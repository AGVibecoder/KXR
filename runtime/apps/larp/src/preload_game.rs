/// The console archive and executable include programs that the game may
/// never register on a particular route. Prime their normal and masked code.
pub(crate) fn preload_game(exe: &std::path::Path) -> bool {
    let Some(root) = exe.parent() else { return false };
    let mut complete = true;
    let mut files = vec![root.join("shaders.rpf"), exe.to_owned()];
    for name in ["XboxBvhBuilder.dll", "amd_fidelityfx_upscaler_xbox.dll", "AMDNRFinalImageFlow.dll"] {
        let path = root.join(name);
        if path.is_file() { files.push(path); }
    }
    use larp_hle::modules::d3d12x::{begin_shader_file, shader_record_finished};
    use std::sync::atomic::{AtomicUsize, Ordering};
    for (index, path) in files.into_iter().enumerate() {
        begin_shader_file(index + 1, 0);
        let Ok(data) = std::fs::read(&path) else {
            tracing::warn!(file = %path.display(), "shader preload: could not read game file");
            complete = false;
            continue;
        };
        let records = sources(&data);
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
        begin_shader_file(index + 1, records.len());
        let next = AtomicUsize::new(0);
        let mut totals = [0usize; 3];
        std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for _ in 0..workers.min(records.len()) {
                let records = &records;
                let next = &next;
                jobs.push(scope.spawn(move || {
                    let mut counts = [0usize; 3];
                    // Translation costs vary widely. Keep every worker fed until the queue drains.
                    while let Some(record) = records.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let result = match record.bytes() {
                            None => 2,
                            Some(bytes) => match title_stage(&bytes) {
                                None => 1,
                                Some(stage) if larp_hle::modules::d3d12x::preload_title_shader(stage, &bytes) => 0,
                                Some(_) => 2,
                            },
                        };
                        counts[result] += 1;
                        shader_record_finished();
                    }
                    counts
                }));
            }
            for job in jobs {
                match job.join() {
                    Ok(counts) => {
                        for (total, count) in totals.iter_mut().zip(counts) { *total += count; }
                    }
                    Err(_) => {
                        tracing::error!("shader preload: worker stopped early");
                        complete = false;
                    }
                }
            }
        });
        complete &= totals[2] == 0 && totals.iter().sum::<usize>() == records.len()
            && (index != 0 || totals[0] != 0);
        tracing::info!(file = %path.display(), found = records.len(), ready = totals[0],
            unsupported = totals[1], failed = totals[2], "shader preload: game archive scanned");
    }
    complete
}

fn title_stage(bytes: &[u8]) -> Option<&'static str> {
    let container = Container::parse(bytes).ok()?;
    let programs = native_programs(container.part(FourCC::DXIL)?.data).ok()?;
    let mut stages = programs.iter().filter_map(|p| larp_hle::modules::d3d12x::shader_replace::stage_name(p.stage));
    let stage = stages.next()?;
    stages.all(|other| other == stage).then_some(stage)
}

