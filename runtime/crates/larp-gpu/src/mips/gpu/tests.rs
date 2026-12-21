use super::*;
mod n6;

#[test]
fn n7_requires_headroom_and_caps_total_work() {
    assert_eq!(allowance(0, 20_000), 0);
    assert_eq!(allowance(1_999, 13_000), 0);
    assert_eq!(allowance(2_000, 20_000), 0);
    assert_eq!(allowance(25_000, 20_000), 0);
    assert_eq!(allowance(50_000, 101_000), 0);
    let budget = AtomicU64::new(allowance(2_500, 20_000));
    assert!(!reserve(&budget, LARGE - 1));
    assert!(!reserve(&budget, 4 * LARGE + 1));
    assert!(reserve(&budget, LARGE));
    assert!(reserve(&budget, 3 * LARGE));
    assert!(!reserve(&budget, LARGE));
    assert_eq!(budget.load(Relaxed), 0);
}
use larp_formats::texture::{Desc, Swizzle};
use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter3,
    IDXGIFactory4,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::Interface;

fn layout(mode: u32, bytes: u32) -> Layout {
    Layout::new(&Desc {
        dimension: Dimension::Tex2d,
        width: 1060,
        height: 548,
        depth: 1,
        mips: 10,
        element_bytes: bytes,
        block: 4,
        samples: 1,
        swizzle: Swizzle(mode),
    })
    .unwrap()
}

#[test]
fn rejects_unsupported_and_out_of_range() {
    let l = layout(9, 16);
    assert!(!supported(&layout(0, 16)));
    assert!(!supported(&layout(9, 4)));
    let mut cpu = l.clone();
    cpu.slices = 2;
    assert!(!supported(&cpu));
    let pitch = (l.mips[0].width * 16).next_multiple_of(256);
    let at = l.mips[0].offset;
    assert!(params(&l, 0, at, l.size - at, 0, pitch, MAX).is_some());
    assert!(params(&l, 0, at, l.size - at - 1, 0, pitch, MAX).is_none());
    assert!(params(&l, 0, at + 1, l.size - at, 0, pitch, MAX).is_none());
    assert!(params(&l, 0, at, l.size - at, 0, pitch, 100).is_none());
    assert!(params(&l, 0, at, l.size - at, 0, 1, MAX).is_none());
    assert!(params(&l, 0, at, l.size - at, 1, pitch, MAX).is_none());
}

fn resource(d: &ID3D12Device, size: u64, kind: D3D12_HEAP_TYPE) -> ID3D12Resource {
    let shared = kind == D3D12_HEAP_TYPE_CUSTOM;
    let readback = kind == D3D12_HEAP_TYPE_READBACK;
    let mut heap = D3D12_HEAP_PROPERTIES {
        Type: kind,
        ..Default::default()
    };
    if shared {
        heap.CPUPageProperty = D3D12_CPU_PAGE_PROPERTY_WRITE_BACK;
        heap.MemoryPoolPreference = D3D12_MEMORY_POOL_L0;
    }
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: size,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        Flags: if readback {
            D3D12_RESOURCE_FLAG_NONE
        } else {
            D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS
        },
        ..Default::default()
    };
    let mut object = None;
    // SAFETY: descriptors live through creation.
    unsafe {
        d.CreateCommittedResource(
            &heap,
            D3D12_HEAP_FLAG_NONE,
            &desc,
            if readback {
                D3D12_RESOURCE_STATE_COPY_DEST
            } else {
                D3D12_RESOURCE_STATE_COMMON
            },
            None,
            &mut object,
        )
        .unwrap();
    }
    object.unwrap()
}

#[test]
#[ignore = "requires a Windows hardware D3D12 adapter"]
fn hardware_detile_matches_cpu() {
    // SAFETY: D3D resources and command lists are live until fence completion.
    unsafe {
        let mut d: Option<ID3D12Device> = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut d).unwrap();
        let d = d.unwrap();
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let adapter: IDXGIAdapter3 = factory.EnumAdapterByLuid(d.GetAdapterLuid()).unwrap();
        let info = adapter.GetDesc1().unwrap();
        assert_eq!(info.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32, 0);
        eprintln!(
            "N5 parity on {}",
            String::from_utf16_lossy(&info.Description).trim_end_matches('\0')
        );
        let shader = Shader::new(&d).unwrap();
        let ty = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue = d
            .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: ty,
                ..Default::default()
            })
            .unwrap();
        let fence: ID3D12Fence = d.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        let src = resource(&d, MAX, D3D12_HEAP_TYPE_CUSTOM);
        let dst = resource(&d, MAX, D3D12_HEAP_TYPE_DEFAULT);
        let check = resource(&d, MAX, D3D12_HEAP_TYPE_READBACK);
        let mut mapped = std::ptr::null_mut();
        src.Map(0, None, Some(&mut mapped)).unwrap();
        let mut sequence = 0;
        let mut pieces = 0;
        let mut checked = 0;
        for mode in [1, 2, 5, 6, 9, 10] {
            for b in [8, 16] {
                let l = layout(mode, b);
                assert!(l.size <= MAX);
                let mut seed = 0x5f175c2du32 ^ mode ^ b;
                let data: Vec<u8> = (0..l.size)
                    .map(|_| {
                        seed ^= seed << 13;
                        seed ^= seed >> 17;
                        seed ^= seed << 5;
                        seed as u8
                    })
                    .collect();
                for partial in [false, true] {
                    let offset = if partial { l.mips[0].offset } else { 0 };
                    let len = l.size - offset;
                    std::ptr::copy_nonoverlapping(
                        data.as_ptr().add(offset as usize),
                        mapped.cast::<u8>(),
                        len as usize,
                    );
                    let mut parts = Vec::new();
                    let mut expected = Vec::new();
                    let mut total = 0u64;
                    for level in 0..if partial { 1 } else { l.desc.mips } {
                        let m = &l.mips[level as usize];
                        let pitch = (m.width * b).next_multiple_of(256);
                        let p = params(&l, level, offset, len, total, pitch, MAX)
                            .expect("supported layout");
                        let mut out = vec![0u8; (pitch * m.height) as usize];
                        let size = out.len();
                        l.detile(&data, level, 0, &mut out, pitch as usize, size)
                            .unwrap();
                        parts.push(p);
                        expected.push(out);
                        total = (total + size as u64).next_multiple_of(512);
                    }
                    assert!(total <= MAX);
                    let allocator: ID3D12CommandAllocator = d.CreateCommandAllocator(ty).unwrap();
                    let list: ID3D12GraphicsCommandList =
                        d.CreateCommandList(0, ty, &allocator, &shader.pso).unwrap();
                    shader.record(&list, &src, &dst, &parts);
                    list.CopyBufferRegion(&check, 0, &dst, 0, total);
                    list.Close().unwrap();
                    queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
                    sequence += 1;
                    queue.Signal(&fence, sequence).unwrap();
                    let event = CreateEventW(None, false, false, None).unwrap();
                    fence.SetEventOnCompletion(sequence, event).unwrap();
                    let waited = WaitForSingleObject(event, 10_000);
                    CloseHandle(event).unwrap();
                    assert_eq!(waited, WAIT_OBJECT_0);
                    d.GetDeviceRemovedReason().unwrap();
                    let mut result = std::ptr::null_mut();
                    check
                        .Map(
                            0,
                            Some(&D3D12_RANGE {
                                Begin: 0,
                                End: total as usize,
                            }),
                            Some(&mut result),
                        )
                        .unwrap();
                    let gpu = std::slice::from_raw_parts(result.cast::<u8>(), total as usize);
                    for (level, (p, cpu)) in parts.iter().zip(&expected).enumerate() {
                        for y in 0..p[1] {
                            let a = (y * p[6]) as usize;
                            let g = a + p[5] as usize;
                            let w = (p[0] * b) as usize;
                            assert!(
                                cpu[a..a + w] == gpu[g..g + w],
                                "mode={mode} bytes={b} mip={level} row={y} partial={partial}"
                            );
                            checked += w;
                        }
                        pieces += 1;
                    }
                    check.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
                }
            }
        }
        src.Unmap(0, None);
        eprintln!("N5: {pieces} pieces, {checked} bytes matched CPU across {sequence} batches");
    }
}
