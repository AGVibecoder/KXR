//! Microsoft's Agility SDK runtime for the host device.
//!
//! The D3D12 loader reads two data exports of the program,
//! `D3D12SDKVersion` and `D3D12SDKPath`, and loads that version's
//! `D3D12Core.dll` (and `d3d12SDKLayers.dll`, the debug layer of the same
//! version) from the path, relative to the program, in place of the
//! system's. `build.rs` exports them. The layer needs it for buffer views
//! by byte offset (`larp_gpu` `byteviews`): the system's runtime of
//! Windows 11 24H2 has no `ID3D12Device15`.
//!
//! With the exports and no such folder the loader makes no device, so the
//! two files (the package `Microsoft.Direct3D.D3D12` on nuget.org, its
//! `build/native/bin/x64`; both redistributable) go into `D3D12\` beside
//! `larp.exe`. vkd3d-proton reads neither export.

use std::sync::atomic::{AtomicU32, Ordering};

/// The version of the runtime KXR ships in `D3D12\` (package 1.621).
const SHIPPED: u32 = 621;

/// [`SHIPPED`], or what [`choose`] puts in its place before Direct3D 12 is
/// loaded. (An atomic: the same bytes as a `u32`, in memory that can be
/// written.) Where something loads `d3d12.dll` ahead of `main` (an overlay,
/// a library beside the program), Windows has read this value by then: any
/// other version than the shipped file's, and Direct3D 12 refuses every call.
#[unsafe(no_mangle)]
#[used]
pub static D3D12SDKVersion: AtomicU32 = AtomicU32::new(SHIPPED);

/// Windows reads [`D3D12SDKVersion`] when `d3d12.dll` is loaded; `build.rs`
/// has that load wait for its first use, so this, first thing in `main`,
/// sets the version Windows reads:
///
/// - `LARP_AGILITY=0`: Windows' own runtime (System32's `D3D12Core.dll`,
///   by the version it exports), so a device removal that goes with the
///   Agility SDK's runtime can be told from one that does not. Buffer views
///   are then made by element (that runtime has no `ID3D12Device15`).
/// - no `D3D12\D3D12Core.dll` beside the program: Windows' own, in place
///   of a loader that makes no device.
/// - a `D3D12Core.dll` there of another version than [`SHIPPED`]: that version
///   (asking for 620 of a 1.618 or 1.614 file makes Windows refuse
///   Direct3D 12 altogether, 0x887E0003).
/// - one that Windows cannot load (cut off, damaged, blocked), of which the
///   version alone says nothing: Windows' own ([`answers`]).
pub fn choose() {
    let off = std::env::var("LARP_AGILITY").is_ok_and(|v| matches!(v.trim(), "0" | "off" | "system"));
    let core = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("D3D12").join("D3D12Core.dll")));
    let bytes = core.as_ref().and_then(|c| std::fs::read(c).ok());
    let chosen = match (off, bytes.as_deref().map(agility_version)) {
        (true, _) => (os_runtime(), "LARP_AGILITY=0"),
        (false, None) => (os_runtime(), "no D3D12\\D3D12Core.dll beside larp.exe"),
        (false, Some(None)) => (os_runtime(), "D3D12\\D3D12Core.dll is no Agility SDK runtime"),
        (false, Some(Some(v))) => (v, "the version of D3D12\\D3D12Core.dll"),
    };
    ask(chosen);
    let Some(refused) = answers().err() else { return };
    let own = os_runtime();
    if own != chosen.0 && !loaded() {
        ask((own, "D3D12\\D3D12Core.dll does not load"));
        if answers().is_ok() {
            eprintln!(
                "D3D12 runtime: KXR's own is damaged or blocked ({refused:#010x}), Windows' own is used in its place; \
                 reinstall KXR to repair it"
            );
            return;
        }
    }
    eprintln!(
        "D3D12 runtime: Direct3D 12 does not work ({refused:#010x}), the game will not start; reinstall KXR, and close \
         overlays and take out files that were put beside kxr37-n7.exe"
    );
}

fn ask((version, why): (u32, &str)) {
    D3D12SDKVersion.store(version, Ordering::Relaxed);
    eprintln!("D3D12 runtime: asking Windows for SDK version {version} ({why})");
}

fn loaded() -> bool {
    // SAFETY: a terminated name.
    !unsafe { windows_sys::Win32::System::LibraryLoader::GetModuleHandleA(c"d3d12.dll".as_ptr().cast()) }.is_null()
}

/// Whether Direct3D 12 works with the version asked for: it serializes an
/// empty root signature, the first call the title makes of it, else the
/// error. `d3d12.dll` is let go again, for the version to be asked anew and
/// for mods to find it not loaded, as ever.
fn answers() -> Result<(), i32> {
    use windows_sys::Win32::Foundation::FreeLibrary;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExA};
    /// `D3D12_VERSIONED_ROOT_SIGNATURE_DESC`: version, parameters, samplers, flags.
    #[repr(C)]
    struct Empty {
        version: u64,
        parameters: [usize; 2],
        samplers: [usize; 2],
        flags: u64,
    }
    type Serialize = unsafe extern "system" fn(*const Empty, *mut *mut Blob, *mut *mut Blob) -> i32;
    /// An `ID3DBlob`: its table, whose third entry releases it.
    #[repr(C)]
    struct Blob(*const [unsafe extern "system" fn(*mut Blob) -> u32; 3]);
    // SAFETY: the system's library and its export of this signature, with a
    // description laid out as it takes it; the blob it makes is released
    // before the library is let go.
    unsafe {
        let library = LoadLibraryExA(c"d3d12.dll".as_ptr().cast(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if library.is_null() {
            return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(-1));
        }
        let mut result = -1;
        if let Some(export) = GetProcAddress(library, c"D3D12SerializeVersionedRootSignature".as_ptr().cast()) {
            let serialize: Serialize = std::mem::transmute(export);
            // (Version 1.1 is 2.)
            let empty = Empty { version: 2, parameters: [0; 2], samplers: [0; 2], flags: 0 };
            let mut blob = std::ptr::null_mut();
            result = serialize(&empty, &mut blob, std::ptr::null_mut());
            if !blob.is_null() {
                ((*(*blob).0)[2])(blob);
            }
        }
        FreeLibrary(library);
        if result < 0 { Err(result) } else { Ok(()) }
    }
}

/// The Agility SDK version of a `D3D12Core.dll` (its file version is
/// `1.<sdk>.<patch>.0`, e.g. 1.620.2.0): from its `VS_FIXEDFILEINFO`.
fn agility_version(dll: &[u8]) -> Option<u32> {
    let signature = 0xFEEF_04BD_u32.to_le_bytes();
    let at = dll.windows(4).position(|w| w == signature)?;
    let most = u32::from_le_bytes(dll.get(at + 8..at + 12)?.try_into().ok()?);
    let (major, minor) = (most >> 16, most & 0xffff);
    (major == 1 && minor >= 600).then_some(minor)
}

/// The version Windows' own runtime exports (System32's `D3D12Core.dll`);
/// asking for it, or less, keeps that runtime. 4 (the first Agility SDK's)
/// where the file is missing or unreadable.
fn os_runtime() -> u32 {
    let system = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
    std::fs::read(system.join("System32").join("D3D12Core.dll"))
        .ok()
        .and_then(|dll| exported_sdk_version(&dll))
        // Wine's own exports the name as code, not as the version.
        .filter(|v| (4..10_000).contains(v))
        .unwrap_or(4)
}

/// The `D3D12SDKVersion` a `D3D12Core.dll` exports (a PE32+ data export).
fn exported_sdk_version(dll: &[u8]) -> Option<u32> {
    let u16_at = |at: usize| Some(u16::from_le_bytes(dll.get(at..at + 2)?.try_into().ok()?));
    let u32_at = |at: usize| Some(u32::from_le_bytes(dll.get(at..at + 4)?.try_into().ok()?));
    let pe = u32_at(0x3c)? as usize;
    (dll.get(pe..pe + 4)? == b"PE\0\0").then_some(())?;
    let sections = usize::from(u16_at(pe + 6)?);
    let optional = pe + 24;
    let table = optional + usize::from(u16_at(pe + 20)?);
    // PE32+ only: the export directory is the first data directory, at 112.
    (u16_at(optional)? == 0x20b).then_some(())?;
    let offset = |rva: u32| -> Option<usize> {
        (0..sections).find_map(|i| {
            let s = table + i * 40;
            let (size, va, raw_size, raw) = (u32_at(s + 8)?, u32_at(s + 12)?, u32_at(s + 16)?, u32_at(s + 20)?);
            (va <= rva && rva < va + size.max(raw_size)).then(|| (rva - va + raw) as usize)
        })
    };
    let exports = offset(u32_at(optional + 112)?)?;
    // NumberOfNames, AddressOfFunctions, AddressOfNames, AddressOfNameOrdinals.
    let count = u32_at(exports + 24)? as usize;
    let functions_at = offset(u32_at(exports + 28)?)?;
    let names_at = offset(u32_at(exports + 32)?)?;
    let ordinals_at = offset(u32_at(exports + 36)?)?;
    (0..count).find_map(|i| {
        let name = offset(u32_at(names_at + 4 * i)?)?;
        if dll.get(name..name + 16)? != b"D3D12SDKVersion\0" {
            return None;
        }
        let ordinal = usize::from(u16_at(ordinals_at + 2 * i)?);
        u32_at(offset(u32_at(functions_at + 4 * ordinal)?)?)
    })
}

/// A pointer to a constant string, as the export is declared in C
/// (`const char*`).
#[repr(transparent)]
pub struct Path(*const u8);
// SAFETY: it points to a constant.
unsafe impl Sync for Path {}

#[unsafe(no_mangle)]
#[used]
pub static D3D12SDKPath: Path = Path(c".\\D3D12\\".as_ptr().cast());

#[cfg(test)]
mod tests {
    use super::*;

    /// A file version `1.<sdk>.2.0` as `VS_FIXEDFILEINFO` holds it.
    fn fixed(major: u32, minor: u32) -> Vec<u8> {
        let mut bytes = vec![0u8; 32];
        bytes.extend_from_slice(&0xFEEF_04BD_u32.to_le_bytes());
        bytes.extend_from_slice(&0x0001_0000_u32.to_le_bytes());
        bytes.extend_from_slice(&((major << 16) | minor).to_le_bytes());
        bytes.extend_from_slice(&0x0002_0000_u32.to_le_bytes());
        bytes
    }

    #[test]
    fn direct3d_answers_with_the_system_s_runtime() {
        D3D12SDKVersion.store(os_runtime(), Ordering::Relaxed);
        assert_eq!(answers(), Ok(()));
    }

    #[test]
    fn agility_runtimes_are_read_by_their_file_version() {
        assert_eq!(agility_version(&fixed(1, 620)), Some(620));
        assert_eq!(agility_version(&fixed(1, 614)), Some(614));
    }

    #[test]
    fn a_system_file_version_is_no_agility_runtime() {
        assert_eq!(agility_version(&fixed(10, 0)), None);
        assert_eq!(agility_version(b"no version here"), None);
    }

    #[test]
    fn a_file_that_is_no_pe_exports_no_version() {
        assert_eq!(exported_sdk_version(&[0u8; 256]), None);
        assert_eq!(exported_sdk_version(b"MZ"), None);
    }
}
