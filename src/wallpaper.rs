use std::time::{Duration, Instant};

use memmap2::MmapMut;

use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;

use crate::buffer::{RenderBuffer, RetiredBuffers};
use crate::output::OutputId;
use crate::stats::RenderStats;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WallpaperId(pub(crate) u64);

pub(crate) struct WallpaperSurface {
    pub(crate) id: WallpaperId,
    pub(crate) output_id: OutputId,

    pub(crate) surface: Option<WlSurface>,
    pub(crate) layer_surface: Option<ZwlrLayerSurfaceV1>,

    pub(crate) scale: i32,
    pub(crate) width: u32,
    pub(crate) height: u32,

    pub(crate) buffer_width: u32,
    pub(crate) buffer_height: u32,

    pub(crate) mmap: Option<MmapMut>,
    pub(crate) buffers: Vec<RenderBuffer>,
    pub(crate) retired_buffers: Vec<RetiredBuffers>,
    pub(crate) stride: usize,
    pub(crate) buffer_size: usize,
    pub(crate) pending_output_scale: Option<i32>,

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

            scale: 1,
            width: 0,
            height: 0,

            buffer_width: 0,
            buffer_height: 0,

            mmap: None,
            buffers: Vec::new(),
            retired_buffers: Vec::new(),
            stride: 0,
            buffer_size: 0,
            pending_output_scale: None,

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
            && self.width > 0
            && self.height > 0
            && !self.needs_resize()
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

        self.destroy_buffers();

        println!("Destroyed {:?} ({:?})", self.id, self.output_id,);
    }

    pub(crate) fn needs_buffers(&self) -> bool {
        self.active
            && self.width > 0
            && self.height > 0
            && self.mmap.is_none()
            && self.buffers.is_empty()
    }

    pub(crate) fn destroy_buffers(&mut self) {
        for buffer in self.buffers.drain(..) {
            buffer.buffer.destroy();
        }

        self.mmap = None;

        self.stride = 0;
        self.buffer_size = 0;

        self.buffer_width = 0;
        self.buffer_height = 0;

        for mut retired in self.retired_buffers.drain(..) {
            for buffer in retired.buffers.drain(..) {
                buffer.buffer.destroy();
            }
        }
    }

    pub(crate) fn retire_buffers(&mut self) {
        let Some(mmap) = self.mmap.take() else {
            return;
        };

        let buffers = std::mem::take(&mut self.buffers);

        self.retired_buffers.push(RetiredBuffers {
            buffers,
            _mmap: mmap,
        });

        self.stride = 0;
        self.buffer_size = 0;

        self.buffer_width = 0;
        self.buffer_height = 0;
    }

    pub(crate) fn release_buffer(&mut self, proxy: &WlBuffer) {
        for buffer in &mut self.buffers {
            if &buffer.buffer == proxy {
                buffer.busy = false;
                return;
            }
        }

        for retired in &mut self.retired_buffers {
            for buffer in &mut retired.buffers {
                if &buffer.buffer == proxy {
                    buffer.busy = false;
                    return;
                }
            }
        }
    }

    pub(crate) fn cleanup_retired_buffers(&mut self) {
        self.retired_buffers.retain_mut(|retired| {
            if retired.buffers.iter().any(|buffer| buffer.busy) {
                return true;
            }

            for buffer in retired.buffers.drain(..) {
                buffer.buffer.destroy();
            }

            println!("Retired buffers released");

            false
        });
    }

    pub(crate) fn needs_resize(&self) -> bool {
        let (width, height) = self.physical_size();

        self.active
            && self.mmap.is_some()
            && self.width > 0
            && self.height > 0
            && (width != self.buffer_width || height != self.buffer_height)
    }

    pub(crate) fn physical_size(&self) -> (u32, u32) {
        let scale = self.scale.max(1) as u32;

        (self.width * scale, self.height * scale)
    }
}
