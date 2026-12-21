//! The console graphics preset the title loads at start. Opt-in: `LARP_CONSOLE_PRESET=ps5pro`
//! (also `ps5`, `sx`, `ss`); unset, the title picks its own. Ported from PengVIn 0.3.0. The title's
//! bytes are compared first: another build of the title is left alone.
//!
//! `CSystemSettings_SelectConsolePreset` (+0x5b56bc0) picks the Xbox Series X preset key
//! (0xBEEFBABE) or the Series S one (0xDEADBEEF) and applies that named preset from presets.zmt.
//! Its `mov eax, 0xbeefbabe` at +0x5b56bd4 and `mov edx, 0xdeadbeef` at +0x5b56bd9 take any key the
//! file holds; both get the asked key, so the console does not matter. The file's presets: Series S
//! 0xDEADBEEF, Series X 0xBEEFBABE, PS5 0xCAFED00D, PS5 Pro 0xCAFEBABE and SafeMode 0x7C3F7B63.

/// `cmp eax, 2; mov eax, 0xbeefbabe; mov edx, 0xdeadbeef; mov rcx, rdi; mov r8, rsi;
/// cmove edx, eax; mov [rsi+0x6f0], edx`.
const SELECT_AT: usize = 0x5b5_6bd1;
const SELECT: [u8; 28] = [
    0x83, 0xf8, 0x02, 0xb8, 0xbe, 0xba, 0xef, 0xbe, 0xba, 0xef, 0xbe, 0xad, 0xde, 0x48, 0x89, 0xf9,
    0x49, 0x89, 0xf0, 0x0f, 0x44, 0xd0, 0x89, 0x96, 0xf0, 0x06, 0x00, 0x00,
];
/// Where the two keys' immediates sit in `SELECT`.
const KEY_A: std::ops::Range<usize> = 4..8;
const KEY_B: std::ops::Range<usize> = 9..13;

/// The console presets' keys in presets.zmt.
const SERIES_S: u32 = 0xDEAD_BEEF;
const SERIES_X: u32 = 0xBEEF_BABE;
const PS5: u32 = 0xCAFE_D00D;
const PS5_PRO: u32 = 0xCAFE_BABE;

/// The key `LARP_CONSOLE_PRESET` asks for: `Ok(None)` unset or empty, `Err` an unknown value.
fn requested(value: Option<&str>) -> Result<Option<u32>, String> {
    let Some(value) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    match value.to_ascii_lowercase().as_str() {
        "ps5pro" | "ps5_pro" | "ps5-pro" => Ok(Some(PS5_PRO)),
        "ps5" => Ok(Some(PS5)),
        "sx" | "seriesx" | "series_x" => Ok(Some(SERIES_X)),
        "ss" | "seriess" | "series_s" => Ok(Some(SERIES_S)),
        _ => Err(value.to_owned()),
    }
}

/// `SELECT` with both keys made `key`.
fn select_with(key: u32) -> [u8; 28] {
    let mut code = SELECT;
    code[KEY_A].copy_from_slice(&key.to_le_bytes());
    code[KEY_B].copy_from_slice(&key.to_le_bytes());
    code
}

/// Makes the title select the preset `key` on either console, if its bytes are the expected ones.
fn apply(base: usize, size: usize, key: u32) -> String {
    if SELECT_AT.checked_add(SELECT.len()).is_none_or(|end| end > size)
        // SAFETY: inside the mapped image (checked against its size).
        || unsafe { std::slice::from_raw_parts((base + SELECT_AT) as *const u8, SELECT.len()) } != SELECT
    {
        return "console preset: NOT changed, the title's bytes are not the ones expected (another build?)".into();
    }
    // SAFETY: whole instructions of this image, compared above, replaced by the same instructions
    // with other immediates; no title code runs yet.
    match unsafe { larp_loader::patch(base + SELECT_AT, &SELECT, &select_with(key)) } {
        Ok(()) => format!("console preset: title+{SELECT_AT:#x} selects presets.zmt key {key:#x}"),
        Err(e) => format!("console preset: title+{SELECT_AT:#x} not patched: {e}"),
    }
}

/// Applies `LARP_CONSOLE_PRESET` to the title image of `size` bytes at `base`. Call before the
/// title runs.
pub fn install(base: usize, size: usize) {
    let key = match requested(std::env::var("LARP_CONSOLE_PRESET").ok().as_deref()) {
        Ok(Some(key)) => key,
        Ok(None) => return,
        Err(other) => {
            tracing::warn!(
                "console preset: LARP_CONSOLE_PRESET={other} is not known (ps5pro, ps5, sx, ss); the title's own"
            );
            return;
        }
    };
    if key == PS5_PRO {
        tracing::info!(
            "console preset: ps5pro selects presets.zmt key 0xCAFEBABE (Pool 2 and transient RT pools are already enlarged by default)"
        );
    }
    let text = apply(base, size, key);
    if text.contains("NOT") || text.contains("not patched") {
        tracing::warn!("{text}");
    } else {
        tracing::info!("{text}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn console_preset_keys_sit_where_the_new_key_goes() {
        assert_eq!(SELECT[KEY_A], SERIES_X.to_le_bytes());
        assert_eq!(SELECT[KEY_B], SERIES_S.to_le_bytes());
        // `mov eax, imm32` and `mov edx, imm32` before them.
        assert_eq!(SELECT[KEY_A.start - 1], 0xb8);
        assert_eq!(SELECT[KEY_B.start - 1], 0xba);
    }

    #[test]
    fn console_preset_values() {
        assert_eq!(requested(None), Ok(None));
        assert_eq!(requested(Some("  ")), Ok(None));
        for (v, key) in [
            ("ps5pro", PS5_PRO),
            ("PS5_Pro", PS5_PRO),
            (" ps5-pro ", PS5_PRO),
            ("ps5", PS5),
            ("SX", SERIES_X),
            ("seriesx", SERIES_X),
            ("series_x", SERIES_X),
            ("ss", SERIES_S),
            ("SeriesS", SERIES_S),
            ("series_s", SERIES_S),
        ] {
            assert_eq!(requested(Some(v)), Ok(Some(key)), "{v}");
        }
        assert_eq!(requested(Some(" xbox ")), Err("xbox".into()));
    }

    #[test]
    fn console_preset_other_bytes_are_left_alone() {
        let mut image = vec![0xccu8; SELECT_AT + 0x40];
        let base = image.as_mut_ptr() as usize;
        assert!(apply(base, image.len(), PS5_PRO).contains("NOT changed"));
        assert!(image.iter().all(|&b| b == 0xcc));
        assert!(apply(base, SELECT_AT + 4, PS5_PRO).contains("NOT changed"), "image too small");
    }

    #[test]
    fn console_preset_patches_both_keys() {
        let mut image = vec![0u8; SELECT_AT + 0x40];
        image[SELECT_AT..SELECT_AT + SELECT.len()].copy_from_slice(&SELECT);
        let base = image.as_mut_ptr() as usize;
        assert!(apply(base, image.len(), PS5_PRO).contains("0xcafebabe"));
        let code = &image[SELECT_AT..SELECT_AT + SELECT.len()];
        assert_eq!(code[KEY_A], PS5_PRO.to_le_bytes());
        assert_eq!(code[KEY_B], PS5_PRO.to_le_bytes());
        assert_eq!(code[..KEY_A.start], SELECT[..KEY_A.start]);
        assert_eq!(code[KEY_A.end..KEY_B.start], SELECT[KEY_A.end..KEY_B.start]);
        assert_eq!(code[KEY_B.end..], SELECT[KEY_B.end..]);
    }
}
