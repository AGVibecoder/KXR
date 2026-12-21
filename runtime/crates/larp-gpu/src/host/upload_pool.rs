//! Mapped buffers for the single host device. Only Deferred::clear after
//! completion may return a buffer. Dropping a list never puts one here.
use super::ID3D12Resource;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const MIN: u64 = 64 << 10;
const CLASSES: usize = 10;
const MAX: u64 = MIN << (CLASSES - 1);
const LIMIT: u64 = 256 << 20;
const SLOTS: usize = 16;

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Upload,
    Scratch,
}

pub(super) struct Entry {
    pub buffer: ID3D12Resource,
    pub capacity: u64,
    pub mapped: usize,
    bucket: Option<usize>,
}

static FREE: [Mutex<Vec<Entry>>; CLASSES * 2] = [const { Mutex::new(Vec::new()) }; CLASSES * 2];
static IDLE: AtomicU64 = AtomicU64::new(0);

fn class(kind: Kind, size: u64) -> Option<(usize, u64)> {
    if !(1..=MAX).contains(&size) {
        return None;
    }
    let cap = size.max(MIN).next_power_of_two();
    let index = (cap / MIN).ilog2() as usize;
    Some((kind as usize * CLASSES + index, cap))
}

fn reserve(bytes: &AtomicU64, size: u64) -> bool {
    bytes.fetch_update(Relaxed, Relaxed, |n| n.checked_add(size).filter(|v| *v <= LIMIT)).is_ok()
}

pub(super) fn acquire(
    kind: Kind,
    size: u64,
    mut make: impl FnMut(u64) -> Option<(ID3D12Resource, *mut u8)>,
) -> Option<Entry> {
    if crate::perf_flags::upload_pool() {
        if let Some((index, capacity)) = class(kind, size) {
            let hit = FREE[index].lock().unwrap_or_else(|e| e.into_inner()).pop();
            if let Some(entry) = hit {
                IDLE.fetch_sub(capacity, Relaxed);
                return Some(entry);
            }
            if let Some((buffer, data)) = make(capacity) {
                return Some(Entry { buffer, capacity, mapped: data as usize, bucket: Some(index) });
            }
            if capacity == size {
                return None;
            }
        }
    }
    // Disabled, oversized, or the rounded allocation didn't fit.
    let (buffer, data) = make(size)?;
    Some(Entry { buffer, capacity: size, mapped: data as usize, bucket: None })
}

impl Entry {
    pub(super) fn completed(self) {
        let Some(index) = self.bucket else { return };
        let mut stack = FREE[index].lock().unwrap_or_else(|e| e.into_inner());
        if stack.len() < SLOTS && reserve(&IDLE, self.capacity) {
            stack.push(self);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_kinds_are_separate() {
        assert_eq!(class(Kind::Upload, 0), None);
        assert_eq!(class(Kind::Upload, 1), Some((0, MIN)));
        assert_eq!(class(Kind::Upload, MIN + 1), Some((1, MIN * 2)));
        assert_eq!(class(Kind::Scratch, MIN), Some((CLASSES, MIN)));
        assert_eq!(class(Kind::Scratch, MAX), Some((FREE.len() - 1, MAX)));
        assert_eq!(class(Kind::Upload, MAX + 1), None);
        assert_eq!(class(Kind::Scratch, u64::MAX), None);
    }

    #[test]
    fn idle_limit_recovers_on_checkout() {
        let bytes = AtomicU64::new(LIMIT - MIN);
        assert!(reserve(&bytes, MIN));
        assert!(!reserve(&bytes, MIN));
        bytes.fetch_sub(MIN, Relaxed);
        assert!(reserve(&bytes, MIN));
        assert_eq!(bytes.load(Relaxed), LIMIT);
    }
}
