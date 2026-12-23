//! The F8 menu: to the waypoint, the time, the weather, fewer people and cars.
//!
//! Game commands run in VISE's plugin `vise\plugins\kxr-devmenu.asi` (`apps/devmenu`), on the game's script
//! thread. VISE is loaded at the first press of F8 and not before, so a game in which nobody opens this menu
//! runs without it. Nothing here is saved: the next start has the game's own world again.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use larp_gpu::overlay::{self, OtherMenu, SettingsCard};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};

use super::menu::{went_down, wrap};
use super::{BACK, CONFIRM, DOWN, LEFT, RIGHT, TOGGLE, UP};

/// The plugin's commands (`apps/devmenu` `game::command`).
mod command {
    pub const TELEPORT: u32 = 1;
    pub const HOUR: u32 = 2;
    pub const HOLD_TIME: u32 = 3;
    pub const WEATHER: u32 = 4;
    pub const LIGHTNING: u32 = 5;
    pub const PEOPLE: u32 = 6;
    pub const CARS: u32 = 7;
}
const PROTOCOL: u32 = 1;

/// The plugin's `Status`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Status {
    ready: u32,
    hour: i32,
    minute: i32,
    time_held: u32,
    weather: u32,
    people: i32,
    cars: i32,
    note: u32,
}

#[derive(Clone, Copy)]
struct Plugin {
    send: unsafe extern "C" fn(u32, u32) -> u32,
    read: unsafe extern "C" fn(*mut Status) -> u32,
}

/// The game's hash of a name (Jenkins one-at-a-time over its lower case).
const fn name_hash(name: &str) -> u32 {
    let bytes = name.as_bytes();
    let (mut h, mut i) = (0u32, 0);
    while i < bytes.len() {
        h = h.wrapping_add(bytes[i].to_ascii_lowercase() as u32);
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
        i += 1;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

const WEATHERS: [(&str, u32); 11] = [
    ("Game's own", 0),
    ("Sunny", name_hash("SUNNY")),
    ("Clouds", name_hash("CLOUDS")),
    ("Overcast", name_hash("OVERCAST")),
    ("Misty", name_hash("MISTY")),
    ("Fog", name_hash("FOG")),
    ("Drizzle", name_hash("DRIZZLE")),
    ("Shower", name_hash("SHOWER")),
    ("Rain", name_hash("RAIN")),
    ("Thunderstorm", name_hash("THUNDERSTORM")),
    ("Hurricane", name_hash("HURRICANE")),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Item {
    Teleport,
    Hour,
    HoldTime,
    Weather,
    Lightning,
    People,
    Cars,
}

const ITEMS: [(Item, &str, &str); 7] = [
    (Item::Teleport, "Teleport to waypoint", "Set a waypoint on the map first. Your car comes along."),
    (Item::Hour, "Time", "Left and Right move the clock one hour."),
    (Item::HoldTime, "Stop the clock", "Keeps the time of day where it is."),
    (Item::Weather, "Weather", "Changes over about 8 seconds. Game's own hands it back."),
    (Item::Lightning, "Lightning flash", "One flash, best seen at night or in a storm."),
    (Item::People, "People", "Fewer people on the street. Those already there leave as you move on."),
    (Item::Cars, "Cars", "Fewer cars, driving and parked. Those already there leave as you move on."),
];

/// Characters in a line under the rows, as in the F11 menu.
pub(super) const LINE: usize = 62;
/// Held keys repeat after the first, then at the second.
const REPEAT: (Duration, Duration) = (Duration::from_millis(400), Duration::from_millis(110));
/// VISE without a tick after this long is not coming.
pub(super) const START: Duration = Duration::from_secs(60);

#[derive(Default)]
struct Menu {
    open: bool,
    cursor: usize,
    f8: bool,
    held: u32,
    repeat: Option<Instant>,
    /// Closed with keys still down: the title gets them when all are up.
    swallow: bool,
    started: Option<Instant>,
    /// What was asked and the plugin has not shown yet: it answers a tick later.
    asked: Option<(Status, Instant)>,
    drawn: Option<SettingsCard>,
}

static MENU: Mutex<Option<Menu>> = Mutex::new(None);
static STARTED: AtomicBool = AtomicBool::new(false);
/// Why VISE could not be started.
static FAILED: OnceLock<String> = OnceLock::new();
static PLUGIN: OnceLock<Plugin> = OnceLock::new();

fn wide(path: &std::ffi::OsStr) -> Vec<u16> {
    path.encode_wide().chain(std::iter::once(0)).collect()
}

/// Loads VISE and has it load its plugins, on a thread of its own. The benchmark's proxy may have done so
/// already (`LARP_BENCH_ROUTE`): then the plugin is only waited for.
pub(super) fn start() {
    if STARTED.swap(true, Ordering::AcqRel) {
        return;
    }
    let run = || {
        let done = std::env::current_exe()
            .map_err(|e| e.to_string())
            .and_then(|exe| boot(&vise_of(exe.parent().unwrap_or(Path::new(".")))));
        if let Err(why) = done {
            tracing::warn!(%why, "dev menu: VISE did not start");
            let _ = FAILED.set(why);
        }
    };
    if std::thread::Builder::new().name("dev-menu-start".into()).spawn(run).is_err() {
        let _ = FAILED.set("no thread for it".into());
    }
}

/// The VISE folder of an exe in `dir`. The OptiScaler runtime uses the one in `bin` too, so a mod put there
/// works whichever upscaler is chosen; its own is only for when that one is missing.
fn vise_of(dir: &Path) -> PathBuf {
    if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("OptiScalerRuntime"))
        && let Some(shared) = dir.parent().map(|bin| bin.join("vise"))
        && shared.join("vise_core.dll").is_file()
    {
        return shared;
    }
    dir.join("vise")
}

/// Starts VISE at once when its plugins folder holds more than KXR's own, or the co-op mod is loaded: those
/// mods work from the start of the title, and VISE takes some 20 s. Without them it waits for F7 or F8. `LARP_NO_MODS=1` leaves them out, as other mods.
fn start_for_mods() {
    static LOOKED: AtomicBool = AtomicBool::new(false);
    if LOOKED.swap(true, Ordering::AcqRel) || std::env::var("LARP_NO_MODS").is_ok_and(|v| v.trim() == "1") {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let mut others = others_in(&vise_of(exe.parent().unwrap_or(Path::new("."))).join("plugins"));
    // SAFETY: a name that ends in a zero.
    if !unsafe { GetModuleHandleW(wide("kxr-coop.asi".as_ref()).as_ptr()) }.is_null() {
        others.push("kxr-coop.asi".into());
    }
    if !others.is_empty() {
        println!("VISE mods      {}", others.join(", "));
        start();
    }
}

/// The mods in `plugins`: not KXR's own plugin, nor VISE's script plugin, which does nothing by itself.
fn others_in(plugins: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(plugins)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.to_ascii_lowercase().ends_with(".asi") && !["kxr-devmenu.asi", "vise-luau.asi"].iter().any(|own| n.eq_ignore_ascii_case(own)))
        .collect();
    names.sort();
    names
}

fn boot(vise: &Path) -> Result<(), String> {
    if !vise.join("plugins").join("kxr-devmenu.asi").is_file() {
        return Err("bin\\vise\\plugins\\kxr-devmenu.asi is missing".into());
    }
    let core = vise.join("vise_core.dll");
    // SAFETY: a path that ends in a zero; the export has this signature (VISE's `vise_core.h`), and the path
    // outlives the call.
    unsafe {
        if !GetModuleHandleW(wide("vise_core.dll".as_ref()).as_ptr()).is_null() {
            return Ok(());
        }
        let module = LoadLibraryW(wide(core.as_os_str()).as_ptr());
        if module.is_null() {
            return Err("bin\\vise\\vise_core.dll did not load".into());
        }
        let Some(entry) = GetProcAddress(module, c"vise_core_bootstrap".as_ptr().cast()) else {
            return Err("vise_core.dll has no entry".into());
        };
        let entry: unsafe extern "C" fn(*const u16) -> i32 = std::mem::transmute(entry);
        let code = entry(wide(vise.as_os_str()).as_ptr());
        tracing::info!(code, "dev menu: VISE started");
    }
    Ok(())
}

/// Why VISE did not start, if it did not.
pub(super) fn failed() -> Option<&'static str> {
    FAILED.get().map(String::as_str)
}

fn plugin() -> Option<Plugin> {
    if let Some(p) = PLUGIN.get() {
        return Some(*p);
    }
    // SAFETY: names that end in a zero; the exports have these signatures at this protocol, asked first. VISE
    // keeps its plugins loaded until the game ends.
    let found = unsafe {
        let module = GetModuleHandleW(wide("kxr-devmenu.asi".as_ref()).as_ptr());
        if module.is_null() {
            return None;
        }
        let protocol: unsafe extern "C" fn() -> u32 =
            std::mem::transmute(GetProcAddress(module, c"kxr_dev_protocol".as_ptr().cast())?);
        if protocol() != PROTOCOL {
            let _ = FAILED.set("kxr-devmenu.asi is from another KXR version".into());
            return None;
        }
        let send = GetProcAddress(module, c"kxr_dev_send".as_ptr().cast())?;
        let read = GetProcAddress(module, c"kxr_dev_read".as_ptr().cast())?;
        Plugin {
            send: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn(u32, u32) -> u32>(send),
            read: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn(*mut Status) -> u32>(read),
        }
    };
    Some(*PLUGIN.get_or_init(|| found))
}

fn read() -> Option<Status> {
    let mut status = Status::default();
    // SAFETY: a `Status` to write to, of the layout `PROTOCOL` names.
    let ticked = unsafe { (plugin()?.read)(std::ptr::from_mut(&mut status).cast::<Status>()) };
    (ticked != 0).then_some(status)
}

/// What a press on `item` asks for, `way` -1 or 1 (0: Enter), as a command and the status it leads to.
fn ask(item: Item, way: i32, now: Status) -> Option<(u32, u32, Status)> {
    let mut to = now;
    let way1 = if way == 0 { 1 } else { way };
    Some(match item {
        Item::Teleport if way == 0 => (command::TELEPORT, 0, to),
        Item::Lightning if way == 0 => (command::LIGHTNING, 0, to),
        Item::Teleport | Item::Lightning => return None,
        Item::Hour => {
            (to.hour, to.minute) = ((now.hour + way1).rem_euclid(24), 0);
            (command::HOUR, to.hour as u32, to)
        }
        Item::HoldTime => {
            to.time_held = u32::from(now.time_held == 0);
            (command::HOLD_TIME, to.time_held, to)
        }
        Item::Weather => {
            let at = WEATHERS.iter().position(|w| w.1 == now.weather).unwrap_or(0) as i32;
            to.weather = WEATHERS[(at + way1).rem_euclid(WEATHERS.len() as i32) as usize].1;
            (command::WEATHER, to.weather, to)
        }
        // Left makes fewer; Enter goes back to all of them.
        Item::People => {
            to.people = if way == 0 { 100 } else { (now.people + way * 10).clamp(0, 100) };
            (command::PEOPLE, to.people as u32, to)
        }
        Item::Cars => {
            to.cars = if way == 0 { 100 } else { (now.cars + way * 10).clamp(0, 100) };
            (command::CARS, to.cars as u32, to)
        }
    })
}

/// The menu's share of a poll of the input, before the F10 menu's: `f8` and the `held` actions, `anything`
/// pressed at all. True if neither the title nor the F10 menu is to get this poll.
pub fn input(held: u32, f8: bool, anything: bool) -> bool {
    start_for_mods();
    let mut guard = MENU.lock().unwrap_or_else(PoisonError::into_inner);
    let menu = guard.get_or_insert_with(Menu::default);
    poll(menu, held, f8, anything, Instant::now())
}

fn poll(m: &mut Menu, held: u32, f8: bool, anything: bool, now: Instant) -> bool {
    let f8_pressed = went_down(&mut m.f8, f8);
    let fresh = held & !std::mem::replace(&mut m.held, held);
    if !m.open {
        if f8_pressed && !super::menu_open() {
            m.open = true;
            m.repeat = None;
            m.drawn = None;
            m.started.get_or_insert(now);
            super::set_menu_open(true);
            start();
        } else {
            m.swallow &= anything;
            return m.swallow;
        }
    } else if f8_pressed || fresh & (BACK | TOGGLE) != 0 {
        m.open = false;
        m.swallow = true;
        super::set_menu_open(false);
        overlay::hide();
        return true;
    }

    let status = read().filter(|s| s.ready != 0);
    // The plugin's answer, or for a moment what was just asked: keys come faster than script ticks.
    if m.asked.is_some_and(|(_, at)| now.duration_since(at) > Duration::from_millis(500)) {
        m.asked = None;
    }
    let shown = status.map(|s| m.asked.map_or(s, |(a, _)| Status { note: s.note, ..a }));

    const STEPS: u32 = UP | DOWN | LEFT | RIGHT;
    let mut act = fresh;
    if fresh & STEPS != 0 {
        m.repeat = Some(now + REPEAT.0);
    } else if held & STEPS == 0 {
        m.repeat = None;
    } else if m.repeat.is_some_and(|at| now >= at) {
        m.repeat = Some(now + REPEAT.1);
        act |= held & STEPS;
    }
    if act & UP != 0 {
        m.cursor = (m.cursor + ITEMS.len() - 1) % ITEMS.len();
    } else if act & DOWN != 0 {
        m.cursor = (m.cursor + 1) % ITEMS.len();
    }
    let way = if act & LEFT != 0 {
        Some(-1)
    } else if act & RIGHT != 0 {
        Some(1)
    } else {
        (act & CONFIRM != 0).then_some(0)
    };
    let mut shown = shown;
    if let (Some(way), Some(at), Some(p)) = (way, shown, plugin())
        && let Some((command, value, to)) = ask(ITEMS[m.cursor].0, way, at)
    {
        // SAFETY: the plugin's export, found at this protocol.
        if unsafe { (p.send)(command, value) } != 0 {
            m.asked = Some((to, now));
            shown = Some(to);
        }
    }

    let waited = m.started.map_or(Duration::ZERO, |at| now.duration_since(at));
    let card = card(m.cursor, shown, FAILED.get().map(String::as_str), read(), waited);
    if m.drawn.as_ref() != Some(&card) {
        m.drawn = Some(card.clone());
        overlay::show_settings_card(card);
    }
    true
}

fn value(item: Item, s: Status) -> String {
    let share = |p: i32| if p >= 100 { "100% (all)".to_owned() } else { format!("{p}%") };
    match item {
        Item::Teleport | Item::Lightning => "Enter".into(),
        Item::Hour => format!("{:02}:{:02}", s.hour, s.minute),
        Item::HoldTime => if s.time_held != 0 { "On" } else { "Off" }.into(),
        Item::Weather => WEATHERS.iter().find(|w| w.1 == s.weather).map_or("Game's own", |w| w.0).into(),
        Item::People => share(s.people),
        Item::Cars => share(s.cars),
    }
}

/// How a line is meant.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mood {
    Plain,
    Good,
    Bad,
}

/// The line under the list: how the last command went, or what is being waited for.
fn state_line(shown: Option<Status>, failed: Option<&str>, raw: Option<Status>, waited: Duration) -> (String, Mood) {
    if let Some(why) = failed {
        return (format!("Not available: {why}."), Mood::Bad);
    }
    match (shown.or(raw).map(|s| s.note), shown.is_some()) {
        (Some(5), _) => ("Stopped: a command failed inside the game. Restart to use this menu.".into(), Mood::Bad),
        (Some(1), _) => ("Teleporting...".into(), Mood::Good),
        (_, false) if raw.is_some() => ("Waiting until you are in the game world.".into(), Mood::Plain),
        (_, false) if waited > START => ("Did not start. It needs game version 1.0.2.1.".into(), Mood::Bad),
        (_, false) => ("Starting...".into(), Mood::Plain),
        (Some(2), _) => ("You are at the waypoint.".into(), Mood::Good),
        (Some(3), _) => ("There is no waypoint. Set one on the map.".into(), Mood::Bad),
        (Some(4), _) => ("The teleport did not get there.".into(), Mood::Bad),
        _ => ("Ready. Nothing here is saved.".into(), Mood::Plain),
    }
}

fn card(cursor: usize, shown: Option<Status>, failed: Option<&str>, raw: Option<Status>, waited: Duration) -> SettingsCard {
    let (status, mood) = state_line(shown, failed, raw, waited);
    let turns = !matches!(ITEMS[cursor].0, Item::Teleport | Item::Lightning);
    SettingsCard {
        title: "WORLD".into(),
        rows: ITEMS.iter().map(|(item, label, _)| ((*label).into(), shown.map_or(String::new(), |s| value(*item, s)))).collect(),
        selected: cursor,
        // Left and Right change it at once: shown with its arrows.
        editing: turns && shown.is_some(),
        details: wrap(ITEMS[cursor].2, LINE),
        status,
        warning: mood == Mood::Bad,
        other: Some(OtherMenu {
            heading: "DEV MENU",
            key: "F8",
            keys: "UP / DOWN    MOVE       LEFT / RIGHT    CHANGE       ENTER    DO IT       F8    CLOSE",
            good: mood == Mood::Good,
            ..OtherMenu::default()
        }),
        ..SettingsCard::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Status = Status { ready: 1, hour: 23, minute: 41, time_held: 0, weather: 0, people: 100, cars: 10, note: 0 };

    #[test]
    fn names_hash_as_the_game_hashes_them() {
        // The one the route benchmark has always set.
        assert_eq!(WEATHERS[1].1, 1_632_247_697);
    }

    #[test]
    fn both_runtimes_use_the_same_vise_folder() {
        let bin = std::env::temp_dir().join(format!("kxr-vise-{}", std::process::id()));
        let opti = bin.join("OptiScalerRuntime");
        std::fs::create_dir_all(bin.join("vise")).unwrap();
        assert_eq!(vise_of(&opti), opti.join("vise"));
        std::fs::write(bin.join("vise").join("vise_core.dll"), "").unwrap();
        assert_eq!(vise_of(&opti), bin.join("vise"));
        assert_eq!(vise_of(&bin), bin.join("vise"));
        std::fs::remove_dir_all(&bin).unwrap();
    }

    #[test]
    fn only_other_plugins_start_vise_early() {
        let dir = std::env::temp_dir().join(format!("kxr-plugins-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for name in ["kxr-devmenu.asi", "vise-luau.asi", "readme.txt", "old.asi.off"] {
            std::fs::write(dir.join(name), "").unwrap();
        }
        assert!(others_in(&dir).is_empty());
        std::fs::write(dir.join("ViceGarageBoats.asi"), "").unwrap();
        assert_eq!(others_in(&dir), ["ViceGarageBoats.asi"]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(others_in(&dir).is_empty());
    }

    #[test]
    fn values_wrap_or_stop_at_their_ends() {
        assert_eq!(ask(Item::Hour, 1, HERE).unwrap().1, 0);
        assert_eq!(ask(Item::Weather, -1, HERE).unwrap().1, name_hash("HURRICANE"));
        assert_eq!(ask(Item::Cars, -1, HERE).unwrap().1, 0);
        assert_eq!(ask(Item::People, 1, HERE).unwrap().1, 100);
        assert_eq!(ask(Item::Cars, 0, HERE).unwrap().1, 100);
        // Holding Right on the list must not fire a teleport.
        assert!(ask(Item::Teleport, 1, HERE).is_none());
    }

    #[test]
    fn a_closed_menu_leaves_the_input_alone() {
        let mut m = Menu::default();
        assert!(!poll(&mut m, UP | CONFIRM, false, true, Instant::now()));
        // Closed with a key still down, the title gets nothing until it is up.
        m.swallow = true;
        assert!(poll(&mut m, 0, false, true, Instant::now()));
        assert!(!poll(&mut m, 0, false, false, Instant::now()));
    }

    #[test]
    fn f8_opens_and_closes_every_time() {
        let _one = super::super::menu::ONE_MENU.lock().unwrap_or_else(PoisonError::into_inner);
        let mut m = Menu::default();
        for round in 0..3 {
            for (down, open) in [(true, true), (true, true), (false, true), (true, false), (true, false), (false, false)] {
                poll(&mut m, 0, down, down, Instant::now());
                assert_eq!(m.open, open, "round {round}");
            }
        }
        // Escape closes it, and F8 opens it again.
        for (held, f8, open) in [(0, true, true), (0, false, true), (BACK, false, false), (0, false, false), (0, true, true), (0, false, true), (0, true, false)] {
            poll(&mut m, held, f8, f8 || held != 0, Instant::now());
            assert_eq!(m.open, open);
        }
    }

    #[test]
    fn the_card_says_what_the_cursor_is_on() {
        for cursor in 0..ITEMS.len() {
            for note in 0..6 {
                for shown in [None, Some(Status { note, ..HERE })] {
                    let c = card(cursor, shown, None, shown, START * 2);
                    assert!(c.selected == cursor && c.rows.len() == ITEMS.len() && c.details.len() <= 2);
                    assert!(c.status.len() <= 76, "{}", c.status);
                    assert!(!c.editing || shown.is_some());
                }
            }
        }
    }

    /// `KXR_PANELS=<folder>`: as `coop`'s.
    #[test]
    #[ignore = "writes pictures"]
    fn cards_to_look_at() {
        let dir = PathBuf::from(std::env::var("KXR_PANELS").unwrap());
        for (name, c) in [("8-ready", card(3, Some(HERE), None, Some(HERE), START)), ("9-starting", card(0, None, None, None, Duration::ZERO))] {
            let (w, h, rgb) = overlay::preview_card(c, (3440, 1440)).unwrap();
            std::fs::write(dir.join(format!("{name}-{w}x{h}.rgb")), rgb.concat()).unwrap();
        }
    }
}
