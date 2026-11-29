use std::time::Instant;

use crate::{
    AppResult,
    source_manager::SourceId,
    transition::{TransitionConfig, TransitionState},
};

use super::framebuffer::Framebuffer;

pub(crate) struct TransitionBuffers<'a> {
    pub(crate) old: Framebuffer<'a>,
    pub(crate) new: Framebuffer<'a>,
}

impl<'a> TransitionBuffers<'a> {
    pub(crate) fn new(gl: &'a glow::Context, width: u32, height: u32) -> AppResult<Self> {
        Ok(Self {
            old: Framebuffer::new(gl, width, height)?,
            new: Framebuffer::new(gl, width, height)?,
        })
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        self.old.size()
    }
}

pub(crate) struct WindowTransition {
    pub(crate) old_source_id: SourceId,

    state: TransitionState,
}

impl WindowTransition {
    pub(crate) fn new(old_source_id: SourceId, now: Instant, config: TransitionConfig) -> Self {
        Self {
            old_source_id,

            state: TransitionState::new(now, config.duration, config.easing),
        }
    }

    pub(crate) fn progress(&self, now: Instant) -> f32 {
        self.state.progress(now)
    }

    pub(crate) fn is_finished(&self, now: Instant) -> bool {
        self.state.is_finished(now)
    }

    pub(crate) fn remaining(&self, now: Instant) -> std::time::Duration {
        self.state.remaining(now)
    }
}
