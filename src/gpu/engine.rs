use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use wayland_client::QueueHandle;

use crate::gpu::{
    crossfade::CrossfadeRenderer,
    framebuffer::Framebuffer,
    transition::{TransitionBuffers, WindowTransition},
};
use crate::transition::TransitionConfig;
use crate::{
    AppResult, source::WallpaperSource, state::AppState, video::player::VideoPlayer,
    wallpaper::WallpaperId,
};
use std::collections::{HashMap, HashSet};

use super::{
    cuda::{driver::CudaDriver, renderer::CudaVideoRenderer},
    transfer::GpuTransfer,
};
use crate::source_manager::SourceId;

use super::{
    egl::EglContext, gradient::GpuGradientRenderer, image::GpuImageRenderer,
    video::GpuVideoRenderer, window::EglWindow,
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

    Image(GpuImageRenderer<'a>),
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

            WallpaperSource::Image { image, mode } => Ok(Self::Image(GpuImageRenderer::new(
                egl,
                image.as_ref(),
                *mode,
            )?)),
        }
    }

    fn update(&mut self) -> AppResult<bool> {
        match self {
            Self::Gradient(_) => Ok(false),

            Self::Video { renderer, player } => renderer.update(&player.borrow()),

            Self::CudaVideo { renderer, player } => renderer.update(&player.borrow()),

            Self::Image(_) => Ok(false),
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

            Self::Image(renderer) => renderer.render(width, height),
        }
    }

    fn is_animated(&self) -> bool {
        match self {
            Self::Gradient(_) => true,

            Self::Video { player, .. } | Self::CudaVideo { player, .. } => {
                !player.borrow().is_finished()
            }

            Self::Image(_) => false,
        }
    }
}

struct GpuWindow<'a> {
    id: WallpaperId,

    window: EglWindow,

    transition: Option<WindowTransition>,

    transition_buffers: Option<TransitionBuffers<'a>>,
}

pub(crate) struct GpuEngine<'a> {
    egl: &'a EglContext,

    renderers: HashMap<SourceId, GpuRenderer<'a>>,

    windows: Vec<GpuWindow<'a>>,

    transfer: GpuTransfer,

    cuda_driver: Option<&'a CudaDriver>,

    crossfade: CrossfadeRenderer<'a>,

    transition_config: TransitionConfig,
}

impl<'a> GpuEngine<'a> {
    pub(crate) fn new(
        egl: &'a EglContext,
        source_id: SourceId,
        source: &WallpaperSource,
        transfer: GpuTransfer,
        cuda_driver: Option<&'a CudaDriver>,
        transition_config: TransitionConfig,
    ) -> AppResult<Self> {
        egl.make_pbuffer_current()?;

        let renderer = GpuRenderer::new(egl, source, transfer, cuda_driver)?;

        let mut renderers = HashMap::new();

        renderers.insert(source_id, renderer);

        let crossfade = CrossfadeRenderer::new(egl)?;

        println!("GPU renderer registered for {:?}", source_id,);

        Ok(Self {
            egl,

            renderers,

            windows: Vec::new(),

            transfer,

            cuda_driver,

            crossfade,

            transition_config,
        })
    }

    pub(crate) fn update(&mut self) -> AppResult<bool> {
        self.egl.make_pbuffer_current()?;

        let now = Instant::now();

        let mut changed = false;

        for renderer in self.renderers.values_mut() {
            if renderer.update()? {
                changed = true;
            }
        }

        Framebuffer::bind_default(&self.egl.gl);

        for entry in &mut self.windows {
            let Some(transition) = entry.transition.as_ref() else {
                continue;
            };

            if transition.is_finished(now) {
                Self::finish_window_transition(entry);
            }

            changed = true;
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
                transition: None,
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

        let transition_now = Instant::now();

        for entry in &mut self.windows {
            let Some(wallpaper) = state
                .wallpapers
                .iter()
                .find(|wallpaper| wallpaper.id == entry.id)
            else {
                continue;
            };

            let source_id = wallpaper.source_id;

            let Some(source) = state.sources.get(source_id) else {
                continue;
            };

            let time = source.elapsed(transition_now) as f32;

            let Some(renderer) = self.renderers.get(&source_id) else {
                continue;
            };

            let animated = entry.transition.is_some() || renderer.is_animated();

            // Resolve the old source before borrowing
            // the wallpaper mutably.

            let old_render = if let Some(transition) = entry.transition.as_ref() {
                let old_source = state
                    .sources
                    .get(transition.old_source_id)
                    .ok_or("Missing transition source")?;

                let old_renderer = self
                    .renderers
                    .get(&transition.old_source_id)
                    .ok_or("Missing transition renderer")?;

                let old_time = old_source.elapsed(transition_now) as f32;

                let progress = transition.progress(transition_now);

                Some((old_renderer, old_time, progress))
            } else {
                None
            };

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

            // Respect the target frame rate.

            let now = Instant::now();

            if wallpaper.next_frame.is_some_and(|deadline| now < deadline) {
                continue;
            }

            let (width, height) = wallpaper.physical_size();

            if width == 0 || height == 0 {
                continue;
            }

            self.egl.make_window_current(&entry.window)?;

            self.egl.set_swap_interval(0)?;

            let Some(surface) = wallpaper.surface.as_ref() else {
                continue;
            };

            // Configure Wayland scaling.

            if let Some(viewport) = wallpaper.viewport.as_ref() {
                surface.set_buffer_scale(1);

                viewport.set_destination(wallpaper.width as i32, wallpaper.height as i32);
            } else {
                surface.set_buffer_scale(wallpaper.scale);
            }

            if let Some((old_renderer, old_time, progress)) = old_render {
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
                    .expect("Transition buffers must exist");

                // Pass 1: old source.

                buffers.old.bind();

                let old_result = old_renderer.render(width as i32, height as i32, old_time);

                Framebuffer::bind_default(&self.egl.gl);

                old_result?;

                // Pass 2: new source.

                buffers.new.bind();

                let new_result = renderer.render(width as i32, height as i32, time);

                Framebuffer::bind_default(&self.egl.gl);

                new_result?;

                // Pass 3: crossfade.

                self.crossfade.render(
                    buffers.old.color(),
                    buffers.new.color(),
                    width as i32,
                    height as i32,
                    progress,
                )?;
            } else {
                // Normal rendering.

                Framebuffer::bind_default(&self.egl.gl);

                renderer.render(width as i32, height as i32, time)?;
            }

            // Request the next Wayland frame callback.

            surface.frame(qhandle, wallpaper.id);

            // Present the rendered frame.

            self.egl.swap_buffers(&entry.window)?;

            wallpaper.advance_frame(now, frame_interval);

            wallpaper.frame_ready = false;

            wallpaper.dirty = false;
        }

        Ok(())
    }

    pub(crate) fn next_timeout(&self, state: &AppState) -> Option<Duration> {
        let now = Instant::now();

        let frame_timeout = state
            .wallpapers
            .iter()
            .filter(|wallpaper| {
                if !wallpaper.active
                    || !wallpaper.frame_ready
                    || !wallpaper.scaling_ready()
                    || wallpaper.width == 0
                    || wallpaper.height == 0
                {
                    return false;
                }

                let Some(renderer) = self.renderers.get(&wallpaper.source_id) else {
                    return false;
                };

                let transitioning = self
                    .windows
                    .iter()
                    .any(|entry| entry.id == wallpaper.id && entry.transition.is_some());

                transitioning || renderer.is_animated() || wallpaper.dirty
            })
            .map(|wallpaper| {
                wallpaper.next_frame.map_or(Duration::ZERO, |deadline| {
                    deadline.saturating_duration_since(now)
                })
            })
            .min();

        let source_timeout = state.sources.next_timeout(now);

        let transition_timeout = self
            .windows
            .iter()
            .filter_map(|entry| {
                entry
                    .transition
                    .as_ref()
                    .map(|transition| transition.remaining(now))
            })
            .min();

        [frame_timeout, source_timeout, transition_timeout]
            .into_iter()
            .flatten()
            .min()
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

            Framebuffer::bind_default(&self.egl.gl);

            Self::finish_window_transition(&mut entry);

            entry.transition_buffers = None;

            self.egl.destroy_window(entry.window)?;
        }

        Ok(())
    }

    pub(crate) fn shutdown(&mut self) -> AppResult<()> {
        self.egl.make_pbuffer_current()?;

        Framebuffer::bind_default(&self.egl.gl);

        while let Some(mut entry) = self.windows.pop() {
            Self::finish_window_transition(&mut entry);

            entry.transition_buffers = None;

            self.egl.destroy_window(entry.window)?;
        }

        if !self.renderers.is_empty() {
            self.renderers.clear();

            println!("All GPU renderers destroyed");
        }

        Ok(())
    }

    fn finish_window_transition(entry: &mut GpuWindow<'_>) {
        if entry.transition.take().is_none() {
            return;
        }

        entry.transition_buffers = None;

        println!("GPU transition finished for {:?}", entry.id,);
    }

    pub(crate) fn replace_source(
        &mut self,
        state: &AppState,
        new_source_id: SourceId,
        source: &WallpaperSource,
        wallpaper_ids: &[WallpaperId],
    ) -> AppResult<()> {
        self.egl.make_pbuffer_current()?;

        let mut renderer = GpuRenderer::new(self.egl, source, self.transfer, self.cuda_driver)?;

        renderer.update()?;

        self.renderers.insert(new_source_id, renderer);

        if let Err(error) = self.begin_transitions(state, new_source_id, wallpaper_ids) {
            self.renderers.remove(&new_source_id);

            return Err(error);
        }

        Ok(())
    }

    pub(crate) fn sync_renderers(&mut self, state: &AppState) -> AppResult<()> {
        self.egl.make_pbuffer_current()?;

        for (id, source) in state.sources.iter() {
            if self.renderers.contains_key(&id) {
                continue;
            }

            let mut renderer =
                GpuRenderer::new(self.egl, &source.source, self.transfer, self.cuda_driver)?;

            renderer.update()?;

            self.renderers.insert(id, renderer);

            println!("GPU renderer registered for {:?}", id,);
        }

        self.renderers.retain(|id, _| state.sources.contains(*id));

        Ok(())
    }

    pub(crate) fn transition_source_ids(&self) -> HashSet<SourceId> {
        self.windows
            .iter()
            .filter_map(|entry| {
                entry
                    .transition
                    .as_ref()
                    .map(|transition| transition.old_source_id)
            })
            .collect()
    }

    fn begin_transitions(
        &mut self,
        state: &AppState,
        new_source_id: SourceId,
        wallpaper_ids: &[WallpaperId],
    ) -> AppResult<()> {
        let wallpaper_ids = state.wallpapers_needing_source(wallpaper_ids, new_source_id);

        if wallpaper_ids.is_empty() {
            return Ok(());
        }

        if !self.renderers.contains_key(&new_source_id) {
            return Err(format!("Missing GPU renderer for {:?}", new_source_id,).into());
        }

        for wallpaper in &state.wallpapers {
            if !wallpaper_ids.contains(&wallpaper.id) {
                continue;
            }

            if !self.renderers.contains_key(&wallpaper.source_id) {
                return Err(format!("Missing GPU renderer for {:?}", wallpaper.source_id,).into());
            }
        }

        self.egl.make_pbuffer_current()?;

        let now = Instant::now();

        let config = self.transition_config;

        for entry in &mut self.windows {
            if !wallpaper_ids.contains(&entry.id) {
                continue;
            }

            let Some(wallpaper) = state
                .wallpapers
                .iter()
                .find(|wallpaper| wallpaper.active && wallpaper.id == entry.id)
            else {
                continue;
            };

            let old_source_id = wallpaper.source_id;

            Self::finish_window_transition(entry);

            if config.is_enabled() {
                entry.transition = Some(WindowTransition::new(old_source_id, now, config));

                println!(
                    "GPU transition started for {:?}: {:?} -> {:?}",
                    entry.id, old_source_id, new_source_id,
                );
            }
        }

        Ok(())
    }

    pub(crate) fn reuse_source(
        &mut self,
        state: &AppState,
        source_id: SourceId,
        wallpaper_ids: &[WallpaperId],
    ) -> AppResult<()> {
        self.begin_transitions(state, source_id, wallpaper_ids)
    }
}

impl Drop for GpuEngine<'_> {
    fn drop(&mut self) {
        if let Err(error) = self.shutdown() {
            eprintln!("Failed to shut down GPU engine: {error}");
        }
    }
}
