//! Neural rendering of the title's finished picture by a library beside the
//! executable (`nr-dropin\nvngx_dlssnr.dll`), on any card the library runs on.
//!
//! At each present: our encode pass makes an 8-bit picture at the model's
//! size, a second pass brings the title's motion vectors to that size and to
//! pixels of it, the library works on the graphics queue between two lists of
//! ours, and the resolve pass lays its change on the title's picture at full
//! size (`nr/shader.hlsl`). The title's interface planes and the layer's own
//! panels come after. Loading the library and making its feature take up to
//! seconds, so both happen on a thread of their own; until then, and after any
//! failure, the picture is shown as the title made it.
//!
//! The passes and the order of work are those of VODKA's `dlss/nr.rs`
//! (GPL-3.0-or-later); the library's parameter map is our own, so nothing of a
//! card vendor's is needed.

use std::any::Any;
use std::ffi::{CStr, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::{CreateFeature, EvaluateFeature, LAYOUTS, Map, Params, ReleaseFeature, succeeded};
use crate::host::{Host, transition};
use crate::resource::HostTexture;

const FEATURE: i32 = 18;
const API_VERSION: u32 = 0x15;
const FAILURES: u32 = 8;
/// Card memory that must be free before the model is made: its weights, plus
/// this many bytes for each pixel it works on.
const WEIGHTS: u64 = 300 << 20;
const BYTES_PER_PIXEL: u64 = 400;

const PROXY: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
const VECTORS: DXGI_FORMAT = DXGI_FORMAT_R16G16_FLOAT;
const READ: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE;
const WRITE: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_UNORDERED_ACCESS;
const COMMON: D3D12_RESOURCE_STATES = D3D12_RESOURCE_STATE_COMMON;

/// The part of each side of the picture the model works at (bits of an f32); 0 off.
static ASKED: AtomicU32 = AtomicU32::new(0);
static STATE: Mutex<Option<State>> = Mutex::new(None);
static GAVE_UP: OnceLock<String> = OnceLock::new();
/// Frames shown with the model's work, and the size it works at (width << 32 | height).
static SHOWN: AtomicU64 = AtomicU64::new(0);
static WORKING: AtomicU64 = AtomicU64::new(0);
static WAITING: AtomicU32 = AtomicU32::new(0);

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The player's choice: 0 off, else the model's part of the picture's sides.
pub fn ask(scale: f64) {
    let scale = if scale.is_finite() && scale > 0.0 { scale.clamp(0.25, 1.0) as f32 } else { 0.0 };
    ASKED.store(scale.to_bits(), Relaxed);
}

fn asked() -> f32 {
    f32::from_bits(ASKED.load(Relaxed))
}

/// Whether the frame's depth and motion vectors are wanted (`crate::dlssfg::dispatched`).
pub(crate) fn on() -> bool {
    asked() != 0.0 && GAVE_UP.get().is_none()
}

pub fn status() -> String {
    if let Some(why) = GAVE_UP.get() {
        return format!("Off: {why}. Restart to retry.");
    }
    if asked() == 0.0 {
        return String::new();
    }
    let size = WORKING.load(Relaxed);
    if size != 0 {
        return format!("Active, model at {}x{} ({} frames).", size >> 32, size & 0xFFFF_FFFF, SHOWN.load(Relaxed));
    }
    match WAITING.load(Relaxed) {
        1 => "Loading the model.",
        2 => "Waiting for motion vectors: turn on FSR or DLSS upscaling.",
        3 => "Not enough free video memory.",
        4 => "This picture format is not supported.",
        _ => "Starting.",
    }
    .to_owned()
}

fn waiting(why: u32) {
    let was = WAITING.swap(why, Relaxed);
    WORKING.store(0, Relaxed);
    if was != why {
        say();
    }
}

/// The state as a line of the log that is there with tracing off too; no more than a few a run.
fn say() {
    static LINES: AtomicU32 = AtomicU32::new(0);
    if LINES.fetch_add(1, Relaxed) < 40 {
        println!("neural         {}", status());
    }
}

fn give_up(why: String) {
    WORKING.store(0, Relaxed);
    if GAVE_UP.set(why.clone()).is_ok() {
        println!("neural         {}", status());
        tracing::warn!("neural rendering: off for the rest of the run: {why}");
    }
}

// ---- the library's parameter map ----

/// An object the library reads as its parameter interface: a table of 17
/// functions first (`LAYOUTS[0]`), then our values by name.
#[repr(C)]
struct Values {
    table: *const usize,
    values: Vec<(&'static CStr, u64)>,
}

const NOT_THERE: u32 = 0xBAD0_0005;

unsafe fn put(p: *mut Params, name: *const u8, value: u64) {
    // SAFETY: every map we hand out is a `Values`, and the name is terminated.
    let (values, name) = unsafe { (&mut (*p.cast::<Values>()).values, CStr::from_ptr(name.cast())) };
    match values.iter_mut().find(|(n, _)| *n == name) {
        Some(v) => v.1 = value,
        // (Only names the library makes up itself: few, and once each.)
        None => values.push((Box::leak(name.to_owned().into_boxed_c_str()), value)),
    }
}

unsafe fn find(p: *const Params, name: *const u8) -> Option<u64> {
    // SAFETY: as `put`.
    let (values, name) = unsafe { (&(*p.cast::<Values>()).values, CStr::from_ptr(name.cast())) };
    values.iter().find(|(n, _)| *n == name).map(|v| v.1)
}

unsafe extern "C" fn set_64(p: *mut Params, name: *const u8, value: u64) {
    // SAFETY: the library's call of the interface.
    unsafe { put(p, name, value) }
}
unsafe extern "C" fn set_32(p: *mut Params, name: *const u8, value: u32) {
    // SAFETY: as above.
    unsafe { put(p, name, u64::from(value)) }
}
unsafe extern "C" fn set_float(p: *mut Params, name: *const u8, value: f32) {
    // SAFETY: as above.
    unsafe { put(p, name, u64::from(value.to_bits())) }
}
unsafe extern "C" fn set_double(p: *mut Params, name: *const u8, value: f64) {
    // SAFETY: as above.
    unsafe { put(p, name, value.to_bits()) }
}
unsafe extern "C" fn get_64(p: *const Params, name: *const u8, out: *mut u64) -> u32 {
    // SAFETY: as above; `out` takes eight bytes.
    unsafe { find(p, name).map_or(NOT_THERE, |v| { out.write_unaligned(v); 1 }) }
}
unsafe extern "C" fn get_32(p: *const Params, name: *const u8, out: *mut u32) -> u32 {
    // SAFETY: as above; `out` takes four bytes.
    unsafe { find(p, name).map_or(NOT_THERE, |v| { out.write_unaligned(v as u32); 1 }) }
}
unsafe extern "C" fn reset(p: *mut Params) {
    // SAFETY: as above.
    unsafe { (*p.cast::<Values>()).values.clear() }
}

impl Values {
    fn new() -> Box<Values> {
        static TABLE: OnceLock<[usize; 17]> = OnceLock::new();
        let table = TABLE.get_or_init(|| {
            let (s64, s32, sf, sd) = (set_64 as *const () as usize, set_32 as *const () as usize, set_float as *const () as usize, set_double as *const () as usize);
            let (g64, g32) = (get_64 as *const () as usize, get_32 as *const () as usize);
            // pointer, D3D12, D3D11, i32, u32, f64, f32, u64
            [s64, s64, s64, s32, s32, sd, sf, s64, g64, g64, g64, g32, g32, g64, g32, g64, reset as *const () as usize]
        });
        Box::new(Values { table: table.as_ptr(), values: Vec::new() })
    }

    fn map(&mut self) -> Map {
        Map { params: (&raw mut *self).cast(), layout: LAYOUTS[0] }
    }
}

// ---- the library ----

struct Library {
    create: CreateFeature,
    evaluate: EvaluateFeature,
    release: ReleaseFeature,
}

fn file() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    // (The second runtime folder shares the first one's files.)
    [Some(dir.as_path()), dir.parent()].into_iter().flatten().map(|d| d.join("nr-dropin").join("nvngx_dlssnr.dll")).find(|f| f.is_file())
}

fn library(device: &ID3D12Device) -> Result<&'static Library, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    static LIBRARY: OnceLock<Result<Library, String>> = OnceLock::new();
    LIBRARY
        .get_or_init(|| {
            let file = file().ok_or("bin\\nr-dropin\\nvngx_dlssnr.dll is missing")?;
            let name: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
            // SAFETY: a full, terminated path. Never unloaded: the library's own threads and the card may use it to the end.
            let module = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32) };
            if module.is_null() {
                return Err(format!("the library did not load ({})", std::io::Error::last_os_error()));
            }
            let export = |name: &CStr| {
                // SAFETY: a loaded module and a terminated name.
                unsafe { GetProcAddress(module, name.as_ptr().cast()) }.map(|f| f as usize).ok_or_else(|| "the library lacks a function".to_owned())
            };
            type Init = unsafe extern "C" fn(u64, *const u16, *mut c_void, u32, *mut Params) -> u32;
            // SAFETY: the exports have these signatures (docs/SPEC.md of the library).
            let (init, library) = unsafe {
                (
                    std::mem::transmute::<usize, Init>(export(c"NVSDK_NGX_D3D12_Init_Ext")?),
                    Library {
                        create: std::mem::transmute::<usize, CreateFeature>(export(c"NVSDK_NGX_D3D12_CreateFeature")?),
                        evaluate: std::mem::transmute::<usize, EvaluateFeature>(export(c"NVSDK_NGX_D3D12_EvaluateFeature")?),
                        release: std::mem::transmute::<usize, ReleaseFeature>(export(c"NVSDK_NGX_D3D12_ReleaseFeature")?),
                    },
                )
            };
            // SAFETY: a live device, which the host keeps to the end of the process.
            let result = unsafe { init(0, std::ptr::null(), device.as_raw(), API_VERSION, std::ptr::null_mut()) };
            if succeeded(result) { Ok(library) } else { Err(format!("the library refused to start ({result:#x})")) }
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// The library's feature for one size; let go of when dropped.
struct Feature {
    handle: *mut c_void,
    library: &'static Library,
}

// SAFETY: the library takes its calls from any thread, under a lock of its own.
unsafe impl Send for Feature {}

impl Drop for Feature {
    fn drop(&mut self) {
        // SAFETY: made by this library and let go of once.
        unsafe { (self.library.release)(self.handle) };
    }
}

fn make_feature(device: &ID3D12Device, [w, h]: [u32; 2]) -> Result<Feature, String> {
    let library = library(device)?;
    let own = OwnList::new(device).map_err(|e| format!("no host list ({e})"))?;
    let mut values = Values::new();
    let map = values.map();
    map.set_u32(c"DLSSNR.Width", w);
    map.set_u32(c"DLSSNR.Height", h);
    let mut handle = std::ptr::null_mut();
    // SAFETY: a live list and map, and a place for the handle.
    let result = unsafe { (library.create)(own.list.as_raw(), FEATURE, map.params, &mut handle) };
    if !succeeded(result) || handle.is_null() {
        return Err(format!("the model could not be made ({result:#x})"));
    }
    Ok(Feature { handle, library })
}

// ---- our passes ----

/// The shader's constants (`Params` in `nr/shader.hlsl`).
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Constants {
    mode: u32,
    hdr: u32,
    src_srgb: u32,
    same_size: u32,
    src: [u32; 2],
    work: [u32; 2],
    white: f32,
    max_ratio: f32,
    scale: [f32; 2],
}
const WORDS: u32 = (size_of::<Constants>() / 4) as u32;

const VIEWS: u32 = 4;
const PASSES: u32 = 3;
const RING: u32 = 8;

#[derive(Clone)]
struct Pass {
    device: ID3D12Device,
    root: ID3D12RootSignature,
    /// The passes that write a picture, and the one that writes motion vectors.
    pipelines: [ID3D12PipelineState; 2],
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
}

impl Pass {
    fn new(device: &ID3D12Device) -> Result<Pass, String> {
        let range = |kind, count, at| D3D12_DESCRIPTOR_RANGE {
            RangeType: kind,
            NumDescriptors: count,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: at,
        };
        let ranges = [range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 3, 0), range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, 1, 3)];
        let params = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: WORDS },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 2, pDescriptorRanges: ranges.as_ptr() },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let sampler = D3D12_STATIC_SAMPLER_DESC {
            Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
            MaxLOD: f32::MAX,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            ..Default::default()
        };
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: 2,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        const SOURCE: &str = include_str!("nr/shader.hlsl");
        let text = |e: windows::core::Error| format!("our passes could not be made ({e})");
        // SAFETY: descriptions of live parameters, ranges, sampler and code.
        unsafe {
            let mut blob = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None).map_err(text)?;
            let blob = blob.ok_or("no root signature")?;
            let root: ID3D12RootSignature = device
                .CreateRootSignature(0, std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()))
                .map_err(text)?;
            let pipeline = |entry| -> Result<ID3D12PipelineState, String> {
                let code = crate::host::compile(SOURCE, entry, windows::core::s!("cs_5_1")).map_err(text)?;
                device
                    .CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                        pRootSignature: std::mem::transmute_copy(&root),
                        CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
                        ..Default::default()
                    })
                    .map_err(text)
            };
            let pipelines = [pipeline(windows::core::s!("main"))?, pipeline(windows::core::s!("vectors"))?];
            let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
            let views: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: kind,
                    NumDescriptors: VIEWS * PASSES * RING,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .map_err(text)?;
            Ok(Pass {
                device: device.clone(),
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                root,
                pipelines,
                views,
            })
        }
    }

    /// Records a pass over `size` pixels: `read` as t0 to t2, `target` as u0.
    ///
    /// # Safety
    /// An open list of ours; no list still to run uses `slot`; the resources
    /// are in the states the views need.
    unsafe fn record(
        &self,
        list: &ID3D12GraphicsCommandList,
        slot: u32,
        read: [Option<(&ID3D12Resource, DXGI_FORMAT)>; 3],
        target: (&ID3D12Resource, DXGI_FORMAT),
        constants: &Constants,
        size: [u32; 2],
    ) {
        let first = slot * VIEWS;
        let at = |i: u32| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.cpu + ((first + i) * self.step) as usize };
        let by = "as a view of neural rendering's passes";
        // SAFETY: the caller's.
        unsafe {
            for (i, view) in read.iter().enumerate() {
                let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                    Format: view.map_or(PROXY, |v| v.1),
                    ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                    Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                    Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() } },
                };
                self.device.CreateShaderResourceView(view.map(|v| v.0), Some(&desc), at(i as u32));
                crate::shows::wrote(at(i as u32), view.map(|v| v.0), by);
            }
            let desc = D3D12_UNORDERED_ACCESS_VIEW_DESC {
                Format: target.1,
                ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
                Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 { Texture2D: D3D12_TEX2D_UAV::default() },
            };
            self.device.CreateUnorderedAccessView(target.0, None::<&ID3D12Resource>, Some(&desc), at(3));
            crate::shows::wrote(at(3), Some(target.0), by);
            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetComputeRootSignature(&self.root);
            list.SetPipelineState(&self.pipelines[usize::from(target.1 == VECTORS)]);
            list.SetComputeRoot32BitConstants(0, WORDS, (&raw const *constants).cast(), 0);
            list.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.gpu + u64::from(first * self.step) });
            list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), 1);
        }
    }
}

// ---- the frame ----

struct OwnList {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    /// Our fence's value behind its last run.
    sent: u64,
}

impl OwnList {
    fn new(device: &ID3D12Device) -> windows::core::Result<OwnList> {
        // SAFETY: plain object creation.
        unsafe {
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
            let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None)?;
            list.Close()?;
            crate::host::name(&list, || "neural rendering".to_owned());
            Ok(OwnList { allocator, list, sent: 0 })
        }
    }
}

/// How our passes read and write the title's picture.
#[derive(Clone, Copy, PartialEq)]
struct Picture {
    hdr: bool,
    view: DXGI_FORMAT,
    srgb: bool,
    store: DXGI_FORMAT,
}

fn picture(resource: DXGI_FORMAT, hdr: bool) -> Option<Picture> {
    let (view, srgb, store) = match resource.0 {
        27 | 28 => (28, false, 28),
        29 => (29, true, 28),
        87 | 90 => (87, false, 87),
        91 => (91, true, 87),
        23 | 24 => (24, false, 24),
        _ => return None,
    };
    (!hdr || view == 24).then_some(Picture { hdr, view: DXGI_FORMAT(view), srgb, store: DXGI_FORMAT(store) })
}

/// The format the title's motion vectors are read in.
fn vectors_view(resource: DXGI_FORMAT) -> Option<DXGI_FORMAT> {
    match resource.0 {
        33 | 34 => Some(DXGI_FORMAT_R16G16_FLOAT),
        9 | 10 => Some(DXGI_FORMAT_R16G16B16A16_FLOAT),
        15 | 16 => Some(DXGI_FORMAT_R32G32_FLOAT),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Made {
    size: [u32; 2],
    work: [u32; 2],
    picture: Picture,
}

struct Textures {
    proxy: ID3D12Resource,
    vectors: ID3D12Resource,
    model: ID3D12Resource,
    /// In turn: frame generation on a queue of its own may still read the last.
    resolved: [Arc<HostTexture>; 3],
}

impl Drop for Textures {
    /// The present's own list, sent behind ours, may still read the last picture.
    fn drop(&mut self) {
        for picture in &self.resolved {
            crate::host::retire(picture.clone());
        }
    }
}

struct State {
    fence: ID3D12Fence,
    sent: u64,
    lists: Vec<OwnList>,
    pass: Pass,
    made: Option<(Made, Arc<Textures>)>,
    feature: Option<([u32; 2], Feature)>,
    /// The feature being made on a thread of its own.
    coming: Option<([u32; 2], std::sync::mpsc::Receiver<Result<Feature, String>>)>,
    /// What lists of ours name, until our fence passes the value.
    retiring: Vec<(u64, Box<dyn Any + Send>)>,
    values: Box<Values>,
    last_serial: u64,
    turn: usize,
    gap: bool,
    failures: u32,
}

// SAFETY: free-threaded host objects and a map of ours, used under the lock.
unsafe impl Send for State {}

fn texture(device: &ID3D12Device, [w, h]: [u32; 2], format: DXGI_FORMAT, state: D3D12_RESOURCE_STATES) -> Result<ID3D12Resource, String> {
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(w),
        Height: h,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
        ..Default::default()
    };
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let mut made = None;
    // SAFETY: plain creation of a texture.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }
        .map_err(|e| format!("a {w}x{h} texture could not be made ({e})"))?;
    made.inspect(|t| crate::hostmem::committed(crate::hostmem::Pool::FrameGen, &heap, t)).ok_or_else(|| "a texture was not made".to_owned())
}

/// Even sides, at least 64.
fn work_size(size: [u32; 2], scale: f32) -> [u32; 2] {
    if scale >= 1.0 {
        return size;
    }
    size.map(|v| (((v as f32 * scale).round() as u32) & !1).clamp(64.min(v), v))
}

impl State {
    fn new(host: &Host) -> Result<State, String> {
        Ok(State {
            // SAFETY: plain object creation.
            fence: unsafe { host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.map_err(|e| format!("no fence ({e})"))?,
            sent: 0,
            lists: Vec::new(),
            pass: Pass::new(&host.device)?,
            made: None,
            feature: None,
            coming: None,
            retiring: Vec::new(),
            values: Values::new(),
            last_serial: 0,
            turn: 0,
            gap: true,
            failures: 0,
        })
    }

    fn reap(&mut self) -> u64 {
        // SAFETY: our fence. (All ones once the device is gone: then nothing runs any more.)
        let finished = unsafe { self.fence.GetCompletedValue() };
        self.retiring.retain(|(at, _)| *at > finished);
        finished
    }

    fn retire(&mut self, thing: Box<dyn Any + Send>) {
        self.retiring.push((self.sent, thing));
    }

    /// Records a list of ours and sends it to the graphics queue; the list, for the library's call.
    fn run(&mut self, host: &Host, record: impl FnOnce(&ID3D12GraphicsCommandList)) -> Result<ID3D12GraphicsCommandList, String> {
        let finished = self.reap();
        let index = match self.lists.iter().position(|l| l.sent <= finished) {
            Some(i) => i,
            None => {
                self.lists.push(OwnList::new(&host.device).map_err(|e| format!("no host list ({e})"))?);
                self.lists.len() - 1
            }
        };
        let own = &mut self.lists[index];
        // SAFETY: the list's last run has finished.
        unsafe {
            (|| {
                own.allocator.Reset()?;
                own.list.Reset(&own.allocator, None)?;
                record(&own.list);
                own.list.Close()
            })()
        }
        .map_err(|e: windows::core::Error| format!("a list did not record ({e})"))?;
        self.sent += 1;
        own.sent = self.sent;
        let list = own.list.clone();
        host.run_own(&list, &self.fence, self.sent).map_err(|e| format!("a list did not run ({e})"))?;
        Ok(list)
    }

    /// The feature for `size` if it is there; else it is made in the background.
    fn feature(&mut self, host: &Host, size: [u32; 2]) -> Result<bool, String> {
        if let Some((of, coming)) = &self.coming {
            match coming.try_recv() {
                Ok(made) => {
                    let of = *of;
                    self.coming = None;
                    self.feature = Some((of, made?));
                    self.gap = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    waiting(1);
                    return Ok(false);
                }
                Err(_) => return Err("the model's loader stopped".to_owned()),
            }
        }
        if self.feature.as_ref().is_some_and(|(of, _)| *of == size) {
            return Ok(true);
        }
        let old = self.feature.take();
        let wanted = WEIGHTS + u64::from(size[0]) * u64::from(size[1]) * BYTES_PER_PIXEL;
        if old.is_none() && crate::cardmem::figures().is_some_and(|f| f.budget.saturating_sub(f.used) < wanted) {
            waiting(3);
            return Ok(false);
        }
        let device = host.device.clone();
        let (send, coming) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("neural rendering".to_owned())
            .spawn(move || {
                drop(old);
                let _ = send.send(make_feature(&device, size));
            })
            .map_err(|e| format!("no thread for the model ({e})"))?;
        self.coming = Some((size, coming));
        waiting(1);
        Ok(false)
    }
}

/// Turned off: everything is let go of once the card is done with it.
fn release() {
    let mut guard = held(&STATE);
    let Some(s) = guard.as_mut() else { return };
    WORKING.store(0, Relaxed);
    if s.reap() < s.sent {
        return;
    }
    if let Some((_, coming)) = &s.coming {
        match coming.try_recv() {
            Ok(made) => drop(made),
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => {}
        }
    }
    *guard = None;
    tracing::info!("neural rendering: off, its memory is released");
}

/// `LARP_NEURAL_ANY_CARD=1`: for testers with another card.
fn supported(rdna3: bool) -> bool {
    static ANY: OnceLock<bool> = OnceLock::new();
    rdna3 || *ANY.get_or_init(|| std::env::var("LARP_NEURAL_ANY_CARD").is_ok_and(|v| v.trim() == "1"))
}

/// The picture to show in place of `shown`; none: `shown` itself.
pub(crate) fn present(host: &Host, shown: &HostTexture, size: [u32; 2], format: DXGI_FORMAT) -> Option<Arc<HostTexture>> {
    // The library's fast way is made for these cards and has run on no other in the game.
    if asked() != 0.0 && !supported(larp_shader::emit::host_rdna3()) {
        give_up("this graphics card is not supported yet, only Radeon RX 7000".to_owned());
    }
    if !on() || !super::on() {
        if asked() != 0.0 {
            waiting(2);
        }
        release();
        return None;
    }
    let mut guard = held(&STATE);
    if guard.is_none() {
        match State::new(host) {
            Ok(s) => *guard = Some(s),
            Err(why) => {
                give_up(why);
                return None;
            }
        }
    }
    let s = guard.as_mut()?;
    match evaluate(s, host, shown, size, format) {
        Ok(done) => {
            match &done {
                Some(_) => {
                    s.failures = 0;
                    s.gap = false;
                    SHOWN.fetch_add(1, Relaxed);
                }
                None => s.gap = true,
            }
            done
        }
        Err(why) => {
            s.gap = true;
            s.failures += 1;
            if s.failures >= FAILURES || s.feature.is_none() {
                give_up(why);
            }
            None
        }
    }
}

fn evaluate(s: &mut State, host: &Host, shown: &HostTexture, size: [u32; 2], format: DXGI_FORMAT) -> Result<Option<Arc<HostTexture>>, String> {
    let work = work_size(size, asked());
    // SAFETY: a live resource.
    let desc = unsafe { shown.texture.GetDesc() };
    let hdr = crate::hdr::hdr_active();
    let Some(kind) = picture(desc.Format, hdr).filter(|p| {
        format == p.store
            && [desc.Width as u32, desc.Height] == size
            && size.iter().all(|v| *v >= 64)
            && desc.MipLevels == 1
            && desc.DepthOrArraySize == 1
            && desc.SampleDesc.Count == 1
            && !desc.Flags.contains(D3D12_RESOURCE_FLAG_DENY_SHADER_RESOURCE)
    }) else {
        waiting(4);
        return Ok(None);
    };
    if !s.feature(host, work)? {
        return Ok(None);
    }
    let Some(inputs) = crate::dlssfg::peek_for_nr().filter(|i| i.serial != s.last_serial) else {
        waiting(2);
        return Ok(None);
    };
    s.last_serial = inputs.serial;
    // SAFETY: a live resource.
    let vectors_desc = unsafe { inputs.vectors.GetDesc() };
    let Some(vectors_format) = vectors_view(vectors_desc.Format) else {
        waiting(2);
        return Ok(None);
    };
    let made = Made { size, work, picture: kind };
    if s.made.as_ref().is_none_or(|(of, _)| *of != made) {
        if let Some((_, old)) = s.made.take() {
            s.retire(Box::new(old));
        }
        let resolved = || texture(&host.device, size, kind.store, COMMON).map(|t| Arc::new(HostTexture::own(t, COMMON.0 as u32)));
        let textures = Textures {
            proxy: texture(&host.device, work, PROXY, READ)?,
            vectors: texture(&host.device, work, VECTORS, READ)?,
            model: texture(&host.device, work, PROXY, WRITE)?,
            resolved: [resolved()?, resolved()?, resolved()?],
        };
        s.made = Some((made, Arc::new(textures)));
    }
    // Two lists a frame: a slot is free again once the list `RING` frames back has run.
    let finished = s.reap();
    if s.sent.saturating_sub(finished) >= u64::from(RING - 1) * 2 {
        return Ok(None);
    }
    let Some((_, textures)) = &s.made else { return Ok(None) };
    let textures = textures.clone();
    s.turn = s.turn.wrapping_add(1);
    let slot = (s.turn as u32 % RING) * PASSES;
    let resolved = textures.resolved[s.turn % 3].clone();
    let (proxy, vectors, model) = (&textures.proxy, &textures.vectors, &textures.model);
    let constants = Constants {
        mode: 0,
        hdr: u32::from(kind.hdr),
        src_srgb: u32::from(kind.srgb),
        same_size: u32::from(work == size),
        src: size,
        work,
        white: crate::hdr::paper_white(),
        max_ratio: 4.0,
        scale: [1.0; 2],
    };
    // The part of the title's texture the frame uses; its values are pixels of that part once scaled.
    let extent = [vectors_desc.Width as u32, vectors_desc.Height];
    let used: [u32; 2] = std::array::from_fn(|i| if inputs.vectors_size[i] == 0 { extent[i] } else { inputs.vectors_size[i].min(extent[i]) });
    let to_pixels = |i: usize| {
        let scale = if inputs.vectors_scale[i] == 0.0 { 1.0 } else { inputs.vectors_scale[i] };
        scale * work[i] as f32 / used[i].max(1) as f32
    };
    let of_vectors = Constants { mode: 2, src: used, scale: [to_pixels(0), to_pixels(1)], ..constants };
    let pass = s.pass.clone();
    let picture = Some((&shown.texture, kind.view));

    let list = s.run(host, |list| {
        let (there, back) = crate::barriers::bracket(shown, crate::barriers::ACCESS_SHADER_RESOURCE);
        // SAFETY: an open list; the title's picture bracketed to where a shader reads it, ours at rest before and after.
        unsafe {
            crate::barriers::record_textures(list, &there);
            list.ResourceBarrier(&[transition(proxy, READ, WRITE), transition(vectors, READ, WRITE)]);
            pass.record(list, slot, [picture, None, None], (proxy, PROXY), &constants, work);
            pass.record(list, slot + 1, [Some((&inputs.vectors, vectors_format)), None, None], (vectors, VECTORS), &of_vectors, work);
            list.ResourceBarrier(&[transition(proxy, WRITE, READ), transition(vectors, WRITE, READ)]);
            crate::barriers::record_textures(list, &back);
        }
    })?;

    let map = s.values.map();
    map.set_resource(c"DLSSNR.Color", proxy.as_raw());
    map.set_resource(c"DLSSNR.MVec", vectors.as_raw());
    map.set_resource(c"DLSSNR.Output", model.as_raw());
    map.set_pointer(c"DLSSNR.Queue", host.graphics_queue().as_raw());
    map.set_u32(c"DLSSNR.Width", work[0]);
    map.set_u32(c"DLSSNR.Height", work[1]);
    map.set_f32(c"DLSSNR.MVecScaleX", 1.0);
    map.set_f32(c"DLSSNR.MVecScaleY", 1.0);
    map.set_f32(c"DLSSNR.Intensity", 1.0);
    map.set_u32(c"DLSSNR.Reset", u32::from(inputs.reset || s.gap));
    let Some((_, feature)) = &s.feature else { return Ok(None) };
    // SAFETY: a live feature, map and list; the library submits its own lists to the queue in the map, behind ours.
    let result = unsafe { (feature.library.evaluate)(list.as_raw(), feature.handle, map.params, std::ptr::null()) };
    let hold = |s: &mut State| s.retire(Box::new((inputs.hold, textures.clone(), Held(Some(shown.texture.clone())))));
    if !succeeded(result) {
        hold(s);
        return Err(format!("the library refused a frame ({result:#x})"));
    }

    let answer = &resolved.texture;
    let ran = s.run(host, |list| {
        let (there, back) = crate::barriers::bracket(shown, crate::barriers::ACCESS_SHADER_RESOURCE);
        // SAFETY: as above.
        unsafe {
            crate::barriers::record_textures(list, &there);
            list.ResourceBarrier(&[transition(model, WRITE, READ), transition(answer, COMMON, WRITE)]);
            pass.record(list, slot + 2, [picture, Some((proxy, PROXY)), Some((model, PROXY))], (answer, kind.store), &Constants { mode: 1, ..constants }, size);
            list.ResourceBarrier(&[transition(model, READ, WRITE), transition(answer, WRITE, COMMON)]);
            crate::barriers::record_textures(list, &back);
        }
    });
    hold(s);
    ran?;
    let working = u64::from(work[0]) << 32 | u64::from(work[1]);
    if WORKING.swap(working, Relaxed) != working {
        WAITING.store(0, Relaxed);
        say();
    }
    static SAID: AtomicBool = AtomicBool::new(false);
    if !SAID.swap(true, Relaxed) {
        tracing::info!(picture = ?size, model = ?work, vectors = ?used, hdr, "neural rendering: the first frame was shown");
    }
    Ok(Some(resolved))
}

/// A title texture a list of ours reads: let go of the way the host lets go of what its lists name.
struct Held(Option<ID3D12Resource>);

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(texture) = self.0.take() {
            crate::host::retire(texture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_map_gives_back_what_was_set() {
        let mut values = Values::new();
        let map = values.map();
        map.set_u32(c"a", 7);
        map.set_i32(c"b", -3);
        map.set_f32(c"c", 0.5);
        map.set_pointer(c"d", 0x1234_5678_9ABC_usize as *const c_void);
        map.set_u32(c"a", 8);
        assert_eq!(map.get_u32(c"a"), Some(8));
        assert_eq!(map.get_i32(c"b"), Some(-3));
        assert_eq!(map.get(map.layout.get_f32, c"c").map(|v| f32::from_bits(v as u32)), Some(0.5));
        assert_eq!(map.get(8, c"d"), Some(0x1234_5678_9ABC));
        assert_eq!(map.get_u32(c"none"), None);
    }

    #[test]
    fn the_model_works_at_even_sizes_within_the_picture() {
        assert_eq!(work_size([3440, 1440], 0.75), [2580, 1080]);
        assert_eq!(work_size([1921, 1081], 1.0), [1921, 1081]);
        assert_eq!(work_size([100, 100], 0.25), [64, 64]);
    }

    #[test]
    fn only_rx_7000_cards_are_supported() {
        assert!(supported(true));
        assert!(!supported(false));
    }

    #[test]
    fn hdr_needs_ten_bits() {
        assert!(picture(DXGI_FORMAT(28), true).is_none());
        assert!(picture(DXGI_FORMAT(24), true).is_some());
        assert!(picture(DXGI_FORMAT(28), false).is_some());
    }

    /// The whole way at a real card, with no title: a picture and still
    /// motion vectors in, the library between, the picture to show out.
    /// `NR_TEST_FRAME` is a raw R8G8B8A8 picture, `NR_TEST_SIZE` its size
    /// (`1920x1080`), `NR_TEST_OUT` a folder for the results.
    #[test]
    #[ignore = "requires a D3D12 adapter, the library beside the test and a picture"]
    fn a_picture_goes_through_the_model() {
        let host = crate::host::host().expect("a D3D12 device");
        let size: Vec<u32> = std::env::var("NR_TEST_SIZE").unwrap().split('x').map(|v| v.parse().unwrap()).collect();
        let size = [size[0], size[1]];
        let input = std::fs::read(std::env::var("NR_TEST_FRAME").unwrap()).unwrap();
        assert_eq!(input.len(), (size[0] * size[1] * 4) as usize);
        super::super::TAKEN.store(u64::from(super::super::FSR) << super::super::UPSCALER_SHIFT, Relaxed);
        assert!(super::super::on());
        let own = OwnList::new(&host.device).unwrap();
        // SAFETY: plain creation, and lists of ours waited for one by one.
        let fence: ID3D12Fence = unsafe { host.device.CreateFence(0, D3D12_FENCE_FLAG_NONE) }.unwrap();
        let mut sent = 0;
        let mut run = |record: &dyn Fn(&ID3D12GraphicsCommandList)| unsafe {
            own.allocator.Reset().unwrap();
            own.list.Reset(&own.allocator, None).unwrap();
            record(&own.list);
            own.list.Close().unwrap();
            sent += 1;
            host.run_own(&own.list, &fence, sent).unwrap();
            // (No event: waits until the fence is there.)
            fence.SetEventOnCompletion(sent, windows::Win32::Foundation::HANDLE::default()).unwrap();
        };
        let pitch = (size[0] * 4).next_multiple_of(256);
        let buffer = |kind, state| {
            let heap = D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() };
            let desc = D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                Width: u64::from(pitch * size[1]),
                Height: 1,
                DepthOrArraySize: 1,
                MipLevels: 1,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                ..Default::default()
            };
            let mut made: Option<ID3D12Resource> = None;
            // SAFETY: plain creation.
            unsafe { host.device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, state, None, &mut made) }.unwrap();
            let made = made.unwrap();
            let mut at = std::ptr::null_mut();
            // SAFETY: a buffer the processor sees; it stays mapped.
            unsafe { made.Map(0, None, Some(&mut at)) }.unwrap();
            (made, at.cast::<u8>())
        };
        let (upload, up) = buffer(D3D12_HEAP_TYPE_UPLOAD, D3D12_RESOURCE_STATE_GENERIC_READ);
        let (readback, down) = buffer(D3D12_HEAP_TYPE_READBACK, D3D12_RESOURCE_STATE_COPY_DEST);
        for y in 0..size[1] as usize {
            let row = size[0] as usize * 4;
            // SAFETY: inside the buffer.
            unsafe { std::ptr::copy_nonoverlapping(input[y * row..].as_ptr(), up.add(y * pitch as usize), row) };
        }
        let in_buffer = |b: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: a borrowed pointer the location never releases.
            pResource: unsafe { std::mem::transmute_copy(b) },
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: PROXY, Width: size[0], Height: size[1], Depth: 1, RowPitch: pitch },
                },
            },
        };
        let in_texture = |t: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            // SAFETY: as above.
            pResource: unsafe { std::mem::transmute_copy(t) },
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let shown = HostTexture::own(texture(&host.device, size, PROXY, COMMON).unwrap(), COMMON.0 as u32);
        // (A new texture's memory may hold anything: cleared by a copy of nothing but zeroes is not needed,
        // committed textures start at zero, which is no motion.)
        let render = [size[0] * 2 / 3, size[1] * 2 / 3];
        let vectors = texture(&host.device, render, DXGI_FORMAT_R16G16B16A16_FLOAT, READ).unwrap();
        run(&|list| unsafe { list.CopyTextureRegion(&in_texture(&shown.texture), 0, 0, 0, &in_buffer(&upload), None) });

        for scale in [1.0, 0.75, 0.5, 1.0] {
            ask(scale);
            let begun = std::time::Instant::now();
            let mut out = None;
            let mut early = 0;
            while out.is_none() {
                assert!(begun.elapsed().as_secs() < 30 && GAVE_UP.get().is_none(), "{}", status());
                crate::dlssfg::submit_for_test(&vectors, &vectors, render, false);
                out = present(host, &shown, size, PROXY);
                early += u32::from(out.is_none());
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let ready = begun.elapsed().as_millis();
            let mut times = Vec::new();
            let mut plain = 0;
            for _ in 0..200 {
                let at = std::time::Instant::now();
                crate::dlssfg::submit_for_test(&vectors, &vectors, render, false);
                match present(host, &shown, size, PROXY) {
                    Some(o) => out = Some(o),
                    None => plain += 1,
                }
                // The frame is done once the queue is.
                run(&|_| {});
                times.push(at.elapsed().as_secs_f64() * 1e3);
            }
            times.sort_by(f64::total_cmp);
            let out = out.unwrap();
            run(&|list| unsafe { list.CopyTextureRegion(&in_buffer(&readback), 0, 0, 0, &in_texture(&out.texture), None) });
            let mut answer = vec![0u8; input.len()];
            for y in 0..size[1] as usize {
                let row = size[0] as usize * 4;
                // SAFETY: inside the buffer.
                unsafe { std::ptr::copy_nonoverlapping(down.add(y * pitch as usize), answer[y * row..].as_mut_ptr(), row) };
            }
            let difference = input.iter().zip(&answer).map(|(a, b)| f64::from(a.abs_diff(*b))).sum::<f64>() / input.len() as f64;
            println!(
                "NR {}x{} at {scale}: {}; ready after {ready} ms ({early} plain frames), then {plain} plain of 200, frame p50 {:.2} p95 {:.2} ms, mean change {difference:.2}",
                size[0], size[1], status(), times[100], times[190]
            );
            if let Ok(dir) = std::env::var("NR_TEST_OUT") {
                std::fs::write(format!("{dir}/kxr_{}x{}_{}.raw", size[0], size[1], (scale * 100.0) as u32), &answer).unwrap();
            }
            assert_eq!(plain, 0);
            assert!(difference > 0.5 && difference < 60.0);
        }
        // Off: the title's own picture at once, and all of it let go.
        ask(0.0);
        assert!(present(host, &shown, size, PROXY).is_none());
        for _ in 0..200 {
            if held(&STATE).is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            present(host, &shown, size, PROXY);
        }
        assert!(held(&STATE).is_none());
        // SAFETY: a live device.
        unsafe { host.device.GetDeviceRemovedReason() }.expect("the device is still there");
    }
}
