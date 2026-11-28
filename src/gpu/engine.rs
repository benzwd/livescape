use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use wayland_client::QueueHandle;

use crate::gpu::{
    crossfade::CrossfadeRenderer,
    framebuffer::Framebuffer,
    transition::{TransitionBuffers, TransitionPlayback},
};
use crate::transition::TransitionConfig;
use crate::{
    AppResult, source::WallpaperSource, state::AppState, video::player::VideoPlayer,
    wallpaper::WallpaperId,
};

use super::{
    cuda::{driver::CudaDriver, renderer::CudaVideoRenderer},
    transfer::GpuTransfer,
};

use super::{
    egl::EglContext, gradient::GpuGradientRenderer, video::GpuVideoRenderer, window::EglWindow,
};

enum GpuRenderer<'a> {
    Gradient(GpuGradientRenderer<'a>),

    Video {
        renderer: GpuVideoRenderer<'a>,
        player: Rc<RefCell<VideoPlayer>>,
    },

    CudaVideo {
        renderer: CudaVideoRenderer<'a>,
        player: Rc<RefCell<VideoPlayer>>,
    },
}

impl<'a> GpuRenderer<'a> {
    fn new(
        egl: &'a EglContext,
        source: &WallpaperSource,
        transfer: GpuTransfer,
        cuda_driver: Option<&'a CudaDriver>,
    ) -> AppResult<Self> {
        match source {
            WallpaperSource::Gradient => Ok(Self::Gradient(GpuGradientRenderer::new(egl)?)),

            WallpaperSource::Video { .. } => {
                let (player, mode) = source.video_player().ok_or("Missing video player")?;

                match transfer {
                    GpuTransfer::Download => Ok(Self::Video {
                        renderer: GpuVideoRenderer::new(egl, mode)?,
                        player,
                    }),

                    GpuTransfer::Direct => {
                        let driver = cuda_driver.ok_or("Missing CUDA driver")?;

                        Ok(Self::CudaVideo {
                            renderer: CudaVideoRenderer::new(egl, driver, mode)?,
                            player,
                        })
                    }
                }
            }

            WallpaperSource::Image { .. } => Err("GPU image rendering is not supported yet".into()),
        }
    }

    fn update(&mut self) -> AppResult<bool> {
        match self {
            Self::Gradient(_) => Ok(false),

            Self::Video { renderer, player } => renderer.update(&player.borrow()),

            Self::CudaVideo { renderer, player } => renderer.update(&player.borrow()),
        }
    }

    fn render(&self, width: i32, height: i32, time: f32) -> AppResult<()> {
        match self {
            Self::Gradient(renderer) => {
                renderer.render(width, height, time);

                Ok(())
            }

            Self::Video { renderer, .. } => renderer.render(width, height),

            Self::CudaVideo { renderer, .. } => renderer.render(width, height),
        }
    }

    fn is_animated(&self) -> bool {
        match self {
            Self::Gradient(_) => true,

            Self::Video { player, .. } | Self::CudaVideo { player, .. } => {
                !player.borrow().is_finished()
            }
        }
    }
}

struct GpuTransition<'a> {
    old_renderer: GpuRenderer<'a>,

    playback: TransitionPlayback,
}

struct GpuWindow<'a> {
    id: WallpaperId,
    window: EglWindow,
    transition_buffers: Option<TransitionBuffers<'a>>,
}

pub(crate) struct GpuEngine<'a> {
    egl: &'a EglContext,

    renderer: GpuRenderer<'a>,

    windows: Vec<GpuWindow<'a>>,

    transfer: GpuTransfer,

    cuda_driver: Option<&'a CudaDriver>,

    crossfade: CrossfadeRenderer<'a>,

    transition: Option<GpuTransition<'a>>,

    transition_config: TransitionConfig,
}

impl<'a> GpuEngine<'a> {
    pub(crate) fn new(
        egl: &'a EglContext,
        source: &WallpaperSource,
        transfer: GpuTransfer,
        cuda_driver: Option<&'a CudaDriver>,
        transition_config: TransitionConfig,
    ) -> AppResult<Self> {
        let crossfade = CrossfadeRenderer::new(egl)?;
        let renderer = GpuRenderer::new(egl, source, transfer, cuda_driver)?;

        println!(
            "GPU transitions: enabled={}, duration={}ms, easing={:?}",
            transition_config.is_enabled(),
            transition_config.duration.as_millis(),
            transition_config.easing,
        );

        Ok(Self {
            egl,

            renderer,

            windows: Vec::new(),

            transfer,

            cuda_driver,

            crossfade,

            transition: None,

            transition_config,
        })
    }

    pub(crate) fn update(&mut self) -> AppResult<bool> {
        self.egl.make_pbuffer_current()?;

        let now = Instant::now();

        let mut changed = self.renderer.update()?;

        if let Some(transition) = self.transition.as_mut() {
            if transition.playback.is_finished(now) {
                self.finish_transition();

                changed = true;
            } else {
                transition.playback.update(now)?;

                transition.old_renderer.update()?;

                changed = true;
            }
        }

        Ok(changed)
    }

    pub(crate) fn sync_windows(&mut self, state: &mut AppState) -> AppResult<()> {
        for wallpaper in &mut state.wallpapers {
            if !wallpaper.active
                || !wallpaper.scaling_ready()
                || wallpaper.width == 0
                || wallpaper.height == 0
            {
                continue;
            }

            let (width, height) = wallpaper.physical_size();

            if width == 0 || height == 0 {
                continue;
            }

            if let Some(entry) = self
                .windows
                .iter_mut()
                .find(|entry| entry.id == wallpaper.id)
            {
                if entry.window.size() != (width, height) {
                    entry.window.resize(width, height)?;

                    wallpaper.dirty = true;
                }

                continue;
            }

            let surface = wallpaper
                .surface
                .as_ref()
                .ok_or("Wayland surface unavailable")?;

            let window = self.egl.create_window(surface, width, height)?;

            self.windows.push(GpuWindow {
                id: wallpaper.id,
                window,
                transition_buffers: None,
            });

            wallpaper.frame_ready = true;
            wallpaper.dirty = true;

            println!("GPU wallpaper ready: {:?}", wallpaper.id,);
        }

        Ok(())
    }

    pub(crate) fn render_all(
        &mut self,
        state: &mut AppState,
        qhandle: &QueueHandle<AppState>,
    ) -> AppResult<()> {
        if !state.running {
            return Ok(());
        }

        let frame_interval = state.frame_interval();

        let time = state.source_elapsed() as f32;

        let animated = self.transition.is_some() || self.renderer.is_animated();

        let transition_now = Instant::now();

        for entry in &mut self.windows {
            let Some(wallpaper) = state.wallpaper_mut(entry.id) else {
                continue;
            };

            if !wallpaper.active
                || !wallpaper.frame_ready
                || !wallpaper.scaling_ready()
                || wallpaper.width == 0
                || wallpaper.height == 0
            {
                continue;
            }

            if !animated && !wallpaper.dirty {
                continue;
            }

            let now = Instant::now();

            if let Some(deadline) = wallpaper.next_frame
                && now < deadline
            {
                continue;
            }

            let (width, height) = entry.window.size();

            if width == 0 || height == 0 {
                continue;
            }

            self.egl.make_window_current(&entry.window)?;
            self.egl.set_swap_interval(0)?;

            let surface = wallpaper
                .surface
                .as_ref()
                .ok_or("Wayland surface unavailable")?;

            if let Some(viewport) = wallpaper.viewport.as_ref() {
                surface.set_buffer_scale(1);

                viewport.set_destination(wallpaper.width as i32, wallpaper.height as i32);
            } else {
                surface.set_buffer_scale(wallpaper.scale);
            }

            if let Some(transition) = self.transition.as_ref() {
                let needs_buffers = entry
                    .transition_buffers
                    .as_ref()
                    .is_none_or(|buffers| buffers.size() != (width, height));

                if needs_buffers {
                    entry.transition_buffers =
                        Some(TransitionBuffers::new(&self.egl.gl, width, height)?);
                }

                let buffers = entry
                    .transition_buffers
                    .as_ref()
                    .expect("Missing transition buffers");

                let old_time = transition.playback.source_elapsed(transition_now) as f32;

                buffers.old.bind();

                let old_result =
                    transition
                        .old_renderer
                        .render(width as i32, height as i32, old_time);

                Framebuffer::bind_default(&self.egl.gl);

                old_result?;
                buffers.new.bind();

                let new_result = self.renderer.render(width as i32, height as i32, time);

                Framebuffer::bind_default(&self.egl.gl);

                new_result?;
                let progress = transition.playback.progress(transition_now);

                self.crossfade.render(
                    buffers.old.color(),
                    buffers.new.color(),
                    width as i32,
                    height as i32,
                    progress,
                )?;
            } else {
                Framebuffer::bind_default(&self.egl.gl);

                self.renderer.render(width as i32, height as i32, time)?;
            }

            surface.frame(qhandle, wallpaper.id);

            // eglSwapBuffers effectue le commit Wayland.
            self.egl.swap_buffers(&entry.window)?;

            wallpaper.advance_frame(now, frame_interval);

            wallpaper.frame_ready = false;
            wallpaper.dirty = false;
        }

        Ok(())
    }

    pub(crate) fn next_timeout(&self, state: &AppState) -> Option<Duration> {
        let now = Instant::now();

        let animated = self.transition.is_some() || self.renderer.is_animated();

        let render_timeout = self
            .windows
            .iter()
            .filter_map(|entry| {
                let wallpaper = state
                    .wallpapers
                    .iter()
                    .find(|wallpaper| wallpaper.id == entry.id)?;

                if !wallpaper.active
                    || !wallpaper.frame_ready
                    || !wallpaper.scaling_ready()
                    || wallpaper.width == 0
                    || wallpaper.height == 0
                    || (!animated && !wallpaper.dirty)
                {
                    return None;
                }

                Some(
                    wallpaper
                        .next_frame_deadline()
                        .saturating_duration_since(now),
                )
            })
            .min();

        let time = state.source_elapsed();

        let video_timeout = state.source.next_timeout(time);

        match (render_timeout, video_timeout) {
            (Some(render), Some(video)) => Some(render.min(video)),

            (Some(render), None) => Some(render),

            (None, Some(video)) => Some(video),

            (None, None) => None,
        }
    }

    pub(crate) fn cleanup_inactive(&mut self, state: &AppState) -> AppResult<()> {
        let mut index = 0;

        while index < self.windows.len() {
            let id = self.windows[index].id;

            let active = state
                .wallpapers
                .iter()
                .any(|wallpaper| wallpaper.id == id && wallpaper.active);

            if active {
                index += 1;
                continue;
            }

            self.egl.make_pbuffer_current()?;

            let mut entry = self.windows.remove(index);

            entry.transition_buffers = None;

            self.egl.destroy_window(entry.window)?;
        }

        Ok(())
    }

    pub(crate) fn shutdown(&mut self) -> AppResult<()> {
        self.egl.make_pbuffer_current()?;
        self.finish_transition();

        while let Some(entry) = self.windows.pop() {
            self.egl.destroy_window(entry.window)?;
        }

        Ok(())
    }

    fn finish_transition(&mut self) {
        if self.transition.is_none() {
            return;
        }

        Framebuffer::bind_default(&self.egl.gl);

        for entry in &mut self.windows {
            entry.transition_buffers = None;
        }

        self.transition = None;

        println!("GPU crossfade transition resources released");
    }

    pub(crate) fn replace_source(
        &mut self,
        source: &WallpaperSource,
        old_source: &WallpaperSource,
        old_elapsed: f64,
    ) -> AppResult<()> {
        self.egl.make_pbuffer_current()?;
        let mut renderer = GpuRenderer::new(self.egl, source, self.transfer, self.cuda_driver)?;

        renderer.update()?;
        self.finish_transition();
        if !self.transition_config.is_enabled() {
            self.renderer = renderer;

            println!("GPU renderer replaced without transition");

            return Ok(());
        }

        let old_renderer = std::mem::replace(&mut self.renderer, renderer);
        let now = Instant::now();

        let playback =
            TransitionPlayback::new(old_source.clone(), old_elapsed, now, self.transition_config);

        self.transition = Some(GpuTransition {
            old_renderer,

            playback,
        });

        println!(
            "GPU crossfade transition started: {}ms, {:?}",
            self.transition_config.duration.as_millis(),
            self.transition_config.easing,
        );

        Ok(())
    }
}

impl Drop for GpuEngine<'_> {
    fn drop(&mut self) {
        if let Err(error) = self.shutdown() {
            eprintln!("Failed to shut down GPU engine: {error}");
        }
    }
}
