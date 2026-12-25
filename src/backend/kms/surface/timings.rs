use std::{collections::VecDeque, num::NonZeroU64, time::Duration};

use smithay::{
    backend::drm::DrmNode,
    utils::{Clock, Monotonic, Time},
};
use tracing::{debug, error, info};

use super::vrr_glide::{self, Config as GlideConfig, Pacer};

const BASE_SAFETY_MARGIN: Duration = Duration::from_millis(3);
pub const SAMPLE_TIME_WINDOW: usize = 5;

pub struct Timings {
    refresh_interval_ns: Option<NonZeroU64>,
    min_refresh_interval_ns: Option<NonZeroU64>,
    vrr: bool,
    vendor: Option<u32>,

    /// Limits for desktop pacing under VRR on this output (amdgpu only).
    glide: Option<GlideSetup>,
    /// Present while the compositor sets the pace of this output.
    pacer: Option<Pacer>,
    glide_stats: GlideStats,

    pub pending_frame: Option<PendingFrame>,
    pub previous_frames: VecDeque<Frame>,
}

/// Pacing limits for one mode of one output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideSetup {
    pub config: GlideConfig,
    /// Gap above which amdgpu starts inserting frames of its own, if it does.
    pub lfc_enter_above: Option<Duration>,
    /// The minimum rate the limits were taken from.
    pub min_hz: u32,
    pub max_hz: u32,
}

impl GlideSetup {
    /// The strictest limits over every minimum rate the display reports: the
    /// driver may use any one of them, and a higher minimum never allows a
    /// longer frame than the driver accepts.
    pub fn for_amdgpu(
        mins: &[u32],
        max_hz: u32,
        interval: Duration,
        tune: &GlideTuning,
    ) -> Option<GlideSetup> {
        mins.iter()
            .filter_map(|&min| {
                let mut config = GlideConfig::for_amdgpu_panel(min, max_hz, tune.guard).ok()?;
                config.fastest = interval;
                config.rise_hz_per_s = tune.rise_hz_per_s;
                config.fall_hz_per_s = tune.fall_hz_per_s;
                config.hold = tune.hold;
                (config.slowest > config.fastest).then_some(GlideSetup {
                    config,
                    lfc_enter_above: vrr_glide::amdgpu_lfc_zone(min, max_hz)
                        .map(|zone| zone.enter_above),
                    min_hz: min,
                    max_hz,
                })
            })
            .min_by_key(|setup| setup.config.slowest)
            .map(|mut setup| {
                // Steady by default: the output holds its top rate and every
                // surface shows its newest frame at the next tick.
                if !tune.idle_glide {
                    setup.config.slowest = setup.config.fastest;
                }
                setup
            })
    }
}

/// Owner-tunable pacing settings, read once from the environment:
/// `MESMERIZE_VRR_GLIDE=0` switches pacing off; by default a paced output
/// stays at its top rate, `MESMERIZE_VRR_GLIDE_IDLE=1` lets it glide down when
/// nothing moves, tuned by `_RISE` and `_FALL` in Hz per second (`inf` jumps),
/// `_HOLD_MS`, `_GUARD_US` and `_MIN_HZ` (overrides the display's minimum);
/// `_LOG=1` writes a summary every 10 s.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlideTuning {
    pub enabled: bool,
    /// Glide down to a slower rate when nothing moves (off: steady top rate).
    pub idle_glide: bool,
    pub rise_hz_per_s: f64,
    pub fall_hz_per_s: f64,
    pub hold: Duration,
    pub guard: Duration,
    pub min_hz: Option<u32>,
    pub log: bool,
}

impl GlideTuning {
    /// Distance kept below the driver's threshold. Larger than the 300 µs the
    /// pacing module was tested with, because the flip time here also carries
    /// the error of the render-time estimate.
    pub const DEFAULT_GUARD: Duration = Duration::from_millis(1);

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> GlideTuning {
        let num = |key: &str| get(key).and_then(|v| v.trim().parse::<f64>().ok());
        let slew = |key: &str| {
            num(key)
                .filter(|v| *v > 0.0)
                .unwrap_or(GlideConfig::AMD_RAMP_HZ_PER_S)
        };
        let ms = |key: &str, default: Duration, scale: f64| {
            num(key)
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(|v| Duration::from_secs_f64(v * scale))
                .unwrap_or(default)
        };
        GlideTuning {
            enabled: !matches!(
                get("MESMERIZE_VRR_GLIDE").as_deref().map(str::trim),
                Some("0" | "false" | "off" | "no")
            ),
            idle_glide: matches!(
                get("MESMERIZE_VRR_GLIDE_IDLE").as_deref().map(str::trim),
                Some("1" | "true" | "on" | "yes")
            ),
            rise_hz_per_s: slew("MESMERIZE_VRR_GLIDE_RISE"),
            fall_hz_per_s: slew("MESMERIZE_VRR_GLIDE_FALL"),
            hold: ms(
                "MESMERIZE_VRR_GLIDE_HOLD_MS",
                GlideConfig::DEFAULT_HOLD,
                1e-3,
            ),
            guard: ms("MESMERIZE_VRR_GLIDE_GUARD_US", Self::DEFAULT_GUARD, 1e-6),
            min_hz: num("MESMERIZE_VRR_GLIDE_MIN_HZ")
                .filter(|v| *v >= 1.0 && *v < 1000.0)
                .map(|v| v as u32),
            log: matches!(
                get("MESMERIZE_VRR_GLIDE_LOG").as_deref().map(str::trim),
                Some("1" | "true" | "on" | "yes")
            ),
        }
    }

    pub fn get() -> &'static GlideTuning {
        static TUNING: std::sync::OnceLock<GlideTuning> = std::sync::OnceLock::new();
        TUNING.get_or_init(|| GlideTuning::from_lookup(|key| std::env::var(key).ok()))
    }
}

/// What the paced gaps looked like, for the optional log.
#[derive(Debug, Default)]
struct GlideStats {
    since: Option<Duration>,
    previous: Option<Duration>,
    last_gap: Option<Duration>,
    frames: u64,
    longest: Duration,
    shortest: Option<Duration>,
    over_threshold: u64,
    largest_step: f64,
}

#[derive(Debug)]
pub struct PendingFrame {
    render_start: Time<Monotonic>,
    render_duration_elements: Option<Duration>,
    render_duration_draw: Option<Duration>,
    presentation_submitted: Option<Time<Monotonic>>,
}

#[derive(Debug)]
pub struct Frame {
    pub render_start: Time<Monotonic>,
    pub render_duration_elements: Duration,
    pub render_duration_draw: Duration,
    pub presentation_submitted: Time<Monotonic>,
    pub presentation_presented: Time<Monotonic>,
}

impl Frame {
    fn render_time(&self) -> Duration {
        self.render_duration_elements + self.render_duration_draw
    }

    fn submit_time(&self) -> Duration {
        Time::elapsed(&self.render_start, self.presentation_submitted)
    }

    fn frame_time(&self) -> Duration {
        Time::elapsed(&self.render_start, self.presentation_presented)
    }
}

impl Timings {
    const CLEANUP: usize = 360;

    pub fn new(
        refresh_interval: Option<Duration>,
        min_interval: Option<Duration>,
        vrr: bool,
        node: DrmNode,
    ) -> Self {
        let refresh_interval_ns = if let Some(interval) = &refresh_interval {
            assert_eq!(interval.as_secs(), 0);
            Some(NonZeroU64::new(interval.subsec_nanos().into()).unwrap())
        } else {
            None
        };

        let min_refresh_interval_ns = if let Some(interval) = &min_interval {
            assert_eq!(interval.as_secs(), 0);
            Some(NonZeroU64::new(interval.subsec_nanos().into()).unwrap())
        } else {
            None
        };

        let vendor = if let Ok(vendor) = std::fs::read_to_string(format!(
            "/sys/class/drm/renderD{}/device/vendor",
            node.minor()
        )) {
            u32::from_str_radix(&vendor.trim()[2..], 16).ok()
        } else {
            None
        };

        Self {
            refresh_interval_ns,
            min_refresh_interval_ns,
            vrr,
            vendor,

            glide: None,
            pacer: None,
            glide_stats: GlideStats::default(),

            pending_frame: None,
            previous_frames: VecDeque::new(),
        }
    }

    pub fn refresh_interval(&self) -> Duration {
        match self.refresh_interval_ns {
            Some(ns) => Duration::from_nanos(ns.get()),
            None => Duration::ZERO,
        }
    }

    pub fn set_refresh_interval(&mut self, interval: Option<Duration>) {
        self.refresh_interval_ns = interval
            .map(|duration| duration.subsec_nanos() as u64)
            .and_then(NonZeroU64::new);

        self.previous_frames.clear();
    }

    pub fn set_min_refresh_interval(&mut self, min_interval: Option<Duration>) {
        self.min_refresh_interval_ns = min_interval
            .map(|duration| duration.subsec_nanos() as u64)
            .and_then(NonZeroU64::new);
    }

    pub fn set_vrr(&mut self, vrr: bool) {
        self.vrr = vrr;
    }

    pub fn vrr(&self) -> bool {
        self.vrr
    }

    /// Vendor id of the GPU this output renders on.
    pub fn vendor(&self) -> Option<u32> {
        self.vendor
    }

    /// Sets the pacing limits for the current mode. A running pacer with other
    /// limits is dropped and starts again at the top rate.
    pub fn set_glide(&mut self, glide: Option<GlideSetup>) {
        if glide != self.glide {
            self.pacer = None;
            self.glide_stats = GlideStats::default();
        }
        self.glide = glide;
    }

    pub fn glide(&self) -> Option<&GlideSetup> {
        self.glide.as_ref()
    }

    /// Switches compositor-driven pacing on or off. On only takes effect when
    /// the output has pacing limits.
    pub fn set_pacing(&mut self, on: bool) {
        if !on {
            self.pacer = None;
            self.glide_stats.previous = None;
            self.glide_stats.last_gap = None;
        } else if self.pacer.is_none()
            && let Some(glide) = self.glide
        {
            self.pacer = Pacer::new(glide.config).ok();
        }
    }

    pub fn pacing(&self) -> bool {
        self.pacer.is_some()
    }

    /// Marks the user or the content as busy at `now` (monotonic).
    pub fn note_activity(&mut self, now: Duration) {
        if let Some(pacer) = self.pacer.as_mut() {
            pacer.note_activity(now);
        }
    }

    fn record_glide(&mut self, at: Duration) {
        let Some(glide) = self.glide else { return };
        if self.pacer.is_none() {
            return;
        }
        let stats = &mut self.glide_stats;
        let previous = stats.previous.replace(at);
        if let Some(prev) = previous
            && at > prev
        {
            let gap = at - prev;
            stats.frames += 1;
            stats.longest = stats.longest.max(gap);
            stats.shortest = Some(stats.shortest.map_or(gap, |s| s.min(gap)));
            if glide.lfc_enter_above.is_some_and(|limit| gap > limit) {
                stats.over_threshold += 1;
            }
            if let Some(last) = stats.last_gap {
                let step = (gap.as_secs_f64() / last.as_secs_f64() - 1.0).abs();
                stats.largest_step = stats.largest_step.max(step);
            }
            stats.last_gap = Some(gap);
        }
        let since = *stats.since.get_or_insert(at);
        if at.saturating_sub(since) >= Duration::from_secs(10) {
            if GlideTuning::get().log {
                info!(
                    target: "cosmic_comp::vrr",
                    frames = stats.frames,
                    shortest_ms = stats.shortest.unwrap_or_default().as_secs_f64() * 1e3,
                    longest_ms = stats.longest.as_secs_f64() * 1e3,
                    slowest_planned_ms = glide.config.slowest.as_secs_f64() * 1e3,
                    lfc_threshold_ms = glide.lfc_enter_above.map_or(0.0, |d| d.as_secs_f64() * 1e3),
                    gaps_over_lfc_threshold = stats.over_threshold,
                    largest_step_percent = stats.largest_step * 100.0,
                    min_hz = glide.min_hz,
                    max_hz = glide.max_hz,
                    "vrr glide: last 10 s"
                );
            }
            *stats = GlideStats {
                since: Some(at),
                previous: stats.previous,
                last_gap: stats.last_gap,
                ..GlideStats::default()
            };
        }
    }

    pub fn start_render(&mut self, clock: &Clock<Monotonic>) {
        self.pending_frame = Some(PendingFrame {
            render_start: clock.now(),
            render_duration_elements: None,
            render_duration_draw: None,
            presentation_submitted: None,
        });
    }

    pub fn elements_done(&mut self, clock: &Clock<Monotonic>) {
        if let Some(frame) = self.pending_frame.as_mut() {
            frame.render_duration_elements = Some(Time::elapsed(&frame.render_start, clock.now()));
        }
    }

    pub fn draw_done(&mut self, clock: &Clock<Monotonic>) {
        if let Some(frame) = self.pending_frame.as_mut() {
            frame.render_duration_draw = Some(
                Time::elapsed(&frame.render_start, clock.now())
                    - frame.render_duration_elements.unwrap_or(Duration::ZERO),
            );
        }
    }

    pub fn submitted_for_presentation(&mut self, clock: &Clock<Monotonic>) {
        if let Some(frame) = self.pending_frame.as_mut() {
            frame.presentation_submitted = Some(clock.now());
        }
    }

    pub fn presented(&mut self, value: Time<Monotonic>) {
        let at: Duration = value.into();
        self.record_glide(at);
        if let Some(pacer) = self.pacer.as_mut() {
            pacer.presented(at);
        }
        if let Some(frame) = self.pending_frame.take() {
            let new_frame = Frame {
                render_start: frame.render_start,
                render_duration_elements: frame.render_duration_elements.unwrap_or_default(),
                render_duration_draw: frame.render_duration_draw.unwrap_or_default(),
                presentation_submitted: frame.presentation_submitted.unwrap(),
                presentation_presented: value,
            };
            if new_frame.render_start > new_frame.presentation_submitted {
                debug!(
                    "frame time overflowed: {}",
                    new_frame.frame_time().as_millis()
                );
            }
            self.previous_frames.push_back(new_frame);

            if let Some(overflow) = self.previous_frames.len().checked_sub(Self::CLEANUP * 2) {
                self.previous_frames = self.previous_frames.split_off(overflow + Self::CLEANUP);
            }
        }
    }

    pub fn discard_current_frame(&mut self) {
        let _ = self.pending_frame.take();
    }

    pub fn max_rendertime(&self) -> Duration {
        self.previous_frames
            .iter()
            .map(|f| f.render_time())
            .max()
            .unwrap_or(Duration::ZERO)
    }

    pub fn min_rendertime(&self) -> Duration {
        self.previous_frames
            .iter()
            .map(|f| f.render_time())
            .min()
            .unwrap_or(Duration::ZERO)
    }

    pub fn max_frametime(&self, window: usize) -> Duration {
        self.previous_frames
            .iter()
            .rev()
            .take(window)
            .map(|f| f.frame_time())
            .max()
            .unwrap_or(Duration::ZERO)
    }

    pub fn min_frametime(&self, window: usize) -> Duration {
        self.previous_frames
            .iter()
            .rev()
            .take(window)
            .map(|f| f.frame_time())
            .min()
            .unwrap_or(Duration::ZERO)
    }

    pub fn avg_rendertime(&self) -> Duration {
        let Some(sum_rendertime) = self
            .previous_frames
            .iter()
            .map(|f| f.render_time())
            .try_fold(Duration::ZERO, |acc, x| acc.checked_add(x))
        else {
            return Duration::ZERO;
        };

        sum_rendertime
            .checked_div(self.previous_frames.len() as u32)
            .unwrap_or(Duration::ZERO)
    }

    pub fn avg_submittime(&self, window: usize) -> Option<Duration> {
        if self.previous_frames.len() < window || window == 0 {
            return None;
        }

        Some(
            self.previous_frames
                .iter()
                .rev()
                .take(window)
                .map(|f| f.submit_time())
                .try_fold(Duration::ZERO, |acc, x| acc.checked_add(x))?
                / (window.min(self.previous_frames.len()) as u32),
        )
    }

    pub fn avg_frametime(&self, window: usize) -> Option<Duration> {
        if self.previous_frames.len() < window || window == 0 {
            return None;
        }

        Some(
            self.previous_frames
                .iter()
                .rev()
                .take(window)
                .map(|f| f.frame_time())
                .try_fold(Duration::ZERO, |acc, x| acc.checked_add(x))?
                / (window.min(self.previous_frames.len()) as u32),
        )
    }

    pub fn avg_fps(&self) -> f64 {
        if self.previous_frames.is_empty() {
            return 0.0;
        }
        let secs = match (self.previous_frames.front(), self.previous_frames.back()) {
            (Some(Frame { render_start, .. }), Some(end_frame)) => {
                Time::elapsed(render_start, end_frame.render_start) + end_frame.frame_time()
            }
            _ => {
                return 0.0;
            }
        }
        .as_secs_f64();

        1.0 / (secs / self.previous_frames.len() as f64)
    }

    pub fn next_presentation_time(&self, clock: &Clock<Monotonic>) -> Duration {
        let mut now = clock.now().into();

        // The compositor sets the pace: present at the planned time, with or
        // without new content.
        if let Some(pacer) = self.pacer.as_ref() {
            return pacer.plan(now).present_at.saturating_sub(now);
        }

        let Some(refresh_interval_ns) = self.refresh_interval_ns else {
            return Duration::ZERO;
        };
        let Some(last_presentation_time): Option<Duration> = self
            .previous_frames
            .back()
            .map(|frame| frame.presentation_presented.into())
        else {
            return Duration::ZERO;
        };
        let refresh_interval_ns = refresh_interval_ns.get();

        if now <= last_presentation_time {
            // Got an early VBlank.
            let orig_now = now;
            now += Duration::from_nanos(refresh_interval_ns);

            if now < last_presentation_time {
                // Not sure when this can happen.
                error!(
                    now = ?orig_now,
                    ?last_presentation_time,
                    "got a 2+ early VBlank, {:?} until presentation",
                    last_presentation_time - now,
                );
                now = last_presentation_time + Duration::from_nanos(refresh_interval_ns);
            }
        }

        let since_last = now - last_presentation_time;
        let since_last_ns =
            since_last.as_secs() * 1_000_000_000 + u64::from(since_last.subsec_nanos());
        let to_next_ns = (since_last_ns / refresh_interval_ns + 1) * refresh_interval_ns;

        // If VRR is enabled and more than one frame passed since last presentation, assume that we
        // can present immediately.
        if self.vrr && to_next_ns > refresh_interval_ns {
            Duration::ZERO
        } else {
            last_presentation_time + Duration::from_nanos(to_next_ns) - now
        }
    }

    pub fn past_min_render_time(&self, clock: &Clock<Monotonic>) -> bool {
        let now: Duration = clock.now().into();
        let Some(min_refresh_interval_ns) = self.min_refresh_interval_ns else {
            return true;
        };
        let Some(last_presentation_time): Option<Duration> = self
            .previous_frames
            .back()
            .map(|frame| frame.presentation_presented.into())
        else {
            return true;
        };

        let min_refresh_interval_ns = min_refresh_interval_ns.get();
        if now <= last_presentation_time {
            return false;
        }

        const MIN_MARGIN: Duration = Duration::from_millis(3);
        let baseline = if let Some(refresh_interval_ns) = self.refresh_interval_ns {
            MIN_MARGIN.max(Duration::from_nanos(refresh_interval_ns.get() / 2))
        } else {
            MIN_MARGIN
        };

        let next_presentation_time =
            last_presentation_time + Duration::from_nanos(min_refresh_interval_ns);
        let deadline = next_presentation_time.saturating_sub(
            if let Some(avg_submittime) = self.avg_submittime(SAMPLE_TIME_WINDOW) {
                avg_submittime
            } else {
                baseline
            } + BASE_SAFETY_MARGIN,
        );

        now >= deadline
    }

    pub fn next_render_time(&self, clock: &Clock<Monotonic>) -> Duration {
        let Some(refresh_interval) = self.refresh_interval_ns else {
            return Duration::ZERO; // we don't know what to expect, so render immediately.
        };

        const MIN_MARGIN: Duration = Duration::from_millis(3);
        let baseline = MIN_MARGIN.max(Duration::from_nanos(refresh_interval.get() / 2));

        let estimated_presentation_time = self.next_presentation_time(clock);
        if estimated_presentation_time.is_zero() {
            return Duration::ZERO;
        }

        // Paced: under VRR a flip that arrives after the minimum frame time is
        // shown at once, so a frame meant to be longer than the minimum starts
        // rendering just one submit time early, without the safety margin
        // (that would make every paced frame about 3 ms short). At the top
        // rate the hardware holds an early flip, so the margin stays.
        if let Some(pacer) = self.pacer.as_ref() {
            let plan = pacer.plan(clock.now().into());
            let submit = self.avg_submittime(SAMPLE_TIME_WINDOW).unwrap_or(baseline);
            let margin = if plan.interval > pacer.config().fastest {
                submit
            } else {
                submit + BASE_SAFETY_MARGIN
            };
            return estimated_presentation_time.saturating_sub(margin);
        }

        // HACK: Nvidia returns `page_flip`/`commit` early, so we have no information to optimize latency on submission.
        if self.vendor == Some(0x10de) {
            return Duration::ZERO;
        }

        let Some(avg_submittime) = self.avg_submittime(SAMPLE_TIME_WINDOW) else {
            return estimated_presentation_time.saturating_sub(baseline + BASE_SAFETY_MARGIN);
        };

        let margin = avg_submittime + BASE_SAFETY_MARGIN;
        estimated_presentation_time.saturating_sub(margin)
    }
}

#[cfg(test)]
mod glide_tests {
    use super::*;

    fn tuning(pairs: &[(&str, &str)]) -> GlideTuning {
        GlideTuning::from_lookup(|key| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        })
    }

    const MODE_120: Duration = Duration::from_nanos(8_333_333);

    fn idle() -> GlideTuning {
        tuning(&[("MESMERIZE_VRR_GLIDE_IDLE", "1")])
    }

    /// The default holds the top rate: every paced frame is one mode interval.
    #[test]
    fn steady_by_default() {
        assert!(!tuning(&[]).idle_glide && idle().idle_glide);
        let setup = GlideSetup::for_amdgpu(&[50, 48], 120, MODE_120, &tuning(&[])).unwrap();
        assert_eq!(setup.config.slowest, MODE_120);
        let mut pacer = Pacer::new(setup.config).unwrap();
        let mut t = Duration::from_secs(1);
        pacer.presented(t);
        for _ in 0..1_000 {
            let plan = pacer.plan(t);
            assert_eq!(plan.present_at - t, MODE_120);
            t = plan.present_at;
            pacer.presented(t);
        }
    }

    #[test]
    fn defaults() {
        let t = tuning(&[]);
        assert!(t.enabled && !t.log);
        assert_eq!(t.rise_hz_per_s, 65.0);
        assert_eq!(t.fall_hz_per_s, 65.0);
        assert_eq!(t.hold, Duration::from_millis(1_500));
        assert_eq!(t.guard, Duration::from_millis(1));
        assert_eq!(t.min_hz, None);
    }

    #[test]
    fn overrides_and_rejects() {
        let t = tuning(&[
            ("MESMERIZE_VRR_GLIDE", "0"),
            ("MESMERIZE_VRR_GLIDE_RISE", "inf"),
            ("MESMERIZE_VRR_GLIDE_FALL", "-3"),
            ("MESMERIZE_VRR_GLIDE_HOLD_MS", "250"),
            ("MESMERIZE_VRR_GLIDE_GUARD_US", "500"),
            ("MESMERIZE_VRR_GLIDE_MIN_HZ", "48"),
            ("MESMERIZE_VRR_GLIDE_LOG", "1"),
        ]);
        assert!(!t.enabled && t.log);
        assert!(t.rise_hz_per_s.is_infinite());
        assert_eq!(t.fall_hz_per_s, 65.0, "a negative slew falls back");
        assert_eq!(t.hold, Duration::from_millis(250));
        assert_eq!(t.guard, Duration::from_micros(500));
        assert_eq!(t.min_hz, Some(48));
        let bad = tuning(&[
            ("MESMERIZE_VRR_GLIDE_HOLD_MS", "nan"),
            ("MESMERIZE_VRR_GLIDE_MIN_HZ", "0"),
        ]);
        assert_eq!(bad.hold, Duration::from_millis(1_500));
        assert_eq!(bad.min_hz, None);
    }

    /// A TV whose range limits say 50 Hz and whose FreeSync block says 48 Hz,
    /// in a 120 Hz mode: the 50 Hz limits are the stricter ones.
    #[test]
    fn strictest_minimum_wins() {
        let setup = GlideSetup::for_amdgpu(&[50, 48], 120, MODE_120, &idle()).unwrap();
        assert_eq!(setup.min_hz, 50);
        assert_eq!(setup.config.fastest, MODE_120);
        // 50-120: frame insertion above 18.750 ms, off below 16.250 ms
        assert_eq!(setup.lfc_enter_above, Some(Duration::from_micros(18_750)));
        assert_eq!(setup.config.slowest, Duration::from_micros(15_250));
        let only_48 = GlideSetup::for_amdgpu(&[48], 120, MODE_120, &idle()).unwrap();
        assert_eq!(only_48.config.slowest, Duration::from_micros(16_083));
        assert!(setup.config.slowest < only_48.config.slowest);
    }

    #[test]
    fn no_limits_no_pacing() {
        assert_eq!(
            GlideSetup::for_amdgpu(&[], 120, MODE_120, &tuning(&[])),
            None
        );
        // a range too narrow to pace in
        assert_eq!(
            GlideSetup::for_amdgpu(&[118], 120, MODE_120, &tuning(&[])),
            None
        );
    }

    #[test]
    fn paced_frames_stay_below_the_driver_threshold() {
        let setup = GlideSetup::for_amdgpu(&[50, 48], 120, MODE_120, &idle()).unwrap();
        let mut pacer = Pacer::new(setup.config).unwrap();
        let mut t = Duration::from_secs(1);
        pacer.note_activity(t);
        pacer.presented(t);
        let mut longest = Duration::ZERO;
        for _ in 0..1_000 {
            let plan = pacer.plan(t);
            longest = longest.max(plan.present_at - t);
            t = plan.present_at;
            pacer.presented(t);
        }
        assert_eq!(longest, setup.config.slowest);
        assert!(longest < setup.lfc_enter_above.unwrap());
    }
}
