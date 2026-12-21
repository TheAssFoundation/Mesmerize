//! Frame pacing for flicker-free variable refresh on the desktop.
//!
//! With variable refresh on, the panel shows each frame for as long as the
//! compositor waits before the next flip. Brightness on many panels depends on
//! that time, so a sudden change in it is visible as flicker. This module makes
//! the compositor own the cadence: it presents a frame on every tick, with or
//! without new content, and moves the tick length toward a target by a bounded
//! amount per frame.
//!
//! Standard library only. Times are `Duration`s on the monotonic clock, which is
//! how cosmic-comp's `Timings` already does its arithmetic.
//!
//! The driver numbers come from Linux 7.3.8,
//! `drivers/gpu/drm/amd/display/modules/freesync/freesync.c`.

use std::collections::VecDeque;
use std::time::Duration;

/// Flip-to-flip times at which amdgpu switches its own frame insertion
/// (low framerate compensation) on and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LfcZone {
    /// A gap longer than this switches frame insertion on.
    pub enter_above: Duration,
    /// A gap shorter than this switches it off again.
    pub exit_below: Duration,
}

/// The thresholds amdgpu applies to the time between two flips.
///
/// Ported from `mod_freesync_build_vrr_params()` and `apply_below_the_range()`,
/// with the same integer microsecond arithmetic. Pass the range the driver
/// reports for the current mode (debugfs `vrr_range`), not a guess from the EDID.
///
/// Returns `None` when the driver leaves frame insertion off, which it does when
/// the maximum is less than twice the minimum, and for ranges that make no sense.
pub fn amdgpu_lfc_zone(min_hz: u32, max_hz: u32) -> Option<LfcZone> {
    if min_hz == 0 || max_hz <= min_hz {
        return None;
    }
    let (min_hz, max_hz) = (u64::from(min_hz), u64::from(max_hz));
    if max_hz < 2 * min_hz {
        return None;
    }
    let max_duration = 1_000_000 / min_hz;
    let min_duration = 1_000_000 / max_hz;
    // BTR_MAX_MARGIN
    let margin = max_duration.saturating_sub(2 * min_duration).min(2_500);
    let max_render_time = max_duration - margin;
    Some(LfcZone {
        enter_above: Duration::from_micros(max_render_time + margin / 2),
        exit_below: Duration::from_micros(max_render_time - margin / 2),
    })
}

/// Why a configuration was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    /// The fastest and slowest frame times leave no room to pace.
    BadRange,
    /// A slew rate is zero, negative or not a number.
    BadSlew,
}

/// Limits for one output.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    /// Frame time at the panel's top refresh rate.
    pub fastest: Duration,
    /// Longest frame the pacer will ever plan. Keep it under
    /// [`LfcZone::exit_below`] so the driver never inserts frames of its own.
    pub slowest: Duration,
    /// How fast the refresh rate may rise, in Hz per second.
    pub rise_hz_per_s: f64,
    /// How fast the refresh rate may fall, in Hz per second.
    pub fall_hz_per_s: f64,
    /// How long after the last activity the pacer keeps the top rate.
    pub hold: Duration,
}

impl Config {
    /// The ramp AMD's own module uses for its static-screen mode:
    /// "Refresh rate ramp at a fixed rate of 65 Hz/second" (freesync.c).
    /// amdgpu on Linux never applies it while variable refresh is active.
    pub const AMD_RAMP_HZ_PER_S: f64 = 65.0;

    /// Default time at the top rate after the last activity.
    pub const DEFAULT_HOLD: Duration = Duration::from_millis(1_500);

    /// Limits for a panel driven by amdgpu.
    ///
    /// `guard` is the distance kept below the driver's switch-off threshold. It
    /// must be larger than the timing error of the thread that submits flips.
    pub fn for_amdgpu_panel(
        min_hz: u32,
        max_hz: u32,
        guard: Duration,
    ) -> Result<Config, ConfigError> {
        if min_hz == 0 || max_hz <= min_hz {
            return Err(ConfigError::BadRange);
        }
        let fastest = Duration::from_nanos(1_000_000_000 / u64::from(max_hz));
        let limit = match amdgpu_lfc_zone(min_hz, max_hz) {
            Some(zone) => zone.exit_below,
            // No frame insertion: the panel minimum itself is the limit.
            None => Duration::from_micros(1_000_000 / u64::from(min_hz)),
        };
        let slowest = limit.checked_sub(guard).ok_or(ConfigError::BadRange)?;
        if slowest <= fastest {
            return Err(ConfigError::BadRange);
        }
        Ok(Config {
            fastest,
            slowest,
            rise_hz_per_s: Self::AMD_RAMP_HZ_PER_S,
            fall_hz_per_s: Self::AMD_RAMP_HZ_PER_S,
            hold: Self::DEFAULT_HOLD,
        })
    }

    fn validate(&self) -> Result<(), ConfigError> {
        if self.fastest.is_zero() || self.slowest < self.fastest {
            return Err(ConfigError::BadRange);
        }
        for slew in [self.rise_hz_per_s, self.fall_hz_per_s] {
            if slew.is_nan() || slew <= 0.0 {
                return Err(ConfigError::BadSlew);
            }
        }
        Ok(())
    }
}

/// When the next frame goes out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Monotonic time of the next presentation. Never earlier than `now`.
    pub present_at: Duration,
    /// How long the frame on screen is meant to stay there.
    pub interval: Duration,
}

/// Decides the length of every frame on one output.
///
/// Call order per frame: [`Pacer::plan`] to schedule, present at that time
/// whether or not anything changed, then [`Pacer::presented`] with the
/// timestamp from the page-flip event.
#[derive(Debug, Clone)]
pub struct Pacer {
    cfg: Config,
    last_presented: Option<Duration>,
    /// Length of the last complete frame, kept inside the configured range.
    current: Duration,
    last_activity: Option<Duration>,
}

impl Pacer {
    pub fn new(cfg: Config) -> Result<Pacer, ConfigError> {
        cfg.validate()?;
        Ok(Pacer {
            cfg,
            last_presented: None,
            current: cfg.fastest,
            last_activity: None,
        })
    }

    pub fn config(&self) -> &Config {
        &self.cfg
    }

    /// Length of the last complete frame as the pacer sees it.
    pub fn current(&self) -> Duration {
        self.current
    }

    /// Forgets the presentation history and starts again from the top rate.
    /// Use it whenever something else drove the output: a mode set, variable
    /// refresh switched off, or a fullscreen application setting the pace.
    /// The time of the last activity is kept.
    pub fn reset(&mut self) {
        self.last_presented = None;
        self.current = self.cfg.fastest;
    }

    /// Marks the user or the content as busy at `now`.
    pub fn note_activity(&mut self, now: Duration) {
        self.last_activity = Some(self.last_activity.map_or(now, |t| t.max(now)));
    }

    /// Records a presentation. The measured frame length replaces the planned
    /// one, clamped to the configured range, so a late frame is followed by a
    /// glide and not by a second jump.
    pub fn presented(&mut self, at: Duration) {
        match self.last_presented {
            Some(prev) if at > prev => {
                self.current = (at - prev).clamp(self.cfg.fastest, self.cfg.slowest);
                self.last_presented = Some(at);
            }
            Some(_) => {}
            None => self.last_presented = Some(at),
        }
    }

    /// Plans the next presentation.
    pub fn plan(&self, now: Duration) -> Plan {
        let Some(last) = self.last_presented else {
            return Plan {
                present_at: now,
                interval: self.current,
            };
        };
        let target = if self.is_active(now) {
            self.cfg.fastest
        } else {
            self.cfg.slowest
        };
        let interval = self.step(self.current, target);
        Plan {
            present_at: (last + interval).max(now),
            interval,
        }
    }

    fn is_active(&self, now: Duration) -> bool {
        self.last_activity
            .is_some_and(|t| now.saturating_sub(t) < self.cfg.hold)
    }

    /// One frame's move from `current` toward `target` at a constant rate in
    /// Hz per second. A frame of length d lets the rate change by slew * d.
    /// Rounding always goes toward the smaller change.
    fn step(&self, current: Duration, target: Duration) -> Duration {
        if current == target {
            return target;
        }
        let d = current.as_secs_f64();
        let rate = 1.0 / d;
        let target_rate = 1.0 / target.as_secs_f64();
        if target < current {
            let next_rate = rate + self.cfg.rise_hz_per_s * d;
            if next_rate >= target_rate {
                return target;
            }
            let next = Duration::from_nanos((1e9 / next_rate).ceil() as u64);
            // Always make progress, even with a slew too small to move one nanosecond.
            next.min(current - Duration::from_nanos(1)).max(target)
        } else {
            let next_rate = rate - self.cfg.fall_hz_per_s * d;
            if next_rate <= target_rate {
                return target;
            }
            let next = Duration::from_nanos((1e9 / next_rate).floor() as u64);
            next.max(current + Duration::from_nanos(1)).min(target)
        }
    }
}

/// Tells steady content, such as video or an animation, from occasional
/// updates, such as a blinking text cursor or a clock.
#[derive(Debug, Clone)]
pub struct SustainedDamage {
    frames: usize,
    within: Duration,
    times: VecDeque<Duration>,
}

impl SustainedDamage {
    /// Content is sustained when the last `frames` updates fall inside `within`.
    /// `frames` below 2 is treated as 2.
    pub fn new(frames: usize, within: Duration) -> SustainedDamage {
        let frames = frames.max(2);
        SustainedDamage {
            frames,
            within,
            times: VecDeque::with_capacity(frames + 1),
        }
    }

    /// Records an update and says whether content is sustained right now.
    pub fn note(&mut self, now: Duration) -> bool {
        self.times.push_back(now);
        while self.times.len() > self.frames {
            self.times.pop_front();
        }
        self.times.len() == self.frames
            && now.saturating_sub(*self.times.front().unwrap()) <= self.within
    }
}
