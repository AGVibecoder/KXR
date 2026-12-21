//! `LARP_DEFER_LISTS=auto`: whether threads of ours translate the lists
//! written down, chosen by trying both while the title runs.
//!
//! Why: testers' A/Bs of the deferral (larpcity/larp#2837) split by machine.
//! Where cores sit idle (an 18-core Xeon, 12- and 16-core Ryzens under
//! Linux, X3D parts) our threads take the translation off the title's
//! render workers and frames are 12-24% shorter. Where the title already
//! keeps the cores busy (a 5700G, a 5900X under Windows with an RTX 4090),
//! our threads compete with the title's, the submission waits for a list a
//! descheduled thread of ours holds, and frames come long and short in turn.
//! Neither core counts nor cache sizes told the two apart beforehand; the
//! frames themselves do.
//!
//! How: the lists are always written down (`thin`); what changes is who
//! translates a chunk handed over. Deferring, threads of ours do; not, the
//! title's thread that recorded it does, at once, as before the deferral
//! (`Front::hand_over`). The switch takes effect at the next chunk, keeps
//! the chunks of a list in order (a list already with a thread of ours
//! stays with it) and needs no other change to a list.
//!
//! [`Adapt`] tries each way for a [`WINDOW`] in turn, [`PAIRS`] times, then
//! keeps the faster for [`HOLD`] and tries again. A window is scored by its
//! mean frame time plus half the mean change from one frame to the next
//! (uneven frames count against a way even when the mean is shorter). Only
//! neighbouring windows of a like load are compared (draws a frame within
//! [`LIKE_DRAWS`]), as the title's load moves with the camera. Deferring is
//! kept only if it wins by [`MARGIN`] in most pairs; a tie keeps the title's
//! threads, which costs less processor time.

use std::time::{Duration, Instant};

/// How long each way is tried at a time.
pub(super) const WINDOW: Duration = Duration::from_millis(1000);
/// What of a window is not counted: lists recorded before the switch are
/// still being submitted.
const SETTLE: Duration = Duration::from_millis(200);
/// Windows of each way per trial.
pub(super) const PAIRS: usize = 6;
/// How long the better way is kept before the next trial.
pub(super) const HOLD: Duration = Duration::from_secs(60);
/// Neighbouring windows are compared only if their draws a frame are within
/// this share of each other.
const LIKE_DRAWS: f64 = 0.20;
/// Below this many draws a frame (menus, loading screens) a window says
/// nothing about the world and is not counted.
const FEW_DRAWS: f64 = 500.0;
/// The share by which deferring must score better in a pair to count as a
/// win.
const MARGIN: f64 = 0.03;
/// The weight of the frame-to-frame change in a window's score.
const UNEVEN: f64 = 0.5;

/// A window's frames.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Window {
    frames: u32,
    /// Sum of the frame times, ms.
    ms: f64,
    /// Sum of the changes from one frame time to the next, ms.
    steps: f64,
    steps_n: u32,
    draws: f64,
}

impl Window {
    fn add(&mut self, ms: f64, step: Option<f64>, draws: f64) {
        self.frames += 1;
        self.ms += ms;
        self.draws += draws;
        if let Some(step) = step {
            self.steps += step;
            self.steps_n += 1;
        }
    }

    fn draws(&self) -> f64 {
        self.draws / f64::from(self.frames.max(1))
    }

    /// Mean frame time plus [`UNEVEN`] times the mean change from one frame
    /// to the next, ms; `None` if the window says nothing.
    fn score(&self) -> Option<f64> {
        if self.frames < 3 || self.draws() < FEW_DRAWS {
            return None;
        }
        let mean = self.ms / f64::from(self.frames);
        let uneven = if self.steps_n > 0 { self.steps / f64::from(self.steps_n) } else { 0.0 };
        Some(mean + UNEVEN * uneven)
    }
}

/// What a trial found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Verdict {
    pub(super) defer: bool,
    /// Pairs compared, and of them those deferring won.
    pub(super) pairs: usize,
    pub(super) wins: usize,
    /// Median over the pairs of the score with our threads over the score
    /// without (below 1: deferring better).
    pub(super) ratio: f64,
}

/// Decides from pairs of (deferring, not) windows.
pub(super) fn verdict(pairs: &[(Window, Window)]) -> Verdict {
    let mut ratios: Vec<f64> = pairs
        .iter()
        .filter_map(|(on, off)| {
            let (a, b) = (on.score()?, off.score()?);
            let (da, db) = (on.draws(), off.draws());
            ((da - db).abs() <= LIKE_DRAWS * da.max(db)).then_some(a / b)
        })
        .collect();
    let wins = ratios.iter().filter(|&&r| r < 1.0 - MARGIN).count();
    ratios.sort_by(f64::total_cmp);
    let n = ratios.len();
    let ratio = if n == 0 { 1.0 } else if n % 2 == 1 { ratios[n / 2] } else { (ratios[n / 2 - 1] + ratios[n / 2]) / 2.0 };
    // Most pairs, and at least half the trial's (a trial of few usable
    // pairs keeps the title's threads).
    let defer = n * 2 >= PAIRS && wins * 2 > n && ratio < 1.0 - MARGIN;
    Verdict { defer, pairs: n, wins, ratio }
}

#[derive(Debug)]
enum Phase {
    /// N3 starts on workers until a sustained scene replaces menu/loading draws.
    Warming { since: Option<Instant> },
    /// Trying: the window under way, deferring or not, and the windows so
    /// far (deferring's waits for its pair).
    Trying { since: Instant, defer: bool, window: Window, waiting: Option<Window>, pairs: Vec<(Window, Window)> },
    /// Keeping a way until `until`.
    Keeping { until: Instant },
}

/// The controller: told of each presented frame, says which way to
/// translate.
#[derive(Debug)]
pub(super) struct Adapt {
    last_stall: Option<Instant>,
    relief_until: Option<Instant>,
    relief_count: u32,
    first_scene: bool,
    defer: bool,
    phase: Phase,
    last: Option<Instant>,
    last_ms: Option<f64>,
    drawn: Option<u64>,
}

impl Adapt {
    /// Starts trying at `now`, deferring first.
    pub(super) fn new(now: Instant) -> Self {
        Adapt {
            last_stall: None,
            relief_until: None,
            relief_count: 0,
            first_scene: false,
            defer: true,
            phase: Phase::Trying { since: now, defer: true, window: Window::default(), waiting: None, pairs: Vec::new() },
            last: None,
            last_ms: None,
            drawn: None,
        }
    }

    pub(super) fn for_gameplay(now: Instant) -> Self {
        Self { first_scene: true, phase: Phase::Warming { since: None }, ..Self::new(now) }
    }

    /// Whether threads of ours translate now.
    pub(super) fn defer(&self) -> bool {
        self.defer
    }

    // N9 changes only the effective handoff during a worker hold. Leave
    // paired trials and the normal 60 s decision untouched. Never take
    // ownership away from a worker that already owns a recording.
    pub(super) fn after_wait(&mut self, now: Instant, stalled: bool) -> bool {
        if !self.defer || !matches!(self.phase, Phase::Keeping { .. }) {
            self.last_stall = None;
            self.relief_until = None;
            return self.defer;
        }
        if self.relief_until.is_some_and(|end| now < end) {
            return false;
        }
        self.relief_until = None;
        if stalled && self.last_ms.is_some_and(|ms| (45.0..150.0).contains(&ms)) {
            let previous = self.last_stall.replace(now);
            if previous.is_some_and(|t| now.saturating_duration_since(t) <= Duration::from_millis(500)) {
                self.last_stall = None;
                self.relief_until = Some(now + Duration::from_secs(2));
                self.relief_count += 1;
                if self.relief_count.is_power_of_two() {
                    eprintln!("N9: {} translation relief windows", self.relief_count);
                }
                return false;
            }
        }
        true
    }

    /// A frame presented at `now`, with `drawn` draws counted so far. A
    /// verdict when a trial ends.
    pub(super) fn frame(&mut self, now: Instant, drawn: u64) -> Option<Verdict> {
        let ms = self.last.map(|l| now.saturating_duration_since(l).as_secs_f64() * 1000.0);
        let draws = self.drawn.map(|d| drawn.saturating_sub(d) as f64);
        let step = match (ms, self.last_ms) {
            (Some(a), Some(b)) => Some((a - b).abs()),
            _ => None,
        };
        self.last = Some(now);
        self.last_ms = ms;
        self.drawn = Some(drawn);
        match &mut self.phase {
            Phase::Warming { since } => {
                if draws.is_some_and(|n| n >= FEW_DRAWS) && ms.is_some_and(|t| t < 250.0) {
                    if now.saturating_duration_since(*since.get_or_insert(now)) >= WINDOW {
                        self.phase = Phase::Trying {
                            since: now, defer: true, window: Window::default(), waiting: None, pairs: Vec::new(),
                        };
                        tracing::info!("adaptive: first gameplay trial started");
                    }
                } else {
                    *since = None;
                }
                None
            }
            Phase::Keeping { until } => {
                if now >= *until {
                    self.defer = true;
                    self.phase = Phase::Trying {
                        since: now,
                        defer: true,
                        window: Window::default(),
                        waiting: None,
                        pairs: Vec::new(),
                    };
                }
                None
            }
            Phase::Trying { since, defer, window, waiting, pairs } => {
                let into = now.saturating_duration_since(*since);
                if let (Some(ms), Some(draws)) = (ms, draws)
                    && into >= SETTLE
                {
                    window.add(ms, step, draws);
                }
                if into < WINDOW {
                    return None;
                }
                let done = std::mem::take(window);
                if *defer {
                    *waiting = Some(done);
                } else if let Some(on) = waiting.take() {
                    pairs.push((on, done));
                }
                *defer = !*defer;
                *since = now;
                self.defer = *defer;
                if pairs.len() < PAIRS {
                    return None;
                }
                let v = verdict(pairs);
                if self.first_scene && v.pairs == 0 {
                    self.defer = true;
                    self.phase = Phase::Warming { since: None };
                    return None;
                }
                self.first_scene = false;
                self.defer = v.defer;
                self.phase = Phase::Keeping { until: now + HOLD };
                Some(v)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n9_only_reacts_to_repeated_long_wait_frames_in_worker_holds() {
        let start = Instant::now();
        let t = |ms| start + Duration::from_millis(ms);
        let mut a = Adapt::for_gameplay(start);
        a.last_ms = Some(60.0);
        assert!(a.after_wait(t(0), true));
        a.phase = Phase::Keeping { until: t(60_000) };
        assert!(a.after_wait(t(100), true));
        assert!(a.after_wait(t(200), false));
        a.last_ms = Some(22.0);
        assert!(a.after_wait(t(250), true));
        a.last_ms = Some(60.0);
        assert!(a.after_wait(t(700), true));
        assert!(!a.after_wait(t(800), true));
        assert!(!a.after_wait(t(2799), false));
        assert!(a.after_wait(t(2800), false));
        assert_eq!(a.relief_count, 1);
        assert!(a.after_wait(t(3000), true));
        assert!(!a.after_wait(t(3100), true));
        a.phase = Phase::Trying { since: t(3200), defer: true, window: Window::default(), waiting: None, pairs: vec![] };
        assert!(a.after_wait(t(3200), true));
        a.defer = false;
        assert!(!a.after_wait(t(3300), true));
    }

    /// Frames of `ms` each (alternating `ms + jitter` and `ms - jitter`) with
    /// `draws` draws, deferring or not, for `secs` seconds from `at`.
    fn run(a: &mut Adapt, at: &mut Instant, drawn: &mut u64, secs: f64, frame: impl Fn(bool, u64) -> (f64, u64)) -> Vec<Verdict> {
        let end = *at + Duration::from_secs_f64(secs);
        let mut out = Vec::new();
        let mut n = 0;
        while *at < end {
            let (ms, draws) = frame(a.defer(), n);
            n += 1;
            *at += Duration::from_secs_f64(ms / 1000.0);
            *drawn += draws;
            out.extend(a.frame(*at, *drawn));
        }
        out
    }

    #[test]
    fn gameplay_start_skips_the_menu_and_loading_bursts() {
        let (mut now, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::for_gameplay(now);
        let v = run(&mut a, &mut now, &mut drawn, 100.0, |defer, n| {
            assert!(defer);
            (16.0, if n % 50 == 0 { 12000 } else { 12 })
        });
        assert!(v.is_empty());
        let v = run(&mut a, &mut now, &mut drawn, 15.0, |defer, _| (if defer { 20.0 } else { 30.0 }, 6200));
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].pairs, PAIRS);
        assert!(v[0].defer);
    }

    #[test]
    fn empty_first_trial_retries_then_keeps_a_real_title_win() {
        let (mut now, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::for_gameplay(now);
        run(&mut a, &mut now, &mut drawn, 1.2, |_, _| (20.0, 6200));
        assert!(run(&mut a, &mut now, &mut drawn, 14.0, |_, _| (16.0, 10)).is_empty());
        assert!(a.defer());
        let v = run(&mut a, &mut now, &mut drawn, 15.0, |defer, _| (if defer { 30.0 } else { 20.0 }, 6200));
        assert_eq!(v.len(), 1);
        assert!(!v[0].defer);
        assert!(run(&mut a, &mut now, &mut drawn, 50.0, |defer, _| {
            assert!(!defer);
            (20.0, 6200)
        }).is_empty());
    }

    #[test]
    fn deferring_is_kept_where_it_makes_frames_shorter() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(v[0].defer, "{v:?}");
        assert_eq!(v[0].pairs, PAIRS);
        assert!(a.defer());
    }

    #[test]
    fn the_titles_threads_are_kept_where_deferring_is_slower() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 52.0 } else { 48.0 }, 11_700));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(!v[0].defer, "{v:?}");
        assert!(!a.defer());
    }

    #[test]
    fn a_shorter_mean_with_frames_long_and_short_in_turn_loses() {
        // The 5900X + RTX 4090 report: deferring a little shorter on average
        // but each frame 35 ms off the one before.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 16.0, |defer, n| {
            if defer { (if n % 2 == 0 { 30.0 } else { 62.0 }, 12_000) } else { (47.0, 11_800) }
        });
        assert!(!v[0].defer, "{v:?}");
    }

    #[test]
    fn a_tie_keeps_the_titles_threads() {
        // At a frame-rate cap both ways give the same frames.
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |_, _| (16.7, 7000));
        assert!(!v[0].defer, "{v:?}");
    }

    #[test]
    fn menus_and_loading_screens_decide_nothing() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 10.0 } else { 16.0 }, 120));
        assert_eq!(v[0].pairs, 0, "{v:?}");
        assert!(!v[0].defer);
    }

    #[test]
    fn windows_of_unlike_load_are_not_compared() {
        let on = Window { frames: 40, ms: 40.0 * 25.0, steps: 0.0, steps_n: 39, draws: 40.0 * 4000.0 };
        let off = Window { frames: 30, ms: 30.0 * 33.0, steps: 0.0, steps_n: 29, draws: 30.0 * 9000.0 };
        let v = verdict(&[(on, off); PAIRS]);
        assert_eq!(v.pairs, 0);
        assert!(!v.defer);
    }

    #[test]
    fn the_way_is_kept_for_the_hold_then_tried_again() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 14.0, |defer, _| (if defer { 25.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1);
        // Kept: no trial (no switching) until the hold ends.
        let mut switched = false;
        let end = at + HOLD - Duration::from_secs(1);
        while at < end {
            at += Duration::from_millis(25);
            drawn += 6000;
            assert!(a.frame(at, drawn).is_none());
            switched |= !a.defer();
        }
        assert!(!switched);
        // Then tried again, and the second trial ends with a verdict too.
        let v = run(&mut a, &mut at, &mut drawn, 16.0, |defer, _| (if defer { 40.0 } else { 33.0 }, 6000));
        assert_eq!(v.len(), 1, "{v:?}");
        assert!(!v[0].defer);
    }
}
