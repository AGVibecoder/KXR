//! Real car logos: the logo pictures of the vehicle texture stores
//! (`data\ttdb\vehicles\*.ttpf`), swapped while the title reads them. No game
//! file is changed and none of the game's bytes are shipped: `logos.bin` holds,
//! for each place of a store that changes, the old bytes xor the new ones. A
//! read that touches no such place costs one binary search, a read of any
//! other file one test for `None`.
//!
//! The logos are those of "Vrais Logos Voitures" 1.9 (a fan mod; see the
//! README's notes), some of them altered. When that mod's own loader
//! (`carswap.dll`) is in the game, it swaps the same places and this steps
//! aside: swapping twice would give the old bytes back.
//!
//! `LARP_CAR_LOGOS=1` turns it on; `LARP_CAR_LOGOS_FILE` names another file.
//!
//! The file, little-endian: `KXRLOGO1`, u32 stores; for each store its name
//! (u32 length, UTF-8, lower case, `/`), u64 size, u32 length and u64 FNV-1a of
//! its first bytes (its chunk table, which says where everything lies), u32
//! places; for each place u64 offset in the store, u64 offset of its bytes in
//! this file, u32 length. Places are in order and do not overlap.
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

const MAGIC: &[u8; 8] = b"KXRLOGO1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    at: u64,
    data: u64,
    len: u32,
}

#[derive(Debug)]
struct Store {
    name: String,
    size: u64,
    head: u32,
    hash: u64,
    places: Vec<Place>,
}

#[derive(Debug)]
struct Pack {
    file: std::fs::File,
    /// Tells one logos file from another.
    tag: u64,
    stores: Vec<Store>,
}

/// The places of one open store.
pub(super) struct Logos {
    pack: Arc<Pack>,
    store: usize,
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

fn read_exact(file: &std::fs::File, mut out: &mut [u8], mut at: u64) -> std::io::Result<()> {
    while !out.is_empty() {
        match file.seek_read(out, at)? {
            0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
            n => {
                out = &mut out[n..];
                at += n as u64;
            }
        }
    }
    Ok(())
}

impl Pack {
    fn open(path: &Path) -> Result<Pack, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let size = file.metadata().map_err(|e| e.to_string())?.len();
        // The lists take some tens of KB; the bytes after them are read as needed.
        let mut head = vec![0; size.min(1 << 20) as usize];
        read_exact(&file, &mut head, 0).map_err(|e| e.to_string())?;
        let stores = Self::parse(&head, size).ok_or("not a logos file, or a damaged one")?;
        let time = file.metadata().map_or(0, |m| std::os::windows::fs::MetadataExt::last_write_time(&m));
        Ok(Pack { tag: fnv(&head) ^ size.rotate_left(32) ^ time, file, stores })
    }

    fn parse(head: &[u8], size: u64) -> Option<Vec<Store>> {
        let mut rest = head.strip_prefix(MAGIC)?;
        let mut take = |n: usize| {
            let (a, b) = rest.split_at_checked(n)?;
            rest = b;
            Some(a)
        };
        let u32_ = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap_or_default());
        let u64_ = |b: &[u8]| u64::from_le_bytes(b.try_into().unwrap_or_default());
        let count = u32_(take(4)?);
        let mut stores = Vec::new();
        for _ in 0..count {
            let len = u32_(take(4)?) as usize;
            let name = String::from_utf8(take(len)?.to_vec()).ok()?;
            let (store_size, head, hash) = (u64_(take(8)?), u32_(take(4)?), u64_(take(8)?));
            let mut places = Vec::<Place>::new();
            for _ in 0..u32_(take(4)?) {
                let place = Place { at: u64_(take(8)?), data: u64_(take(8)?), len: u32_(take(4)?) };
                let from = places.last().map_or(0, |p| p.at + u64::from(p.len));
                let ends = |start: u64| start.checked_add(u64::from(place.len));
                if place.at < from || ends(place.at)? > store_size || ends(place.data)? > size {
                    return None;
                }
                places.push(place);
            }
            stores.push(Store { name, size: store_size, head, hash, places });
        }
        Some(stores)
    }
}

fn pack() -> Option<Arc<Pack>> {
    static PACK: OnceLock<Option<Arc<Pack>>> = OnceLock::new();
    PACK.get_or_init(|| {
        if !std::env::var("LARP_CAR_LOGOS").is_ok_and(|v| v.trim() == "1") {
            return None;
        }
        let path = match std::env::var_os("LARP_CAR_LOGOS_FILE") {
            Some(path) => PathBuf::from(path),
            None => std::env::current_exe().ok()?.parent()?.join("logos.bin"),
        };
        match Pack::open(&path) {
            Ok(pack) => Some(Arc::new(pack)),
            Err(why) => {
                tracing::warn!(path = %path.display(), "car logos: {why}; the game keeps its own");
                None
            }
        }
    })
    .clone()
}

/// The logos of the file the title opened as `path`, if it is one of the
/// stores and the very one the logos were made for.
pub(super) fn of(path: &str, file: &std::fs::File) -> Option<Logos> {
    let pack = pack()?;
    let logos = find(pack, path, file)?;
    if crate::cars::mod_loader() {
        tracing::info!(path, "car logos: the logo mod is loaded and swaps them itself");
        return None;
    }
    tracing::info!(path, places = logos.pack.stores[logos.store].places.len(), "car logos: in use");
    Some(logos)
}

fn find(pack: Arc<Pack>, path: &str, file: &std::fs::File) -> Option<Logos> {
    let path = path.to_lowercase().replace('\\', "/");
    let store = pack.stores.iter().position(|s| {
        path.strip_suffix(s.name.as_str()).is_some_and(|before| before.is_empty() || before.ends_with('/'))
    })?;
    let want = &pack.stores[store];
    let mut head = vec![0; want.head as usize];
    let same = file.metadata().is_ok_and(|m| m.len() == want.size)
        && read_exact(file, &mut head, 0).is_ok()
        && fnv(&head) == want.hash;
    if !same {
        tracing::warn!(path, "car logos: made for another version of this file; the game keeps its own");
        return None;
    }
    Some(Logos { pack, store })
}

impl Logos {
    pub(super) fn tag(&self) -> u64 {
        self.pack.tag
    }

    /// Whether a read holds any changed place.
    pub(super) fn touches(&self, offset: u64, len: usize) -> bool {
        let places = &self.pack.stores[self.store].places;
        let first = places.partition_point(|p| p.at + u64::from(p.len) <= offset);
        places.get(first).is_some_and(|p| p.at < offset + len as u64)
    }

    /// `out` holds the store's bytes from `offset`: swaps those that change.
    /// If the logos cannot be read, `out` keeps the game's own.
    pub(super) fn swap(&self, offset: u64, out: &mut [u8]) {
        let places = &self.pack.stores[self.store].places;
        let end = offset + out.len() as u64;
        let first = places.partition_point(|p| p.at + u64::from(p.len) <= offset);
        for place in places[first..].iter().take_while(|p| p.at < end) {
            let (from, to) = (place.at.max(offset), (place.at + u64::from(place.len)).min(end));
            let mut change = vec![0; (to - from) as usize];
            if let Err(error) = read_exact(&self.pack.file, &mut change, place.data + (from - place.at)) {
                tracing::warn!(%error, "car logos: reading them failed");
                return;
            }
            let part = &mut out[(from - offset) as usize..(to - offset) as usize];
            part.iter_mut().zip(&change).for_each(|(byte, change)| *byte ^= change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("kxr-logos-{}-{name}", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    /// A logos file for `store` with these places (offset, new bytes).
    fn make(name: &str, store: &[u8], places: &[(u64, &[u8])]) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(1u32.to_le_bytes());
        out.extend((name.len() as u32).to_le_bytes());
        out.extend(name.as_bytes());
        out.extend((store.len() as u64).to_le_bytes());
        out.extend(16u32.to_le_bytes());
        out.extend(fnv(&store[..16]).to_le_bytes());
        out.extend((places.len() as u32).to_le_bytes());
        let mut data = (out.len() + 20 * places.len()) as u64;
        for (at, new) in places {
            out.extend(at.to_le_bytes());
            out.extend(data.to_le_bytes());
            out.extend((new.len() as u32).to_le_bytes());
            data += new.len() as u64;
        }
        for (at, new) in places {
            out.extend(new.iter().zip(&store[*at as usize..]).map(|(n, o)| n ^ o));
        }
        out
    }

    #[test]
    fn every_read_gets_the_new_bytes() {
        let store: Vec<u8> = (0..400u32).map(|i| (i * 7) as u8).collect();
        let places: [(u64, &[u8]); 3] = [(20, &[1; 30]), (50, &[2; 5]), (390, &[3; 10])];
        let mut want = store.clone();
        for (at, new) in places {
            want[at as usize..][..new.len()].copy_from_slice(new);
        }
        let (s, l) = (temp("a.ttpf", &store), temp("a.bin", &make("ttdb/a.ttpf", &store, &places)));
        let pack = Arc::new(Pack::open(&l).unwrap());
        let logos = find(pack, "G:\\data\\TTDB\\A.ttpf", &std::fs::File::open(&s).unwrap()).unwrap();
        for from in 0..store.len() {
            for to in from + 1..=store.len() {
                let mut out = store[from..to].to_vec();
                logos.swap(from as u64, &mut out);
                assert_eq!(logos.touches(from as u64, to - from), places.iter().any(|(at, new)| (*at as usize) < to && *at as usize + new.len() > from), "{from}..{to}");
                assert!(out == want[from..to], "{from}..{to}");
            }
        }
        drop(logos);
        let _ = (std::fs::remove_file(s), std::fs::remove_file(l));
    }

    #[test]
    fn other_files_and_versions_are_left_alone() {
        let store = [9u8; 64];
        let (s, l) = (temp("b.ttpf", &store), temp("b.bin", &make("ttdb/b.ttpf", &store, &[(32, &[1; 4])])));
        let pack = Arc::new(Pack::open(&l).unwrap());
        let open = |p: &Path| std::fs::File::open(p).unwrap();
        assert!(find(pack.clone(), "ttdb/b.ttpf", &open(&s)).is_some());
        assert!(find(pack.clone(), "g:/data/xttdb/b.ttpf", &open(&s)).is_none());
        assert!(find(pack.clone(), "g:/ttdb/c.ttpf", &open(&s)).is_none());
        let mut changed = store;
        changed[3] = 1;
        let other = temp("c.ttpf", &changed);
        assert!(find(pack.clone(), "g:/ttdb/b.ttpf", &open(&other)).is_none());
        let longer = temp("d.ttpf", &[9u8; 65]);
        assert!(find(pack, "g:/ttdb/b.ttpf", &open(&longer)).is_none());
        for p in [s, l, other, longer] {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let store = [9u8; 64];
        let good = make("a", &store, &[(20, &[1; 4]), (30, &[2; 4])]);
        assert!(Pack::parse(&good, good.len() as u64).is_some());
        for cut in 0..good.len() - 8 {
            assert!(Pack::parse(&good[..cut], cut as u64).is_none(), "cut at {cut}");
        }
        let overlapping = make("a", &store, &[(20, &[1; 4]), (22, &[2; 4])]);
        assert!(Pack::parse(&overlapping, overlapping.len() as u64).is_none());
    }

    /// `KXR_LOGOS_TEST` = `<logos.bin>|<game folder>|<patches folder>`: every
    /// place of the real stores, against the mod's own patches where given.
    #[test]
    #[ignore = "needs the game's files"]
    fn the_real_stores_open_and_change() {
        let env = std::env::var("KXR_LOGOS_TEST").unwrap();
        let mut parts = env.split('|');
        let pack = Arc::new(Pack::open(Path::new(parts.next().unwrap())).unwrap());
        let game = PathBuf::from(parts.next().unwrap());
        assert_eq!(pack.stores.len(), 3);
        for store in &pack.stores {
            let path = game.join(&store.name);
            let file = std::fs::File::open(&path).unwrap();
            let logos = find(pack.clone(), &path.to_string_lossy(), &file).unwrap();
            for place in &store.places {
                let mut out = vec![0; place.len as usize];
                read_exact(&file, &mut out, place.at).unwrap();
                let old = out.clone();
                logos.swap(place.at, &mut out);
                assert_ne!(old, out);
            }
        }
    }
}
