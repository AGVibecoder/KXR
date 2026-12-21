//! The phone taken out or put away leaves the scene's exposure easing as it does elsewhere.
//! Opt-in: `LARP_PHONE_EXPOSURE_FIX=1` (also `on`, `true`, `yes`); off by default. Ported from
//! PengVIn 0.3.0. The title's bytes are compared first: another build of the title is left alone.
//!
//! What the title does (retail build, image offsets): the phone's script sets a script timecycle
//! modifier when the phone comes up (`_SET_TIMECYCLE_MODIFIER_BY_HASH` with 0x89fc4a95, through
//! +0x3c23680: the depth of field that blurs the scene behind the phone) and clears it when the
//! phone goes away (`CLEAR_TIMECYCLE_MODIFIER`, +0x3c35f40). Both end in +0x5b7d8f0 with 3, which
//! stores it in a counter (+0x7659800): while it is above 0, +0x55530a0 drops its averaged history
//! and counts it down, one a frame. For those 3 frames the auto exposure takes its target at once
//! instead of easing to it, and with the phone in view the target is about half a stop away: the
//! scene steps brighter or darker on the frame the phone comes up, and back on the frame it goes.
//!
//! So both are hooked: around the phone's set, and around the clear while the phone's modifier is
//! the one set, the counter goes back to what it held before, where the call only wrote its own 3.
//! The modifier and its blur stay; every other set, clear and reset (camera cuts) is the title's.
//!
//! Before anything is written: the set and the clear whole (their writes of the script's modifier
//! and their request of 3), the request, and the counter's reader.

use std::sync::atomic::Ordering::{Acquire, Relaxed};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicUsize};

/// The set by hash (the native's only callee) and its first instructions; the clear and its.
const SET: usize = 0x3c2_3680;
const SET_HEAD: [u8; 6] = [0x48, 0x83, 0xec, 0x28, 0x89, 0xca];
const CLEAR: usize = 0x3c3_5f40;
const CLEAR_HEAD: [u8; 10] = [0x48, 0xb8, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x80, 0x3f];
/// The reset counter, and the script's modifier index (-1 for none).
const COUNTER: usize = 0x765_9800;
const SCRIPT_MODIFIER: usize = 0xab4_bb04;
/// What the set and the clear write in the counter.
const REQUEST: u32 = 3;
/// The phone's modifier.
const PHONE: u32 = 0x89fc_4a95;

/// The code relied on: (image offset, length, FNV-1a 64 of its bytes).
const REGIONS: [(usize, usize, u64); 4] = [
    (SET, 0x30, 0x2ed4_31b6_379c_cea2),         // the set: index, no transition, request
    (CLEAR, 0x2c, 0xac2b_57c5_5cde_c7c1),       // the clear: none, strength 1, request
    (0x5b7_d8f0, 7, 0x6479_7bed_5051_5227),     // the request: the counter's write
    (0x555_30a0, 0x1a5, 0x9e59_3af1_0098_09ac), // the counter's reader: history dropped, counted down
];

static ORIG_SET: AtomicUsize = AtomicUsize::new(0);
static ORIG_CLEAR: AtomicUsize = AtomicUsize::new(0);
static BASE: AtomicUsize = AtomicUsize::new(0);
/// The phone's modifier index, once its set has run.
static PHONE_INDEX: AtomicI32 = AtomicI32::new(-1);

/// Whether `LARP_PHONE_EXPOSURE_FIX` asks for the fix (`1`, `on`, `true`, `yes`).
fn enabled(value: Option<&str>) -> bool {
    matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("1" | "on" | "true" | "yes")
    )
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The image's bytes at `at`, `len` long, if inside the image of `size` bytes.
fn region(base: usize, size: usize, at: usize, len: usize) -> Option<&'static [u8]> {
    if at.checked_add(len).is_none_or(|end| end > size) {
        return None;
    }
    // SAFETY: inside the mapped image (checked against its size).
    Some(unsafe { std::slice::from_raw_parts((base + at) as *const u8, len) })
}

/// Whether the image holds the code this fix relies on, byte for byte.
fn title_matches(base: usize, size: usize) -> bool {
    REGIONS.iter().all(|&(at, len, hash)| region(base, size, at, len).is_some_and(|b| fnv1a64(b) == hash))
        && region(base, size, SET, SET_HEAD.len()) == Some(&SET_HEAD[..])
        && region(base, size, CLEAR, CLEAR_HEAD.len()) == Some(&CLEAR_HEAD[..])
}

/// Runs `call`; where `phone`, puts back in `counter` what it held before, if what it holds after
/// is the call's own request (a frame that counted it down in between keeps its count).
fn keep_counter(counter: &AtomicU32, phone: bool, call: impl FnOnce()) {
    let before = counter.load(Relaxed);
    call();
    if phone {
        let _ = counter.compare_exchange(REQUEST, before, Relaxed, Relaxed);
    }
}

/// Whether the modifier `current` is the phone's: `phone` is its index, once known.
fn is_phone(current: i32, phone: i32) -> bool {
    current >= 0 && current == phone
}

fn counter(base: usize) -> &'static AtomicU32 {
    // SAFETY: the title's aligned u32 in its mapped data, for the process.
    unsafe { AtomicU32::from_ptr((base + COUNTER) as *mut u32) }
}

fn script_modifier(base: usize) -> i32 {
    // SAFETY: the title's i32 in its mapped data.
    unsafe { ((base + SCRIPT_MODIFIER) as *const i32).read_volatile() }
}

unsafe extern "win64" fn set(hash: u32) -> u64 {
    // SAFETY: set to the checked function's trampoline before the hook was placed.
    let title = unsafe {
        std::mem::transmute::<usize, unsafe extern "win64" fn(u32) -> u64>(ORIG_SET.load(Acquire))
    };
    let base = BASE.load(Relaxed);
    let mut made = 0;
    // SAFETY: the title's own call and argument.
    keep_counter(counter(base), hash == PHONE, || made = unsafe { title(hash) });
    if hash == PHONE {
        PHONE_INDEX.store(script_modifier(base), Relaxed);
    }
    made
}

unsafe extern "win64" fn clear() -> u64 {
    // SAFETY: set to the checked function's trampoline before the hook was placed.
    let title =
        unsafe { std::mem::transmute::<usize, unsafe extern "win64" fn() -> u64>(ORIG_CLEAR.load(Acquire)) };
    let base = BASE.load(Relaxed);
    let phone = is_phone(script_modifier(base), PHONE_INDEX.load(Relaxed));
    let mut made = 0;
    // SAFETY: the title's own call.
    keep_counter(counter(base), phone, || made = unsafe { title() });
    made
}

/// Hooks the phone's modifier set and clear in the title image of `size` bytes at `base`, when
/// `LARP_PHONE_EXPOSURE_FIX` is on. Call before the title runs.
pub fn install(base: usize, size: usize) {
    if !enabled(std::env::var("LARP_PHONE_EXPOSURE_FIX").ok().as_deref()) {
        tracing::debug!("phone exposure: off (LARP_PHONE_EXPOSURE_FIX=1 turns it on)");
        return;
    }
    if !title_matches(base, size) {
        tracing::warn!("phone exposure: the title's bytes are not the ones expected (another build?); left as it is");
        return;
    }
    BASE.store(base, Relaxed);
    let hooks: [(usize, &[u8], usize, &AtomicUsize); 2] = [
        (SET, &SET_HEAD, set as *const () as usize, &ORIG_SET),
        (CLEAR, &CLEAR_HEAD, clear as *const () as usize, &ORIG_CLEAR),
    ];
    for (at, head, hook, original) in hooks {
        // SAFETY: whole instructions with no PC-relative field, compared above, in code that has
        // not run yet.
        if let Err(error) = unsafe { larp_loader::detour(base + at, head, &[], hook, original) } {
            tracing::warn!(%error, "phone exposure: title+{at:#x} not hooked; the phone may still step the exposure");
            return;
        }
    }
    tracing::info!("phone exposure: the phone's modifier leaves the exposure easing (LARP_PHONE_EXPOSURE_FIX)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phone_exposure_env_is_opt_in() {
        for on in ["1", "on", "TRUE", " yes "] {
            assert!(enabled(Some(on)), "{on}");
        }
        for off in [None, Some(""), Some("0"), Some("off"), Some("2")] {
            assert!(!enabled(off), "{off:?}");
        }
    }

    #[test]
    fn phone_exposure_request_gives_the_counter_back_what_it_held() {
        let cases = [
            ("nothing pending", true, 0, REQUEST, 0),
            ("a cut's reset pending", true, 2, REQUEST, 2),
            ("another modifier", false, 0, REQUEST, REQUEST),
            ("a frame counted it down", true, 0, 2, 2),
        ];
        for (name, phone, before, after, want) in cases {
            let counter = AtomicU32::new(before);
            keep_counter(&counter, phone, || counter.store(after, Relaxed));
            assert_eq!(counter.load(Relaxed), want, "{name}");
        }
    }

    #[test]
    fn phone_exposure_only_the_phone_s_modifier_is_the_phone_s() {
        assert!(is_phone(3553, 3553));
        assert!(!is_phone(63, 3553), "another modifier");
        assert!(!is_phone(-1, -1), "none set and the phone's never set");
    }

    #[test]
    fn phone_exposure_other_bytes_are_left_alone() {
        let image = vec![0xccu8; 0x400_0000];
        assert!(!title_matches(image.as_ptr() as usize, image.len()));
        assert!(!title_matches(image.as_ptr() as usize, 0x100), "image too small");
    }
}
