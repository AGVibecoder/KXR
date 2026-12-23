//! The half of KXR's F8 menu that talks to the game: a plugin of VISE (letilav0's VI Script Extender, MIT;
//! plugin ABI v1.1), shipped as `vise\plugins\kxr-devmenu.asi`. The menu itself (`larp-hle`
//! `settings/devmenu.rs`) draws and reads the keys; it hands commands to [`kxr_dev_send`] and reads
//! [`Status`] back. Every game command runs here, in VISE's tick on the script thread.
//!
//! The ABI's Rust side comes from larp frontier's route benchmark (GPL-3.0-or-later).

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};

mod game;

use game::Game;

const MAX_ARGS: usize = 32;
pub(crate) const MAX_RETURNS: usize = 4;

#[repr(C)]
struct NativeCtx {
    size: u32,
    arg_count: u32,
    return_count: u32,
    flags: u32,
    args: [u64; MAX_ARGS],
    returns: [u64; MAX_RETURNS],
}

#[repr(C)]
struct StrView {
    data: *const u8,
    len: usize,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Handle {
    id: u32,
    generation: u32,
}

type TickFn = unsafe extern "C" fn(user: *mut c_void, dt: f64);

#[repr(C)]
struct HostApi {
    size: u32,
    abi_major: u16,
    abi_minor: u16,
    ctx: *mut c_void,
    log: unsafe extern "C" fn(*mut c_void, i32, StrView),
    register_tick: unsafe extern "C" fn(*mut c_void, TickFn, *mut c_void, *mut Handle) -> i32,
    unregister_tick: unsafe extern "C" fn(*mut c_void, Handle) -> i32,
    query_capability: *const c_void,
    register_ui: *const c_void,
    unregister_ui: *const c_void,
    invoke_native: unsafe extern "C" fn(*mut c_void, u64, *mut NativeCtx) -> i32,
    invoke_interface: *const c_void,
    resolve_native_name: *const c_void,
}

#[repr(C)]
struct PluginInfo {
    size: u32,
    abi_major: u16,
    abi_minor: u16,
    name: StrView,
    version: StrView,
    author: StrView,
}

/// What the menu shows, copied out by [`kxr_dev_read`]. The same layout is in `larp-hle`
/// `settings/devmenu.rs`; [`PROTOCOL`] goes up with every change to it or to the commands.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    /// The player is in the world and commands run.
    pub ready: u32,
    pub hour: i32,
    pub minute: i32,
    pub time_held: u32,
    /// The weather the menu set (a name's hash), 0 the game's own.
    pub weather: u32,
    pub people: i32,
    pub cars: i32,
    /// How the last teleport or command went (`game::note`).
    pub note: u32,
}

const PROTOCOL: u32 = 1;
/// A command waits for the script thread; more than this means nothing takes them.
const QUEUE: usize = 32;

static HALTED: AtomicBool = AtomicBool::new(false);
static HOST: AtomicPtr<HostApi> = AtomicPtr::new(std::ptr::null_mut());
static COMMANDS: Mutex<VecDeque<(u32, u32)>> = Mutex::new(VecDeque::new());
static STATUS: Mutex<Option<Status>> = Mutex::new(None);
static GAME: Mutex<Option<Game>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn log(text: &str) {
    use std::io::Write;
    let _ = writeln!(std::io::stderr(), "dev menu: {text}");
}

/// The game's commands as VISE calls them.
struct Host;

impl game::Natives for Host {
    fn call(&mut self, hash: u64, args: &[u64]) -> Option<[u64; MAX_RETURNS]> {
        let host = HOST.load(Relaxed);
        if host.is_null() || HALTED.load(Relaxed) || args.len() > MAX_ARGS {
            return None;
        }
        let mut ctx = NativeCtx {
            size: std::mem::size_of::<NativeCtx>() as u32,
            arg_count: args.len() as u32,
            return_count: 0,
            flags: 0,
            args: [0; MAX_ARGS],
            returns: [0; MAX_RETURNS],
        };
        ctx.args[..args.len()].copy_from_slice(args);
        // SAFETY: the host's table and a context of the size it names; called on the script thread (the tick).
        let status = unsafe { ((*host).invoke_native)((*host).ctx, hash, &mut ctx) };
        // A command that faulted inside the game (VISE_ERR_INTERNAL): no more of them this run.
        if status == 8 && !HALTED.swap(true, Relaxed) {
            log(&format!("stopped, command {hash:#018x} faulted inside the game"));
        }
        (status == 0).then_some(ctx.returns)
    }

    fn halted(&self) -> bool {
        HALTED.load(Relaxed)
    }
}

unsafe extern "C" fn tick(_user: *mut c_void, dt: f64) {
    let mut game = lock(&GAME);
    let game = game.get_or_insert_with(Game::default);
    let status = game.tick(&mut Host, dt, || lock(&COMMANDS).pop_front());
    *lock(&STATUS) = Some(status);
    coop(dt);
}

/// The protocol of KXR co-op that is known here (its `HOOK.md`).
const COOP_PROTOCOL: u32 = 2;

type CoopCall = unsafe extern "C" fn(u64, *const u64, u32, *mut u64) -> i32;
type CoopTick = unsafe extern "C" fn(CoopCall, f64);

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

/// Gives KXR co-op, if it is there (`bin\mods\kxr-coop.asi`), its turn on the script thread.
fn coop(dt: f64) {
    static TICK: std::sync::OnceLock<Option<CoopTick>> = std::sync::OnceLock::new();
    let found = *TICK.get_or_init(|| {
        // SAFETY: names that end in a zero; the exports have these signatures at this protocol, asked first. Mods
        // are loaded before the title starts and stay.
        unsafe {
            let module = GetModuleHandleA(c"kxr-coop.asi".as_ptr().cast());
            if module.is_null() {
                return None;
            }
            let protocol = GetProcAddress(module, c"kxr_coop_protocol".as_ptr().cast());
            let tick = GetProcAddress(module, c"kxr_coop_tick".as_ptr().cast());
            if protocol.is_null() || tick.is_null() {
                return None;
            }
            let protocol: unsafe extern "C" fn() -> u32 = std::mem::transmute(protocol);
            (protocol() == COOP_PROTOCOL).then(|| std::mem::transmute::<*mut c_void, CoopTick>(tick))
        }
    });
    if let Some(tick) = found {
        // SAFETY: this is the script thread.
        unsafe { tick(coop_call, dt) };
    }
}

unsafe extern "C" fn coop_call(hash: u64, args: *const u64, count: u32, returns: *mut u64) -> i32 {
    if count as usize > MAX_ARGS || returns.is_null() || (args.is_null() && count != 0) {
        return 1;
    }
    let mut own = [0; MAX_ARGS];
    // SAFETY: the mod gives `count` arguments and room for the values back.
    unsafe {
        if count != 0 {
            std::ptr::copy_nonoverlapping(args, own.as_mut_ptr(), count as usize);
        }
        match game::Natives::call(&mut Host, hash, &own[..count as usize]) {
            Some(back) => {
                std::ptr::copy_nonoverlapping(back.as_ptr(), returns, MAX_RETURNS);
                0
            }
            None => 1,
        }
    }
}

/// The version of the commands and of [`Status`].
#[unsafe(no_mangle)]
pub extern "C" fn kxr_dev_protocol() -> u32 {
    PROTOCOL
}

/// Queues a command for the script thread; 1 if there was room.
#[unsafe(no_mangle)]
pub extern "C" fn kxr_dev_send(command: u32, value: u32) -> u32 {
    let mut queue = lock(&COMMANDS);
    if queue.len() >= QUEUE {
        return 0;
    }
    queue.push_back((command, value));
    1
}

/// Copies the status out; 0 until the script thread has ticked.
///
/// # Safety
/// `out` is null or points to a writable [`Status`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn kxr_dev_read(out: *mut Status) -> u32 {
    let Some(status) = *lock(&STATUS) else { return 0 };
    if out.is_null() {
        return 0;
    }
    // SAFETY: as the caller promises.
    unsafe { out.write(status) };
    1
}

/// The plugin's entry (`vise_plugin_entry_fn`).
///
/// # Safety
/// Called by VISE with its host table and an info block to fill.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vise_plugin_init(host: *const c_void, info: *mut c_void) -> i32 {
    let host = host as *mut HostApi;
    if host.is_null() {
        return 1;
    }
    // SAFETY: the host's table; its size and version are checked before anything past them is used.
    unsafe {
        if (*host).abi_major != 1 || (*host).abi_minor < 1 || ((*host).size as usize) < std::mem::size_of::<HostApi>() {
            return 2;
        }
        if !info.is_null() {
            let view = |text: &'static str| StrView { data: text.as_ptr(), len: text.len() };
            (info as *mut PluginInfo).write(PluginInfo {
                size: std::mem::size_of::<PluginInfo>() as u32,
                abi_major: 1,
                abi_minor: 1,
                name: view("KXR F8 menu"),
                version: view("1.0"),
                author: view("KXR"),
            });
        }
        HOST.store(host, Relaxed);
        let mut handle = Handle::default();
        let status = ((*host).register_tick)((*host).ctx, tick, std::ptr::null_mut(), &mut handle);
        if status != 0 {
            HOST.store(std::ptr::null_mut(), Relaxed);
        }
        status
    }
}

/// The plugin's shutdown (`vise_plugin_shutdown_fn`).
///
/// # Safety
/// Called by VISE once, after `vise_plugin_init` returned 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vise_plugin_shutdown(_host: *const c_void) {
    HOST.store(std::ptr::null_mut(), Relaxed);
}
