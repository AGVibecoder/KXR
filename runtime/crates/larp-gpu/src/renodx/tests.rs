use super::*;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_0;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_SAMPLE_DESC};

#[test]
fn only_the_hdr_table_program_is_named() {
    assert!(names_bake(b"..CS_BakeACESWithGamutCompressTonemapOnlyLUT_QuasiLogShaper_f65c9ea6_Wrapped.."));
    for other in [
        &b"CS_BakeACESWithGamutCompressLUT_QuasiLogShaper_f65c9ea6_Wrapped"[..],
        b"CS_BakeCESTonemapOnlyLUT_QuasiLogShaper_f65c9ea6_Wrapped",
        b"",
    ] {
        assert!(!names_bake(other));
    }
}

#[test]
fn off_without_being_asked() {
    if std::env::var_os("LARP_RENODX").is_none() {
        assert!(!enabled());
        assert!(!makes_table("compute", BAKE));
    }
}

#[test]
fn numbers_that_make_no_sense_leave_the_table_alone() {
    let step = Some(1.0 / 32.0);
    assert_eq!(numbers(33, Some(1.0), step), Some([1.0, 1.0 / 32.0]));
    assert!(numbers(33, Some(1.0e-4), step).is_some());
    for scale in [None, Some(0.0), Some(-1.0), Some(f32::NAN), Some(f32::INFINITY), Some(1.0e9)] {
        assert_eq!(numbers(33, scale, step), None, "{scale:?}");
    }
    for bad in [None, Some(0.0), Some(1.0), Some(f32::NAN), Some(1.0 / 64.0)] {
        assert_eq!(numbers(33, Some(1.0), bad), None, "{bad:?}");
    }
    assert_eq!(numbers(0, Some(1.0), step), None);
    assert_eq!(numbers(1, Some(1.0), step), None);
}

const N: u32 = 33;

fn scene(i: u32) -> f32 {
    (0.18 * (14.0 * (i as f32 / (N - 1) as f32 - 0.4183773)).exp2() - 0.00310498).max(0.0)
}

fn mul(m: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    m.map(|r| r[0] * v[0] + r[1] * v[1] + r[2] * v[2])
}

const BT709_TO_AP1: [[f32; 3]; 3] =
    [[0.6130974, 0.3395231, 0.0473795], [0.0701937, 0.9163539, 0.0134524], [0.0206156, 0.1095698, 0.8698146]];

/// A buffer of `bytes` in memory the CPU reaches.
fn buffer(device: &ID3D12Device, bytes: u64, kind: D3D12_HEAP_TYPE) -> ID3D12Resource {
    let state = if kind == D3D12_HEAP_TYPE_UPLOAD { D3D12_RESOURCE_STATE_GENERIC_READ } else { D3D12_RESOURCE_STATE_COPY_DEST };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
        Width: bytes,
        Height: 1,
        DepthOrArraySize: 1,
        MipLevels: 1,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
        ..Default::default()
    };
    let mut out = None;
    // SAFETY: a plain buffer.
    unsafe {
        device
            .CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES { Type: kind, ..Default::default() },
                D3D12_HEAP_FLAG_NONE,
                &desc,
                state,
                None,
                &mut out,
            )
            .unwrap();
    }
    out.unwrap()
}

/// Runs the pass on the card over a table such as the title makes (a plain
/// curve in AP1 nits, times `scale`) and gives back every cell in nits.
fn run(scale: f32, light: [f32; 2], times: usize) -> Vec<[f32; 3]> {
    let mut device: Option<ID3D12Device> = None;
    // SAFETY: plain device work on objects of this test's own; the maps cover the buffers.
    unsafe {
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut device).unwrap();
        let device = device.unwrap();
        let desc = D3D12_RESOURCE_DESC {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE3D,
            Width: u64::from(N),
            Height: N,
            DepthOrArraySize: N as u16,
            MipLevels: 1,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Flags: D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
            ..Default::default()
        };
        let mut table: Option<ID3D12Resource> = None;
        device
            .CreateCommittedResource(
                &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() },
                D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_RESOURCE_STATE_COPY_DEST,
                None,
                &mut table,
            )
            .unwrap();
        let table = table.unwrap();
        let mut foot = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
        let mut total = 0;
        device.GetCopyableFootprints(&desc, 0, 1, 0, Some(&mut foot), None, None, Some(&mut total));
        let pitch = foot.Footprint.RowPitch as usize;
        let cell = |x: u32, y: u32, z: u32| (z * N + y) as usize * pitch + x as usize * 16;

        let up = buffer(&device, total, D3D12_HEAP_TYPE_UPLOAD);
        let mut at = std::ptr::null_mut();
        up.Map(0, None, Some(&mut at)).unwrap();
        for z in 0..N {
            for y in 0..N {
                for x in 0..N {
                    let c = [scene(x), scene(y), scene(z)].map(|c| 100.0 * c / (1.0 + c));
                    let c = mul(BT709_TO_AP1, c).map(|c| c * scale);
                    at.cast::<u8>().add(cell(x, y, z)).cast::<[f32; 4]>().write_unaligned([c[0], c[1], c[2], 1.0]);
                }
            }
        }
        up.Unmap(0, None);
        let down = buffer(&device, total, D3D12_HEAP_TYPE_READBACK);

        let queue: ID3D12CommandQueue = device
            .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC { Type: D3D12_COMMAND_LIST_TYPE_DIRECT, ..Default::default() })
            .unwrap();
        let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT).unwrap();
        let list: ID3D12GraphicsCommandList =
            device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None).unwrap();
        let whole = |resource: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(resource),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        let laid = |resource: &ID3D12Resource| D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(resource),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { PlacedFootprint: foot },
        };
        list.CopyTextureRegion(&whole(&table), 0, 0, 0, &laid(&up), None);
        list.ResourceBarrier(&[transition(&table, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_UNORDERED_ACCESS)]);
        let pass = pass(&device).expect("the pass compiles");
        let kept = kept(&device, &table, DXGI_FORMAT_R32G32B32A32_FLOAT).unwrap();
        let numbers = numbers(N, Some(scale), Some(1.0 / (N - 1) as f32)).unwrap();
        for _ in 0..times {
            record(&list, &pass, &kept, light, numbers);
        }
        list.ResourceBarrier(&[transition(&table, D3D12_RESOURCE_STATE_UNORDERED_ACCESS, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        list.CopyTextureRegion(&laid(&down), 0, 0, 0, &whole(&table), None);
        list.Close().expect("every command is valid");
        queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        queue.Signal(&fence, 1).unwrap();
        let began = std::time::Instant::now();
        while fence.GetCompletedValue() < 1 {
            assert!(began.elapsed().as_secs() < 20, "the card did not finish");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        device.GetDeviceRemovedReason().expect("the card is well");
        let mut at = std::ptr::null_mut();
        down.Map(0, None, Some(&mut at)).unwrap();
        let mut out = Vec::new();
        for z in 0..N {
            for y in 0..N {
                for x in 0..N {
                    let c = at.cast::<u8>().add(cell(x, y, z)).cast::<[f32; 4]>().read_unaligned();
                    out.push([c[0] / scale, c[1] / scale, c[2] / scale]);
                }
            }
        }
        out
    }
}

fn grey(cells: &[[f32; 3]], i: u32) -> [f32; 3] {
    cells[((i * N + i) * N + i) as usize]
}

#[test]
fn the_card_writes_a_sound_table() {
    let (peak, white) = (1000.0, 200.0);
    let cells = run(1.0, [peak, white], 1);
    for c in &cells {
        assert!(c.iter().all(|v| v.is_finite() && *v >= 0.0 && *v <= peak * 1.001), "{c:?}");
    }
    // Greys stay grey, get only brighter, go from black to near the peak.
    let mut last = -1.0;
    for i in 0..N {
        let g = grey(&cells, i);
        let (low, high) = (g[0].min(g[1]).min(g[2]), g[0].max(g[1]).max(g[2]));
        assert!(high - low <= 0.01 * high + 0.01, "grey {i}: {g:?}");
        assert!(g[1] >= last, "grey {i} is darker than the one before");
        last = g[1];
    }
    assert!(grey(&cells, 0)[1] < 0.05);
    assert!(last > 0.8 * peak, "the brightest is {last} nits");
    // Middle grey (0.18) is a tenth of paper white.
    let (below, above) = ((0..N).filter(|&i| scene(i) <= 0.18).max().unwrap(), (0..N).find(|&i| scene(i) > 0.18).unwrap());
    assert!(grey(&cells, below)[1] <= 0.1 * white * 1.02 && grey(&cells, above)[1] >= 0.1 * white * 0.98);
    // A red stays a red.
    let red = cells[20];
    assert!(red[0] > 3.0 * red[1] && red[0] > 3.0 * red[2], "{red:?}");
}

#[test]
fn the_title_scale_is_kept_and_lights_are_followed() {
    let plain = run(1.0, [1000.0, 200.0], 1);
    let scaled = run(1.0e-4, [1000.0, 200.0], 1);
    for (a, b) in plain.iter().zip(&scaled) {
        for (a, b) in a.iter().zip(b) {
            assert!((a - b).abs() <= 0.002 * a.max(1.0), "{a} nits is {b} with another scale");
        }
    }
    let dim = run(1.0, [400.0, 200.0], 1);
    assert!(grey(&dim, N - 1)[1] <= 400.4);
    assert!(grey(&plain, N - 1)[1] > grey(&dim, N - 1)[1]);
}

#[test]
fn a_table_made_again_in_one_list_is_still_sound() {
    let once = run(1.0, [1000.0, 200.0], 1);
    let again = run(1.0, [1000.0, 200.0], 3);
    for i in 0..N {
        let (a, b) = (grey(&once, i)[1], grey(&again, i)[1]);
        assert!((a - b).abs() <= 0.01 * a + 0.01, "grey {i}: {a} then {b}");
    }
}
