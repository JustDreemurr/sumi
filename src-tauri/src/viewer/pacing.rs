//! Time the start of a capture, so filter and swap time consume the same budget.
use std::time::{Duration, Instant};

pub(super) struct Pacer {
    cap: u32,
    minimum: u32,
    period: Duration,
    next_read: Instant,
    next_probe: Instant,
    refresh_due: Option<Instant>,
    quiet_since: Option<Instant>,
}

impl Pacer {
    pub fn new(now: Instant, cap: u32, minimum: u32) -> Self {
        let mut timer = Self {
            cap,
            minimum,
            period: Duration::ZERO,
            next_read: now,
            next_probe: now,
            refresh_due: None,
            quiet_since: None,
        };
        timer.monitor_changed(None);
        timer
    }

    pub fn monitor_changed(&mut self, milli_hz: Option<u32>) {
        let display = milli_hz.filter(|&hz| hz > 0).unwrap_or(60_000);
        let ceiling = if self.cap == 0 {
            display
        } else {
            display.min(self.cap.saturating_mul(1000))
        };
        self.period = Duration::from_nanos(1_000_000_000_000u64.div_ceil(ceiling as u64));
    }

    pub fn next(&self) -> Instant {
        let probe = self.refresh_due.map_or(self.next_probe, |due| due.min(self.next_probe));
        self.next_read.max(probe)
    }

    pub fn clear_source(&mut self) {
        self.refresh_due = None;
    }

    pub fn refresh_due(&self, now: Instant) -> bool {
        self.refresh_due.is_some_and(|due| now >= due)
    }

    /// Missing XDamage events are cheap probes, not new render slots. Back off
    /// while idle, but let a click or keystroke immediately wake the probe.
    pub fn input(&mut self, now: Instant) {
        self.quiet_since = None;
        self.next_probe = now;
    }

    pub fn observed(&mut self, now: Instant, read_pixels: bool, updated: bool, render: bool) {
        if updated {
            self.input(now);
        } else {
            let quiet = now - *self.quiet_since.get_or_insert(now);
            let delay = match quiet.as_millis() {
                0..=100 => 1,
                101..=500 => 4,
                _ => 12,
            };
            self.next_probe = now + Duration::from_millis(delay);
        }
        if read_pixels || render {
            // Retain phase across small wake-up delays without replaying missed slots.
            let late = now.saturating_duration_since(self.next_read);
            self.next_read = if late < self.period / 2 {
                self.next_read + self.period
            } else {
                now + self.period
            };
        }
        if render && self.minimum > 0 {
            // Align the maximum interval to a whole number of display periods.
            // Account for the nanosecond rounding used for fractional refresh rates.
            let slots = ((1_000_000_000 / self.minimum as u64 + 1000)
                / self.period.as_nanos() as u64).max(1);
            self.refresh_due = Some(self.next_read + self.period * (slots as u32 - 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration as D;

    #[test]
    fn automatic_ceiling_follows_the_monitor_and_respects_manual_caps() {
        let start = Instant::now();
        let mut timer = Pacer::new(start, 0, 10);
        timer.monitor_changed(Some(144_000));
        timer.observed(start, true, true, true);
        assert_eq!(timer.next() - start, D::from_nanos(6_944_445));
        let mut capped = Pacer::new(start, 30, 10);
        capped.monitor_changed(Some(144_000));
        capped.observed(start, true, true, true);
        assert_eq!(capped.next() - start, D::from_nanos(33_333_334));
        capped.monitor_changed(Some(24_000));
        assert_eq!(capped.period, D::from_nanos(41_666_667));
    }

    #[test]
    fn duplicates_do_not_postpone_the_floor_or_manufacture_an_initial_frame() {
        let start = Instant::now();
        let mut timer = Pacer::new(start, 0, 10);
        assert!(!timer.refresh_due(start + D::from_secs(2)));
        timer.observed(start, true, true, true);
        for i in 1..6 {
            let now = start + timer.period * i;
            assert!(!timer.refresh_due(now));
            timer.observed(now, true, false, false);
        }
        assert!(timer.refresh_due(timer.next()));
        assert_eq!(timer.next() - start, timer.period * 6);
        let mut still = Pacer::new(start, 0, 0);
        still.observed(start, true, true, true);
        assert!(!still.refresh_due(start + D::from_secs(5)));
    }

    #[test]
    fn input_wakes_an_idle_probe_without_bypassing_the_ceiling() {
        let start = Instant::now();
        let mut timer = Pacer::new(start, 0, 0);
        timer.observed(start, false, false, false);
        let later = start + D::from_secs(1);
        timer.observed(later, false, false, false);
        assert_eq!(timer.next() - later, D::from_millis(12));
        timer.input(later);
        assert_eq!(timer.next(), later);
        timer.observed(later, true, true, true);
        timer.input(later);
        assert_eq!(timer.next(), later + timer.period);
    }
}
