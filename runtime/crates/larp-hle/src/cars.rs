//! Real car badges and names: the vehicle models with real 3D badges, the
//! vehicles' names in every language and their info, of the fan mod "Vrais
//! Logos Voitures" 1.9 (see the README's notes). The flat logos are
//! `modules/dstorage/logos.rs`.
//!
//! `cars.bin` holds only what changes. For each nested archive a table: the
//! game's bytes xor the new ones. For each changed file a recipe: which of
//! the game's own (inflated) bytes to copy, and what goes between them.
//! [`build`] makes the changed files once from the player's own game, into
//! one file in the cache; the title's reads are answered from that. No game
//! file is changed.
//!
//! `LARP_CAR_LOGOS=1` turns it on, `LARP_CAR_MODELS_FILE` names `cars.bin`.
//!
//! A changed file is mostly larger than the game's, and keeps its place in
//! the archive: its end lies over the next file's bytes. A read is told
//! apart by where it starts: the title reads a file from its start, the 16
//! bytes after it, or the start of one of its streams.
use std::collections::HashMap;
use std::fs::File;
use std::io::{Error, Result};
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError, RwLock};

const MAGIC: &[u8; 8] = b"KXRCARS1";
const BUILT: &[u8; 8] = b"KXRBUILT";
/// Magic and the BLAKE3 of the lists of `cars.bin`.
const BUILT_HEAD: u64 = 40;

fn bad(why: impl Into<String>) -> Error {
    Error::other(why.into())
}

/// A nested archive's table: `len` bytes at `at` of the archive, xor the
/// bytes at `data` of `cars.bin`. `check`: BLAKE3 (16 bytes) of the game's.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub at: u64,
    pub len: u32,
    pub data: u64,
    pub check: [u8; 16],
}

/// Bytes of the game a file is made from: `stored` bytes at `at`, which
/// inflate to `len` (`zlib`), or are taken as they are.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub at: u64,
    pub stored: u32,
    pub len: u32,
    pub zlib: bool,
}

/// The next `plain` new bytes: compressed at `level` they are the `stored`
/// bytes at `at` of the file; level 255: as they are. The rest is zero.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub at: u32,
    pub stored: u32,
    pub plain: u32,
    pub level: u8,
}

/// A changed file (or run of files) at `at` of the archive, `len` bytes.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub at: u64,
    pub len: u32,
    /// BLAKE3 (16 bytes) of the made bytes.
    pub hash: [u8; 16],
    /// Where a read may start, from `at`.
    pub starts: Vec<u32>,
    pub sources: Vec<Source>,
    pub pieces: Vec<Piece>,
    /// The recipe in `cars.bin`: deflated copies, then deflated insertions.
    pub data: u64,
    pub ops: (u32, u32),
    pub inserts: (u32, u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Archive {
    /// Lower case, from the game folder, with `/`.
    pub name: String,
    pub size: u64,
    pub tables: Vec<Table>,
    pub parts: Vec<Part>,
}

/// Numbers in a list file, little-endian.
#[derive(Default)]
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    pub fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }
}

struct In<'a>(&'a [u8]);

impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
    }
    fn list<T>(&mut self, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = self.u32()?;
        // No capacity from the file: a damaged count ends at the first missing record.
        (0..n).map(|_| one(self)).collect()
    }
}

/// The lists as they stand after the magic and their own length.
pub fn write_lists(archives: &[Archive]) -> Vec<u8> {
    let mut o = Out::default();
    o.u32(archives.len() as u32);
    for a in archives {
        o.u32(a.name.len() as u32);
        o.0.extend(a.name.as_bytes());
        o.u64(a.size);
        o.u32(a.tables.len() as u32);
        for t in &a.tables {
            o.u64(t.at);
            o.u32(t.len);
            o.u64(t.data);
            o.0.extend(t.check);
        }
        o.u32(a.parts.len() as u32);
        for p in &a.parts {
            o.u64(p.at);
            o.u32(p.len);
            o.0.extend(p.hash);
            o.u32(p.starts.len() as u32);
            p.starts.iter().for_each(|s| o.u32(*s));
            o.u32(p.sources.len() as u32);
            for s in &p.sources {
                o.u64(s.at);
                o.u32(s.stored);
                o.u32(s.len);
                o.0.push(s.zlib.into());
            }
            o.u32(p.pieces.len() as u32);
            for c in &p.pieces {
                o.u32(c.at);
                o.u32(c.stored);
                o.u32(c.plain);
                o.0.push(c.level);
            }
            o.u64(p.data);
            [p.ops.0, p.ops.1, p.inserts.0, p.inserts.1].iter().for_each(|v| o.u32(*v));
        }
    }
    o.0
}

fn read_lists(bytes: &[u8], file_size: u64) -> Option<Vec<Archive>> {
    let mut i = In(bytes);
    let archives = i.list(|i| {
        let n = i.u32()? as usize;
        let name = String::from_utf8(i.take(n)?.to_vec()).ok()?;
        let size = i.u64()?;
        let tables = i.list(|i| Some(Table { at: i.u64()?, len: i.u32()?, data: i.u64()?, check: i.take(16)?.try_into().ok()? }))?;
        let parts = i.list(|i| {
            Some(Part {
                at: i.u64()?,
                len: i.u32()?,
                hash: i.take(16)?.try_into().ok()?,
                starts: i.list(In::u32)?,
                sources: i.list(|i| Some(Source { at: i.u64()?, stored: i.u32()?, len: i.u32()?, zlib: i.take(1)? == [1] }))?,
                pieces: i.list(|i| Some(Piece { at: i.u32()?, stored: i.u32()?, plain: i.u32()?, level: i.take(1)?[0] }))?,
                data: i.u64()?,
                ops: (i.u32()?, i.u32()?),
                inserts: (i.u32()?, i.u32()?),
            })
        })?;
        Some(Archive { name, size, tables, parts })
    })?;
    let within = |at: u64, len: u64, end: u64| at.checked_add(len).is_some_and(|e| e <= end);
    let good = i.0.is_empty()
        && archives.iter().all(|a| {
            a.tables.iter().all(|t| within(t.at, t.len.into(), a.size) && within(t.data, t.len.into(), file_size))
                && a.tables.windows(2).all(|w| w[0].at + u64::from(w[0].len) <= w[1].at)
                && a.parts.iter().all(|p| {
                    within(p.at, p.len.into(), a.size)
                        && within(p.data, u64::from(p.ops.0) + u64::from(p.inserts.0), file_size)
                        && p.starts.iter().all(|s| *s < p.len)
                        && p.sources.iter().all(|s| within(s.at, s.stored.into(), a.size))
                        && p.pieces.iter().all(|c| within(c.at.into(), c.stored.into(), p.len.into()))
                })
        });
    good.then_some(archives)
}

fn read_at(file: &File, at: u64, len: usize) -> Result<Vec<u8>> {
    let mut out = vec![0; len];
    fill(file, at, &mut out)?;
    Ok(out)
}

fn fill(file: &File, mut at: u64, mut out: &mut [u8]) -> Result<()> {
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

pub fn hash16(bytes: &[u8]) -> [u8; 16] {
    let mut out = [0; 16];
    out.copy_from_slice(&blake3::hash(bytes).as_bytes()[..16]);
    out
}

/// `cars.bin`: its file, its lists and what they hash to.
pub struct Pack {
    file: File,
    archives: Vec<Archive>,
    id: [u8; 32],
}

impl Pack {
    pub fn open(path: &Path) -> Result<Pack> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        let head = read_at(&file, 0, 16)?;
        let len = u64::from_le_bytes(head[8..].try_into().map_err(|_| bad("head"))?);
        if &head[..8] != MAGIC || len > size.saturating_sub(16) || len > 64 << 20 {
            return Err(bad("not a cars file, or a damaged one"));
        }
        let lists = read_at(&file, 16, len as usize)?;
        let archives = read_lists(&lists, size).ok_or_else(|| bad("a damaged cars file"))?;
        Ok(Pack { file, archives, id: *blake3::hash(&lists).as_bytes() })
    }

    /// Bytes all made files take.
    pub fn built_size(&self) -> u64 {
        BUILT_HEAD + self.parts().map(|(_, p)| u64::from(p.len)).sum::<u64>()
    }

    fn parts(&self) -> impl Iterator<Item = (usize, &Part)> {
        self.archives.iter().enumerate().flat_map(|(i, a)| a.parts.iter().map(move |p| (i, p)))
    }

    /// Whether `file` is the archive these changes were made for.
    fn fits(&self, archive: &Archive, file: &File) -> Result<bool> {
        if file.metadata()?.len() != archive.size {
            return Ok(false);
        }
        for t in &archive.tables {
            if hash16(&read_at(file, t.at, t.len as usize)?) != t.check {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The bytes of `part`, made from the player's `game` archive.
    fn make(&self, part: &Part, game: &File) -> Result<Vec<u8>> {
        let mut zlib = libdeflater::Decompressor::new();
        let mut old = Vec::new();
        for s in &part.sources {
            let stored = read_at(game, s.at, s.stored as usize)?;
            if s.zlib {
                let from = old.len();
                old.resize(from + s.len as usize, 0);
                let n = zlib.zlib_decompress(&stored, &mut old[from..]).map_err(|e| bad(format!("a game file does not inflate: {e}")))?;
                old.truncate(from + n);
            } else {
                old.extend(stored);
            }
        }
        let mut part_of = |at: u64, (stored, len): (u32, u32)| -> Result<Vec<u8>> {
            let mut out = vec![0; len as usize];
            let n = zlib
                .deflate_decompress(&read_at(&self.file, at, stored as usize)?, &mut out)
                .map_err(|e| bad(format!("a damaged cars file: {e}")))?;
            out.truncate(n);
            Ok(out)
        };
        let ops = part_of(part.data, part.ops)?;
        let inserts = part_of(part.data + u64::from(part.ops.0), part.inserts)?;
        let new = apply(&old, &ops, &inserts).ok_or_else(|| bad("a recipe that does not fit the game's file"))?;
        let mut out = vec![0; part.len as usize];
        let mut rest = &new[..];
        for c in &part.pieces {
            let (plain, after) = rest.split_at_checked(c.plain as usize).ok_or_else(|| bad("a recipe that ends early"))?;
            rest = after;
            let to = &mut out[c.at as usize..][..c.stored as usize];
            let packed;
            let bytes = if c.level == 255 {
                plain
            } else {
                packed = miniz_oxide::deflate::compress_to_vec_zlib(plain, c.level);
                &packed
            };
            if bytes.len() != to.len() {
                return Err(bad("a made file has another size"));
            }
            to.copy_from_slice(bytes);
        }
        if hash16(&out) != part.hash {
            return Err(bad("a made file is not the right one"));
        }
        Ok(out)
    }

    fn is_built(&self, path: &Path) -> Option<File> {
        let file = File::open(path).ok()?;
        let head = read_at(&file, 0, BUILT_HEAD as usize).ok()?;
        (file.metadata().ok()?.len() == self.built_size() && head[..8] == *BUILT && head[8..] == self.id).then_some(file)
    }
}

/// The new bytes: `ops` are copy length, insert length and how far the
/// place in `old` jumps after the copy (zigzag), each a varint.
pub fn apply(old: &[u8], mut ops: &[u8], mut inserts: &[u8]) -> Option<Vec<u8>> {
    fn varint(b: &mut &[u8]) -> Option<u64> {
        let mut v = 0;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = b.split_first()?;
            *b = rest;
            v |= u64::from(byte & 127) << shift;
            if byte < 128 {
                return Some(v);
            }
        }
        None
    }
    let (mut out, mut at) = (Vec::new(), 0i64);
    while !ops.is_empty() {
        let (copy, insert, jump) = (varint(&mut ops)? as usize, varint(&mut ops)? as usize, varint(&mut ops)?);
        let from = usize::try_from(at).ok()?;
        out.extend_from_slice(old.get(from..from.checked_add(copy)?)?);
        let (now, later) = inserts.split_at_checked(insert)?;
        out.extend_from_slice(now);
        inserts = later;
        at = at.checked_add(copy as i64)?.checked_add((jump >> 1) as i64 ^ -((jump & 1) as i64))?;
    }
    inserts.is_empty().then_some(out)
}

/// Makes every changed file of the pack from the game in `game`, into
/// `out`, unless that is there already. `progress` gets done and all.
pub fn build(pack: &Path, game: &Path, out: &Path, progress: impl Fn(usize, usize) + Sync) -> Result<()> {
    let pack = Pack::open(pack)?;
    if pack.is_built(out).is_some() {
        return Ok(());
    }
    let open = || pack.archives.iter().map(|a| File::open(game.join(&a.name))).collect::<Result<Vec<_>>>();
    for (a, file) in pack.archives.iter().zip(open()?) {
        if !pack.fits(a, &file)? {
            return Err(bad(format!("{} is of another version of the game", a.name)));
        }
    }
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let beside = out.with_extension("part");
    let made = File::create(&beside)?;
    made.set_len(pack.built_size())?;
    let mut at = BUILT_HEAD;
    let mut work: Vec<_> = pack
        .parts()
        .map(|(archive, part)| {
            at += u64::from(part.len);
            (archive, part, at - u64::from(part.len))
        })
        .collect();
    // The largest first, so that no thread is left alone with one at the end.
    work.sort_by_key(|(_, p, _)| std::cmp::Reverse(p.len));
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let failed: Mutex<Option<Error>> = Mutex::new(None);
    let threads = std::thread::available_parallelism().map_or(4, usize::from).saturating_sub(1).clamp(1, 16);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                let run = || -> Result<()> {
                    let games = open()?;
                    while let Some((archive, part, at)) = work.get(next.fetch_add(1, Relaxed)) {
                        let bytes = pack.make(part, &games[*archive])?;
                        write_at(&made, *at, &bytes)?;
                        progress(done.fetch_add(1, Relaxed) + 1, work.len());
                    }
                    Ok(())
                };
                if let Err(error) = run() {
                    next.store(work.len(), Relaxed);
                    failed.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(error);
                }
            });
        }
    });
    if let Some(error) = failed.into_inner().unwrap_or_else(PoisonError::into_inner) {
        drop(made);
        let _ = std::fs::remove_file(&beside);
        return Err(error);
    }
    made.sync_all()?;
    // Last: a file cut off before this has no head.
    write_at(&made, 0, &[&BUILT[..], &pack.id].concat())?;
    made.sync_all()?;
    drop(made);
    std::fs::rename(&beside, out)
}

fn write_at(file: &File, mut at: u64, mut bytes: &[u8]) -> Result<()> {
    while !bytes.is_empty() {
        let n = file.seek_write(bytes, at)?;
        if n == 0 {
            return Err(std::io::ErrorKind::WriteZero.into());
        }
        bytes = &bytes[n..];
        at += n as u64;
    }
    Ok(())
}

/// A file open several times: one handle runs one read at a time, and the
/// title's streaming threads would wait for each other's.
struct Shared {
    files: Vec<File>,
    next: AtomicUsize,
}

impl Shared {
    fn open(path: &Path) -> Result<Shared> {
        let files = (0..8).map(|_| File::open(path)).collect::<Result<_>>()?;
        Ok(Shared { files, next: AtomicUsize::new(0) })
    }

    fn file(&self) -> &File {
        &self.files[self.next.fetch_add(1, Relaxed) % self.files.len()]
    }
}

/// The pack in use: which read start belongs to which made bytes.
struct Cars {
    pack: Pack,
    changes: Shared,
    built: Shared,
    /// For each archive: start of a read, to where its bytes are in `built`
    /// and how many follow.
    starts: Vec<HashMap<u64, (u64, u32)>>,
}

impl Cars {
    fn open(pack: &Path, built: &Path) -> Result<Cars> {
        let changes = Shared::open(pack)?;
        let pack = Pack::open(pack)?;
        pack.is_built(built).ok_or_else(|| bad("the badges are not made yet"))?;
        let built = Shared::open(built)?;
        let mut starts = vec![HashMap::new(); pack.archives.len()];
        let mut at = BUILT_HEAD;
        for (archive, part) in pack.parts() {
            for s in &part.starts {
                starts[archive].insert(part.at + u64::from(*s), (at + u64::from(*s), part.len - s));
            }
            at += u64::from(part.len);
        }
        Ok(Cars { pack, changes, built, starts })
    }

    /// Whether a read of `len` at `offset` is one of a changed file.
    fn part(&self, archive: usize, offset: u64, len: usize) -> Option<u64> {
        self.starts[archive].get(&offset).filter(|(_, left)| len <= *left as usize).map(|(at, _)| *at)
    }

    /// The tables' share of a read that has the game's bytes in `out`.
    fn tables(&self, archive: usize, offset: u64, out: &mut [u8]) -> Result<bool> {
        let tables = &self.pack.archives[archive].tables;
        let end = offset + out.len() as u64;
        let first = tables.partition_point(|t| t.at + u64::from(t.len) <= offset);
        let mut any = false;
        for t in tables[first..].iter().take_while(|t| t.at < end) {
            let (from, to) = (t.at.max(offset), (t.at + u64::from(t.len)).min(end));
            let change = read_at(self.changes.file(), t.data + (from - t.at), (to - from) as usize)?;
            out[(from - offset) as usize..(to - offset) as usize].iter_mut().zip(&change).for_each(|(b, c)| *b ^= c);
            any = true;
        }
        Ok(any)
    }
}

static CARS: OnceLock<Cars> = OnceLock::new();
static STOPPED: AtomicBool = AtomicBool::new(false);

/// The title refuses changed tables: it gets its own files.
pub fn stop() {
    STOPPED.store(true, Relaxed);
}

fn cars() -> Option<&'static Cars> {
    CARS.get().filter(|_| !STOPPED.load(Relaxed))
}

/// Gets the badges and names ready for the title in `game`: makes the
/// changed files if they are not there yet, and checks the archives. All or
/// nothing: a changed table without its files, or the other way round, would
/// break the title's loading. The title must accept changed tables first
/// (`larp`'s `hooks::car_tables`, which calls this).
pub fn start(game: &Path, cache: &Path) -> bool {
    if !std::env::var("LARP_CAR_LOGOS").is_ok_and(|v| v.trim() == "1") {
        return false;
    }
    let Some(pack) = std::env::var_os("LARP_CAR_MODELS_FILE").map(PathBuf::from) else {
        return false;
    };
    let built = cache.join("car-badges.bin");
    let shown = AtomicUsize::new(usize::MAX);
    let ready = build(&pack, game, &built, |done, all| {
        let percent = done * 100 / all;
        if shown.swap(percent, Relaxed) != percent {
            // The launcher shows lines with this tag.
            println!("kestrel preload: Preparing the car badges, only once: {percent}%");
        }
    })
    .and_then(|()| Cars::open(&pack, &built))
    .and_then(|cars| {
        for a in &cars.pack.archives {
            if !cars.pack.fits(a, &File::open(game.join(&a.name))?)? {
                return Err(bad(format!("{} is of another version of the game", a.name)));
            }
        }
        Ok(cars)
    });
    match ready {
        Ok(cars) => {
            println!("car badges     {} files changed", cars.pack.parts().count());
            CARS.set(cars).is_ok()
        }
        Err(why) => {
            println!("car badges     off: {why}; the game keeps its own");
            false
        }
    }
}

/// Whether the mod's own loader is in the process: it does all this itself.
pub(crate) fn mod_loader() -> bool {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    let name: Vec<u16> = "carswap.dll\0".encode_utf16().collect();
    // SAFETY: a NUL-terminated name; the handle is only compared.
    !unsafe { GetModuleHandleW(name.as_ptr()) }.is_null()
}

/// An archive of the title with changes in it.
#[derive(Clone, Copy)]
pub(crate) struct Changed {
    cars: &'static Cars,
    archive: usize,
}

/// The changes of the file the title opened as `path`, if any. `size` is
/// asked for only where the name fits.
pub(crate) fn of(path: &str, size: impl FnOnce() -> Option<u64>) -> Option<Changed> {
    let cars = cars()?;
    let path = path.to_lowercase().replace('\\', "/");
    let archives = &cars.pack.archives;
    let archive = archives
        .iter()
        .position(|a| path.strip_suffix(a.name.as_str()).is_some_and(|before| before.is_empty() || before.ends_with('/')))?;
    if size() != Some(archives[archive].size) {
        return None;
    }
    if mod_loader() {
        tracing::info!(path, "car badges and names: the logo mod is loaded and does this itself");
        return None;
    }
    tracing::info!(path, "car badges and names: in use");
    Some(Changed { cars, archive })
}

impl Changed {
    /// Fills `out` if the read at `offset` is one of a changed file.
    pub(crate) fn part(&self, offset: u64, out: &mut [u8]) -> Option<Result<()>> {
        let at = self.cars.part(self.archive, offset, out.len())?;
        Some(fill(self.cars.built.file(), at, out))
    }

    /// Changes the tables in `out`, which holds the game's bytes.
    pub(crate) fn tables(&self, offset: u64, out: &mut [u8]) -> Result<bool> {
        self.cars.tables(self.archive, offset, out)
    }

    /// Tells one set of changes from another.
    pub(crate) fn tag(&self) -> u64 {
        self.cars.pack.id.iter().take(8).fold(0, |v, b| v << 8 | u64::from(*b))
    }

    /// Whether a read gets anything but the game's bytes.
    pub(crate) fn touches(&self, offset: u64, len: usize) -> bool {
        let end = offset + len as u64;
        self.cars.part(self.archive, offset, len).is_some()
            || self.cars.pack.archives[self.archive].tables.iter().any(|t| t.at < end && t.at + u64::from(t.len) > offset)
    }
}

/// The title's own handles of changed archives (its synchronous reads).
static HANDLES: RwLock<Vec<(usize, Changed)>> = RwLock::new(Vec::new());
static ANY: AtomicBool = AtomicBool::new(false);

/// A file the title opened. The value of a closed handle comes back for
/// another file, so every handle is looked at once one is kept.
pub(crate) fn opened(handle: *mut core::ffi::c_void, path: impl FnOnce() -> String) {
    use windows_sys::Win32::Storage::FileSystem::GetFileSizeEx;
    if cars().is_none() || handle.is_null() || handle as isize == -1 {
        return;
    }
    let changed = of(&path(), || {
        let mut size = 0;
        // SAFETY: an open handle and a local for the size.
        (unsafe { GetFileSizeEx(handle.cast(), &mut size) } != 0).then_some(size as u64)
    });
    if changed.is_none() && !ANY.load(Relaxed) {
        return;
    }
    let mut handles = HANDLES.write().unwrap_or_else(PoisonError::into_inner);
    handles.retain(|(h, _)| *h != handle as usize);
    if let Some(changed) = changed {
        handles.push((handle as usize, changed));
        ANY.store(true, Relaxed);
    }
}

/// The changes of the title's handle.
pub(crate) fn handle(handle: *mut core::ffi::c_void) -> Option<Changed> {
    if !ANY.load(Relaxed) {
        return None;
    }
    let handles = HANDLES.read().unwrap_or_else(PoisonError::into_inner);
    handles.iter().find(|(h, _)| *h == handle as usize).map(|(_, c)| *c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lists() -> Vec<Archive> {
        let part = Part {
            at: 100,
            len: 60,
            hash: [7; 16],
            starts: vec![0, 16],
            sources: vec![Source { at: 116, stored: 20, len: 40, zlib: true }],
            pieces: vec![Piece { at: 16, stored: 30, plain: 50, level: 9 }],
            data: 300,
            ops: (4, 5),
            inserts: (6, 7),
        };
        vec![Archive { name: "levels.rpf".into(), size: 1000, tables: vec![Table { at: 10, len: 20, data: 200, check: [1; 16] }], parts: vec![part] }]
    }

    #[test]
    fn lists_come_back_and_damage_is_refused() {
        let bytes = write_lists(&lists());
        assert_eq!(read_lists(&bytes, 400).unwrap(), lists());
        for cut in 0..bytes.len() {
            assert!(read_lists(&bytes[..cut], 400).is_none(), "cut at {cut}");
        }
        assert!(read_lists(&bytes, 305).is_none(), "data past the end");
        let mut far = lists();
        far[0].parts[0].pieces[0].at = 40;
        assert!(read_lists(&write_lists(&far), 400).is_none(), "a piece past its file");
    }

    #[test]
    fn recipes_copy_insert_and_jump() {
        // 4 copied, 2 inserted, back by 3; 3 copied, nothing, on.
        assert_eq!(apply(b"abcdefgh", &[4, 2, 5, 3, 0, 0], b"XY").unwrap(), b"abcdXYbcd");
        assert!(apply(b"abc", &[4, 0, 0], b"").is_none(), "past the old bytes");
        assert!(apply(b"abc", &[1, 1, 0], b"").is_none(), "nothing to insert");
        assert!(apply(b"abc", &[1, 0, 0], b"X").is_none(), "bytes left over");
        assert!(apply(b"abc", &[1, 0, 9, 1, 0, 0], b"").is_none(), "a jump before the start");
    }

    /// A small game, its pack, the build and every read of it.
    #[test]
    fn a_made_file_is_read_from_its_starts_and_tables_change_in_place() {
        let dir = std::env::temp_dir().join(format!("kxr-cars-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let old: Vec<u8> = (0..5000u32).map(|i| (i * i / 7) as u8).collect();
        let packed = miniz_oxide::deflate::compress_to_vec_zlib(&old, 6);
        let mut game = vec![0x55u8; 64];
        game.resize(80, 0);
        game.extend(&packed);
        game.resize(20_000, 0xEE);
        std::fs::write(dir.join("a.rpf"), &game).unwrap();

        let mut new = old[..1000].to_vec();
        new.extend([9; 300]);
        new.extend(&old[1000..]);
        let stream = miniz_oxide::deflate::compress_to_vec_zlib(&new, 9);
        let mut made = vec![0; 16];
        made.extend(&stream);
        let table: Vec<u8> = (0..32).collect();

        let ops: Vec<u8> = [&[0xE8, 7, 0xAC, 2, 0][..], &[0xA0, 31, 0, 0]].concat();
        let deflate = |b: &[u8]| miniz_oxide::deflate::compress_to_vec(b, 9);
        let (o, i) = (deflate(&ops), deflate(&[9; 300]));
        let mut archive = Archive {
            name: "a.rpf".into(),
            size: game.len() as u64,
            tables: vec![Table { at: 8, len: 32, data: 0, check: hash16(&game[8..40]) }],
            parts: vec![Part {
                at: 64,
                len: made.len() as u32,
                hash: hash16(&made),
                starts: vec![0, 16],
                sources: vec![Source { at: 80, stored: packed.len() as u32, len: 5000, zlib: true }],
                pieces: vec![Piece { at: 16, stored: stream.len() as u32, plain: new.len() as u32, level: 9 }],
                data: 0,
                ops: (o.len() as u32, ops.len() as u32),
                inserts: (i.len() as u32, 300),
            }],
        };
        let base = 16 + write_lists(std::slice::from_ref(&archive)).len() as u64;
        archive.tables[0].data = base;
        archive.parts[0].data = base + 32;
        let lists = write_lists(std::slice::from_ref(&archive));
        let change: Vec<u8> = table.iter().zip(&game[8..40]).map(|(a, b)| a ^ b).collect();
        let file = [&MAGIC[..], &(lists.len() as u64).to_le_bytes(), &lists, &change, &o, &i].concat();
        let (pack, out) = (dir.join("cars.bin"), dir.join("built.bin"));
        std::fs::write(&pack, file).unwrap();

        assert!(Cars::open(&pack, &out).is_err(), "not made yet");
        build(&pack, &dir, &out, |_, _| {}).unwrap();
        let cars = Cars::open(&pack, &out).unwrap();
        for (start, len) in [(0, 16), (16, stream.len()), (0, made.len())] {
            let mut got = vec![0; len];
            fill(cars.built.file(), cars.part(0, 64 + start as u64, len).unwrap(), &mut got).unwrap();
            assert_eq!(got, made[start..start + len]);
        }
        assert!(cars.part(0, 65, 4).is_none(), "no start of a read");
        assert!(cars.part(0, 64, made.len() + 1).is_none(), "ends later");
        for from in 0..60 {
            for to in from + 1..=60 {
                let mut got = game[from..to].to_vec();
                assert_eq!(cars.tables(0, from as u64, &mut got).unwrap(), from < 40 && to > 8);
                for (k, b) in got.iter().enumerate() {
                    let at = from + k;
                    assert_eq!(*b, if (8..40).contains(&at) { table[at - 8] } else { game[at] });
                }
            }
        }
        drop(cars);

        // Another version of the game: nothing is made.
        std::fs::remove_file(&out).unwrap();
        game[9] ^= 1;
        std::fs::write(dir.join("a.rpf"), &game).unwrap();
        assert!(build(&pack, &dir, &out, |_, _| {}).is_err());
        assert!(!out.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
