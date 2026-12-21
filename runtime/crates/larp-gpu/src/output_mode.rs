//! The output mode and the sizes of the display planes composited into it
//! are independent. In particular a 1080p scene can carry a 4K UI plane.
use std::sync::OnceLock;

type Size = (u32, u32);
static SELECTED: OnceLock<Size> = OnceLock::new();
static MAX_IMPLICIT: OnceLock<Size> = OnceLock::new();
static MVFG_DISPLAY: OnceLock<Option<Size>> = OnceLock::new();

/// Set at launch only; the title's resolution setting requires a restart.
pub fn set_present_size(width: u32, height: u32) {
    if width != 0 && height != 0 {
        let _ = SELECTED.set((width, height));
    }
}

/// Caps implicit swapchain sizing (used when no explicit resolution was requested)
/// so a high-res UI overlay plane does not inflate a default Series S swapchain to 4K.
pub fn set_default_present_cap(width: u32, height: u32) {
    if width != 0 && height != 0 {
        let _ = MAX_IMPLICIT.set((width, height));
    }
}

pub(crate) fn for_planes(scene: Size, overlays: impl Iterator<Item = Size>) -> Size {
    let selected = SELECTED.get().copied();
    let size = resolve(selected, MAX_IMPLICIT.get().copied(), scene, overlays);
    if selected.is_some() && crate::mvfg_target::target().is_some() && !crate::xefg::generating_named() {
        return fit(size, *MVFG_DISPLAY.get_or_init(crate::host::mvfg_monitor));
    }
    size
}

// Keep the game and MVFG at their chosen resolution. Only the final
// composite goes into a monitor-sized buffer when supersampling.
fn fit(size: Size, display: Option<Size>) -> Size {
    match display {
        Some((w, h)) if w > 0 && h > 0 && (size.0 > w || size.1 > h) => (w, h),
        _ => size,
    }
}

pub(crate) fn source_aspect(buf: [u32; 2]) -> [u32; 2] {
    if let (Some(&(w, h)), Some(Some(display))) = (SELECTED.get(), MVFG_DISPLAY.get())
        && fit((w, h), Some(*display)) == (buf[0], buf[1])
    {
        return [w, h];
    }
    buf
}

fn resolve(selected: Option<Size>, cap: Option<Size>, scene: Size, overlays: impl Iterator<Item = Size>) -> Size {
    selected.unwrap_or_else(|| {
        let (w, h) = overlays.fold(scene, |(w, h), (x, y)| (w.max(x), h.max(y)));
        match cap {
            Some((cw, ch)) => (w.min(cw), h.min(ch)),
            None => (w, h),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mvfg_output_only_fits_oversized_modes() {
        let screen = Some((2560, 1080));
        assert_eq!(fit((2560, 1440), screen), (2560, 1080));
        assert_eq!(fit((1920, 1080), screen), (1920, 1080));
        assert_eq!(fit((3840, 2160), None), (3840, 2160));
        assert_eq!(fit((3840, 2160), Some((0, 0))), (3840, 2160));
    }

    #[test]
    fn menus_gameplay_and_hud_toggles_do_not_resize_an_explicit_output() {
        let hd = (1920, 1080);
        let uhd = (3840, 2160);
        for output in [hd, (2560, 1440), uhd] {
            for (scene, planes) in [(uhd, &[][..]), (hd, &[uhd][..]), (hd, &[][..])] {
                assert_eq!(resolve(Some(output), None, scene, planes.iter().copied()), output);
            }
        }
    }

    #[test]
    fn without_a_mode_the_title_still_sizes_the_display_with_all_its_planes() {
        assert_eq!(resolve(None, None, (1280, 720), [].into_iter()), (1280, 720));
        assert_eq!(resolve(None, None, (1920, 1080), [(3840, 2160)].into_iter()), (3840, 2160));
        assert_eq!(resolve(None, None, (1920, 1200), [(2560, 1080)].into_iter()), (2560, 1200));
    }

    #[test]
    fn series_s_default_cap_prevents_4k_ui_overlay_from_inflating_swapchain_but_preserves_explicit_mode() {
        let cap = Some((1920, 1080));
        assert_eq!(resolve(None, cap, (1920, 1080), [(3840, 2160)].into_iter()), (1920, 1080));
        assert_eq!(resolve(None, cap, (1280, 720), [].into_iter()), (1280, 720));
        assert_eq!(resolve(Some((2560, 1440)), cap, (2560, 1440), [(3840, 2160)].into_iter()), (2560, 1440));
    }
}
