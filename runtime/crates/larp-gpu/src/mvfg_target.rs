//! Budget MVFG and FSR intermediate pictures. Real pictures always get a slot.
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

fn fps_setting() -> &'static AtomicU32 {
    static FPS: OnceLock<AtomicU32> = OnceLock::new();
    FPS.get_or_init(|| {
        AtomicU32::new(
            std::env::var("LARP_MVFG_TARGET_FPS")
                .ok()
                .and_then(|v| parse_target(&v))
                .unwrap_or(0),
        )
    })
}

fn parse_target(v: &str) -> Option<u32> {
    if v == "off" {
        return Some(0);
    }
    v.trim()
        .parse::<u32>()
        .ok()
        .filter(|n| (30..=500).contains(n))
}

fn strength_setting() -> &'static AtomicU32 {
    static AUTO: OnceLock<AtomicU32> = OnceLock::new();
    AUTO.get_or_init(|| {
        AtomicU32::new(u32::from(
            std::env::var("LARP_MVFG_AUTO_STRENGTH").as_deref() == Ok("1"),
        ))
    })
}

pub(crate) fn target() -> Option<u32> {
    let v = fps_setting().load(Relaxed);
    (v != 0).then_some(v)
}

pub(crate) fn adaptive() -> bool {
    strength_setting().load(Relaxed) != 0
}

pub fn edit(key: &str, value: &str) -> bool {
    match key {
        "mvfg_target" => {
            if let Some(fps) = parse_target(value) {
                fps_setting().store(fps, Relaxed);
            } else {
                return false;
            }
        }
        "mvfg_strength" if matches!(value, "0" | "1") => {
            strength_setting().store(u32::from(value == "1"), Relaxed)
        }
        _ => return false,
    }
    true
}

#[derive(Default)]
struct Strength {
    triple: bool,
    mean_ms: f64,
    dwell: Duration,
}

impl Strength {
    fn limit(&mut self, fps: u32, dt: Duration) -> u32 {
        // Average frame times over ~150ms. Require recovery headroom before
        // dropping the extra slot. No sleeping or queuing of real frames.
        let ms = dt.as_secs_f64() * 1000.;
        // Weight each real frame equally. Using the incoming step as its
        // own weight made alternating fast/slow frames look too slow.
        let weight = self.mean_ms / (150. + self.mean_ms);
        self.mean_ms = if self.mean_ms == 0. {
            ms
        } else {
            self.mean_ms + (ms - self.mean_ms) * weight
        };
        let load = self.mean_ms * fps as f64;
        let (change, wait) = if self.triple {
            (load < 2000. / 1.08, 1500)
        } else {
            (load > 2000.01, 300)
        };
        self.dwell = if change {
            self.dwell + dt
        } else {
            Duration::ZERO
        };
        if self.dwell >= Duration::from_millis(wait) {
            self.triple = !self.triple;
            self.dwell = Duration::ZERO;
        }
        if self.triple { 2 } else { 1 }
    }
}
#[derive(Default)]
pub(crate) struct Budget {
    // Keep a fractional remainder and up to one whole missed slot.
    balance: i64,
    mode: (u32, u32, bool),
    strength: Strength,
    grid: Option<Instant>,
    last_output: Option<Instant>,
    gaps_us: Vec<u32>,
    forced: u32,
    gpu_late: u32,
    report: Option<Instant>,
    real: u32,
    extra: u32,
    missed: u32,
}

impl Budget {
    pub fn active(&self) -> bool {
        self.mode.0 != 0
    }
    pub fn choose(&mut self, fps: u32, dt: Duration, each: u32, auto: bool, reset: bool) -> u32 {
        let mode = (fps, each, auto);
        if reset || mode != self.mode || dt >= Duration::from_millis(100) {
            *self = Self::default();
            self.mode = mode;
        }
        let max = if auto && each == 1 && !reset && dt < Duration::from_millis(100) {
            self.strength.limit(fps, dt)
        } else {
            each
        };
        self.allocate(fps, dt, max, reset)
    }
    pub fn fixed(&mut self) {
        if self.active() {
            *self = Self::default();
        }
    }
    fn allocate(&mut self, fps: u32, dt: Duration, maximum: u32, reset: bool) -> u32 {
        const ONE: i64 = 1_000_000_000;
        if reset || dt >= Duration::from_millis(100) {
            self.balance = 0;
            self.grid = None;
            return 0;
        }
        let delta = dt.as_nanos() as i64 * i64::from(fps) - ONE;
        // A fast real frame consumes a slot too. Remember up to one slot
        // ahead, so a following slow frame doesn't manufacture an extra.
        self.balance = (self.balance + delta).max(-ONE);
        let count = (self.balance / ONE).clamp(0, i64::from(maximum)) as u32;
        self.balance = (self.balance - ONE * i64::from(count)).min(2 * ONE - 1);
        count
    }

    /// Keep a continuous output grid over pairs and single real pictures.
    /// The extra batch lets us keep the clock across early real frames.
    /// Limit the lead to two ticks and forget missed deadlines after a stall.
    pub fn schedule(
        &mut self,
        fps: u32,
        now: Instant,
        dt: Duration,
        count: u32,
    ) -> (Instant, Duration) {
        let tick = Duration::from_secs(1) / fps;
        if dt <= tick && count == 0 && self.balance < 0 {
            self.grid = None;
            return (now, tick);
        }
        let first = self.grid.unwrap_or(now).clamp(now, now + tick * 2);
        self.grid = Some(first + tick * (count + 1));
        (first, tick)
    }

    // Keep absolute deadlines for small timing errors. Following a late GPU
    // completion, recover at most 6% per tick instead of bursting presents.
    // Bypass the floor if real frames alone outrun the requested target.
    pub fn due(&self, planned: Instant) -> Instant {
        match (self.grid, self.last_output) {
            (Some(_), Some(last)) if self.active() => {
                planned.max(last + Duration::from_millis(940) / self.mode.0)
            }
            _ => planned,
        }
    }

    pub fn forced(&mut self) {
        self.forced += 1;
    }

    // When the GPU finishes after the first slot, move the following slots
    // with it. Otherwise every batch replays the same long/short pattern.
    // Shift only for an observed fence delay, never for timer wake jitter.
    pub fn batch_late(&mut self, delay: Duration) -> Duration {
        let Some(grid) = self.grid.as_mut() else { return Duration::ZERO };
        if delay < Duration::from_millis(1) { return Duration::ZERO; }
        let shift = delay.min(Duration::from_secs(1) / self.mode.0);
        *grid += shift;
        self.gpu_late += 1;
        shift
    }

    // A consistently busy GPU can finish every batch one tick behind CPU
    // submission. Account for that pipeline delay before discarding extras.
    // Older frames beyond this allowance are still superseded as usual.
    pub fn selection_time(&self, planned: Instant, now: Instant) -> Instant {
        if self.grid.is_none() || !self.active() {
            return now;
        }
        planned.max(now - Duration::from_secs(1) / self.mode.0)
    }

    pub fn presented(&mut self, original: bool, backend: &str) -> bool {
        if original {
            self.real += 1;
        } else {
            self.extra += 1;
        }
        let now = Instant::now();
        if let Some(last) = self.last_output.replace(now) {
            self.gaps_us.push((now - last).as_micros().min(u32::MAX as u128) as u32);
        }
        let elapsed = now.duration_since(*self.report.get_or_insert(now));
        if elapsed.as_secs() >= 10 {
            let sec = elapsed.as_secs_f64();
            println!(
                "{backend} target {} FPS | {:.1} real + {:.1} generated = {:.1} presents/s | {} late extras skipped | 3x assist {}",
                target().unwrap_or_default(),
                self.real as f64 / sec,
                self.extra as f64 / sec,
                (self.real + self.extra) as f64 / sec,
                self.missed,
                self.strength.triple
            );
            if self.gaps_us.len() >= 10 {
                let gaps = &mut self.gaps_us;
                let mut changes: Vec<_> = gaps.windows(2).map(|p| p[0].abs_diff(p[1])).collect();
                changes.sort_unstable();
                gaps.sort_unstable();
                let ms = |v: &[u32], pct: usize| v[v.len() * pct / 100] as f64 / 1000.;
                println!("{backend} CPU Present gaps ms p05 {:.2} p50 {:.2} p95 {:.2} | p95 change {:.2} | forced real {} | late batches {}",
                    ms(gaps, 5), ms(gaps, 50), ms(gaps, 95), ms(&changes, 95), self.forced, self.gpu_late);
            }
            self.gaps_us.clear();
            self.forced = 0;
            self.gpu_late = 0;
            self.real = 0;
            self.extra = 0;
            self.missed = 0;
            self.report = Some(now);
            return true;
        }
        false
    }
    pub fn missed(&mut self, n: u64) {
        self.missed = self.missed.saturating_add(n as u32);
        // Only generated pictures can be skipped. Refund at most one slot
        // and spread recovery over subsequent real intervals.
        if self.active() && n != 0 {
            self.balance = (self.balance + 1_000_000_000).min(1_999_999_999);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fsr_two_x_target_never_requests_a_second_extra() {
        for (rate, expected) in [(30u32, 60), (36, 72), (40, 72), (50, 72), (72, 72), (90, 90)] {
            let mut budget = Budget::default();
            let mut previous = Duration::ZERO;
            let mut output = 0i32;
            for frame in 1..=rate * 10 {
                let elapsed = Duration::from_secs_f64(frame as f64 / rate as f64);
                let n = budget.choose(72, elapsed - previous, 1, false, false);
                assert!(n <= 1 && !budget.strength.triple);
                output += 1 + n as i32;
                previous = elapsed;
            }
            assert!((output - expected * 10).abs() <= 1, "{rate} real: {output} presents");
        }
    }
    #[test]
    fn uneven_base_rate_keeps_actual_presents_on_target() {
        // 50 real FPS with short/long intervals, including frames that
        // arrive earlier than a single 72 Hz presentation interval.
        for pattern in [[10, 30], [8, 32], [6, 34], [20, 20]] {
            let mut b = Budget::default();
            let mut shown = 0;
            let mut skipped = 0;
            for i in 0..500 {
                let dt = Duration::from_millis(pattern[i % 2]);
                let extra = b.choose(72, dt, 1, true, false);
                assert!(!b.strength.triple);
                shown += 1 + extra;
                if extra > 0 && skipped < i / 50 {
                    b.missed(1);
                    skipped += 1;
                    shown -= 1;
                }
            }
            assert!((719..=721).contains(&shown), "{pattern:?}: {shown}");
            eprintln!("72 target, {pattern:?} ms: {shown} presents / 10 s, {skipped} late extras");
        }
    }
    #[test]
    fn buffered_strength() {
        let mut b = Budget::default();
        let ms = Duration::from_millis;
        for _ in 0..100 {
            assert!(b.choose(75, ms(20), 1, true, false) <= 1);
        }
        assert!(b.choose(75, ms(80), 1, true, false) <= 1);
        for _ in 0..40 {
            b.choose(75, ms(20), 1, true, false);
        }
        assert!(!b.strength.triple);
        for _ in 0..8 {
            assert!(b.choose(75, ms(33), 1, true, false) <= 1);
        }
        let extras: u32 = (0..60).map(|_| b.choose(75, ms(33), 1, true, false)).sum();
        assert!(extras > 75 && b.strength.triple);
        for _ in 0..100 {
            b.choose(75, ms(26), 1, true, false);
        }
        assert!(b.strength.triple);
        for _ in 0..65 {
            b.choose(75, ms(20), 1, true, false);
        }
        assert!(b.strength.triple);
        for _ in 0..40 {
            b.choose(75, ms(20), 1, true, false);
        }
        assert!(!b.strength.triple);
        for _ in 0..60 {
            assert!(b.choose(75, ms(33), 1, false, false) <= 1);
        }
        assert_eq!(b.choose(75, ms(120), 1, true, false), 0);
    }
    #[test]
    fn variable_mvfg_rate() {
        for (rate, fps, max, want) in [
            (40u32, 75u32, 1u32, 35i32),
            (45, 75, 1, 30),
            (50, 75, 1, 25),
            (75, 75, 1, 0),
            (90, 75, 1, 0),
            (30, 75, 1, 30),
            (30, 75, 2, 45),
            (30, 120, 3, 90),
            (50, 120, 2, 70),
            (60, 144, 3, 84),
            (40, 60, 1, 20),
            (90, 165, 1, 75),
        ] {
            let mut b = Budget::default();
            let start = Instant::now();
            let mut last = Duration::ZERO;
            let mut total = 0;
            for i in 1..=rate * 10 {
                let t = Duration::from_secs_f64(i as f64 / rate as f64);
                let dt = t - last;
                let n = b.allocate(fps, dt, max, false);
                assert!(n <= max);
                let (first, step) = b.schedule(fps, start + t, dt, n);
                assert!(
                    first >= start + t
                        && first + step * n <= start + t + dt + step + Duration::from_micros(1)
                );
                total += n as i32;
                last = t;
            }
            eprintln!(
                "MVFG {rate} real -> target {fps}, max {}x: {:.1} extra/s",
                max + 1,
                total as f64 / 10.
            );
            assert!((total - want * 10).abs() <= 1);
        }
    }
    #[test]
    fn cuts_and_stalls_clear_credit() {
        let mut b = Budget::default();
        for (ms, cut, n) in [
            (20, false, 0),
            (20, false, 1),
            (20, false, 0),
            (20, true, 0),
            (20, false, 0),
            (215, false, 0),
            (20, false, 0),
            (20, false, 1),
        ] {
            assert_eq!(b.allocate(75, Duration::from_millis(ms), 1, cut), n);
        }
    }
}
