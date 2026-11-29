use std::time::{Duration, Instant};

use memmap2::MmapMut;

use crate::buffer::{RenderBuffer, RetiredBuffers};
use crate::output::OutputId;
use crate::renderers::{Frame, WallpaperRenderer};
use crate::source_manager::SourceId;
use crate::stats::RenderStats;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_v1::WpFractionalScaleV1,
    viewporter::client::wp_viewport::WpViewport,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WallpaperId(pub(crate) u64);

pub(crate) struct WallpaperSurface {
    pub(crate) id: WallpaperId,
    pub(crate) output_id: OutputId,
    pub(crate) source_id: SourceId,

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

    pub(crate) fractional_scale: Option<WpFractionalScaleV1>,
    pub(crate) viewport: Option<WpViewport>,
    pub(crate) preferred_scale_120: Option<u32>,
    pub(crate) renderer: Box<dyn WallpaperRenderer>,
    pub(crate) dirty: bool,
    pub(crate) renderer_generation: u64,
}

impl WallpaperSurface {
    pub(crate) fn new(
        id: WallpaperId,
        output_id: OutputId,
        source_id: SourceId,
        renderer: Box<dyn WallpaperRenderer>,
    ) -> Self {
        Self {
            id,
            output_id,
            source_id,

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

            fractional_scale: None,
            viewport: None,
            preferred_scale_120: None,
            renderer,
            dirty: true,
            renderer_generation: 0,
        }
    }

    pub(crate) fn next_frame_deadline(&self) -> Instant {
        self.next_frame.unwrap_or_else(Instant::now)
    }

    pub(crate) fn can_render(&self) -> bool {
        self.active
            && self.scaling_ready()
            && self.frame_ready
            && self.mmap.is_some()
            && self.width > 0
            && self.height > 0
            && !self.needs_resize()
            && (self.renderer.is_animated() || self.dirty)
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

        if let Some(fractional_scale) = self.fractional_scale.take() {
            fractional_scale.destroy();
        }

        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }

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
            && self.scaling_ready()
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
        let scale = u64::from(self.effective_scale_120());

        let width = (u64::from(self.width) * scale + 60) / 120;

        let height = (u64::from(self.height) * scale + 60) / 120;

        (
            u32::try_from(width).expect("Physical width overflow"),
            u32::try_from(height).expect("Physical height overflow"),
        )
    }

    pub(crate) fn uses_fractional_scaling(&self) -> bool {
        self.fractional_scale.is_some() && self.viewport.is_some()
    }

    pub(crate) fn effective_scale_120(&self) -> u32 {
        if self.uses_fractional_scaling()
            && let Some(scale) = self.preferred_scale_120
        {
            return scale.max(1);
        }

        self.scale.max(1) as u32 * 120
    }

    pub(crate) fn scaling_ready(&self) -> bool {
        !self.uses_fractional_scaling() || self.preferred_scale_120.is_some()
    }

    pub(crate) fn initialize_buffer(&mut self, index: usize) {
        let buffer = &self.buffers[index];

        assert!(!buffer.busy, "Buffer is busy");

        let start = buffer.offset;
        let end = start + self.buffer_size;

        let mmap = self.mmap.as_mut().expect("Memory unavailable");

        let mut frame = Frame {
            pixels: &mut mmap[start..end],
            width: self.buffer_width as usize,
            height: self.buffer_height as usize,
            stride: self.stride,
        };

        self.renderer.initialize(&mut frame);
    }

    pub(crate) fn render_buffer(&mut self, index: usize, time: f32) {
        let buffer = &self.buffers[index];

        assert!(!buffer.busy, "Buffer is busy");

        let start = buffer.offset;
        let end = start + self.buffer_size;

        let mmap = self.mmap.as_mut().expect("Memory unavailable");

        let mut frame = Frame {
            pixels: &mut mmap[start..end],
            width: self.buffer_width as usize,
            height: self.buffer_height as usize,
            stride: self.stride,
        };

        self.renderer.render(&mut frame, time);
    }

    pub(crate) fn replace_renderer(&mut self, renderer: Box<dyn WallpaperRenderer>) {
        self.renderer = renderer;

        self.renderer_generation = self.renderer_generation.wrapping_add(1);

        self.dirty = true;

        self.next_frame = None;
    }
}
