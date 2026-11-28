use std::time::Instant;

use crate::{
    AppResult,
    gpu::framebuffer::Framebuffer,
    source::WallpaperSource,
    transition::{TransitionConfig, TransitionState},
};

// -------------------------------------------------
// Transition framebuffers
// -------------------------------------------------

pub(crate) struct TransitionBuffers<'a> {
    pub(crate) old: Framebuffer<'a>,

    pub(crate) new: Framebuffer<'a>,
}

impl<'a> TransitionBuffers<'a> {
    pub(crate) fn new(gl: &'a glow::Context, width: u32, height: u32) -> AppResult<Self> {
        let old = Framebuffer::new(gl, width, height)?;

        let new = Framebuffer::new(gl, width, height)?;

        Ok(Self { old, new })
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        self.old.size()
    }
}

// -------------------------------------------------
// Transition playback
// -------------------------------------------------

pub(crate) struct TransitionPlayback {
    source: WallpaperSource,

    started_at: Instant,

    old_elapsed: f64,

    state: TransitionState,
}

impl TransitionPlayback {
    pub(crate) fn new(
        source: WallpaperSource,
        old_elapsed: f64,
        now: Instant,
        config: TransitionConfig,
    ) -> Self {
        Self {
            source,

            started_at: now,

            old_elapsed,

            state: TransitionState::new(now, config.duration, config.easing),
        }
    }

    pub(crate) fn source_elapsed(&self, now: Instant) -> f64 {
        self.old_elapsed + now.saturating_duration_since(self.started_at).as_secs_f64()
    }

    pub(crate) fn update(&self, now: Instant) -> AppResult<bool> {
        self.source.update(self.source_elapsed(now))
    }

    pub(crate) fn progress(&self, now: Instant) -> f32 {
        self.state.progress(now)
    }

    pub(crate) fn is_finished(&self, now: Instant) -> bool {
        self.state.is_finished(now)
    }
}
