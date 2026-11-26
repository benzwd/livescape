use std::time::{Duration, Instant};

use memmap2::MmapMut;

use wayland_client::protocol::wl_surface::WlSurface;

use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;

use crate::buffer::RenderBuffer;
use crate::output::OutputId;
use crate::stats::RenderStats;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WallpaperId(pub(crate) u64);

pub(crate) struct WallpaperSurface {
    pub(crate) id: WallpaperId,
    pub(crate) output_id: OutputId,

    pub(crate) surface: Option<WlSurface>,
    pub(crate) layer_surface: Option<ZwlrLayerSurfaceV1>,

    pub(crate) width: u32,
    pub(crate) height: u32,

    pub(crate) mmap: Option<MmapMut>,
    pub(crate) buffers: Vec<RenderBuffer>,
    pub(crate) stride: usize,
    pub(crate) buffer_size: usize,

    pub(crate) frame_ready: bool,
    pub(crate) last_frame: Option<Instant>,
    pub(crate) next_frame: Option<Instant>,

    pub(crate) stats: RenderStats,
    pub(crate) active: bool,
}

impl WallpaperSurface {
    pub(crate) fn new(id: WallpaperId, output_id: OutputId) -> Self {
        Self {
            id,
            output_id,

            surface: None,
            layer_surface: None,

            width: 0,
            height: 0,

            mmap: None,
            buffers: Vec::new(),
            stride: 0,
            buffer_size: 0,

            frame_ready: false,
            last_frame: None,
            next_frame: None,

            stats: RenderStats::new(),
            active: true,
        }
    }

    pub(crate) fn next_frame_deadline(&self) -> Instant {
        self.next_frame.unwrap_or_else(Instant::now)
    }

    pub(crate) fn can_render(&self) -> bool {
        self.active
            && self.frame_ready
            && self.mmap.is_some()
            && self.buffers.iter().any(|buffer| !buffer.busy)
    }

    pub(crate) fn advance_frame(&mut self, now: Instant, interval: Duration) {
        let deadline = self.next_frame.unwrap_or(now);

        let next = deadline + interval;

        self.last_frame = Some(now);

        self.next_frame = Some(if next <= now { now + interval } else { next });
    }

    pub(crate) fn deactivate(&mut self) {
        if !self.active {
            return;
        }

        self.active = false;
        self.frame_ready = false;
        self.next_frame = None;

        println!("Deactivated {:?} ({:?})", self.id, self.output_id);
    }

    pub(crate) fn destroy(&mut self) {
        self.deactivate();

        if let Some(layer_surface) = self.layer_surface.take() {
            layer_surface.destroy();
        }

        if let Some(surface) = self.surface.take() {
            surface.destroy();
        }

        for buffer in self.buffers.drain(..) {
            buffer.buffer.destroy();
        }

        self.mmap = None;

        println!("Destroyed {:?} ({:?})", self.id, self.output_id);
    }

    pub(crate) fn needs_buffers(&self) -> bool {
        self.active
            && self.width > 0
            && self.height > 0
            && self.mmap.is_none()
            && self.buffers.is_empty()
    }
}
