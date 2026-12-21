//! Directional (sun) shadow atlas and middle-cascade fit
//! (`larp_game::hooks::Shadows`), ported from PengVIn 0.3.0 `shadows.rs`.
//! The CPU half only. Larger atlas tiles come from the title's own sizing
//! policy, and C1/C2 are refitted further out in the retail cascade builder.
//!
//! - `LARP_SUN_SHADOW_QUALITY=high|ultra`: opt-in, off by default. Unset,
//!   empty, `off`, `native`, `low` or `medium` places nothing. `high` and
//!   `ultra` both raise every sun atlas tile to 4096 px (the two atlases go
//!   from 2048x8192 and 1024x4096 to 4096x16384 each, about 256 MiB of D16
//!   in all, up from about 40 MiB). They also push C1 out to 2x and C2 out to
//!   3.1x their retail far planes, with C2's projection trimmed back toward
//!   the camera and its small-caster cutoff scaled to match. A value that does
//!   not parse is warned about and places nothing.
//! - `LARP_SUN_LONG_SHADOWS=1`: **not ported**, warned about and ignored.
//!
//! What PengVIn does on the GPU side and this does not: `High` (`Mixed`)
//! rasterizes C0/C1 into private 1024/2048 depth targets and blits them into
//! the atlas. `Ultra` rasterizes C2 into a private 8192 target and has the
//! four sun resolve programs sample it through a pushed descriptor. Both also
//! patch the tile classifier's checkerboard predicate (`d3d12x/c2.rs`,
//! `c2_draw.rs`, `pengvin-shader/spirv/c2.rs`). Those parts are host-backend
//! and shader-translator work, so here `high` and `ultra` give the same
//! result: four 4096 tiles, which never drop below the retail texel density
//! in C0, C1 or C3. C2 ends up at about 0.74x the retail density over about
//! 2.7x its retail reach.
//!
//! Long shadows cannot be split off the same way. They stretch C3's light
//! depth by 6x (`LONG_SHADOW_DEPTH_FACTOR`) and push its far plane out 5x.
//! The title's resolve programs then need their receiver bias divided by 6
//! (push word `SUN_BIAS_WORD`), the C2/C3 mask handoff and inset rewritten
//! (`valu` `mask_operand`/`handoff`), and the tree batch caster culling
//! changed (`caster_site`). Without those patches C3 would show acne or
//! peter-panning, blockers would go missing at the C2/C3 seam, and tree
//! casters would be dropped from C3.
//!
//! Every site's bytes (the four sizing calls, which must all call the same
//! helper, the level-count helper's call, and the depth, fit and publication
//! calls) are compared before anything is written. Any other build, or a
//! mismatch, is left untouched with a warning. Until every hook is in, each
//! shim only forwards to the title. The atlas is enlarged only when the
//! title asks for its Series X sizing preset (2, directional shadow quality
//! High). The cascade fit is applied only on frames whose resolution getter
//! reports the enlarged tile. Any other title setting keeps the retail
//! shadows.

use std::cell::Cell;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use larp_game::hooks::{CallSite, Shadows};
use larp_loader::{DetourError, call_site};

/// The enlarged atlas tile (PengVIn `d3d12x::SHADOW_TILE`).
pub const TILE: u32 = 4096;
// Four stacked tiles must stay within the D3D12 2D texture limit.
const _: () = assert!(4 * TILE <= 1 << 14);
/// C2's projection trim the publication cutoff assumes (PengVIn `TRIM`).
const TRIM: f32 = 0.13;
/// C2's far plane relative to retail.
const MIDDLE: f32 = 3.10;
/// C1's far plane relative to retail.
const INNER: f32 = 2.0;
/// The trimmed C2 width below which nothing is trimmed (PengVIn's constant).
const TRIM_WIDTH: f32 = 155.412;

static AVAILABLE: AtomicBool = AtomicBool::new(false);
static SIZE: AtomicUsize = AtomicUsize::new(0);
static LEVELS: AtomicUsize = AtomicUsize::new(0);
static DEPTH: AtomicUsize = AtomicUsize::new(0);
static RESOLUTION: AtomicUsize = AtomicUsize::new(0);
static DISABLED: AtomicUsize = AtomicUsize::new(0);
/// This frame's C2 fit was applied (read by the depth shim and the cutoff).
static FIT_ACTIVE: AtomicBool = AtomicBool::new(false);

/// What `LARP_SUN_SHADOW_QUALITY` asks for: `Ok(true)` for the enlarged
/// atlas, `Ok(false)` for the title's own, `Err` for a value not understood.
fn parse_quality(value: Option<&str>) -> Result<bool, String> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(false);
    };
    match value.to_ascii_lowercase().as_str() {
        "high" | "ultra" => Ok(true),
        "off" | "native" | "low" | "medium" | "0" => Ok(false),
        _ => Err(format!(
            "LARP_SUN_SHADOW_QUALITY={value:?} is not high, ultra or off"
        )),
    }
}

/// Whether `LARP_SUN_LONG_SHADOWS` is set to something that asks for them.
fn long_requested(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|v| {
        !v.is_empty()
            && !matches!(
                v.to_ascii_lowercase().as_str(),
                "0" | "off" | "false" | "no"
            )
    })
}

/// The function a direct call site names: `rva + 5 + rel32`.
fn target(site: &CallSite) -> usize {
    let rel = i32::from_le_bytes([site.bytes[1], site.bytes[2], site.bytes[3], site.bytes[4]]);
    (site.rva as isize + 5 + rel as isize) as usize
}

/// The sites read or rewritten, by name. `restriction` is long-shadow only
/// and is neither read nor written.
fn call_sites(sites: &Shadows) -> [(&'static str, CallSite); 8] {
    [
        ("sizing_0", sites.sizing[0]),
        ("sizing_1", sites.sizing[1]),
        ("sizing_2", sites.sizing[2]),
        ("sizing_3", sites.sizing[3]),
        ("levels", sites.levels),
        ("depth", sites.depth),
        ("fit", sites.fit),
        ("publish", sites.publish),
    ]
}

/// The table's own consistency: every site is a direct call, and the four
/// sizing calls share one destination (the one shim stands in for all four).
fn check_table(sites: &Shadows) -> Result<(), &'static str> {
    for (name, site) in call_sites(sites) {
        if site.bytes[0] != 0xE8 {
            return Err(name);
        }
    }
    let first = target(&sites.sizing[0]);
    for (i, site) in sites.sizing.iter().enumerate().skip(1) {
        if target(site) != first {
            return Err(["sizing_0", "sizing_1", "sizing_2", "sizing_3"][i]);
        }
    }
    Ok(())
}

/// # Safety
/// `base` is the mapped image the table is for.
unsafe fn verify(base: usize, sites: &Shadows) -> Result<(), (&'static str, DetourError)> {
    check_table(sites).map_err(|name| {
        let rva = call_sites(sites)
            .into_iter()
            .find(|(n, _)| *n == name)
            .map_or(0, |(_, s)| s.rva);
        (name, DetourError::OtherCode(base + rva))
    })?;
    for (name, site) in call_sites(sites) {
        // SAFETY: mapped code, by contract.
        let code = unsafe { std::slice::from_raw_parts((base + site.rva) as *const u8, 5) };
        if code != site.bytes {
            return Err((name, DetourError::OtherCode(base + site.rva)));
        }
    }
    Ok(())
}

// The four sizing callers share the verified 2:1 Series X sizing policy. The
// original helper initializes its two outputs before they are inspected.
type Size = unsafe extern "win64" fn(*mut [u32; 2], u32, u32, u8, *mut u32);
type Levels = unsafe extern "win64" fn(u32) -> u32;

/// The atlas size request for `preset`, `alternate`, `slot`, as the
/// title answered it (`out`). Returns the enlarged size, if this one is
/// enlarged.
fn enlarged(out: [u32; 2], preset: u32, alternate: u32, slot: u8) -> Option<[u32; 2]> {
    if preset != 2 || alternate != 0 || slot > 1 {
        return None;
    }
    let w = 2048 >> slot;
    (out == [w, 4 * w]).then_some([TILE, 4 * TILE])
}

unsafe extern "win64" fn size(
    out: *mut [u32; 2],
    preset: u32,
    alternate: u32,
    slot: u8,
    aux: *mut u32,
) {
    // SAFETY: all four call sites name this one helper (verified), whose
    // signature this is; `out` is its output.
    unsafe {
        let original = std::mem::transmute::<usize, Size>(SIZE.load(Ordering::Acquire));
        original(out, preset, alternate, slot, aux);
        if !AVAILABLE.load(Ordering::Acquire) {
            return;
        }
        let Some(size) = enlarged(*out, preset, alternate, slot) else {
            return;
        };
        if !aux.is_null() {
            // The primary keeps its fixed 7. The secondary uses the title's
            // own width helper.
            if slot == 1 {
                let levels = std::mem::transmute::<usize, Levels>(LEVELS.load(Ordering::Acquire));
                *aux = levels(TILE);
            }
            tracing::info!(
                slot,
                width = TILE,
                height = TILE * 4,
                auxiliary = *aux,
                "sun shadows: atlas enlarged"
            );
        }
        *out = size;
    }
}

// The fit inputs are world-space boxes. Take the horizontal view direction
// from this builder's preceding box, independent of world position and yaw.
thread_local! {
    static PREVIOUS: Cell<Option<[f32; 2]>> = const { Cell::new(None) };
}

fn centre(lo: &[f32; 4], hi: &[f32; 4]) -> [f32; 2] {
    [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5]
}

fn trim_bounds(lo: &mut [f32; 4], hi: &mut [f32; 4], previous: [f32; 2], sphere: &mut [f32; 4]) {
    let span = [hi[0] - lo[0], hi[1] - lo[1]];
    let mid = centre(lo, hi);
    let dx = mid[0] - previous[0];
    let dy = mid[1] - previous[1];
    let distance = dx.hypot(dy);
    if !span.iter().all(|d| d.is_finite() && *d > 0.) || !(0.1..500.).contains(&distance) {
        return;
    }
    // The title builds its light-space containment box from the sphere,
    // apart from the copies passed to the projection builder. Keep the
    // native ratio of caster radius to padded projection width, or C3
    // discards objects in a region C2 cannot rasterize.
    if !sphere.iter().all(|v| v.is_finite()) || sphere[3] <= 0. {
        return;
    }
    // Keep the forward edge. Wider fits never lose more than a quarter of
    // the original width.
    let trim = (1.0 - TRIM_WIDTH / span[0].min(span[1])).clamp(0.0, 0.25);
    let shift = span[0].min(span[1]) * trim * 0.5 / distance;
    for i in 0..2 {
        let inset = span[i] * (trim * 0.5);
        let bias = (mid[i] - previous[i]) * shift;
        sphere[i] += bias;
        lo[i] += inset + bias;
        hi[i] += bias - inset;
    }
    sphere[3] *= 1. - trim;
}

extern "win64" fn fit_middle(
    lo: &mut [f32; 4],
    hi: &mut [f32; 4],
    index: usize,
    sphere: &mut [f32; 4],
) {
    if index == 1 {
        PREVIOUS.set(Some(centre(lo, hi)));
        return;
    }
    let Some(previous) = PREVIOUS.take() else {
        return;
    };
    trim_bounds(lo, hi, previous, sphere);
}

// At +0x97e579 the two by-reference inputs are distinct local float4s.
// Observe C1 (r12 = 1, r13 = 4) and adjust C2 only (r12 = 2, r13 = 8). Keep
// every original argument, stack ones included, reserve Win64 home space and
// keep 16-byte call alignment. PengVIn's third branch (C3's half-depth
// stretch, long shadows only) is left out: it always forwards.
#[unsafe(naked)]
unsafe extern "win64" fn before_depth() {
    core::arch::naked_asm!(
        "cmp r12, 1", "jne 4f", "cmp r13, 4", "jne 2f", "jmp 5f",
        "4:", "cmp r12, 2", "jne 2f", "cmp r13, 8", "jne 2f", "5:",
        "cmp byte ptr [rip + {fit_active}], 0", "je 2f",
        "lea r10, [rsp + 0x3c8]", "cmp r8, r10", "jne 2f",
        "lea r10, [rsp + 0x3b8]", "cmp r9, r10", "jne 2f",
        "push rcx", "push rdx", "push r8", "push r9",
        // The fit sphere lives at caller RSP+0x290. Count the return address
        // and four saved registers. +0x97e657 reads it after the fit.
        "mov rcx, r8", "mov rdx, r9", "mov r8, r12", "lea r9, [rsp + 0x2b8]",
        "sub rsp, 40", "call {middle}",
        "add rsp, 40", "pop r9", "pop r8", "pop rdx", "pop rcx",
        "2:", "jmp qword ptr [rip + {next}]",
        middle = sym fit_middle, fit_active = sym FIT_ACTIVE, next = sym DEPTH
    );
}

/// Moves C1 and C2's far planes (the four broadcast split planes), unless the
/// camera is unusual or C2 would cross C3. Returns whether it did.
fn fit_planes(planes: &mut [[f32; 4]; 4]) -> bool {
    let v = planes.map(|p| p[0]);
    if !v.iter().all(|x| x.is_finite() && *x > 0.)
        || !v.windows(2).all(|p| p[0] < p[1])
        || *planes != v.map(|d| [d; 4])
    {
        return false;
    }
    let middle = v[2] * MIDDLE < v[3];
    if middle {
        planes[2] = [v[2] * MIDDLE; 4];
        planes[1] = [v[1] * INNER; 4];
    }
    middle
}

type Resolution = extern "win64" fn() -> u32;
type Disabled = extern "win64" fn(u32) -> u8;

// Tail jumps keep the title's return address and Win64 home space. The +8 in
// each stack offset is the call's return address.
#[unsafe(naked)]
unsafe extern "win64" fn before_fit() -> u32 {
    core::arch::naked_asm!("lea rcx, [rsp + 0x188]", "jmp {}", sym fit);
}

unsafe extern "win64" fn fit(planes: *mut [[f32; 4]; 4]) -> u32 {
    // SAFETY: `place` stores the verified no-argument getter first.
    let original =
        unsafe { std::mem::transmute::<usize, Resolution>(RESOLUTION.load(Ordering::Acquire)) };
    let result = original();
    let applied = if !AVAILABLE.load(Ordering::Acquire) {
        false
    } else if result == TILE {
        // SAFETY: the frame's +0x180..+0x1c0 holds the four far split planes.
        fit_planes(unsafe { &mut *planes })
    } else {
        static RETAIL: Once = Once::new();
        RETAIL.call_once(|| {
            tracing::info!(
                resolution = result,
                "sun shadows: the title's atlas was not enlarged (directional shadow quality is not High); retail cascades kept"
            )
        });
        false
    };
    FIT_ACTIVE.store(applied, Ordering::Release);
    result
}

#[unsafe(naked)]
unsafe extern "win64" fn before_publish(_mode: u32) -> u8 {
    core::arch::naked_asm!("mov rdx, rsi", "lea r8, [rsp + 0xe8]", "jmp {}", sym publish);
}

unsafe extern "win64" fn publish(mode: u32, record: *mut u8, selector: *mut i32) -> u8 {
    // SAFETY: the retail mode predicate takes ECX and returns AL.
    let original =
        unsafe { std::mem::transmute::<usize, Disabled>(DISABLED.load(Ordering::Acquire)) };
    let disabled = original(mode);
    if AVAILABLE.load(Ordering::Acquire) && disabled == 0 && FIT_ACTIVE.load(Ordering::Acquire) {
        // SAFETY: the title owns the aligned record through the C2 cutoff.
        unsafe { adjust(record, selector) };
    }
    disabled
}

/// The title drops small casters by squared projected size. Compensate the
/// enlarged C2 (+0x2eb0) for its effective scale once the cascades in use
/// reach it (selector 3 or 4). The selector itself is never changed.
///
/// # Safety
/// `record` is valid through +0x2eb4 and 4-aligned; `selector` is valid.
unsafe fn adjust(record: *mut u8, selector: *mut i32) {
    // SAFETY: by contract.
    unsafe {
        if !matches!(*selector, 3 | 4) {
            return;
        }
        let inner = record.add(0x2EB0).cast::<f32>();
        let effective = MIDDLE * (1. - TRIM);
        *inner /= effective * effective;
    }
}

/// # Safety
/// The mapped retail image passed [`verify`] and no title thread is running.
unsafe fn place(base: usize, sites: Shadows) -> Result<(), DetourError> {
    RESOLUTION.store(base + target(&sites.fit), Ordering::Release);
    DISABLED.store(base + target(&sites.publish), Ordering::Release);
    SIZE.store(base + target(&sites.sizing[0]), Ordering::Release);
    LEVELS.store(base + target(&sites.levels), Ordering::Release);
    DEPTH.store(base + target(&sites.depth), Ordering::Release);
    // SAFETY: every site was compared; until AVAILABLE is set every shim
    // forwards to the title's own function.
    unsafe {
        for site in sites.sizing {
            call_site(base + site.rva, &site.bytes, size as *const () as usize)?;
        }
        call_site(
            base + sites.depth.rva,
            &sites.depth.bytes,
            before_depth as *const () as usize,
        )?;
        call_site(
            base + sites.fit.rva,
            &sites.fit.bytes,
            before_fit as *const () as usize,
        )?;
        call_site(
            base + sites.publish.rva,
            &sites.publish.bytes,
            before_publish as *const () as usize,
        )?;
    }
    AVAILABLE.store(true, Ordering::Release);
    Ok(())
}

pub fn install(blake3_hex: &str, base: usize) {
    if long_requested(std::env::var("LARP_SUN_LONG_SHADOWS").ok().as_deref()) {
        tracing::warn!(
            "sun shadows: LARP_SUN_LONG_SHADOWS is not supported (it needs the resolve shaders' C3 bias and C2/C3 handoff patches); ignored"
        );
    }
    let enhanced = match parse_quality(std::env::var("LARP_SUN_SHADOW_QUALITY").ok().as_deref()) {
        Ok(enhanced) => enhanced,
        Err(e) => {
            tracing::warn!("sun shadows: {e}; the title's shadows are kept");
            return;
        }
    };
    if !enhanced {
        return;
    }
    let Some(sites) = larp_game::hooks::hooks(blake3_hex).and_then(|h| h.shadows) else {
        tracing::warn!("hook: none for this build (sun shadows): LARP_SUN_SHADOW_QUALITY ignored");
        return;
    };
    // SAFETY: the table is for this exact image (its hash), mapped at `base`.
    if let Err((name, e)) = unsafe { verify(base, &sites) } {
        tracing::warn!(
            "sun shadows: {name} site not as expected: {e}; nothing placed, LARP_SUN_SHADOW_QUALITY ignored"
        );
        return;
    }
    // SAFETY: every site was compared just above; the hooks have the
    // signatures of the functions they stand in for; no title code runs yet.
    match unsafe { place(base, sites) } {
        Ok(()) => tracing::info!(
            tile = TILE,
            "sun shadows: 7 hooks placed (4096 atlas tiles, C1/C2 fit)"
        ),
        Err(e) => {
            tracing::warn!("sun shadows: hooks not all placed: {e}; the title's shadows are kept")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_is_opt_in() {
        for v in [
            None,
            Some(""),
            Some("  "),
            Some("off"),
            Some("Native"),
            Some("low"),
            Some("MEDIUM"),
            Some("0"),
        ] {
            assert_eq!(parse_quality(v), Ok(false), "{v:?}");
        }
        for v in [Some("high"), Some("Ultra"), Some(" ULTRA ")] {
            assert_eq!(parse_quality(v), Ok(true), "{v:?}");
        }
        assert!(parse_quality(Some("epic")).is_err());
        assert!(!long_requested(None));
        assert!(!long_requested(Some("0")));
        assert!(!long_requested(Some("off")));
        assert!(long_requested(Some("1")));
    }

    #[test]
    fn retail_table_is_consistent() {
        let sites = larp_game::hooks::hooks(
            "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93",
        )
        .and_then(|h| h.shadows)
        .expect("retail 1.0.2.1 has the sun shadow table");
        assert_eq!(check_table(&sites), Ok(()));
        // All four sizing calls name the title's one helper.
        assert_eq!(target(&sites.sizing[0]), 0x1CE_8BB0);
        for site in sites.sizing {
            assert_eq!(target(&site), 0x1CE_8BB0);
        }
        assert_eq!(target(&sites.depth), 0x97_E579 + 5 + 0x1BD2);
        assert_eq!(target(&sites.fit), 0x97_E023 + 5 + 0x2598);
        let mut broken = sites;
        broken.sizing[2].bytes[1] ^= 1;
        assert_eq!(check_table(&broken), Err("sizing_2"));
        let mut broken = sites;
        broken.publish.bytes[0] = 0xE9;
        assert_eq!(check_table(&broken), Err("publish"));
    }

    #[test]
    fn only_the_series_x_atlases_are_enlarged() {
        assert_eq!(enlarged([2048, 8192], 2, 0, 0), Some([4096, 16384]));
        assert_eq!(enlarged([1024, 4096], 2, 0, 1), Some([4096, 16384]));
        // Another preset, the alternate policy, another slot or an answer
        // the policy does not give: untouched.
        assert_eq!(enlarged([2048, 8192], 1, 0, 0), None);
        assert_eq!(enlarged([2048, 8192], 3, 0, 0), None);
        assert_eq!(enlarged([2048, 8192], 2, 1, 0), None);
        assert_eq!(enlarged([512, 2048], 2, 0, 2), None);
        assert_eq!(enlarged([1024, 4096], 2, 0, 0), None);
        assert_eq!(enlarged([2048, 8192], 2, 0, 1), None);
    }

    #[test]
    fn middle_fit_moves_c1_and_c2_only() {
        let mut planes = [3.5, 11., 40., 159.].map(|v| [v; 4]);
        assert!(fit_planes(&mut planes));
        assert_eq!(planes[0], [3.5; 4]);
        assert_eq!(planes[1], [22.; 4]);
        assert_eq!(planes[2], [124.; 4]);
        assert_eq!(planes[3], [159.; 4]);
    }

    #[test]
    fn reject_invalid_or_overlapping_cameras() {
        // C2 x 3.1 would cross C3.
        let mut planes = [3., 10., 50., 120.].map(|v| [v; 4]);
        let original = planes;
        assert!(!fit_planes(&mut planes));
        assert_eq!(planes, original);
        for far in [[50.; 4], [159., 159., 159., 158.], [f32::INFINITY; 4]] {
            let mut planes = [[3.5; 4], [11.; 4], [40.; 4], far];
            let original = planes;
            assert!(!fit_planes(&mut planes));
            assert_eq!(planes, original);
        }
        let mut planes = [[-1.; 4], [11.; 4], [40.; 4], [159.; 4]];
        assert!(!fit_planes(&mut planes));
    }

    #[test]
    fn c2_cutoff_follows_its_own_fit() {
        for start in [2, 3, 4] {
            let mut record = [0f32; 0x2EB8 / 4];
            record[0x2EB0 / 4] = 0.01;
            record[0x2EB4 / 4] = 50.;
            let mut selector = start;
            // SAFETY: local aligned storage through the last cutoff.
            unsafe { adjust(record.as_mut_ptr().cast(), &mut selector) };
            assert_eq!(selector, start);
            assert_eq!(record[0x2EB4 / 4], 50.);
            let effective = MIDDLE * (1. - TRIM);
            let expected = if start >= 3 {
                0.01 / (effective * effective)
            } else {
                0.01
            };
            assert_eq!(record[0x2EB0 / 4], expected);
        }
    }

    #[test]
    fn fit_keeps_the_forward_edge_and_light_depth() {
        let mut lo = [-100., -100., -90., 1.];
        let mut hi = [100., 100., 110., 2.];
        let mut sphere = [0., 0., 10., 98.];
        trim_bounds(&mut lo, &mut hi, [-40., 0.], &mut sphere);
        assert!((centre(&lo, &hi)[0] - sphere[0]).abs() < 1e-5);
        assert!((sphere[3] / (hi[0] - lo[0]) - 0.49).abs() < 1e-6);
        assert_eq!(sphere[2], 10.);
        assert_eq!(hi[0], 100.);
        assert!((hi[0] - lo[0] - TRIM_WIDTH).abs() < 0.001);
        assert_eq!(lo[1], -hi[1]);
        assert_eq!(lo[2..], [-90., 1.]);
        assert_eq!(hi[2..], [110., 2.]);
    }

    #[test]
    fn caster_fit_tracks_diagonal_and_untrimmed_projections() {
        for width in [151.957, 175.7215, 264.] {
            let r = width * 0.5;
            let mut lo = [-2050. - r, -5300. - r, -50., 0.];
            let mut hi = [-2050. + r, -5300. + r, 100., width];
            let mut sphere = [-2050., -5300., 25., r * 0.98855];
            let original = (lo, hi, sphere);
            trim_bounds(&mut lo, &mut hi, [-2080., -5340.], &mut sphere);
            if width < TRIM_WIDTH {
                assert_eq!((lo, hi, sphere), original);
            }
            for (i, mid) in centre(&lo, &hi).into_iter().enumerate() {
                assert!((mid - sphere[i]).abs() < 0.001);
                assert!(sphere[i] - sphere[3] > lo[i]);
                assert!(sphere[i] + sphere[3] < hi[i]);
                assert!((sphere[3] / (hi[i] - lo[i]) - 0.494275).abs() < 1e-5);
            }
            assert_eq!(sphere[2], 25.);
        }
    }

    #[test]
    fn invalid_caster_radius_leaves_both_inputs_alone() {
        let mut lo = [-100., -100., -90., 1.];
        let mut hi = [100., 100., 110., 2.];
        let mut sphere = [0., 0., 10., 0.];
        let original = (lo, hi, sphere);
        trim_bounds(&mut lo, &mut hi, [-40., 0.], &mut sphere);
        assert_eq!((lo, hi, sphere), original);
    }

    #[test]
    fn fit_middle_observes_c1_then_trims_c2_once() {
        PREVIOUS.set(None);
        let mut lo1 = [-150., -10., 0., 0.];
        let mut hi1 = [-130., 10., 0., 0.];
        let mut s = [0., 0., 0., 1.];
        fit_middle(&mut lo1, &mut hi1, 1, &mut s);
        assert_eq!((lo1, hi1), ([-150., -10., 0., 0.], [-130., 10., 0., 0.]));
        let mut lo = [-100., -100., -90., 1.];
        let mut hi = [100., 100., 110., 2.];
        let mut sphere = [0., 0., 10., 98.];
        fit_middle(&mut lo, &mut hi, 2, &mut sphere);
        assert!(hi[0] - lo[0] < 200.);
        // The observation is used up: a second C2 call is left alone.
        let (lo0, hi0, s0) = (lo, hi, sphere);
        fit_middle(&mut lo, &mut hi, 2, &mut sphere);
        assert_eq!((lo, hi, sphere), (lo0, hi0, s0));
    }
}
