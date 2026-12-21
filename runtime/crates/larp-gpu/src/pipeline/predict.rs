static STARTUP_VARIANTS: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
static ARCHIVE_VARIANTS: Mutex<Vec<super::created::Listed>> = Mutex::new(Vec::new());

fn queue_variant(base: &Arc<Pending>, recipe: super::created::Listed) {
    // Both the warm list and the game can submit the same variant. Keep one
    // target for each key, including inferred mesh targets outside the manifest.
    let key = recipe.key();
    if !STARTUP_VARIANTS.lock().unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(Default::default).insert(key) {
        return;
    }
    if !base.shaders.iter().map(|s| (s.stage, &s.hash)).eq(recipe.shaders.iter().map(|(s,h)| (*s,h))) {
        // The archive scan may still be in progress. Resolve at the phase barrier.
        let mut variants = ARCHIVE_VARIANTS.lock().unwrap_or_else(|e| e.into_inner());
        variants.push(recipe);
        return;
    }
    queue_pair(base.shaders.clone(), &recipe);
}

fn queue_archive_variant(recipe: &super::created::Listed) {
    let programs: Option<Vec<_>> = {
        let table = super::SHADERS.lock().unwrap_or_else(|e| e.into_inner());
        let Some(table) = table.as_ref() else { return };
        recipe.shaders.iter().map(|(stage, hash)| {
            table.values().find(|s| s.stage == *stage && s.hash == *hash).cloned()
        }).collect()
    };
    if let Some(programs) = programs {
        queue_pair(programs, recipe);
    } else {
        tracing::warn!(key = recipe.key(), "preload: shader pair unavailable in title archive");
    }
}

fn queue_pair(shaders: Vec<Arc<Shader>>, recipe: &super::created::Listed) {
    let extra = shared(Pending::new(shaders, recipe.graphics()));
    queue(&extra);
    queue(&shared(Pending::quad_of(&extra)));
}

static LIST_STARTED: AtomicBool = AtomicBool::new(false);
static PHASES_READY: AtomicBool = AtomicBool::new(false);
static STARTUP_OOM: AtomicBool = AtomicBool::new(false);
static ARCHIVE_FAILED: AtomicBool = AtomicBool::new(false);

pub(super) fn check_allocation_error(code: i32) {
    if code == 0x8007000eu32 as i32 && predict_all() && !PHASES_READY.load(Ordering::Acquire)
        && !STARTUP_OOM.swap(true, Ordering::AcqRel)
    {
        tracing::error!("pipeline allocation failed (E_OUTOFMEMORY), stopping before gameplay");
    }
}

fn stop_if_exhausted() {
    if STARTUP_OOM.load(Ordering::Acquire) {
        tracing::error!("startup cancelled: Direct3D could not allocate all pipelines");
        std::process::exit(32);
    }
}

pub fn begin_render_phases() {
    if predict_all() {
        refresh_pressure();
    }
}

fn predict_all() -> bool {
    static BUILD: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        preload_asked(std::env::var("LARP_PRELOAD").ok().as_deref())
            || preload_asked(std::env::var("LARP_PIPELINE_BUILD_ALL").ok().as_deref())
    });
    keep_graphics_pipelines() || *BUILD
}

fn refresh_pressure() {
    if super::commit::refresh() {
        let _queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
        AVAILABLE.notify_all();
    }
}

fn drain_archive() {
    let todo = std::mem::take(&mut *ARCHIVE_VARIANTS.lock().unwrap_or_else(|e| e.into_inner()));
    for recipe in &todo { queue_archive_variant(recipe); }
}

// A drained queue includes failures, releases and deliberately excluded shaders.
// Verify actual resident normal AND masked PSOs by canonical title key.
fn audit_residency(phase: &str) -> usize {
    let keys = super::created::variants::targets().collect::<Vec<_>>();
    let generated = STARTUP_VARIANTS.lock().unwrap_or_else(|e| e.into_inner())
        .as_ref().map_or(0, HashSet::len);
    let watch = std::env::var("KXR_PRELOAD_WATCH").unwrap_or_default();
    let map = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    let resident = |k: &str| map.as_ref().and_then(|m| m.get(k))
        .is_some_and(|p| matches!(p.made.get(), Some(Some(_))));
    let mut missing = 0usize;
    let mut excluded = 0usize;
    for &key in &keys {
        if !(resident(key) && resident(&quad_key(key))) {
            // Report the real pair count even for intentionally skipped work.
            // Only a completed skip of both entries qualifies as an exclusion.
            let skipped = |k: &str| map.as_ref().and_then(|m| m.get(k))
                .filter(|p| matches!(p.made.get(), Some(None)))
                .and_then(|p| left_out(&p.shaders));
            if let (Some(reason), Some(_)) = (skipped(key), skipped(&quad_key(key))) {
                tracing::info!(phase, key, reason, "KXR excluded variant pair");
                excluded += 1;
            } else if missing - excluded < 12 {
                tracing::warn!(phase, key, "KXR missing resident variant pair");
            }
            missing += 1;
        }
    }
    for key in watch.split(',').filter(|k| !k.is_empty()) {
        tracing::info!(phase, key, normal=resident(key), quad=resident(&quad_key(key)), "KXR watched pipeline");
    }
    let resident_total = map.as_ref().map_or(0, |m| m.values()
        .filter(|p| matches!(p.made.get(), Some(Some(_)))).count());
    let unique = map.as_ref().map_or(0, HashMap::len);
    drop(map);
    tracing::info!(phase, generated, expected=keys.len(), resident_pairs=keys.len()-missing,
        missing, excluded, unexpected_missing=missing-excluded, resident_total, unique, "KXR preload coverage");
    missing - excluded
}
