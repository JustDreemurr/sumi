use std::collections::VecDeque;
use std::time::{Duration, Instant};

const SECOND: Duration = Duration::from_secs(1);
const HISTORY: Duration = Duration::from_secs(2);

pub(super) struct FrameStats {
    started_at: Instant,
    captures: VecDeque<Instant>,
    renders: VecDeque<Instant>,
    swaps: VecDeque<Instant>,
    pending: bool,
    draw_ms: f32,
}

pub(super) struct Sample {
    pub capture_fps: u32,
    pub render_fps: u32,
    pub swap_fps: u32,
    pub draw_ms: f32,
    pub intervals: Vec<f32>,
}

impl FrameStats {
    pub fn new(started_at: Instant) -> Self {
        Self {
            started_at,
            captures: VecDeque::new(),
            renders: VecDeque::new(),
            swaps: VecDeque::new(),
            pending: false,
            draw_ms: 0.0,
        }
    }

    pub fn captured(&mut self, now: Instant) {
        self.captures.push_back(now);
        self.pending = true;
    }

    // A minimum-rate refresh is real filter work but not a new source frame.
    pub fn forced_refresh(&mut self) {
        self.pending = true;
    }

    /// Call only after a successful swap. Multiple grabs can coalesce into one
    /// redraw. Resizing, switching profiles or repainting the HUD alone isn't a frame.
    pub fn swapped(&mut self, now: Instant, rendered: bool, draw_time: Duration) {
        self.swaps.push_back(now);
        if !rendered || !self.pending {
            return;
        }
        self.pending = false;
        let ms = draw_time.as_secs_f32() * 1000.0;
        if self
            .renders
            .back()
            .is_some_and(|&last| (now - last).saturating_sub(draw_time) <= SECOND)
        {
            self.draw_ms = self.draw_ms * 0.8 + ms * 0.2;
        } else {
            // A full window waiting for input is idle. Never count time spent
            // drawing or swapping as a dialogue pause.
            self.renders.clear();
            self.draw_ms = ms;
        }
        self.renders.push_back(now);
    }

    pub fn sample(&mut self, now: Instant) -> Sample {
        // Use one half-open window for all three rates, even during startup.
        let window = (now - self.started_at).min(SECOND);
        let capture_fps = fps(&mut self.captures, now, window);
        let render_fps = fps(&mut self.renders, now, window);
        let swap_fps = fps(&mut self.swaps, now, window);
        let intervals = if render_fps == 0 {
            Vec::new()
        } else {
            self.renders
                .iter()
                .zip(self.renders.iter().skip(1))
                .map(|(&a, &b)| (b - a).as_secs_f32() * 1000.0)
                .collect()
        };
        Sample {
            capture_fps,
            render_fps,
            swap_fps,
            draw_ms: if render_fps == 0 { 0.0 } else { self.draw_ms },
            intervals,
        }
    }
}

fn fps(times: &mut VecDeque<Instant>, now: Instant, window: Duration) -> u32 {
    // Retain one preceding timestamp to measure the first interval ending in the history.
    while times.get(1).is_some_and(|&t| now - t >= HISTORY) {
        times.pop_front();
    }
    if window.is_zero() {
        return 0;
    }
    let frames = times
        .iter()
        .rev()
        .take_while(|&&t| now - t < window)
        .count();
    (frames as f64 / window.as_secs_f64()).round() as u32
}

pub(super) fn compute_frametime_stats(samples: &[f32]) -> (f32, u32) {
    if samples.is_empty() {
        return (0.0, 0);
    }
    let avg = samples.iter().sum::<f32>() / samples.len() as f32;
    let mut sorted = samples.to_vec();
    sorted.sort_unstable_by(|a, b| b.total_cmp(a));
    let slowest = &sorted[..sorted.len().div_ceil(100)];
    let low_ms = slowest.iter().sum::<f32>() / slowest.len() as f32;
    let low = if low_ms > 0.0 {
        (1000.0 / low_ms).round() as u32
    } else {
        0
    };
    (avg, low)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_refresh_counts_as_a_render_but_not_a_capture_or_a_hud_swap() {
        let start = Instant::now();
        let mut stats = FrameStats::new(start);
        for i in 1..=10 {
            let now = start + Duration::from_millis(i * 100);
            stats.forced_refresh();
            stats.swapped(now, true, Duration::from_millis(1));
            stats.swapped(now, false, Duration::ZERO);
        }
        let s = stats.sample(start + SECOND);
        assert_eq!((s.capture_fps, s.render_fps, s.swap_fps), (0, 10, 20));
    }

    #[test]
    fn slow_frames_count_and_idle_resets_history() {
        let start = Instant::now();
        let mut stats = FrameStats::new(start);
        for i in 0..=5 {
            let now = start + Duration::from_millis(i * 200);
            stats.captured(now);
            stats.swapped(now, true, Duration::from_millis(150));
        }
        let sample = stats.sample(start + SECOND);
        assert_eq!(sample.render_fps, 5);
        assert_eq!(compute_frametime_stats(&sample.intervals), (200.0, 5));
        let idle = stats.sample(start + 2 * SECOND);
        assert_eq!((idle.render_fps, idle.draw_ms), (0, 0.0));
        assert!(idle.intervals.is_empty());
        let resumed = start + 3 * SECOND;
        stats.captured(resumed);
        stats.swapped(resumed, true, Duration::from_millis(5));
        assert!(stats.sample(resumed).intervals.is_empty());
    }

    #[test]
    fn a_slow_draw_is_not_an_idle_source() {
        let start = Instant::now();
        let mut stats = FrameStats::new(start);
        stats.captured(start);
        stats.swapped(start, true, Duration::ZERO);
        stats.captured(start + Duration::from_millis(20));
        let done = start + Duration::from_millis(2250);
        stats.swapped(done, true, Duration::from_millis(2230));
        assert_eq!(stats.sample(done).intervals, [2250.0]);
    }

    #[test]
    fn warmup_and_full_window_have_the_same_rate() {
        let start = Instant::now();
        let mut stats = FrameStats::new(start);
        for i in 0..=320 {
            let now = start + Duration::from_micros(i * 6250);
            stats.captured(now);
            stats.swapped(now, true, Duration::from_millis(2));
            if i == 40 || i == 160 || i == 320 {
                let s = stats.sample(now);
                assert_eq!((s.capture_fps, s.render_fps, s.swap_fps), (160, 160, 160));
                assert_eq!(s.intervals.len(), i as usize);
            }
        }
    }

    #[test]
    fn shader_startup_uses_one_timebase_for_all_three_rates() {
        let start = Instant::now();
        let mut stats = FrameStats::new(start);
        stats.swapped(start, false, Duration::ZERO);
        for i in 1..=5 {
            let now = start + Duration::from_millis(400 + i * 100);
            stats.captured(now);
            stats.swapped(
                now + Duration::from_millis(50),
                true,
                Duration::from_millis(50),
            );
        }
        let s = stats.sample(start + SECOND);
        assert_eq!((s.capture_fps, s.render_fps, s.swap_fps), (5, 5, 5));
    }

    #[test]
    fn coalesced_grabs_and_overlay_or_resize_swaps_are_counted_separately() {
        let start = Instant::now();
        let mut stats = FrameStats::new(start);
        for i in 0..=30 {
            let now = start + Duration::from_secs_f64(i as f64 / 30.0);
            stats.captured(now);
            stats.captured(now + Duration::from_millis(5));
            stats.swapped(
                now + Duration::from_millis(10),
                true,
                Duration::from_millis(3),
            );
            stats.swapped(now + Duration::from_millis(15), false, Duration::ZERO);
            stats.swapped(now + Duration::from_millis(20), true, Duration::ZERO);
        }
        let s = stats.sample(start + Duration::from_millis(1020));
        assert_eq!((s.capture_fps, s.render_fps, s.swap_fps), (60, 30, 90));
    }

    #[test]
    fn one_percent_low_uses_the_mean_of_the_slowest_frames() {
        let mut samples = vec![10.0; 198];
        samples.extend([40.0, 60.0]);
        assert_eq!(compute_frametime_stats(&samples).1, 20);
    }
}
