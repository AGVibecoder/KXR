//! Short-lived working set of inflated plain-zlib file reads. Turning the
//! camera or driving back over a block asks for the same compressed chunks
//! again, and each was read and inflated again (the decoded-result store,
//! [`super::store`], keeps BCPack only). Adapted from San-AMD-Enhanced 1.3.0
//! (`fddc9c3`): file sources only (a memory source would need a hash of its
//! bytes at every request), and the cache steps aside under Windows commit
//! pressure.
//!
//! A file's bytes are stable for the life of its open, read-only handle; a
//! new open has a new generation even at the same path and address.
//! `LARP_INFLATE_CACHE_MB`: the budget (default by RAM, `0` off).
use super::{HRESULT, Request, ZLIB};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

const SHARDS: usize = 16;
const MIB: usize = 1 << 20;
const MAX_ENTRIES: usize = 4096;
/// Below this commit headroom nothing new is kept; below half of it the
/// cache is emptied.
const MIN_COMMIT_HEADROOM: u64 = 2 << 30;
const PRESSURE_RECHECK_MS: u64 = 250;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Key {
    generation: u64,
    offset: u64,
    bytes: u32,
    size: u32,
}

#[derive(Default)]
struct Shard {
    used: usize,
    order: VecDeque<Key>,
    data: HashMap<Key, (Arc<Vec<u8>>, bool)>,
}

impl Shard {
    fn get(&mut self, key: &Key) -> Option<Arc<Vec<u8>>> {
        let (value, used) = self.data.get_mut(key)?;
        *used = true;
        Some(value.clone())
    }

    /// Second chance: an entry read since it was kept goes round once more,
    /// so a scan of unrelated world data evicts cold entries first.
    fn insert(&mut self, key: Key, value: Arc<Vec<u8>>, budget: usize) {
        let cost = value.capacity();
        if cost > budget || self.data.contains_key(&key) {
            return;
        }
        while self.used + cost > budget || self.order.len() >= MAX_ENTRIES {
            let Some(old) = self.order.pop_front() else {
                return;
            };
            if let Some((_, referenced)) = self.data.get_mut(&old)
                && std::mem::take(referenced)
            {
                self.order.push_back(old);
                continue;
            }
            if let Some((old, _)) = self.data.remove(&old) {
                self.used -= old.capacity();
            }
        }
        self.order.push_back(key);
        self.used += cost;
        self.data.insert(key, (value, false));
    }

    #[cfg(test)]
    fn clear(&mut self) {
        *self = Shard::default();
    }
}

fn budget_mb(ram_gib: Option<u64>) -> usize {
    match ram_gib {
        Some(48..) => 512,
        Some(24..) => 256,
        Some(15..) => 128,
        _ => 0,
    }
}

/// Bytes a shard may hold.
fn budget() -> usize {
    static BYTES: OnceLock<usize> = OnceLock::new();
    *BYTES.get_or_init(|| {
        let mb = std::env::var("LARP_INFLATE_CACHE_MB")
            .ok()
            .and_then(|s| s.trim().parse::<usize>().ok())
            .unwrap_or_else(|| budget_mb(memory().map(|(total, _)| total >> 30)))
            .min(2048);
        tracing::info!(mb, "dstorage: inflated zlib working set (LARP_INFLATE_CACHE_MB)");
        mb * MIB / SHARDS
    })
}

fn shards() -> &'static [Mutex<Shard>; SHARDS] {
    static CACHE: OnceLock<[Mutex<Shard>; SHARDS]> = OnceLock::new();
    CACHE.get_or_init(|| std::array::from_fn(|_| Mutex::default()))
}

fn shard(key: &Key) -> &'static Mutex<Shard> {
    let seed = key.offset ^ key.generation.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    &shards()[(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 60) as usize]
}

/// Total physical memory and commit headroom, in bytes.
#[cfg(windows)]
fn memory() -> Option<(u64, u64)> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    // SAFETY: plain data the call fills in.
    let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: a sized structure.
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some((m.ullTotalPhys, m.ullAvailPageFile))
}

#[cfg(not(windows))]
fn memory() -> Option<(u64, u64)> {
    None
}

/// Whether there is commit headroom to keep more, sampled at most every
/// [`PRESSURE_RECHECK_MS`]. Deep pressure empties the cache.
fn room() -> bool {
    static BASE: OnceLock<Instant> = OnceLock::new();
    static SAMPLED: AtomicU64 = AtomicU64::new(u64::MAX);
    static ROOM: AtomicBool = AtomicBool::new(true);
    let now = BASE.get_or_init(Instant::now).elapsed().as_millis() as u64;
    let last = SAMPLED.load(Relaxed);
    if last != u64::MAX && now.saturating_sub(last) < PRESSURE_RECHECK_MS {
        return ROOM.load(Relaxed);
    }
    if SAMPLED.compare_exchange(last, now, Relaxed, Relaxed).is_err() {
        return ROOM.load(Relaxed);
    }
    let headroom = memory().map(|(_, headroom)| headroom);
    let room = headroom.is_none_or(|h| h >= MIN_COMMIT_HEADROOM);
    ROOM.store(room, Relaxed);
    if headroom.is_some_and(|h| h < MIN_COMMIT_HEADROOM / 2) {
        for shard in shards() {
            let old = std::mem::take(&mut *shard.lock().unwrap_or_else(|e| e.into_inner()));
            drop(old);
        }
    }
    room
}

fn count(hit: bool, size: usize) {
    static REQUESTS: AtomicU64 = AtomicU64::new(0);
    static HITS: AtomicU64 = AtomicU64::new(0);
    static BYTES: AtomicU64 = AtomicU64::new(0);
    if hit {
        HITS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size as u64, Relaxed);
    }
    let requests = REQUESTS.fetch_add(1, Relaxed) + 1;
    if requests.is_multiple_of(8192) {
        let used: usize = shards().iter().map(|s| s.lock().unwrap_or_else(|e| e.into_inner()).used).sum();
        tracing::info!(
            requests,
            hits = HITS.load(Relaxed),
            reused_mb = BYTES.load(Relaxed) >> 20,
            held_mb = used >> 20,
            "dstorage: zlib reuse"
        );
    }
}

/// A plain-zlib file request's inflated bytes: from the working set, or read
/// and inflated (and kept). `None` when the request is not one it takes.
pub(super) fn serve(request: &Request, scratch: &mut super::ReadScratch) -> Option<Result<Arc<Vec<u8>>, HRESULT>> {
    serve_with_limit(request, budget(), room, scratch)
}

fn serve_with_limit(
    request: &Request,
    limit: usize,
    room: impl FnOnce() -> bool,
    scratch: &mut super::ReadScratch,
) -> Option<Result<Arc<Vec<u8>>, HRESULT>> {
    if request.options != ZLIB || limit == 0 {
        return None;
    }
    let size = request.destination_size;
    if !(4096..=4 * 1024 * 1024).contains(&size) || size as usize > limit || request.source_size == 0 {
        return None;
    }
    let file = super::source_file(request)?;
    let key = Key { generation: file.generation, offset: request.offset, bytes: request.source_size, size };
    let bucket = shard(&key);
    let hit = bucket.lock().unwrap_or_else(|e| e.into_inner()).get(&key);
    count(hit.is_some(), size as usize);
    if let Some(data) = hit {
        return Some(Ok(data));
    }
    // No lock held during the read and the inflate. Only a whole, successful
    // result is kept: the destination's tail past it is never remembered.
    Some((|| {
        let compressed = super::unpacked_source(request, 0, scratch)?;
        let mut data = vec![0; size as usize];
        let n = super::inflate(&compressed, &mut data).map_err(|hr| super::fail(request, hr, "zlib"))?;
        data.truncate(n);
        let decoded = Arc::new(data);
        if room() {
            bucket.lock().unwrap_or_else(|e| e.into_inner()).insert(key, decoded.clone(), limit);
        }
        Ok(decoded)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(i: u64) -> Key {
        Key { generation: i, offset: 0, bytes: 4, size: 8 }
    }

    #[test]
    fn clock_keeps_hot_entries_and_active_copies_survive_eviction() {
        let mut cache = Shard::default();
        for i in 0..2 {
            cache.insert(key(i), Arc::new(vec![i as u8; 8]), 16);
        }
        let hold = cache.get(&key(0)).unwrap();
        cache.insert(key(2), Arc::new(vec![2; 8]), 16);
        assert!(cache.get(&key(1)).is_none());
        assert!(cache.get(&key(0)).is_some());
        for i in 3..9 {
            cache.insert(key(i), Arc::new(vec![i as u8; 8]), 16);
        }
        assert_eq!(hold.as_slice(), &[0; 8]);
        assert_eq!(cache.used, 16);
    }

    #[test]
    fn concurrent_misses_cannot_double_charge_or_override_a_value() {
        let mut cache = Shard::default();
        for _ in 0..4 {
            cache.insert(key(1), Arc::new(vec![3; 8]), 8);
        }
        assert_eq!((cache.used, cache.order.len()), (8, 1));
        assert!(cache.get(&key(2)).is_none());
        assert!(cache.get(&Key { size: 7, ..key(1) }).is_none());
        cache.insert(key(3), Arc::new(vec![0; 9]), 8);
        assert!(cache.get(&key(1)).is_some());
        cache.clear();
        assert_eq!((cache.used, cache.data.len()), (0, 0));
    }

    #[test]
    fn the_budget_follows_ram_and_offsets_distinguish_entries() {
        assert_eq!(budget_mb(Some(8)), 0);
        assert_eq!(budget_mb(Some(31)), 256);
        assert_eq!(budget_mb(Some(64)), 512);
        assert_ne!(key(1), Key { offset: 65536, ..key(1) });
        assert_ne!(key(1), Key { bytes: 5, ..key(1) });
        assert_ne!(key(1), key(2));
    }

    #[test]
    fn memory_sources_and_bcpack_are_left_to_the_ordinary_path() {
        let src = [0u8; 16];
        let mut req = Request {
            options: ZLIB | super::super::MEMORY_SOURCE,
            source: src.as_ptr().cast(),
            offset: 0,
            source_size: src.len() as u32,
            destination_size: 8192,
            intermediate_size: 0,
            destination: std::ptr::null_mut(),
            _page_offset: 0,
            tag: 0,
            name: std::ptr::null(),
        };
        assert!(serve_with_limit(&req, MIB, || true, &mut super::super::ReadScratch::new(false)).is_none());
        req.options = ZLIB | super::super::BCPACK;
        assert!(serve_with_limit(&req, MIB, || true, &mut super::super::ReadScratch::new(false)).is_none());
        req.options = ZLIB;
        assert!(serve_with_limit(&req, 0, || true, &mut super::super::ReadScratch::new(false)).is_none());
    }
}
