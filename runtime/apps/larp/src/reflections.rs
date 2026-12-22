//! KXR reflection resolution and Ultra repair. Adapted from Redstone LRRLP's
//! rtultra.rs and reflections.rs (GPL-3.0). The global map is from
//! sov87's larp-rt-ultra, Ultra repair from Thanos Larp and the opaque
//! reflection layer change from joeytho (PR 46).
//! Layer choices are applied once, before reflection targets are allocated.
//! Auto retains each GI row's native resolution. No runtime resource resize.

use larp_loader::callhook::{self, Regs};
use std::sync::atomic::{
    AtomicBool, AtomicUsize,
    Ordering::{Acquire, Relaxed, Release},
};
static CUSTOM_LAYERS: AtomicBool = AtomicBool::new(false);
static REPAIR_LOGGED: AtomicBool = AtomicBool::new(false);
static LAST_TIER: AtomicUsize = AtomicUsize::new(usize::MAX);
static BASE: AtomicUsize = AtomicUsize::new(0);
static UPSCALE_OFF: AtomicBool = AtomicBool::new(false);
static LAST_PRESET: AtomicUsize = AtomicUsize::new(usize::MAX);

/// The retail build these offsets are for (1.0.2.1, the BLAKE3 of the exe).
const RETAIL_BUILD: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";

/// The global illumination presets: one row per quality, low to ultra.
const PRESETS: usize = 0x06B4_D760;
const PRESET_BYTES: usize = 0x100;
const HIGH: usize = 2;
/// In a preset: the three reflection shifts (u32).
const PRESET_SHIFTS: usize = 0x20;
/// In a preset: two u32 the pass recorder (`+0x358df90`) puts in its constants.
const PRESET_COUNTS: usize = 0x2C;
/// In a preset: four f32 (start, end) pairs the setup copies on.
const PRESET_RANGES: usize = 0x60;
/// High's row as the image has it, checked before anything changes.
const HIGH_STOCK_SHIFTS: [u32; 3] = [1, 1, 1];
const HIGH_STOCK_COUNTS: [u32; 2] = [2, 2];
const HIGH_STOCK_RANGES: [f32; 8] = [1.0, 2.0, 1.0, 1.0, 0.5, 0.75, 0.5, 0.5];

/// The title's reflection upscale switch (a byte; 1 runs the upscale).
const UPSCALE_SWITCH: usize = 0x06B4_DF58;
/// The reflection setup: push rbp ; push r15 ; push r14 ; push r13 ; push r12.
const SETUP: usize = 0x01EE_A9E0;
const SETUP_PROLOGUE: [u8; 9] = [0x55, 0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54];
/// The setup does its work only while this byte is 1.
const SETUP_ARMED: usize = 0x0876_E10C;
/// In the setup's settings (`rcx`): the preset it sizes for (i32, clamped to 0..=3 by the title).
const SETUP_PRESET: usize = 0x58;
/// The reflection teardown: push r15 ; push r14 ; push r13.
const TEARDOWN: usize = 0x0358_D170;
const TEARDOWN_PROLOGUE: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
/// The traced slots, then (8 words on) their full-size targets.
const SLOTS: usize = 0x0876_E640;
/// The traced slots the setup can give their target's texture.
const SHARING_SLOTS: [usize; 6] = [0, 1, 2, 4, 5, 6];
const RVA_ULTRA_ROW: usize = 0x06B4_DA60;
const RVA_GI_TIER: usize = 0x06B4_DEF4;
const RVA_MIN_HISTORY_BLEND: usize = 0x06B4_DF40;
const RVA_TEMPORAL_RAMP: usize = 0x06B4_DF48;
const RVA_SCREEN_PROBE_WEIGHT: usize = 0x06B4_DC94;
const RVA_SCREEN_PROBE_HYST: usize = 0x06B4_DC98;
const RVA_RADIANCE_HYST_1: usize = 0x06B4_DD94;
const RVA_RADIANCE_HYST_2: usize = 0x06B4_DD9C;
const RVA_RADIANCE_HYST_3: usize = 0x06B4_DE28;

// Ultra-row degenerate [1, 1, 1, 1] / NaN sanitization targets (4-float vectors each):
const Q3_ROUGH_RVAS: [usize; 2] = [RVA_ULTRA_ROW + 0x60, RVA_ULTRA_ROW + 0x70];
const Q3_REMAP_RVAS: [usize; 3] = [
    RVA_ULTRA_ROW + 0x80,
    RVA_ULTRA_ROW + 0x90,
    RVA_ULTRA_ROW + 0xA0,
];
const LIVE_ROUGH_RVAS: [usize; 3] = [0x06B4_DF70, 0x06B4_DF80, 0x06B4_DF90];
const LIVE_REMAP_RVAS: [usize; 3] = [0x0876_E160, 0x0876_E170, 0x0876_E180];

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() <= 1e-4
}

#[inline]
fn stock_pe_floats_match(
    ramp: f32,
    blend: f32,
    sp_hyst: f32,
    sp_weight: f32,
    rad_h1: f32,
    rad_h2: f32,
    rad_h3: f32,
) -> bool {
    approx_eq(ramp, 8.0)
        && approx_eq(blend, 0.05)
        && approx_eq(sp_hyst, 0.995)
        && approx_eq(sp_weight, 8.0)
        && approx_eq(rad_h1, 0.995)
        && approx_eq(rad_h2, 0.95)
        && approx_eq(rad_h3, 0.95)
}

#[inline]
unsafe fn read_val<T: Copy>(base: usize, rva: usize) -> T {
    // SAFETY: caller guarantees `base` is the mapped retail 1.0.2.1 image and `rva` is valid.
    unsafe { ((base + rva) as *const T).read_volatile() }
}

#[inline]
unsafe fn write_if_diff<T: Copy + PartialEq>(base: usize, rva: usize, value: T) {
    // SAFETY: caller guarantees `base` is the mapped retail 1.0.2.1 image and `rva` is writable.
    let ptr = (base + rva) as *mut T;
    let cur = unsafe { ptr.read_volatile() };
    if cur != value {
        unsafe { ptr.write_volatile(value) };
    }
}

// Thanos Larp 6.2, GPL-3.0, foolery-hle/src/rtultra.rs (5442dba412d9).
// Stock mode only. Keep finite lanes, including equal endpoints, unmodified.
fn sanitize_vec4(v: &mut [f32; 4]) -> bool {
    let mut changed = false;
    for lane in v.iter_mut() {
        if !lane.is_finite() {
            *lane = 0.0;
            changed = true;
        }
    }
    changed
}

unsafe fn guard_thanos(base: usize) -> u32 {
    let mut fixed = 0;
    for &rva in Q3_ROUGH_RVAS
        .iter()
        .chain(&Q3_REMAP_RVAS)
        .chain(&LIVE_ROUGH_RVAS)
        .chain(&LIVE_REMAP_RVAS)
    {
        // SAFETY: identical five Ultra and six live vectors in the verified title.
        let mut v = unsafe { read_val::<[f32; 4]>(base, rva) };
        if sanitize_vec4(&mut v) {
            unsafe { write_if_diff(base, rva, v) };
            fixed += 1;
        }
    }
    fixed
}

// Order matches the title's opaque, glass and water slots.
fn layer_rows(value: &str) -> Option<[[u32; 3]; 2]> {
    let mut fields = value.split(',');
    let mut rows = [HIGH_STOCK_SHIFTS, [0; 3]];
    let mut custom = false;
    for layer in 0..3 {
        let shift = match fields.next()? {
            "auto" => continue,
            "half" => 1,
            "full" => 0,
            _ => return None,
        };
        custom = true;
        for row in &mut rows {
            row[layer] = shift;
        }
    }
    (custom && fields.next().is_none()).then_some(rows)
}

fn compatible(hash: &str, base: usize, len: usize) -> bool {
    hash == RETAIL_BUILD
        && base != 0
        && base % 8 == 0
        && len >= SLOTS + 16 * 8
        && base.checked_add(len).is_some()
}

/// # Safety
/// The entire original title image must still be mapped, its data writable,
/// before any game code runs. Called once by the loader.
pub unsafe fn install(hash: &str, base: usize, len: usize) {
    if std::env::var("KXR_REFLECTIONS").as_deref() != Ok("1") {
        return;
    }
    let layers = std::env::var("KXR_REFLECTION_LAYERS")
        .ok()
        .and_then(|v| layer_rows(&v));
    if !compatible(hash, base, len) {
        eprintln!("KXR reflection controls disabled (incompatible game image)");
        return;
    }
    // SAFETY: all fields and entry signatures lie within the verified image.
    unsafe {
        let ramp: f32 = read_val(base, RVA_TEMPORAL_RAMP);
        let blend: f32 = read_val(base, RVA_MIN_HISTORY_BLEND);
        let sp_hyst: f32 = read_val(base, RVA_SCREEN_PROBE_HYST);
        let sp_weight: f32 = read_val(base, RVA_SCREEN_PROBE_WEIGHT);
        let rad_h1: f32 = read_val(base, RVA_RADIANCE_HYST_1);
        let rad_h2: f32 = read_val(base, RVA_RADIANCE_HYST_2);
        let rad_h3: f32 = read_val(base, RVA_RADIANCE_HYST_3);

        if !stock_pe_floats_match(ramp, blend, sp_hyst, sp_weight, rad_h1, rad_h2, rad_h3)
            || read_val::<[u8; 9]>(base, SETUP) != SETUP_PROLOGUE
            || read_val::<[u8; 6]>(base, TEARDOWN) != TEARDOWN_PROLOGUE
            || read_val::<[u32; 3]>(base, RVA_ULTRA_ROW + PRESET_SHIFTS) != [0; 3]
        {
            eprintln!("KXR reflection controls disabled (unexpected RT state or entry point)");
            return;
        }
    }
    let high = base + PRESETS + HIGH * PRESET_BYTES;
    // SAFETY: the exact retail image (its hash) at `base`: aligned reads of its `.data`.
    let (shifts, counts, ranges, switch) = unsafe {
        (
            *((high + PRESET_SHIFTS) as *const [u32; 3]),
            *((high + PRESET_COUNTS) as *const [u32; 2]),
            *((high + PRESET_RANGES) as *const [f32; 8]),
            *((base + UPSCALE_SWITCH) as *const u8),
        )
    };
    if shifts != HIGH_STOCK_SHIFTS
        || counts != HIGH_STOCK_COUNTS
        || ranges != HIGH_STOCK_RANGES
        || switch != 1
    {
        eprintln!("KXR reflection controls disabled (GI High table mismatch)");
        return;
    }
    // Publish only after both hooks succeed. A callback left installed on
    // partial failure sees a null BASE and has no effect.
    let result = unsafe {
        callhook::hook_entry(base + TEARDOWN, &TEARDOWN_PROLOGUE, teardown_entered)
            .and_then(|()| callhook::hook_entry(base + SETUP, &SETUP_PROLOGUE, setup_entered))
    };
    if let Err(e) = result {
        eprintln!("KXR reflection controls disabled (reflection setup failed: {e})");
        return;
    }
    if let Some([high_shifts, ultra_shifts]) = layers {
        // SAFETY: both stock rows and the exact image were verified above.
        // Set the rows once during startup, before any title thread reads them.
        unsafe {
            write_if_diff(base, high - base + PRESET_SHIFTS, high_shifts);
            write_if_diff(base, RVA_ULTRA_ROW + PRESET_SHIFTS, ultra_shifts);
        }
        CUSTOM_LAYERS.store(true, Relaxed);
        eprintln!(
            "KXR reflection layers (opaque/glass/water, 0=full 1=half) High={high_shifts:?} Ultra={ultra_shifts:?}"
        );
    }
    BASE.store(base, Release);
}

/// Called on the title's settings-update thread.
pub fn tick() {
    let base = BASE.load(Acquire);
    if base == 0 {
        return;
    }
    // SAFETY: install verified and published the mapped image. The process
    // cannot unload it while the title's frame callback is running.
    let custom = CUSTOM_LAYERS.load(Relaxed);
    unsafe {
        let fixed = guard_thanos(base);
        let tier = read_val::<i32>(base, RVA_GI_TIER);
        if (0..=3).contains(&tier) {
            let upscale = if custom && tier >= HIGH as i32 {
                let row = PRESETS + tier as usize * PRESET_BYTES + PRESET_SHIFTS;
                u8::from(!upscale_off_for(read_val::<[u32; 3]>(base, row)))
            } else {
                u8::from(tier != 3)
            };
            write_if_diff(base, UPSCALE_SWITCH, upscale);
            if LAST_TIER.load(Relaxed) != tier as usize
                && LAST_TIER.swap(tier as usize, Relaxed) != tier as usize
            {
                let mode = "reflections";
                eprintln!("KXR {mode} active, GI={tier}, reflection upscale={upscale}");
            }
        }
        if fixed > 0 && !REPAIR_LOGGED.load(Relaxed) && !REPAIR_LOGGED.swap(true, Relaxed) {
            eprintln!("KXR Thanos Ultra first repair, vectors={fixed}");
        }
    }
}
fn upscale_off_for(shifts: [u32; 3]) -> bool {
    shifts[0] == 0
}

unsafe extern "C" fn setup_entered(regs: *mut Regs) {
    let base = BASE.load(Acquire);
    if base == 0 {
        return;
    }
    // SAFETY: the exact retail image verified at install; `rcx` is the setup's settings.
    unsafe {
        if *((base + SETUP_ARMED) as *const u8) != 1 {
            return;
        }
        let Some(settings) = regs.as_ref().map(|r| r.rcx as usize) else {
            return;
        };
        if settings == 0 || settings % 4 != 0 || settings.checked_add(SETUP_PRESET + 4).is_none() {
            return;
        }
        let preset = read_val::<u32>(settings, SETUP_PRESET) as usize;
        if preset > 3 {
            return;
        }
        let shifts = *((base + PRESETS + preset * PRESET_BYTES + PRESET_SHIFTS) as *const [u32; 3]);
        if LAST_PRESET.load(Relaxed) != preset && LAST_PRESET.swap(preset, Relaxed) != preset {
            tracing::info!(preset, ?shifts, "KXR reflection setup");
            if CUSTOM_LAYERS.load(Relaxed) {
                eprintln!("KXR reflection target setup GI={preset} shifts={shifts:?}");
            }
        }
        let switch = (base + UPSCALE_SWITCH) as *mut u8;
        if upscale_off_for(shifts) {
            *switch = 0;
            if !UPSCALE_OFF.swap(true, Relaxed) {
                tracing::info!(
                    preset,
                    ?shifts,
                    "reflections: car paint layer full size, title upscale turned off"
                );
            }
        } else if UPSCALE_OFF.swap(false, Relaxed) {
            *switch = 1;
            tracing::info!(
                preset,
                ?shifts,
                "reflections: car paint layer reduced again, title upscale back on"
            );
        }
    }
}

fn unshare_slots(slots: &mut [u64; 16]) -> usize {
    let mut cleared = 0;
    for i in SHARING_SLOTS {
        if slots[i] != 0 && slots[i] == slots[i + 8] {
            slots[i] = 0;
            cleared += 1;
        }
    }
    cleared
}

unsafe extern "C" fn teardown_entered(_regs: *mut Regs) {
    let base = BASE.load(Acquire);
    if base == 0 {
        return;
    }
    // SAFETY: the exact retail image at `base`; slots are 8-byte aligned `.data`.
    let cleared = unshare_slots(unsafe { &mut *((base + SLOTS) as *mut [u64; 16]) });
    if cleared > 0 {
        tracing::info!(
            cleared,
            "reflections: teardown frees each full-size texture once (shared slots cleared)"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_layer_choices_preserve_auto_and_select_the_opaque_upscaler() {
        let options = ["auto", "half", "full"];
        for i in 0..27 {
            let inputs = [options[i % 3], options[i / 3 % 3], options[i / 9]];
            let got = layer_rows(&inputs.join(","));
            if i == 0 {
                assert_eq!(got, None);
                continue;
            }
            for (tier, row) in got.unwrap().into_iter().enumerate() {
                let expected = inputs.map(|v| match v {
                    "auto" => {
                        if tier == 0 {
                            1
                        } else {
                            0
                        }
                    }
                    "half" => 1,
                    _ => 0,
                });
                assert_eq!(row, expected);
                assert_eq!(upscale_off_for(row), expected[0] == 0);
            }
        }
        for bad in [
            "full",
            "half,,full",
            "half,full,auto,half",
            "other,auto,auto",
        ] {
            assert_eq!(layer_rows(bad), None);
        }
        assert_eq!(layer_rows("full,half,half"), Some([[0, 1, 1]; 2]));
    }

    #[test]
    fn the_teardown_frees_a_shared_texture_once() {
        let mut slots = [0u64; 16];
        slots[0] = 0xA;
        slots[8] = 0xA;
        slots[1] = 0xB;
        slots[9] = 0xC;
        slots[3] = 0xD;
        slots[11] = 0xD;
        slots[6] = 0xE;
        slots[14] = 0xE;
        assert_eq!(unshare_slots(&mut slots), 2);
        assert_eq!(slots[..8], [0, 0xB, 0, 0xD, 0, 0, 0, 0]);
        assert_eq!(slots[8..], [0xA, 0xC, 0, 0xD, 0, 0, 0xE, 0]);
        assert_eq!(unshare_slots(&mut slots), 0);
    }

    #[test]
    fn the_upscale_is_off_whenever_car_paint_is_full_size() {
        assert!(upscale_off_for([0, 1, 1]));
        assert!(upscale_off_for([0, 0, 0]));
        assert!(!upscale_off_for(HIGH_STOCK_SHIFTS));
        assert!(!upscale_off_for([1, 0, 0]));
    }

    #[test]
    fn reject_invalid_or_short_images_before_reading_them() {
        assert!(!compatible(RETAIL_BUILD, 0, usize::MAX));
        assert!(!compatible("other", 0x10000, 0xb06d000));
        assert!(!compatible(RETAIL_BUILD, 0x10000, SLOTS + 127));
        assert!(!compatible(RETAIL_BUILD, 0x10000, usize::MAX));
        assert!(compatible(RETAIL_BUILD, 0x10000, 0xb06d000));
    }
    #[test]
    fn thanos_changes_only_non_finite_lanes() {
        let mut valid = [1.0; 4];
        assert!(!sanitize_vec4(&mut valid));
        assert_eq!(valid, [1.0; 4]);
        let mut invalid = [f32::NAN, 0.75, f32::INFINITY, f32::NEG_INFINITY];
        assert!(sanitize_vec4(&mut invalid));
        assert_eq!(invalid, [0.0, 0.75, 0.0, 0.0]);
        assert!(!sanitize_vec4(&mut invalid));
    }
}
