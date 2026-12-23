//! Test builds only (feature `census`): what the title's draws come to.
//!
//! With `KXR37_DRAW_CENSUS=<file>`, two frames running out of every [`EVERY`] have each draw wrapped in an
//! occlusion query of its own. Once the card is done with them, the file gets a line per pass (its targets):
//! the draws, how many changed no pixel or only a few, and their triangles. A line for the pair says how many
//! of the hidden draws were hidden in the other frame too: only those could be known in advance.

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};

use crate::query::Answers;

const EVERY: u64 = 90;
/// Presents after which every list of a sampled frame has run.
const DONE: u64 = 20;
const RING: u32 = 1 << 18;
/// An answer nobody wrote.
const UNKNOWN: u64 = u64::MAX;

pub(crate) struct Draw {
    /// What it draws into.
    pub pass: String,
    /// The same thing drawn again has the same number: pipeline, geometry, pass.
    pub id: u64,
    pub triangles: u64,
}

struct Seen {
    draw: Draw,
    frame: u64,
    answer: Option<u32>,
}

static SEEN: Mutex<Vec<Seen>> = Mutex::new(Vec::new());
static NEXT: AtomicU32 = AtomicU32::new(0);

fn file() -> Option<&'static Mutex<std::fs::File>> {
    static FILE: OnceLock<Option<Mutex<std::fs::File>>> = OnceLock::new();
    FILE.get_or_init(|| {
        let mut f = std::fs::File::create(std::env::var_os("KXR37_DRAW_CENSUS")?).ok()?;
        let _ = writeln!(f, "frame\tpass\tdraws\tunmeasured\tzero\tto16\tto64\tto256\ttriangles\tzero_triangles\trepeats");
        Some(Mutex::new(f))
    })
    .as_ref()
}

fn answers() -> &'static Arc<Answers> {
    static ANSWERS: OnceLock<Arc<Answers>> = OnceLock::new();
    ANSWERS.get_or_init(|| Arc::new(Answers::of(RING, UNKNOWN)))
}

/// Whether draws recorded now are counted; writes out what is ready.
pub(crate) fn wanted() -> bool {
    if file().is_none() {
        return false;
    }
    let now = crate::queue::presented();
    let at = now % EVERY;
    if at == DONE + 2 {
        report(now);
    }
    now > EVERY && at < 2
}

/// Runs `work`, one draw on `list`, and keeps what it came to.
pub(crate) fn count(list: &crate::host::HostList, draw: Draw, work: impl FnOnce()) {
    open(list, draw);
    work();
    close(list);
}

thread_local! {
    /// The draw between [`open`] and [`close`] has a query of ours.
    static OPEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn open(list: &crate::host::HostList, draw: Draw) {
    if !draw.pass.starts_with("indirect") {
        broken();
    }
    let frame = crate::queue::presented();
    // The title's own query counts this draw: ours would split it.
    let answer = (!list.queries().open()).then(|| NEXT.fetch_add(1, Relaxed) % RING);
    if let Some(at) = answer {
        answers().set(at, UNKNOWN);
        crate::query::census_begin(list, answers(), at);
    }
    OPEN.set(answer.is_some());
    SEEN.lock().unwrap_or_else(|e| e.into_inner()).push(Seen { draw, frame, answer });
}

pub(crate) fn close(list: &crate::host::HostList) {
    if OPEN.take() {
        crate::query::census_end(list);
    }
}
/// What of an indirect draw another could share: hashes of the pipeline, the kinds and addresses of its
/// root views and tables, its root constants, its targets, and the viewport and other fixed state.
pub(crate) struct Setup {
    pub list: usize,
    pub parts: [u64; 5],
    pub kind: u32,
    pub address: u64,
    pub stride: u32,
    pub max: u32,
    pub counted: bool,
    pub us: f64,
}

/// Indirect draws; those right after another of the list with the same: everything and the next record,
/// everything but the record, pipeline, views, constants, targets, fixed state; several records; counted.
static FOLLOW: Mutex<([u64; 10], f64)> = Mutex::new(([0; 10], 0.0));

thread_local! {
    static LAST: std::cell::RefCell<Option<Setup>> = const { std::cell::RefCell::new(None) };
}

/// A draw that is not indirect came between.
pub(crate) fn broken() {
    LAST.set(None);
}

pub(crate) fn follow(now: Setup) {
    let mut f = FOLLOW.lock().unwrap_or_else(|e| e.into_inner());
    f.0[0] += 1;
    f.0[8] += u64::from(now.max > 1);
    f.0[9] += u64::from(now.counted);
    f.1 += now.us;
    LAST.with_borrow_mut(|last| {
        if let Some(b) = last.as_ref().filter(|b| b.list == now.list && b.kind == now.kind && b.stride == now.stride) {
            let all = b.parts == now.parts;
            let next = b.address + u64::from(b.stride) * u64::from(b.max) == now.address;
            f.0[1] += u64::from(all && next);
            f.0[2] += u64::from(all && !next);
            for k in 0..5 {
                f.0[3 + k] += u64::from(b.parts[k] == now.parts[k]);
            }
        }
        *last = Some(now);
    });
}

#[derive(Default)]
struct Pass {    draws: u64,
    unmeasured: u64,
    zero: u64,
    small: [u64; 3],
    triangles: u64,
    zero_triangles: u64,
    repeats: u64,
}

fn report(now: u64) {
    let seen = {
        let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
        if seen.is_empty() {
            return;
        }
        std::mem::take(&mut *seen)
    };
    let mut passes: HashMap<(u64, &str), Pass> = HashMap::new();
    // By identity: per frame of the pair, the draws and those that changed nothing.
    let mut same: HashMap<u64, [[u64; 2]; 2]> = HashMap::new();
    let mut before: HashMap<&str, u64> = HashMap::new();
    for s in &seen {
        let p = passes.entry((s.frame, &s.draw.pass)).or_default();
        p.draws += 1;
        p.triangles += s.draw.triangles;
        p.repeats += u64::from(before.insert(&s.draw.pass, s.draw.id) == Some(s.draw.id));
        let samples = s.answer.map_or(UNKNOWN, |at| answers().get(at));
        let kept = &mut same.entry(s.draw.id).or_default()[(s.frame % EVERY).min(1) as usize];
        kept[0] += 1;
        match samples {
            UNKNOWN => p.unmeasured += 1,
            0 => {
                p.zero += 1;
                p.zero_triangles += s.draw.triangles;
                kept[1] += 1;
            }
            1..=16 => p.small[0] += 1,
            17..=64 => p.small[1] += 1,
            65..=256 => p.small[2] += 1,
            _ => {}
        }
    }
    let Some(file) = file() else { return };
    let mut f = file.lock().unwrap_or_else(|e| e.into_inner());
    for ((frame, pass), p) in &passes {
        let _ = writeln!(
            f,
            "{frame}\t{pass}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            p.draws, p.unmeasured, p.zero, p.small[0], p.small[1], p.small[2], p.triangles, p.zero_triangles, p.repeats
        );
    }
    // Hidden the first time: how many were there again, all hidden, and how many showed.
    let (mut hidden, mut still, mut showed, mut gone) = (0, 0, 0, 0);
    for [first, second] in same.values() {
        if first[0] == 0 || first[0] != first[1] {
            continue;
        }
        hidden += first[1];
        if second[0] == 0 {
            gone += first[1];
        } else if second[0] == second[1] {
            still += first[1];
        } else {
            showed += first[1];
        }
    }
    let _ = writeln!(f, "#pair\t{now}\thidden {hidden}\tstill {still}\tshowed {showed}\tgone {gone}");
    let (n, us) = std::mem::take(&mut *FOLLOW.lock().unwrap_or_else(|e| e.into_inner()));
    let _ = writeln!(
        f,
        "#indirect\t{now}\tall {}\tmerge {}\tsame_other_record {}\tpipeline {}\tviews {}\tconstants {}\ttargets {}\tfixed {}\tseveral {}\tcounted {}\tus {us:.0}",
        n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7], n[8], n[9]
    );
    let _ = f.flush();
}
