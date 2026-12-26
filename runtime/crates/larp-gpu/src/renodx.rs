//! RenoDX colours on an HDR10 output (`LARP_RENODX=1`, off by default).
//!
//! The title makes a 3D table that takes scene colour to display colour
//! (`CS_BakeACESWithGamutCompressTonemapOnlyLUT_QuasiLogShaper`: linear
//! Rec.709 through a quasi-log shaper in, AP1 luminance out). After it has
//! made one, the same table is written again with RenoDX's curve and hue
//! handling, keeping the title's own hue and chroma as the guide. Nothing is
//! added to a frame: the title reads its table as before.
//!
//! What the program itself says is used, not guessed: its step from cell to
//! shaper, and the scale it multiplies nits by. When either cannot be read
//! the title's table stays as it made it.
//!
//! The way in is after Darner's pull request 1127 (GPL-3.0-or-later). The
//! curve and the hue handling are from RenoDX (`clshortfuse/renodx`,
//! `daniele.hlsl`, `reno_drt.hlsl`, `color/oklab.hlsl`):
//!
//! MIT License
//!
//! Copyright (c) 2025 Carlos Lopez Jr.
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.

use std::sync::{Mutex, OnceLock};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT;
use windows::core::Interface;

use crate::barriers::{
    ACCESS_COPY_SOURCE, LAYOUT_UNORDERED_ACCESS, WHOLE, around, record_textures,
    unordered_again,
};
use crate::host::{HostList, transition};

/// Logs once a run.
macro_rules! once {
    ($($arg:tt)*) => {{
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| tracing::warn!($($arg)*));
    }};
}

/// The program that makes the title's table for HDR output.
const BAKE: &[u8] = b"CS_BakeACESWithGamutCompressTonemapOnlyLUT_QuasiLogShaper";

/// The program's resources, as dwords into the table at root slot 1.
pub(crate) const SLOT: u8 = 1;
/// Its settings, a structured buffer.
pub(crate) const SETTINGS: u32 = 0;
/// Its output, the table.
pub(crate) const OUTPUT: u32 = 8;
/// Its constants: the step from one cell to the next comes first.
pub(crate) const CONSTANTS: u32 = 16;
/// Where in the settings the scale is that it multiplies nits by.
pub(crate) const SCALE_AT: u64 = 0x114;

/// Whether it was asked for (`LARP_RENODX=1`), read once.
pub fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_RENODX").is_ok_and(|v| v.trim() == "1") && crate::hdr::hdr_enabled())
}

/// Whether `container` is the program that makes the title's table. Looked
/// for only when it was asked for: nothing is searched otherwise.
pub(crate) fn makes_table(stage: &str, container: &[u8]) -> bool {
    stage == "compute" && enabled() && names_bake(container)
}

fn names_bake(container: &[u8]) -> bool {
    container.windows(BAKE.len()).any(|w| w == BAKE)
}

/// What the program's own numbers say about the table of `cells` a side:
/// the scale it multiplies nits by and its step. None when they make no
/// sense, and the table is then left alone.
pub(crate) fn numbers(cells: u32, scale: Option<f32>, step: Option<f32>) -> Option<[f32; 2]> {
    let scale = scale.filter(|s| s.is_finite() && (1e-6..=100.0).contains(s))?;
    let n = cells as f32;
    let step = step.filter(|s| cells > 1 && *s >= 0.99 / n && *s <= 1.01 / (n - 1.0))?;
    Some([scale, step])
}

const HLSL: &str = r#"
#define RS "RootConstants(num32BitConstants=8, b0), DescriptorTable(UAV(u0), SRV(t0))"
cbuffer Params : register(b0) {
    uint width; uint height; uint depth; float step_;
    float peak_nits; float paper_white; float scale; float unused;
};
RWTexture3D<float4> lut_out : register(u0);
Texture3D<float4> lut_title : register(t0);

static const float3 LUMA_709 = float3(0.2126, 0.7152, 0.0722);
static const float3x3 BT709_TO_AP1 = {
    0.6130974, 0.3395231, 0.0473795,
    0.0701937, 0.9163539, 0.0134524,
    0.0206156, 0.1095698, 0.8698146,
};
static const float3x3 AP1_TO_BT709 = {
     1.7050510, -0.6217920, -0.0832590,
    -0.1302564,  1.1408047, -0.0105483,
    -0.0240034, -0.1289690,  1.1529724,
};
static const float3x3 BT709_TO_LMS = {
    0.4122214708, 0.5363325363, 0.0514459929,
    0.2119034982, 0.6806995451, 0.1073969566,
    0.0883024619, 0.2817188376, 0.6299787005,
};
static const float3x3 LMS_TO_OKLAB = {
    0.2104542553,  0.7936177850, -0.0040720468,
    1.9779984951, -2.4285922050,  0.4505937099,
    0.0259040371,  0.7827717662, -0.8086757660,
};
static const float3x3 OKLAB_TO_LMS = {
    1.0,  0.3963377774,  0.2158037573,
    1.0, -0.1055613458, -0.0638541728,
    1.0, -0.0894841775, -1.2914855480,
};
static const float3x3 LMS_TO_BT709 = {
     4.0767416621, -3.3077115913,  0.2309699292,
    -1.2684380046,  2.6097574011, -0.3413193965,
    -0.0041960863, -0.7034186147,  1.7076147010,
};

float3 cube_root(float3 v) {
    float3 s = float3(v.x < 0.0 ? -1.0 : 1.0, v.y < 0.0 ? -1.0 : 1.0, v.z < 0.0 ? -1.0 : 1.0);
    return s * pow(abs(v), 1.0 / 3.0);
}
float3 to_oklab(float3 c) { return mul(LMS_TO_OKLAB, cube_root(mul(BT709_TO_LMS, c))); }
float3 from_oklab(float3 lab) {
    float3 lms = mul(OKLAB_TO_LMS, lab);
    return mul(LMS_TO_BT709, lms * lms * lms);
}

// RenoDX, daniele.hlsl: the output is 1 at paper white.
float daniele(float x, float n, float g, float c, float c_d, float t_1) {
    if (x <= 0.0) return 0.0;
    float m_0 = max(n / 100.0, 1.05);
    float m_1 = 0.5 * (m_0 + sqrt(m_0 * (m_0 + 4.0 * t_1)));
    float r_hit = 128.0 + 128.0 * (log(m_0) / log(100.0));
    float u = pow((r_hit / m_1) / ((r_hit / m_1) + 1.0), g);
    float m = m_1 / max(u, 1e-6);
    float c_t = c_d / 100.0;
    float g_ip = 0.5 * (c_t + sqrt(c_t * (c_t + 4.0 * t_1)));
    float p = clamp(pow(max(g_ip / m, 1e-7), 1.0 / g), 1e-6, 0.9999);
    float g_ipp2 = -m_1 * p / (p - 1.0);
    float w_2 = c / max(g_ipp2, 1e-6);
    float s_2 = w_2 * m_1;
    float u_2 = pow((r_hit / m_1) / ((r_hit / m_1) + w_2), g);
    float m_2 = m_1 / max(u_2, 1e-6);
    float ts = pow(x / (x + s_2), g) * m_2;
    return clamp((ts * ts) / max(ts + t_1, 1e-6), 0.0, m_0);
}

[RootSignature(RS)]
[numthreads(8, 8, 4)]
void main(uint3 at : SV_DispatchThreadID) {
    if (at.x >= width || at.y >= height || at.z >= depth) return;
    // The title's shaper, backwards: a cell's scene colour.
    float3 c = max(0.0, 0.18 * exp2(14.0 * (float3(at) * step_ - 0.4183773)) - 0.00310498);

    float y = dot(c, LUMA_709);
    float peak = max(peak_nits / max(paper_white, 1.0), 1.05);
    float y_new = daniele(y, peak * 100.0, 1.15, 0.18, 10.0, 0.015);
    float3 mapped = y > 1e-6 ? c * (y_new / y) : float3(0.0, 0.0, 0.0);

    // RenoDX, reno_drt.hlsl: the scene's hue at the mapped chroma.
    float3 lab = to_oklab(mapped);
    float3 scene = to_oklab(c);
    float before = length(lab.yz);
    lab.yz = lerp(lab.yz, scene.yz, 0.85);
    float after = length(lab.yz);
    if (after > 1e-6) lab.yz *= before / after;

    // The title's own hue and chroma where its table has a colour.
    float3 title = max(0.0, lut_title.Load(int4(at, 0)).rgb / scale);
    float3 title_lab = to_oklab(mul(AP1_TO_BT709, title));
    if (title_lab.x > 1e-6) lab.yz = title_lab.yz * (lab.x / title_lab.x);

    float3 ap1 = max(0.0, mul(BT709_TO_AP1, from_oklab(lab)));
    float most = max(ap1.r, max(ap1.g, ap1.b));
    if (most > peak) ap1 *= peak / most;
    lut_out[at] = float4(ap1 * paper_white * scale, 1.0);
}
"#;

struct Pass {
    root: ID3D12RootSignature,
    pso: ID3D12PipelineState,
}

/// What one table of the title's needs: a copy of what it made (in the
/// common state between lists) and the two views.
#[derive(Clone)]
struct Kept {
    table: ID3D12Resource,
    format: DXGI_FORMAT,
    copy: ID3D12Resource,
    views: ID3D12DescriptorHeap,
}

fn pass(device: &ID3D12Device) -> windows::core::Result<Pass> {
    let code = crate::host::compile(HLSL, windows::core::s!("main"), windows::core::s!("cs_5_1"))?;
    // SAFETY: compiled code that holds the root signature; both live through the calls.
    unsafe {
        let root: ID3D12RootSignature = device.CreateRootSignature(0, &code)?;
        let desc = D3D12_COMPUTE_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(&root),
            CS: D3D12_SHADER_BYTECODE { pShaderBytecode: code.as_ptr().cast(), BytecodeLength: code.len() },
            ..Default::default()
        };
        let pso = device.CreateComputePipelineState(&desc)?;
        Ok(Pass { root, pso })
    }
}

fn kept(device: &ID3D12Device, table: &ID3D12Resource, format: DXGI_FORMAT) -> windows::core::Result<Kept> {
    // SAFETY: a live device and texture; the descriptions live through the calls.
    unsafe {
        let mut desc = table.GetDesc();
        desc.Alignment = 0;
        desc.Layout = D3D12_TEXTURE_LAYOUT_UNKNOWN;
        desc.Flags = D3D12_RESOURCE_FLAG_NONE;
        let mut copy: Option<ID3D12Resource> = None;
        device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
            D3D12_HEAP_FLAG_NONE,
            &desc,
            D3D12_RESOURCE_STATE_COMMON,
            None,
            &mut copy,
        )?;
        let copy = copy.ok_or_else(|| windows::core::Error::from(windows::Win32::Foundation::E_POINTER))?;
        let views: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            NumDescriptors: 2,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            ..Default::default()
        })?;
        let first = views.GetCPUDescriptorHandleForHeapStart();
        let step = device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let written = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE3D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                Texture3D: D3D12_TEX3D_UAV { MipSlice: 0, FirstWSlice: 0, WSize: u32::MAX },
            },
        };
        device.CreateUnorderedAccessView(table, None::<&ID3D12Resource>, Some(&written), first);
        let read = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE3D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture3D: D3D12_TEX3D_SRV { MostDetailedMip: 0, MipLevels: 1, ..Default::default() },
            },
        };
        device.CreateShaderResourceView(&copy, Some(&read), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: first.ptr + step });
        Ok(Kept { table: table.clone(), format, copy, views })
    }
}

/// Records the title's table copied aside and written again. The table is
/// in the unordered access layout before and after.
fn record(list: &ID3D12GraphicsCommandList, pass: &Pass, kept: &Kept, light: [f32; 2], [scale, step]: [f32; 2]) {
    // SAFETY: an open list; the resources are live and the caller keeps them for the list.
    unsafe {
        let desc = kept.table.GetDesc();
        let size = [desc.Width as u32, desc.Height, u32::from(desc.DepthOrArraySize)];
        let [there, back] = around(&kept.table, WHOLE, LAYOUT_UNORDERED_ACCESS, ACCESS_COPY_SOURCE);
        list.ResourceBarrier(&[transition(&kept.copy, D3D12_RESOURCE_STATE_COMMON, D3D12_RESOURCE_STATE_COPY_DEST)]);
        record_textures(list, &[there]);
        list.CopyResource(&kept.copy, &kept.table);
        record_textures(list, &[back]);
        list.ResourceBarrier(&[transition(
            &kept.copy,
            D3D12_RESOURCE_STATE_COPY_DEST,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
        )]);
        let words = [
            size[0],
            size[1],
            size[2],
            step.to_bits(),
            light[0].to_bits(),
            light[1].to_bits(),
            scale.to_bits(),
            0,
        ];
        list.SetDescriptorHeaps(&[Some(kept.views.clone())]);
        list.SetComputeRootSignature(&pass.root);
        list.SetPipelineState(&pass.pso);
        list.SetComputeRoot32BitConstants(0, words.len() as u32, words.as_ptr().cast(), 0);
        list.SetComputeRootDescriptorTable(1, kept.views.GetGPUDescriptorHandleForHeapStart());
        list.Dispatch(size[0].div_ceil(8), size[1].div_ceil(8), size[2].div_ceil(4));
        record_textures(list, &[unordered_again(&kept.table)]);
        list.ResourceBarrier(&[transition(
            &kept.copy,
            D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE,
            D3D12_RESOURCE_STATE_COMMON,
        )]);
    }
}

/// After the title's program made `table` (viewed as `format`) in `list`:
/// the same table with RenoDX's colours. `scale` and `step`: what the
/// program read. True when the list's heaps, compute root and pipeline are
/// no longer the title's.
pub(crate) fn after_table(
    list: &HostList,
    table: &ID3D12Resource,
    format: DXGI_FORMAT,
    scale: Option<f32>,
    step: Option<f32>,
) -> bool {
    if !crate::hdr::hdr_active() {
        once!("RenoDX: the output is not HDR10, the game's own colours stay");
        return false;
    }
    // SAFETY: a live texture.
    let desc = unsafe { table.GetDesc() };
    if desc.Dimension != D3D12_RESOURCE_DIMENSION_TEXTURE3D {
        once!("RenoDX: the colour table is not a 3D texture, the game's own colours stay");
        return false;
    }
    let Some(numbers) = numbers(desc.Width as u32, scale, step) else {
        once!(?scale, ?step, cells = desc.Width, "RenoDX: the program's numbers make no sense, the game's own colours stay");
        return false;
    };
    let Some(device) = crate::host::host().map(|h| &h.device) else { return false };
    static PASS: OnceLock<Option<Pass>> = OnceLock::new();
    let made = PASS.get_or_init(|| {
        pass(device).inspect_err(|e| tracing::warn!(error = %e, "RenoDX: no pass, the game's own colours stay")).ok()
    });
    let Some(pass) = made else { return false };
    let mine = {
        static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
        let mut held = KEPT.lock().unwrap_or_else(|e| e.into_inner());
        match &*held {
            Some(k) if k.table.as_raw() == table.as_raw() && k.format == format => k.clone(),
            _ => match kept(device, table, format) {
                Ok(k) => held.insert(k).clone(),
                Err(e) => {
                    once!(error = %e, "RenoDX: no copy of the colour table, the game's own colours stay");
                    return false;
                }
            },
        }
    };
    list.keep(&mine.table);
    list.keep(&mine.copy);
    list.keep(&mine.views);
    let light = [crate::hdr::display_info().map_or(1000.0, |i| i[1]), crate::hdr::paper_white()];
    once!(
        cells = ?[desc.Width, u64::from(desc.Height), u64::from(desc.DepthOrArraySize)],
        format = format.0,
        scale = numbers[0],
        step = numbers[1],
        peak_nits = light[0],
        paper_white = light[1],
        "RenoDX: colours in use"
    );
    record(&list.list, pass, &mine, light, numbers);
    true
}

#[cfg(test)]
#[path = "renodx/tests.rs"]
mod tests;
