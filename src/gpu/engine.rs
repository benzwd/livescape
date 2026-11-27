use std::time::Instant;

use wayland_client::QueueHandle;

use crate::{AppResult, state::AppState, wallpaper::WallpaperId};

use super::{egl::EglContext, gradient::GpuGradientRenderer, window::EglWindow};
use std::time::Duration;
struct WindowEntry {
    id: WallpaperId,
    window: EglWindow,
}

pub(crate) struct GpuEngine<'a> {
    egl: &'a EglContext,

    renderer: GpuGradientRenderer<'a>,

    windows: Vec<WindowEntry>,
}

impl<'a> GpuEngine<'a> {
    pub(crate) fn new(egl: &'a EglContext) -> AppResult<Self> {
        let renderer = GpuGradientRenderer::new(egl)?;

        Ok(Self {
            egl,
            renderer,
            windows: Vec::new(),
        })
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

            if let Some(entry) = self
                .windows
                .iter_mut()
                .find(|entry| entry.id == wallpaper.id)
            {
                entry.window.resize(width, height)?;

                continue;
            }

            let surface = wallpaper
                .surface
                .as_ref()
                .ok_or("Wayland surface unavailable")?;

            let window = self.egl.create_window(surface, width, height)?;

            self.egl.make_window_current(&window)?;

            if let Err(error) = self.egl.set_swap_interval(0) {
                eprintln!("Unable to disable EGL swap interval: {error}");
            }

            self.windows.push(WindowEntry {
                id: wallpaper.id,
                window,
            });

            wallpaper.frame_ready = true;

            println!("GPU wallpaper ready: {:?}", wallpaper.id,);
        }

        Ok(())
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

            let entry = self.windows.remove(index);

            self.egl.destroy_window(entry.window)?;
        }

        Ok(())
    }

    pub(crate) fn render_all(
        &mut self,
        state: &mut AppState,
        qhandle: &QueueHandle<AppState>,
    ) -> AppResult<()> {
        let interval = state.frame_interval();

        let time = state.start_time.elapsed().as_secs_f32();

        for entry in &self.windows {
            let Some(wallpaper) = state.wallpaper_mut(entry.id) else {
                continue;
            };

            if !wallpaper.active || !wallpaper.frame_ready || !wallpaper.scaling_ready() {
                continue;
            }

            let now = Instant::now();

            if let Some(deadline) = wallpaper.next_frame
                && now < deadline
            {
                continue;
            }

            self.egl.make_window_current(&entry.window)?;

            let (width, height) = entry.window.size();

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

            self.renderer.render(width as i32, height as i32, time);

            // Request a callback for the upcoming
            // EGL-managed surface commit.
            surface.frame(qhandle, wallpaper.id);

            wallpaper.frame_ready = false;

            self.egl.swap_buffers(&entry.window)?;

            wallpaper.advance_frame(now, interval);
            wallpaper.dirty = false;
        }

        Ok(())
    }

    pub(crate) fn shutdown(&mut self) -> AppResult<()> {
        while let Some(entry) = self.windows.pop() {
            self.egl.destroy_window(entry.window)?;
        }

        self.egl.make_pbuffer_current()?;

        Ok(())
    }

    pub(crate) fn next_timeout(&self, state: &AppState) -> Option<Duration> {
        let now = Instant::now();

        self.windows
            .iter()
            .filter_map(|entry| {
                let wallpaper = state
                    .wallpapers
                    .iter()
                    .find(|wallpaper| wallpaper.id == entry.id)?;

                if !wallpaper.active || !wallpaper.frame_ready || !wallpaper.scaling_ready() {
                    return None;
                }

                Some(
                    wallpaper
                        .next_frame_deadline()
                        .saturating_duration_since(now),
                )
            })
            .min()
    }
}

impl Drop for GpuEngine<'_> {
    fn drop(&mut self) {
        if let Err(error) = self.shutdown() {
            eprintln!("GPU engine cleanup failed: {error}");
        }
    }
}
