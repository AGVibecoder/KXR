//! N5: streamed BC blocks only. Storage writes into cacheable, mapped
//! system memory. A compute dispatch replaces the CPU detile pass and
//! produces the same linear footprints for the existing CopyTextureRegion.
use crate::{host, hostmem::Pool};
use larp_formats::texture::{Dimension, Layout};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use windows::Win32::Graphics::Direct3D12::*;
use windows::core::s;

const WORDS: usize = 13;
const MIN: u64 = 128 << 10;
const MAX: u64 = 8 << 20;
const SIZES: [(u64, usize); 4] = [(256 << 10, 16), (1 << 20, 8), (4 << 20, 4), (MAX, 2)];
static POOL: OnceLock<PoolState> = OnceLock::new();
static LAUNCHED: AtomicU64 = AtomicU64::new(0);
static IDLE_US: AtomicU64 = AtomicU64::new(0);
static BUDGET: AtomicU64 = AtomicU64::new(0);
const LARGE: u64 = 512 << 10;

// N7 counts intervals for which both game queues drained. This is a
// scheduling hint, never a lifetime signal. Fences still own all resources.
pub(crate) fn idle(us: u64) {
    if POOL.get().is_some_and(|p| p.adaptive) {
        IDLE_US.fetch_add(us, Relaxed);
    }
}

fn allowance(idle: u64, frame: u64) -> u64 {
    if (1_000..=100_000).contains(&frame) && idle >= 2_000 && idle <= frame && idle * 8 >= frame {
        2 << 20
    } else {
        0
    }
}

pub(crate) fn presented(frame_us: u64) {
    if POOL.get().is_some_and(|p| p.adaptive) {
        BUDGET.store(allowance(IDLE_US.swap(0, Relaxed), frame_us), Relaxed);
    }
}

fn reserve(remaining: &AtomicU64, len: u64) -> bool {
    len >= LARGE && remaining.fetch_update(Relaxed, Relaxed, |n| n.checked_sub(len)).is_ok()
}

struct Shader {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}
impl Shader {
    fn new(device: &ID3D12Device) -> windows::core::Result<Self> {
        Self::from_source(device, include_str!("detile.hlsl"))
    }

    fn from_source(device: &ID3D12Device, source: &str) -> windows::core::Result<Self> {
        let root = host::root_signature_from_params(
            device,
            &[
                host::root_param_constants(0, WORDS as u32),
                host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_SRV, 0),
                host::root_param_descriptor(D3D12_ROOT_PARAMETER_TYPE_UAV, 0),
            ],
        )?;
        let code = host::compile(source, s!("main"), s!("cs_5_1"))?;
        // SAFETY: the root signature and bytecode outlive pipeline creation.
        let pso = unsafe {
            device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&root),
                CS: D3D12_SHADER_BYTECODE {
                    pShaderBytecode: code.as_ptr().cast(),
                    BytecodeLength: code.len(),
                },
                ..Default::default()
            })?
        };
        Ok(Self { root, pso })
    }

    fn record(
        &self,
        list: &ID3D12GraphicsCommandList,
        input: &ID3D12Resource,
        output: &ID3D12Resource,
        parts: &[[u32; WORDS]],
    ) {
        // SAFETY: exclusive buffers start in COMMON. Their last queue
        // submission finished before reuse. Per-mip destination ranges
        // are disjoint, and the final transition orders all UAV writes.
        unsafe {
            list.ResourceBarrier(&[
                host::transition(
                    input,
                    D3D12_RESOURCE_STATE_COMMON,
                    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                ),
                host::transition(
                    output,
                    D3D12_RESOURCE_STATE_COMMON,
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                ),
            ]);
            list.SetComputeRootSignature(&self.root);
            list.SetPipelineState(&self.pso);
            list.SetComputeRootShaderResourceView(1, input.GetGPUVirtualAddress());
            list.SetComputeRootUnorderedAccessView(2, output.GetGPUVirtualAddress());
            for words in parts {
                list.SetComputeRoot32BitConstants(0, WORDS as u32, words.as_ptr().cast(), 0);
                list.Dispatch(words[0].div_ceil(8), words[1].div_ceil(8), 1);
            }
            list.ResourceBarrier(&[
                host::transition(
                    input,
                    D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
                    D3D12_RESOURCE_STATE_COMMON,
                ),
                host::transition(
                    output,
                    D3D12_RESOURCE_STATE_UNORDERED_ACCESS,
                    D3D12_RESOURCE_STATE_COPY_SOURCE,
                ),
            ]);
        }
    }
}

struct Slot {
    src: ID3D12Resource,
    mapped: usize,
    dst: ID3D12Resource,
    size: u64,
}
struct PoolState {
    adaptive: bool,
    shader: Shader,
    idle: Mutex<Vec<Slot>>,
}

/// No allocations on the D3D device while holding the mip registry's lock.
pub(crate) fn init(h: &host::Host) {
    let adaptive = match std::env::var("KXR37_GPU_DETILE").as_deref() {
        Ok("adaptive") => true,
        Ok(s) if s.trim() == "1" => false,
        _ => return,
    };
    let Ok(shader) = Shader::new(&h.device) else {
        eprintln!("N5: shader unavailable, CPU texture fallback");
        return;
    };
    let mut idle = Vec::new();
    for (size, count) in SIZES {
        if adaptive && size != 1 << 20 && size != 4 << 20 {
            continue;
        }
        for _ in 0..count {
            let Some((src, data)) = h.shared_buffer(Pool::Upload, size) else {
                break;
            };
            if data.is_null() {
                break;
            }
            let Some(dst) = h.uav_buffer(Pool::Upload, size) else {
                break;
            };
            idle.push(Slot {
                src,
                mapped: data as usize,
                dst,
                size,
            });
        }
    }
    let bytes: u64 = idle.iter().map(|s| s.size).sum();
    eprintln!(
        "{}: {} texture slots, {} KiB per memory pool",
        if adaptive { "N7" } else { "N5" },
        idle.len(),
        bytes / 1024
    );
    if !idle.is_empty() {
        let _ = POOL.set(PoolState {
            adaptive,
            shader,
            idle: Mutex::new(idle),
        });
    }
}

pub(super) struct Lease(Option<Slot>);
impl Lease {
    pub(super) fn at(&self) -> *mut u8 {
        self.0.as_ref().unwrap().mapped as *mut u8
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        if let (Some(pool), Some(slot)) = (POOL.get(), self.0.take()) {
            pool.idle
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(slot);
        }
    }
}

fn supported(l: &Layout) -> bool {
    l.desc.dimension == Dimension::Tex2d
        && l.desc.samples == 1
        && l.desc.block == 4
        && matches!(l.desc.element_bytes, 8 | 16)
        && l.slices == 1
        && !l.thick
        && matches!(l.desc.swizzle.0, 1 | 2 | 5 | 6 | 9 | 10)
        && l.addressable()
}

pub(super) fn take(layout: &Layout, len: u64) -> Option<Arc<Lease>> {
    let pool = POOL.get()?;
    if pool.adaptive && (len < LARGE || len > BUDGET.load(Relaxed)) {
        return None;
    }
    if !(MIN..=MAX).contains(&len) || !supported(layout) {
        return None;
    }
    let mut idle = pool.idle.try_lock().ok()?;
    let i = idle
        .iter()
        .enumerate()
        .filter(|(_, s)| s.size >= len)
        .min_by_key(|(_, s)| s.size)?
        .0;
    Some(Arc::new(Lease(Some(idle.swap_remove(i)))))
}

fn params(
    l: &Layout,
    level: u32,
    offset: u64,
    len: u64,
    dst: u64,
    pitch: u32,
    limit: u64,
) -> Option<[u32; WORDS]> {
    if !supported(l) || len > MAX || limit > MAX {
        return None;
    }
    let m = l.mips.get(level as usize)?;
    let (a, b) = super::place(l, level, 0);
    let src = a.checked_sub(offset)?;
    let end = b.checked_sub(offset)?;
    let bytes = l.desc.element_bytes;
    let (x, y) = m.tail.map_or((0, 0), |t| (t.x, t.y));
    let [bw, bh, _] = l.block;
    let right = x.checked_add(m.width)?;
    let bottom = y.checked_add(m.height)?;
    let row = m.width.checked_mul(bytes)?;
    if src % bytes as u64 != 0
        || end > len
        || m.width == 0
        || m.height == 0
        || pitch < row
        || dst % bytes as u64 != 0
        || dst
            .checked_add(u64::from(m.height - 1) * u64::from(pitch))?
            .checked_add(row as u64)?
            > limit
        || m.width.div_ceil(8) > 65535
        || m.height.div_ceil(8) > 65535
    {
        return None;
    }
    if m.tail.is_some() {
        if right > bw || bottom > bh {
            return None;
        }
    } else if right > m.pitch || bottom > m.rows || m.pitch % bw != 0 || m.rows % bh != 0 {
        return None;
    }
    Some([
        m.width,
        m.height,
        m.pitch,
        bytes,
        src as u32,
        dst as u32,
        pitch,
        u32::from(matches!(l.desc.swizzle.0, 2 | 6 | 10)),
        bw.ilog2(),
        bh.ilog2(),
        l.alignment.ilog2(),
        x,
        y,
    ])
}

pub(crate) struct Dispatch {
    lease: Arc<Lease>,
    parts: Vec<[u32; WORDS]>,
}
impl Dispatch {
    pub(super) fn plan(
        lease: &Arc<Lease>,
        l: &Layout,
        offset: u64,
        len: u64,
        parts: impl Iterator<Item = (u32, u32, D3D12_PLACED_SUBRESOURCE_FOOTPRINT, u32, u64)>,
    ) -> Option<Self> {
        let size = lease.0.as_ref()?.size;
        if len > size {
            return None;
        }
        let parts = parts
            .map(|(level, slice, f, rows, row_bytes)| {
                let p = params(l, level, offset, len, f.Offset, f.Footprint.RowPitch, size)?;
                (slice == 0
                    && f.Footprint.Depth == 1
                    && rows == p[1]
                    && row_bytes == u64::from(p[0]) * u64::from(p[3]))
                .then_some(p)
            })
            .collect::<Option<Vec<_>>>()?;
        if parts.is_empty() {
            return None;
        }
        // Storage can finish in a later frame. Recheck before committing
        // to the GPU path. Failure leaves the mapped source CPU-readable.
        if POOL.get()?.adaptive && !reserve(&BUDGET, len) {
            return None;
        }
        Some(Self {
            lease: lease.clone(),
            parts,
        })
    }
    pub(super) fn output(&self) -> ID3D12Resource {
        self.lease.0.as_ref().unwrap().dst.clone()
    }
    pub(crate) fn record(&self, list: &ID3D12GraphicsCommandList) {
        let s = self.lease.0.as_ref().unwrap();
        POOL.get()
            .unwrap()
            .shader
            .record(list, &s.src, &s.dst, &self.parts);
        // Keep the entire pair unavailable to storage workers until the
        // submission fence covers both compute and its texture copies.
        host::retire(self.lease.clone());
        let n = LAUNCHED.fetch_add(1, Relaxed) + 1;
        if n.is_power_of_two() {
            let mode = if POOL.get().unwrap().adaptive { "N7" } else { "N5" };
            eprintln!("{mode}: {n} GPU texture batches recorded");
        }
    }
}

#[cfg(test)]
mod tests;
