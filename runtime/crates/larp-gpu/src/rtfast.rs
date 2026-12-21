//! `LARP_RT_FAST_TRACE=0|1|blas|all` (off when unset): the flags the host ray
//! tracing structures are built with. Ported from SousaTrashBin/larp 2223122
//! (from GimzzyLarp V4.5.1, GPL-3.0-or-later as ours), without its exit counts.
//!
//! - unset / `0`: the title's flags.
//! - `1`: `PREFER_FAST_TRACE` in place of `PREFER_FAST_BUILD` on top levels and
//!   on bottom levels built without `ALLOW_UPDATE` (never refitted, so built once).
//! - `all`: on every build.
//!
//! Applied in `rt::host_inputs`, which the prebuild and the build both go
//! through, so the sizes the title is told fit the build. Same geometry, same
//! picture: a slower build, a faster trace.

use std::sync::OnceLock;

const ALLOW_UPDATE: u32 = 0x1;
const PREFER_FAST_TRACE: u32 = 0x4;
const PREFER_FAST_BUILD: u32 = 0x8;

fn mode() -> u8 {
    static MODE: OnceLock<u8> = OnceLock::new();
    *MODE.get_or_init(|| {
        let m = match std::env::var("LARP_RT_FAST_TRACE").ok().as_deref().map(str::trim) {
            None | Some("") | Some("0") => 0,
            Some("1") => 1,
            Some("all") | Some("2") => 2,
            Some("blas") | Some("3") => 3,
            Some(other) => {
                tracing::warn!(value = other, "LARP_RT_FAST_TRACE: 0, 1, blas or all; anything else is off");
                0
            }
        };
        if m != 0 {
            tracing::info!("host ray tracing: LARP_RT_FAST_TRACE mode {m} (PREFER_FAST_TRACE in place of PREFER_FAST_BUILD)");
        }
        m
    })
}

fn fast_trace_flags(mode: u8, top: bool, flags: u32) -> u32 {
    let on = match mode {
        1 => top || flags & ALLOW_UPDATE == 0,
        2 => true,
        3 => !top && flags & (ALLOW_UPDATE | PERFORM_UPDATE) == 0,
        _ => false,
    };
    if on { flags & !PREFER_FAST_BUILD | PREFER_FAST_TRACE } else { flags }
}

/// The flags the host is given for a structure of level `top` the title asked `flags` of.
#[inline]
pub(crate) fn flags(top: bool, flags: u32) -> u32 {
    let trace = fast_trace_flags(mode(), top, flags);
    if trace != flags { return trace; }
    build_mode().map_or(flags, |m| fast_build_flags(m, top, flags))
}

#[cfg(test)]
mod tests {
    use super::fast_trace_flags;

    #[test]
    fn fast_trace_rewrite() {
        for top in [false, true] {
            assert_eq!(fast_trace_flags(0, top, 0x9), 0x9);
        }
        assert_eq!(fast_trace_flags(1, false, 0x8 | 0x2 | 0x10), 0x4 | 0x2 | 0x10);
        assert_eq!(fast_trace_flags(1, false, 0x8 | 0x1), 0x8 | 0x1);
        assert_eq!(fast_trace_flags(1, true, 0x8 | 0x1), 0x4 | 0x1);
        assert_eq!(fast_trace_flags(2, false, 0x8 | 0x1 | 0x20), 0x4 | 0x1 | 0x20);
        assert_eq!(fast_trace_flags(2, false, 0x0), 0x4);
    }
}

const PERFORM_UPDATE: u32 = 0x20;
/// `LARP_RT_FAST_BUILD=tlas|dynamic` (off when unset; larp frontier RC12-Hotfix.7.0, after
/// larp-more-better v0.2.5): `PREFER_FAST_BUILD` in place of `PREFER_FAST_TRACE` on top levels
/// (`tlas`), which the title rebuilds every frame, and (`dynamic`) on bottom levels built with
/// `ALLOW_UPDATE` too: a cheaper build each frame for a slower trace. Same geometry, same picture.
/// Combines with `LARP_RT_FAST_TRACE=blas` (never-refitted bottom levels fast to trace).
/// Some(1) tlas, Some(2) dynamic.
fn build_mode() -> Option<u8> {
    static MODE: OnceLock<Option<u8>> = OnceLock::new();
    *MODE.get_or_init(|| {
        let v = std::env::var("LARP_RT_FAST_BUILD").ok()?;
        let m = match v.trim().to_ascii_lowercase().as_str() {
            "" | "0" | "off" => return None,
            "tlas" => 1,
            "dynamic" | "1" | "on" => 2,
            other => {
                tracing::warn!(value = other, "LARP_RT_FAST_BUILD: tlas or dynamic; anything else is unset");
                return None;
            }
        };
        tracing::info!(
            "host ray tracing: LARP_RT_FAST_BUILD={} PREFER_FAST_BUILD on top levels{}",
            v.trim(),
            if m == 2 { " and refittable bottom levels" } else { "" }
        );
        Some(m)
    })
}

/// `flags` under [`build_mode`] `mode`.
fn fast_build_flags(mode: u8, top: bool, flags: u32) -> u32 {
    let on = match mode {
        1 => top,
        2 => top || flags & (ALLOW_UPDATE | PERFORM_UPDATE) != 0,
        _ => false,
    };
    if on { flags & !PREFER_FAST_TRACE | PREFER_FAST_BUILD } else { flags }
}

#[cfg(test)]
#[test]
fn fast_build_takes_top_levels_and_with_dynamic_refittable_ones() {
    assert_eq!(fast_build_flags(1, true, PREFER_FAST_TRACE), PREFER_FAST_BUILD);
    assert_eq!(fast_build_flags(1, false, PREFER_FAST_TRACE | ALLOW_UPDATE), PREFER_FAST_TRACE | ALLOW_UPDATE);
    assert_eq!(fast_build_flags(2, false, ALLOW_UPDATE), ALLOW_UPDATE | PREFER_FAST_BUILD);
    assert_eq!(fast_build_flags(2, false, PREFER_FAST_TRACE), PREFER_FAST_TRACE);
    assert_eq!(fast_build_flags(0, true, PREFER_FAST_TRACE), PREFER_FAST_TRACE);
}

#[test]
fn blas_trace_does_not_change_dynamic_or_top_level_builds() {
    assert_eq!(fast_trace_flags(3, false, PREFER_FAST_BUILD), PREFER_FAST_TRACE);
    for f in [ALLOW_UPDATE, PERFORM_UPDATE] {
        assert_eq!(fast_trace_flags(3, false, f), f);
    }
    assert_eq!(fast_trace_flags(3, true, PREFER_FAST_BUILD), PREFER_FAST_BUILD);
}
