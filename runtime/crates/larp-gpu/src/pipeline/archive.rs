// The front end understands the title's archive format. Invoke it only after
// device initialization, as part of the same startup gate as the PSO catalog.
// Only accessed during startup, after scanning a file and on record completion.
static ARCHIVE_PROGRESS: std::sync::Mutex<(usize, usize, usize)> = std::sync::Mutex::new((0, 0, 0));

pub fn begin_shader_file(file: usize, total: usize) {
    *ARCHIVE_PROGRESS.lock().unwrap() = (file, 0, total);
}

pub fn shader_record_finished() {
    ARCHIVE_PROGRESS.lock().unwrap().1 += 1;
}

static ARCHIVE_PRELOAD: OnceLock<Box<dyn Fn() -> bool + Send + Sync>> = OnceLock::new();

pub fn register_archive_preload(load: impl Fn() -> bool + Send + Sync + 'static) {
    let _ = ARCHIVE_PRELOAD.set(Box::new(load));
}

/// Keep translations in the exact shader table used by pipeline creation.
pub fn preload_title_shader(stage: &'static str, bytes: &[u8]) -> bool {
    let program = shader(stage, bytes);
    let Some(normal) = program.translated() else { return false };
    if stage == "pixel" && !normal.replaced {
        let _ = program.quad_translated();
    }
    true
}
