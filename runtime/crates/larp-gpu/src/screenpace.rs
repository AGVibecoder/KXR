//! `LARP_SCREEN_PACING=1`, or while the F9 panel shows: when pictures reached the screen, read
//! from the swap chain's frame statistics (DXGI's `GetFrameStatistics`,
//! whose present count goes up as a Present's picture is shown) by a
//! thread of its own every half millisecond. Every five seconds a line:
//! pictures per second on screen, the time between them (median, 95th and
//! 99th percentile, longest), how much one step differs from the next
//! (median, 95th percentile), and the share of steps over one and a half
//! times the median. Pacing as the screen shows it, whoever presents:
//! our pacer, or a swap chain of AMD's (`crate::fsrfg::Proxy`). Each second
//! the last five seconds' figures go to the panel ([`latest`]).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, Once};
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Dxgi::{DXGI_FRAME_STATISTICS, IDXGISwapChain3};

struct Watched(Option<IDXGISwapChain3>);

// SAFETY: the swap chain's statistics are read under this lock only; DXGI
// serialises its calls on one swap chain.
unsafe impl Send for Watched {}

static WATCHED: Mutex<Watched> = Mutex::new(Watched(None));

fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var("LARP_SCREEN_PACING").is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true"))
    })
}

/// Whether a performance panel shows (`crate::overlay`): the meter runs while it does.
static PANEL: AtomicBool = AtomicBool::new(false);

/// The screen's pacing over the last five seconds, for the panel.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pace {
    /// Pictures a second that reached the screen.
    pub(crate) shown: f64,
    /// The time between them, median (ms).
    pub(crate) step_ms: f64,
    /// How much one step differs from the next: median and 95th percentile (ms).
    pub(crate) change_ms: f64,
    pub(crate) change_p95_ms: f64,
}

static LATEST: Mutex<Option<(Instant, Pace)>> = Mutex::new(None);

/// A panel shows (`true`) or none does any more.
pub(crate) fn panel_shows(shows: bool) {
    PANEL.store(shows, Ordering::Relaxed);
}

/// The last figures, if made in the last two and a half seconds.
pub(crate) fn latest() -> Option<Pace> {
    let held = LATEST.lock().unwrap_or_else(|e| e.into_inner());
    held.and_then(|(at, pace)| (at.elapsed() < Duration::from_millis(2500)).then_some(pace))
}

fn wanted() -> bool {
    on() || PANEL.load(Ordering::Relaxed)
}

/// The swap chain shown from now on (held for the meter, which reads it only while wanted).
pub(crate) fn watch(chain: &IDXGISwapChain3) {
    WATCHED.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(chain.clone());
    static STARTED: Once = Once::new();
    STARTED.call_once(|| {
        if on() {
            tracing::info!("screen pacing: watched (LARP_SCREEN_PACING)");
        }
        let _ = std::thread::Builder::new().name("larp-screen-pacing".into()).spawn(run);
    });
}

/// The swap chain is about to go: let go of it.
pub(crate) fn forget() {
    WATCHED.lock().unwrap_or_else(|e| e.into_inner()).0 = None;
}

fn run() {
    const EVERY: Duration = Duration::from_secs(5);
    const PANEL_EVERY: Duration = Duration::from_secs(1);
    const PANEL_SPAN: Duration = Duration::from_secs(5);
    let mut last_count: Option<u32> = None;
    let mut last_at = Instant::now();
    let mut steps: Vec<u32> = Vec::new();
    let mut doubled = 0u32;
    let mut failed = 0u32;
    let mut since = Instant::now();
    // The panel's: the last five seconds' steps (when each ended, its length) and pictures
    // shown unseen between two looks, figured each second.
    let mut recent: VecDeque<(Instant, u32)> = VecDeque::new();
    let mut recent_doubled: VecDeque<(Instant, u32)> = VecDeque::new();
    let mut panel_at = Instant::now();
    let mut started = Instant::now();
    let mut was_wanted = false;
    loop {
        if !wanted() {
            if was_wanted {
                was_wanted = false;
                last_count = None;
                steps.clear();
                recent.clear();
                recent_doubled.clear();
                *LATEST.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            std::thread::sleep(Duration::from_millis(50));
            continue;
        }
        if !was_wanted {
            was_wanted = true;
            (doubled, failed) = (0, 0);
            (since, panel_at, started) = (Instant::now(), Instant::now(), Instant::now());
        }
        std::thread::sleep(Duration::from_micros(500));
        let read = {
            let watched = WATCHED.lock().unwrap_or_else(|e| e.into_inner());
            watched.0.as_ref().map(|chain| {
                let mut stats = DXGI_FRAME_STATISTICS::default();
                // SAFETY: a live swap chain; it writes the statistics.
                unsafe { chain.GetFrameStatistics(&mut stats) }.map(|()| stats.PresentCount)
            })
        };
        let now = Instant::now();
        match read {
            Some(Ok(count)) => {
                if last_count != Some(count) {
                    if let Some(before) = last_count {
                        match count.wrapping_sub(before) {
                            1 => {
                                let step = now.duration_since(last_at).as_micros().min(u128::from(u32::MAX)) as u32;
                                steps.push(step);
                                recent.push_back((now, step));
                            }
                            // More than one shown between two looks: the step is not known.
                            n if n < 1000 => {
                                doubled += n - 1;
                                recent_doubled.push_back((now, n - 1));
                            }
                            _ => {}
                        }
                    }
                    last_count = Some(count);
                    last_at = now;
                }
            }
            Some(Err(e)) => {
                failed += 1;
                last_count = None;
                static SAID: Once = Once::new();
                SAID.call_once(|| tracing::warn!(error = %e, "screen pacing: the swap chain gave no frame statistics (said once; counted)"));
            }
            None => last_count = None,
        }
        if now.duration_since(panel_at) >= PANEL_EVERY {
            panel_at = now;
            while recent.front().is_some_and(|f| now.duration_since(f.0) > PANEL_SPAN) {
                recent.pop_front();
            }
            while recent_doubled.front().is_some_and(|f| now.duration_since(f.0) > PANEL_SPAN) {
                recent_doubled.pop_front();
            }
            let over = now.duration_since(started).min(PANEL_SPAN);
            let pace = pace_of(&recent, recent_doubled.iter().map(|d| d.1).sum(), over);
            *LATEST.lock().unwrap_or_else(|e| e.into_inner()) = pace.map(|p| (now, p));
        }
        if now.duration_since(since) >= EVERY {
            if let Some(line) = summary(&mut steps, doubled, failed, now.duration_since(since)) {
                tracing::info!("{line}");
            }
            steps.clear();
            doubled = 0;
            failed = 0;
            since = now;
        }
    }
}

/// The panel's figures from the last steps (when each ended, its length, oldest first), the
/// pictures shown unseen between looks, over `over`; none for fewer than ten steps.
fn pace_of(recent: &VecDeque<(Instant, u32)>, doubled: u32, over: Duration) -> Option<Pace> {
    if recent.len() < 10 {
        return None;
    }
    let mut steps: Vec<u32> = recent.iter().map(|s| s.1).collect();
    let mut changes: Vec<u32> = steps.windows(2).map(|w| w[0].abs_diff(w[1])).collect();
    let shown = (steps.len() as f64 + f64::from(doubled)) / over.as_secs_f64().max(1e-3);
    Some(Pace {
        shown,
        step_ms: percentile(&mut steps, 0.5),
        change_ms: percentile(&mut changes, 0.5),
        change_p95_ms: percentile(&mut changes, 0.95),
    })
}

#[test]
fn kxr_pacing_needs_samples_and_separates_spikes_from_typical_changes() {
    let now = Instant::now();
    let mut steps = VecDeque::from([(now, 20_000); 9]);
    assert!(pace_of(&steps, 0, Duration::from_secs(1)).is_none());
    steps.extend([(now, 20_000); 9]);
    steps.push_back((now, 65_000));
    steps.push_back((now, 20_000));
    let p = pace_of(&steps, 1, Duration::from_secs(1)).unwrap();
    assert_eq!((p.shown, p.step_ms, p.change_ms, p.change_p95_ms), (21.0, 20.0, 0.0, 45.0));
}

/// The `share` percentile of `v` in ms (reorders `v`); 0 for none.
fn percentile(v: &mut [u32], share: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let at = ((v.len() - 1) as f64 * share.clamp(0.0, 1.0)).round() as usize;
    f64::from(*v.select_nth_unstable(at).1) / 1e3
}

fn summary(steps: &mut Vec<u32>, doubled: u32, failed: u32, over: Duration) -> Option<String> {
    if steps.len() < 10 {
        return (failed > 0).then(|| format!("screen pacing: {failed} reads of the frame statistics failed"));
    }
    let changes: Vec<u32> = steps.windows(2).map(|w| w[0].abs_diff(w[1])).collect();
    let n = steps.len();
    let shown = (n as f64 + f64::from(doubled)) / over.as_secs_f64().max(1e-3);
    let mut all = steps.clone();
    let (median, p95, p99, longest) =
        (percentile(&mut all, 0.5), percentile(&mut all, 0.95), percentile(&mut all, 0.99), percentile(&mut all, 1.0));
    let long = steps.iter().filter(|&&s| f64::from(s) / 1e3 > median * 1.5).count();
    let mut changes = changes;
    let (change_median, change_p95) = (percentile(&mut changes, 0.5), percentile(&mut changes, 0.95));
    Some(format!(
        "screen pacing: {shown:.1} pictures/s on screen; between them median {median:.2} ms, 95th percentile {p95:.2}, \
         99th {p99:.2}, longest {longest:.2}; change from one to the next median {change_median:.2} ms, 95th percentile \
         {change_p95:.2}; {:.1}% of steps over 1.5x the median; {doubled} shown unseen between looks, {failed} reads failed",
        100.0 * long as f64 / n as f64
    ))
}
