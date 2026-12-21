//! Offline only. Inputs must pass the normal zlib decoder before dispatch.
use super::*;
use std::io::{Read, Seek, SeekFrom};
use std::time::Instant;

const STRIDE: usize = 131088;
const COUNT: usize = 128;

fn decode(z: &mut zlib_rs::Inflate, src: &[u8], dst: &mut [u8]) {
    z.reset(true);
    let status = z
        .decompress(src, dst, zlib_rs::InflateFlush::NoFlush)
        .unwrap();
    assert!(matches!(status, zlib_rs::Status::StreamEnd));
    assert_eq!(z.total_in() as usize, src.len());
    assert_eq!(z.total_out() as usize, dst.len());
}

#[test]
#[ignore = "local N6 index and hardware D3D12 device required"]
fn n6_hardware() {
    let path = std::path::PathBuf::from(std::env::var_os("KXR_N6_GAME_DIR").unwrap());
    let index = std::fs::read_to_string(std::env::var_os("KXR_N6_INDEX").unwrap()).unwrap();
    let mut inputs = vec![];
    let mut outputs = vec![];
    let mut z = zlib_rs::Inflate::new(true, 15);
    assert_eq!(index.lines().count(), COUNT);
    for line in index.lines() {
        let fields: Vec<_> = line.split(',').collect();
        let name = fields[0];
        assert!(matches!(name, "levels" | "textures" | "packs" | "data"));
        let len = fields[2].parse::<usize>().unwrap();
        let size = fields[3].parse::<usize>().unwrap();
        assert!((8..=131072).contains(&len) && (32768..=131072).contains(&size));
        let mut file = std::fs::File::open(path.join(format!("{name}.rpf"))).unwrap();
        file.seek(SeekFrom::Start(fields[1].parse().unwrap()))
            .unwrap();
        let mut input = vec![0; len];
        file.read_exact(&mut input).unwrap();
        let mut output = vec![0; size];
        decode(&mut z, &input, &mut output);
        inputs.push(input);
        outputs.push(output);
    }
    // SAFETY: Buffers are fixed-size independent lanes. Each input and
    // output is bounded above. All GPU work completes before Map or reuse.
    unsafe {
        let mut d: Option<ID3D12Device> = None;
        D3D12CreateDevice(None, D3D_FEATURE_LEVEL_12_0, &mut d).unwrap();
        let d = d.unwrap();
        let factory: IDXGIFactory4 = CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).unwrap();
        let adapter: IDXGIAdapter3 = factory.EnumAdapterByLuid(d.GetAdapterLuid()).unwrap();
        let info = adapter.GetDesc1().unwrap();
        assert_eq!(info.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32, 0);
        eprintln!(
            "N6 {}",
            String::from_utf16_lossy(&info.Description).trim_end_matches('\0')
        );
        let shader = Shader::from_source(&d, include_str!("n6.hlsl")).unwrap();
        let ty = D3D12_COMMAND_LIST_TYPE_DIRECT;
        let queue: ID3D12CommandQueue = d
            .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                Type: ty,
                ..Default::default()
            })
            .unwrap();
        let fence: ID3D12Fence = d.CreateFence(0, D3D12_FENCE_FLAG_NONE).unwrap();
        let bytes = (COUNT * STRIDE) as u64;
        let src = resource(&d, bytes, D3D12_HEAP_TYPE_CUSTOM);
        let dst = resource(&d, bytes, D3D12_HEAP_TYPE_DEFAULT);
        let check = resource(&d, bytes, D3D12_HEAP_TYPE_READBACK);
        let mut mapped = std::ptr::null_mut();
        src.Map(0, None, Some(&mut mapped)).unwrap();
        {
            let buf = std::slice::from_raw_parts_mut(mapped.cast::<u8>(), bytes as usize);
            buf.fill(0);
            for (i, chunk) in buf.chunks_exact_mut(STRIDE).enumerate() {
                let input = &inputs[i];
                chunk[..4].copy_from_slice(&(input.len() as u32).to_le_bytes());
                chunk[4..8].copy_from_slice(&(outputs[i].len() as u32).to_le_bytes());
                chunk[8..8 + input.len()].copy_from_slice(input);
            }
        }
        src.Unmap(0, None);
        let event = CreateEventW(None, false, false, None).unwrap();
        let mut seq = 0;
        for n in [8, 32, 128] {
            let mut times = vec![];
            let mut cpu = vec![];
            let total = (n * STRIDE) as u64;
            for step in 0..8 {
                let allocator: ID3D12CommandAllocator = d.CreateCommandAllocator(ty).unwrap();
                let list: ID3D12GraphicsCommandList =
                    d.CreateCommandList(0, ty, &allocator, &shader.pso).unwrap();
                let mut words = [0; WORDS];
                words[0] = n as u32;
                words[1] = 1;
                shader.record(&list, &src, &dst, &[words]);
                if step == 0 {
                    list.CopyBufferRegion(&check, 0, &dst, 0, total);
                }
                list.Close().unwrap();
                let command = [Some(list.cast().unwrap())];
                seq += 1;
                let start = Instant::now();
                queue.ExecuteCommandLists(&command);
                queue.Signal(&fence, seq).unwrap();
                fence.SetEventOnCompletion(seq, event).unwrap();
                let waited = WaitForSingleObject(event, 10000);
                let elapsed = start.elapsed().as_secs_f64() * 1000.;
                assert_eq!(waited, WAIT_OBJECT_0);
                d.GetDeviceRemovedReason().unwrap();
                if step == 0 {
                    let mut p = std::ptr::null_mut();
                    check.Map(0, None, Some(&mut p)).unwrap();
                    let read = std::slice::from_raw_parts(p.cast::<u8>(), total as usize);
                    for (i, result) in read.chunks_exact(STRIDE).enumerate() {
                        let expect = &outputs[i];
                        assert_eq!(result[0], 1, "stream {i}, status {:?}", &result[..8]);
                        assert_eq!(
                            u32::from_le_bytes(result[4..8].try_into().unwrap()) as usize,
                            expect.len()
                        );
                        assert!(
                            result[8..8 + expect.len()] == expect[..],
                            "mismatch stream {i}"
                        );
                    }
                    check.Unmap(0, None);
                    eprintln!(
                        "N6 verified {n} streams, {} bytes",
                        outputs[..n].iter().map(Vec::len).sum::<usize>()
                    );
                } else {
                    times.push(elapsed);
                    let start = Instant::now();
                    for i in 0..n {
                        decode(&mut z, &inputs[i], &mut outputs[i]);
                    }
                    cpu.push(start.elapsed().as_secs_f64() * 1000.);
                }
            }
            times.sort_by(f64::total_cmp);
            cpu.sort_by(f64::total_cmp);
            eprintln!(
                "N6 batch {n} median CPU {:.3} ms GPU {:.3} ms CPU {cpu:.3?} GPU {times:.3?}",
                cpu[3], times[3]
            );
        }
        CloseHandle(event).unwrap();
    }
}
