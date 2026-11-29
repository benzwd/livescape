use std::time::{Duration, Instant};

use clap::ValueEnum;
use serde::{Deserialize, Serialize};

pub(crate) const DEFAULT_TRANSITION_DURATION: Duration = Duration::from_millis(800);

// -------------------------------------------------
// Easing
// -------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Easing {
    Linear,

    #[default]
    SmoothStep,

    EaseInOutCubic,
}

impl Easing {
    pub(crate) fn apply(self, progress: f32) -> f32 {
        let t = progress.clamp(0.0, 1.0);

        match self {
            Self::Linear => t,

            Self::SmoothStep => t * t * (3.0 - 2.0 * t),

            Self::EaseInOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TransitionConfig {
    pub(crate) duration: Duration,

    pub(crate) easing: Easing,
}

impl Default for TransitionConfig {
    fn default() -> Self {
        Self {
            duration: DEFAULT_TRANSITION_DURATION,
            easing: Easing::default(),
        }
    }
}

impl TransitionConfig {
    pub(crate) fn is_enabled(self) -> bool {
        !self.duration.is_zero()
    }
}

// -------------------------------------------------
// Transition state
// -------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub(crate) struct TransitionState {
    started_at: Instant,

    duration: Duration,

    easing: Easing,
}

impl TransitionState {
    pub(crate) fn new(started_at: Instant, duration: Duration, easing: Easing) -> Self {
        Self {
            started_at,
            duration,
            easing,
        }
    }

    pub(crate) fn elapsed(&self, now: Instant) -> Duration {
        now.saturating_duration_since(self.started_at)
    }

    pub(crate) fn remaining(&self, now: Instant) -> Duration {
        self.duration.saturating_sub(self.elapsed(now))
    }

    pub(crate) fn raw_progress(&self, now: Instant) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }

        let elapsed = self.elapsed(now);

        let progress = elapsed.as_secs_f64() / self.duration.as_secs_f64();

        progress.clamp(0.0, 1.0) as f32
    }

    pub(crate) fn progress(&self, now: Instant) -> f32 {
        self.easing.apply(self.raw_progress(now))
    }

    pub(crate) fn is_finished(&self, now: Instant) -> bool {
        self.elapsed(now) >= self.duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 0.00001,
            "Expected {expected}, got {actual}",
        );
    }

    #[test]
    fn linear_transition_progress() {
        let start = Instant::now();

        let transition = TransitionState::new(start, Duration::from_secs(1), Easing::Linear);

        assert_close(transition.progress(start), 0.0);

        assert_close(
            transition.progress(start + Duration::from_millis(250)),
            0.25,
        );

        assert_close(transition.progress(start + Duration::from_millis(500)), 0.5);

        assert_close(transition.progress(start + Duration::from_secs(1)), 1.0);
    }

    #[test]
    fn progress_is_clamped_after_completion() {
        let start = Instant::now();

        let transition = TransitionState::new(start, Duration::from_secs(1), Easing::Linear);

        assert_close(transition.progress(start + Duration::from_secs(10)), 1.0);
    }

    #[test]
    fn progress_before_start_is_zero() {
        let now = Instant::now();

        let transition = TransitionState::new(
            now + Duration::from_secs(1),
            Duration::from_secs(1),
            Easing::Linear,
        );

        assert_close(transition.progress(now), 0.0);
    }

    #[test]
    fn transition_completion() {
        let start = Instant::now();

        let transition =
            TransitionState::new(start, Duration::from_millis(800), Easing::SmoothStep);

        assert!(!transition.is_finished(start));

        assert!(!transition.is_finished(start + Duration::from_millis(799),));

        assert!(transition.is_finished(start + Duration::from_millis(800),));
    }

    #[test]
    fn zero_duration_is_immediate() {
        let start = Instant::now();

        let transition = TransitionState::new(start, Duration::ZERO, Easing::SmoothStep);

        assert_close(transition.progress(start), 1.0);

        assert!(transition.is_finished(start));

        assert_eq!(transition.remaining(start), Duration::ZERO,);
    }

    #[test]
    fn remaining_duration() {
        let start = Instant::now();

        let transition = TransitionState::new(start, Duration::from_millis(800), Easing::Linear);

        assert_eq!(
            transition.remaining(start + Duration::from_millis(300),),
            Duration::from_millis(500),
        );

        assert_eq!(
            transition.remaining(start + Duration::from_secs(2),),
            Duration::ZERO,
        );
    }

    #[test]
    fn smoothstep_values() {
        assert_close(Easing::SmoothStep.apply(0.0), 0.0);

        assert_close(Easing::SmoothStep.apply(0.25), 0.15625);

        assert_close(Easing::SmoothStep.apply(0.5), 0.5);

        assert_close(Easing::SmoothStep.apply(0.75), 0.84375);

        assert_close(Easing::SmoothStep.apply(1.0), 1.0);
    }

    #[test]
    fn cubic_values() {
        assert_close(Easing::EaseInOutCubic.apply(0.0), 0.0);

        assert_close(Easing::EaseInOutCubic.apply(0.25), 0.0625);

        assert_close(Easing::EaseInOutCubic.apply(0.5), 0.5);

        assert_close(Easing::EaseInOutCubic.apply(0.75), 0.9375);

        assert_close(Easing::EaseInOutCubic.apply(1.0), 1.0);
    }

    #[test]
    fn easing_is_monotonic() {
        for easing in [Easing::Linear, Easing::SmoothStep, Easing::EaseInOutCubic] {
            let mut previous = 0.0;

            for i in 0..=1000 {
                let t = i as f32 / 1000.0;

                let value = easing.apply(t);

                assert!((0.0..=1.0).contains(&value));

                assert!(value >= previous);

                previous = value;
            }
        }
    }

    #[test]
    fn default_transition_configuration() {
        assert_eq!(Easing::default(), Easing::SmoothStep,);

        assert_eq!(DEFAULT_TRANSITION_DURATION, Duration::from_millis(800),);
    }

    #[test]
    fn default_config_enables_transition() {
        let config = TransitionConfig::default();

        assert!(config.is_enabled());

        assert_eq!(config.duration, Duration::from_millis(800),);

        assert_eq!(config.easing, Easing::SmoothStep,);
    }

    #[test]
    fn zero_duration_disables_transition() {
        let config = TransitionConfig {
            duration: Duration::ZERO,

            easing: Easing::Linear,
        };

        assert!(!config.is_enabled());
    }

    #[test]
    fn custom_transition_config() {
        let config = TransitionConfig {
            duration: Duration::from_secs(2),

            easing: Easing::EaseInOutCubic,
        };

        let start = Instant::now();

        let transition = TransitionState::new(start, config.duration, config.easing);

        assert_close(
            transition.progress(start + Duration::from_millis(500)),
            0.0625,
        );
    }
}
