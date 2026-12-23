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
//!
//! A trial runs the slower way half its time, which shows: on a 5900X with
//! an RX 7900 XTX the title's threads took 6 ms a frame longer in each of 60
//! windows, so every minute had six slow seconds in turn with fast ones. So a
//! trial ends as soon as [`CLEAR_PAIRS`] pairs all say the same, by
//! [`CLEAR`] on average, and each clear trial that finds the same way again doubles the
//! time to the next, from twice [`HOLD`] up to [`LONGEST_HOLD`]. A trial with
//! too few pairs of a like load says nothing: the way kept before it stays
//! (on a drive through a city one such trial gave a minute to the slower way).

use std::time::{Duration, Instant};

/// How long each way is tried at a time.
pub(super) const WINDOW: Duration = Duration::from_millis(1000);
/// What of a window is not counted: lists recorded before the switch are
/// still being submitted.
const SETTLE: Duration = Duration::from_millis(200);
/// Windows of each way per trial.
pub(super) const PAIRS: usize = 6;
/// How long the better way is kept before the next trial, if it did not win
/// clearly.
pub(super) const HOLD: Duration = Duration::from_secs(60);
/// The longest a way that keeps winning clearly is kept.
const LONGEST_HOLD: Duration = Duration::from_secs(16 * 60);
/// The share by which a way must score better on average to win clearly.
const CLEAR: f64 = 0.10;
/// Pairs that end a trial early if one way won them all, and clearly.
const CLEAR_PAIRS: usize = 2;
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
    /// One way won clearly ([`CLEAR`]): the median, and every pair but at
    /// most one of a whole trial.
    clear: bool,
    /// There were enough pairs to say anything.
    enough: bool,
    /// How long it is kept.
    pub(super) hold: Duration,
}

/// The scores of the pairs that can be compared, deferring's over the other's.
fn ratios(pairs: &[(Window, Window)]) -> Vec<f64> {
    pairs
        .iter()
        .filter_map(|(on, off)| {
            let (a, b) = (on.score()?, off.score()?);
            let (da, db) = (on.draws(), off.draws());
            ((da - db).abs() <= LIKE_DRAWS * da.max(db)).then_some(a / b)
        })
        .collect()
}

/// Whether a score (deferring's over the other's) is better one way or the
/// other by `share`.
fn beyond(ratio: f64, share: f64) -> bool {
    ratio < 1.0 - share || 1.0 / ratio < 1.0 - share
}

/// Of `ratios`, the most that say the same way by [`MARGIN`].
fn agreeing(ratios: &[f64]) -> usize {
    let won = ratios.iter().filter(|&&r| r < 1.0 - MARGIN).count();
    let lost = ratios.iter().filter(|&&r| 1.0 / r < 1.0 - MARGIN).count();
    won.max(lost)
}

/// Whether the pairs so far settle a trial: enough of them, all won by the
/// same way, and clearly on average. (Of 240 trials in recorded drives, 202
/// were settled after two pairs, and none against the whole trial.)
fn settled(pairs: &[(Window, Window)]) -> bool {
    let ratios = ratios(pairs);
    let n = ratios.len();
    n >= CLEAR_PAIRS && agreeing(&ratios) == n && beyond(ratios.iter().sum::<f64>() / n as f64, CLEAR)
}

/// Decides from pairs of (deferring, not) windows.
pub(super) fn verdict(pairs: &[(Window, Window)]) -> Verdict {
    let mut ratios = ratios(pairs);
    let agreeing = agreeing(&ratios);
    let wins = ratios.iter().filter(|&&r| r < 1.0 - MARGIN).count();
    ratios.sort_by(f64::total_cmp);
    let n = ratios.len();
    let ratio = if n == 0 { 1.0 } else if n % 2 == 1 { ratios[n / 2] } else { (ratios[n / 2 - 1] + ratios[n / 2]) / 2.0 };
    // Most pairs, and at least half the trial's (a trial of few usable
    // pairs keeps the title's threads).
    let settled = settled(pairs);
    let enough = settled || n * 2 >= PAIRS;
    let defer = enough && wins * 2 > n && ratio < 1.0 - MARGIN;
    let clear = settled || (n * 2 >= PAIRS && agreeing + 1 >= n && beyond(ratio, CLEAR));
    Verdict { defer, pairs: n, wins, ratio, clear, enough, hold: HOLD }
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
    /// The way that won the last trial clearly, and how long it was kept.
    kept: Option<(bool, Duration)>,
    /// The way the last trial with enough pairs chose.
    chosen: Option<bool>,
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
            kept: None,
            chosen: None,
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
                if pairs.len() < PAIRS && !(self.defer && settled(pairs)) {
                    return None;
                }
                let mut v = verdict(pairs);
                if self.first_scene && v.pairs == 0 {
                    self.defer = true;
                    self.phase = Phase::Warming { since: None };
                    return None;
                }
                self.first_scene = false;
                if v.clear {
                    let before = self.kept.filter(|&(way, _)| way == v.defer).map_or(HOLD, |(_, hold)| hold);
                    v.hold = (before * 2).min(LONGEST_HOLD);
                }
                if v.enough {
                    self.kept = v.clear.then_some((v.defer, v.hold));
                    self.chosen = Some(v.defer);
                } else if let Some(way) = self.chosen {
                    v.defer = way;
                }
                self.defer = v.defer;
                self.phase = Phase::Keeping { until: now + v.hold };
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
        assert_eq!(v[0].pairs, CLEAR_PAIRS);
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
        assert_eq!(v[0].pairs, CLEAR_PAIRS);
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
        // Better, but not clearly: a whole trial, and the shortest hold.
        let v = run(&mut a, &mut at, &mut drawn, 12.5, |defer, _| (if defer { 25.0 } else { 27.0 }, 6000));
        assert_eq!(v.len(), 1);
        assert!(v[0].defer, "{v:?}");
        assert_eq!((v[0].pairs, v[0].hold), (PAIRS, HOLD));
        // Kept: no trial (no switching) until the hold ends.
        let mut switched = false;
        let end = at + HOLD - Duration::from_secs(2);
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

    #[test]
    fn a_way_that_keeps_winning_clearly_is_tried_ever_more_rarely() {
        for ours_better in [true, false] {
            let (mut at, mut drawn) = (Instant::now(), 0);
            let mut a = Adapt::new(at);
            let (mut slow, mut frames) = (0.0, 0.0);
            let v = run(&mut a, &mut at, &mut drawn, 3600.0, |defer, _| (if defer == ours_better { 22.0 } else { 28.0 }, 5000));
            let holds: Vec<u64> = v.iter().map(|v| v.hold.as_secs() / 60).collect();
            assert_eq!(holds, [2, 4, 8, 16, 16, 16], "{v:?}");
            assert!(v.iter().all(|v| v.defer == ours_better && v.pairs == CLEAR_PAIRS));
            // Two seconds or so of the slower way a trial.
            run(&mut a, &mut at, &mut drawn, 1200.0, |defer, _| {
                let ms = if defer == ours_better { 22.0 } else { 28.0 };
                (ms, 5000)
            });
            let mut last = at;
            let end = at + Duration::from_secs(1200);
            while at < end {
                let ms = if a.defer() == ours_better { 22.0 } else { 28.0 };
                at += Duration::from_secs_f64(ms / 1000.0);
                drawn += 5000;
                a.frame(at, drawn);
                let took = (at - last).as_secs_f64();
                last = at;
                frames += took;
                if ms > 25.0 { slow += took; }
            }
            assert!(slow <= 4.5, "{slow} of {frames}");
        }
    }

    #[test]
    fn a_change_of_the_better_way_goes_back_to_short_holds() {
        let (mut at, mut drawn) = (Instant::now(), 0);
        let mut a = Adapt::new(at);
        let v = run(&mut a, &mut at, &mut drawn, 300.0, |defer, _| (if defer { 22.0 } else { 28.0 }, 5000));
        assert_eq!(v.iter().map(|v| v.hold.as_secs()).collect::<Vec<_>>(), [120, 240]);
        let v = run(&mut a, &mut at, &mut drawn, 200.0, |defer, _| (if defer { 28.0 } else { 22.0 }, 5000));
        assert!(!v.is_empty() && !v[0].defer, "{v:?}");
        assert_eq!(v[0].hold.as_secs(), 120);
    }

    #[test]
    fn a_trial_with_too_few_like_pairs_keeps_the_way_before_it() {
        for ours_better in [true, false] {
            let (mut at, mut drawn) = (Instant::now(), 0);
            let mut a = Adapt::new(at);
            let ms = |defer| if defer == ours_better { 22.0 } else { 28.0 };
            let v = run(&mut a, &mut at, &mut drawn, 100.0, |defer, _| (ms(defer), 5000));
            assert_eq!(v.len(), 1);
            assert_eq!((v[0].defer, v[0].hold.as_secs()), (ours_better, 120));
            // The load differs from each window to the next.
            let v = run(&mut a, &mut at, &mut drawn, 60.0, |defer, _| (ms(defer), if defer { 3000 } else { 6000 }));
            assert_eq!(v.len(), 1, "{v:?}");
            assert_eq!((v[0].pairs, v[0].defer, v[0].hold), (0, ours_better, HOLD));
            assert_eq!(a.defer(), ours_better);
            // A trial that can tell goes on from the hold there was.
            let v = run(&mut a, &mut at, &mut drawn, 60.0, |defer, _| (ms(defer), 5000));
            assert_eq!(v.len(), 1, "{v:?}");
            assert_eq!((v[0].defer, v[0].hold.as_secs()), (ours_better, 240));
        }
    }

    #[test]
    fn pairs_that_disagree_do_not_end_a_trial_early() {
        let w = |ms: f64| Window { frames: 40, ms: 40.0 * ms, steps: 0.0, steps_n: 39, draws: 40.0 * 5000.0 };
        assert!(!settled(&[(w(22.0), w(28.0))]));
        assert!(settled(&[(w(22.0), w(28.0)); 2]));
        assert!(settled(&[(w(28.0), w(22.0)); 2]));
        assert!(!settled(&[(w(22.0), w(28.0)), (w(28.0), w(22.0))]));
        // One weak pair beside a clear one settles it; a tie does not.
        assert!(settled(&[(w(22.0), w(28.0)), (w(22.0), w(23.0))]));
        assert!(!settled(&[(w(22.0), w(28.0)), (w(22.0), w(22.0))]));
        assert!(!settled(&[(w(22.0), w(23.0)); 2]));
        // One pair that disagrees with five leaves a whole trial clear.
        let mut pairs = vec![(w(22.0), w(28.0)); 5];
        pairs.insert(0, (w(23.0), w(22.0)));
        let v = verdict(&pairs);
        assert!(v.defer && v.clear, "{v:?}");
    }
}
