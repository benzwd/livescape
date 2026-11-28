use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use wayland_client::QueueHandle;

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

struct GpuWindow {
    id: WallpaperId,
    window: EglWindow,
}

pub(crate) struct GpuEngine<'a> {
    egl: &'a EglContext,

    renderer: GpuRenderer<'a>,

    windows: Vec<GpuWindow>,

    transfer: GpuTransfer,

    cuda_driver: Option<&'a CudaDriver>,
}

impl<'a> GpuEngine<'a> {
    pub(crate) fn new(
        egl: &'a EglContext,
        source: &WallpaperSource,
        transfer: GpuTransfer,
        cuda_driver: Option<&'a CudaDriver>,
    ) -> AppResult<Self> {
        let renderer = GpuRenderer::new(egl, source, transfer, cuda_driver)?;

        Ok(Self {
            egl,

            renderer,

            windows: Vec::new(),

            transfer,

            cuda_driver,
        })
    }

    pub(crate) fn update(&mut self) -> AppResult<bool> {
        self.egl.make_pbuffer_current()?;

        self.renderer.update()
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

        let animated = self.renderer.is_animated();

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

            self.renderer.render(width as i32, height as i32, time)?;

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

        let animated = self.renderer.is_animated();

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

            let entry = self.windows.remove(index);

            self.egl.destroy_window(entry.window)?;
        }

        Ok(())
    }

    pub(crate) fn shutdown(&mut self) -> AppResult<()> {
        self.egl.make_pbuffer_current()?;

        while let Some(entry) = self.windows.pop() {
            self.egl.destroy_window(entry.window)?;
        }

        Ok(())
    }

    pub(crate) fn replace_source(&mut self, source: &WallpaperSource) -> AppResult<()> {
        self.egl.make_pbuffer_current()?;

        let mut renderer = GpuRenderer::new(self.egl, source, self.transfer, self.cuda_driver)?;
        renderer.update()?;
        self.renderer = renderer;

        println!("GPU renderer replaced");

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
