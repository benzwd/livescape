use std::collections::HashSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use wayland_client::Proxy;
use wayland_client::protocol::{wl_compositor::WlCompositor, wl_shm::WlShm};

use wayland_protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    viewporter::client::wp_viewporter::WpViewporter,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;

use crate::AppResult;
use crate::backend::RenderBackend;
use crate::config::Config;
use crate::gpu::transfer::GpuTransfer;
use crate::loading::LoadingStatus;
use crate::loading_tracker::LoadingTracker;
use crate::output::{Output, OutputId};
use crate::request_queue::RequestQueue;
use crate::source::WallpaperSource;
use crate::source_config::SourceConfig;
use crate::source_manager::{ManagedSource, SourceId, SourceManager};
use crate::source_target::SourceTarget;
use crate::wallpaper::{WallpaperId, WallpaperSurface};
use crate::wallpaper_request::{RequestOrigin, WallpaperRequest};

pub(crate) struct AppState {
    next_wallpaper_id: u64,
    requests: RequestQueue,

    pub(crate) running: bool,
    pub(crate) compositor: Option<WlCompositor>,
    pub(crate) layer_shell: Option<ZwlrLayerShellV1>,
    pub(crate) shm: Option<WlShm>,

    pub(crate) outputs: Vec<Output>,
    pub(crate) target_output: Option<String>,

    pub(crate) wallpapers: Vec<WallpaperSurface>,

    pub(crate) start_time: Instant,
    pub(crate) target_fps: u32,

    pub(crate) fractional_scale_manager: Option<WpFractionalScaleManagerV1>,
    pub(crate) viewporter: Option<WpViewporter>,
    pub(crate) backend: RenderBackend,

    pub(crate) gpu_transfer: GpuTransfer,
    pub(crate) source_config: SourceConfig,
    pub(crate) loading_status: LoadingStatus,
    pub(crate) loading_tracker: LoadingTracker,
    pub(crate) sources: SourceManager,

    pub(crate) default_source_id: SourceId,
}

impl AppState {
    pub(crate) fn new(config: Config, source: WallpaperSource) -> Self {
        let mut sources = SourceManager::new();

        let now = Instant::now();

        let default_source_id = sources.insert(
            source,
            config.image.clone().or_else(|| config.video.clone()),
            now,
        );

        Self {
            next_wallpaper_id: 0,
            requests: RequestQueue::new(),

            running: true,
            compositor: None,
            layer_shell: None,
            shm: None,

            outputs: Vec::new(),
            target_output: config.output,

            wallpapers: Vec::new(),

            start_time: now,
            target_fps: config.fps,

            fractional_scale_manager: None,
            viewporter: None,
            backend: config.backend,

            gpu_transfer: config.gpu_transfer,

            source_config: SourceConfig {
                mode: config.mode,
                looping: !config.no_loop,
                hwdec: config.hwdec,
                transfer: config.gpu_transfer.frame_transfer(),
            },

            loading_status: LoadingStatus::Idle,
            loading_tracker: LoadingTracker::new(),

            sources,
            default_source_id,
        }
    }

    pub(crate) fn frame_interval(&self) -> Duration {
        Duration::from_secs_f64(1.0 / self.target_fps.max(1) as f64)
    }

    pub(crate) fn next_frame_deadline(&self) -> Option<Instant> {
        self.wallpapers
            .iter()
            .filter(|wallpaper| wallpaper.can_render())
            .map(WallpaperSurface::next_frame_deadline)
            .min()
    }

    pub(crate) fn wallpaper_mut(&mut self, id: WallpaperId) -> Option<&mut WallpaperSurface> {
        self.wallpapers
            .iter_mut()
            .find(|wallpaper| wallpaper.id == id)
    }

    pub(crate) fn allocate_wallpaper_id(&mut self) -> WallpaperId {
        let id = WallpaperId(self.next_wallpaper_id);

        self.next_wallpaper_id += 1;

        id
    }

    pub(crate) fn remove_output(&mut self, id: OutputId) {
        let index = self.outputs.iter().position(|output| output.id == id);

        let Some(index) = index else {
            return;
        };

        let output = self.outputs.remove(index);

        println!(
            "Output removed: {} ({:?})",
            output.name.as_deref().unwrap_or("Unknown"),
            output.id,
        );

        if output.proxy.version() >= 3 {
            output.proxy.release();
        }

        for wallpaper in &mut self.wallpapers {
            if wallpaper.output_id == id {
                wallpaper.deactivate();
            }
        }
    }

    pub(crate) fn cleanup_inactive_wallpapers(&mut self) {
        self.wallpapers.retain_mut(|wallpaper| {
            if wallpaper.active {
                true
            } else {
                wallpaper.destroy();

                false
            }
        });
    }

    pub(crate) fn update_output_scale(&mut self, output_id: OutputId, scale: i32) {
        let scale = scale.max(1);

        for wallpaper in &mut self.wallpapers {
            if !wallpaper.active {
                continue;
            }

            if wallpaper.output_id != output_id {
                continue;
            }

            wallpaper.pending_output_scale = Some(scale);

            println!("Pending output scale for {:?}: {}", wallpaper.id, scale,);
        }
    }

    pub(crate) fn request_wallpaper(&mut self, path: PathBuf, target: SourceTarget) -> u64 {
        let id = self.requests.push(path.clone(), target.clone());

        self.register_wallpaper_request(id, path, &target);

        id
    }

    pub(crate) fn request_restoration(&mut self, path: PathBuf, target: SourceTarget) -> u64 {
        let id =
            self.requests
                .push_with_origin(path.clone(), target.clone(), RequestOrigin::Restore);

        self.register_wallpaper_request(id, path, &target);

        id
    }

    fn register_wallpaper_request(&mut self, id: u64, path: PathBuf, target: &SourceTarget) {
        let status = LoadingStatus::Pending { id, path };

        self.loading_tracker.register(target, status.clone());

        self.loading_status = status;
    }

    pub(crate) fn take_wallpaper_request(&mut self) -> Option<WallpaperRequest> {
        self.requests.pop()
    }

    pub(crate) fn reset_source_clock(&mut self) {
        self.sources
            .get_mut(self.default_source_id)
            .expect("Default source must exist")
            .reset_clock(Instant::now());
    }

    pub(crate) fn replace_source(
        &mut self,
        source: WallpaperSource,
        path: Option<PathBuf>,
        target: &SourceTarget,
        wallpaper_ids: &[WallpaperId],
    ) -> SourceId {
        let new_source_id = self.sources.insert(source, path, Instant::now());

        self.assign_source(new_source_id, target, wallpaper_ids);

        new_source_id
    }

    pub(crate) fn is_latest_request(&self, id: u64, target: &SourceTarget) -> bool {
        self.requests.is_latest(id, target)
    }

    fn update_loading_status(&mut self, id: u64, target: &SourceTarget, status: LoadingStatus) {
        if !self.requests.is_latest(id, target) {
            return;
        }

        self.loading_tracker.update(target, status.clone());

        if id == self.requests.latest_id() {
            self.loading_status = status;
        }
    }

    pub(crate) fn mark_loading(&mut self, id: u64, path: PathBuf, target: &SourceTarget) {
        self.update_loading_status(id, target, LoadingStatus::Loading { id, path });
    }

    pub(crate) fn mark_completed(&mut self, id: u64, path: PathBuf, target: &SourceTarget) {
        self.update_loading_status(id, target, LoadingStatus::Completed { id, path });
    }

    pub(crate) fn mark_failed(
        &mut self,
        id: u64,
        path: PathBuf,
        target: &SourceTarget,
        message: String,
    ) {
        self.update_loading_status(id, target, LoadingStatus::Failed { id, path, message });
    }

    pub(crate) fn default_source(&self) -> &ManagedSource {
        self.sources
            .get(self.default_source_id)
            .expect("Default source must exist")
    }

    pub(crate) fn source_for_wallpaper(&self, id: WallpaperId) -> Option<&ManagedSource> {
        let wallpaper = self
            .wallpapers
            .iter()
            .find(|wallpaper| wallpaper.id == id && wallpaper.active)?;

        self.sources.get(wallpaper.source_id)
    }

    pub(crate) fn update_sources(&mut self, now: Instant) -> AppResult<()> {
        let changed_sources = self.sources.update_all(now)?;

        if changed_sources.is_empty() {
            return Ok(());
        }

        for wallpaper in &mut self.wallpapers {
            if !wallpaper.active {
                continue;
            }

            if changed_sources.contains(&wallpaper.source_id) {
                wallpaper.dirty = true;
            }
        }

        Ok(())
    }

    pub(crate) fn active_source_ids(&self) -> HashSet<SourceId> {
        let mut retained = HashSet::new();

        retained.insert(self.default_source_id);

        for wallpaper in &self.wallpapers {
            if wallpaper.active {
                retained.insert(wallpaper.source_id);
            }
        }

        retained
    }

    pub(crate) fn cleanup_unused_sources(&mut self, transition_sources: &HashSet<SourceId>) {
        let mut retained = self.active_source_ids();

        retained.extend(transition_sources.iter().copied());

        let before = self.sources.len();

        self.sources.retain_sources(&retained);

        let after = self.sources.len();

        if before != after {
            println!("Unused sources cleaned up: {} -> {}", before, after,);
        }
    }

    pub(crate) fn wallpapers_for_target(
        &self,
        target: &SourceTarget,
    ) -> AppResult<Vec<WallpaperId>> {
        let wallpapers = match target {
            SourceTarget::All => self
                .wallpapers
                .iter()
                .filter(|wallpaper| wallpaper.active)
                .map(|wallpaper| wallpaper.id)
                .collect(),

            SourceTarget::Output(name) => {
                let output = self
                    .outputs
                    .iter()
                    .find(|output| output.ready && output.name.as_deref() == Some(name.as_str()))
                    .ok_or_else(|| format!("Output not found: {name}"))?;

                let wallpapers: Vec<_> = self
                    .wallpapers
                    .iter()
                    .filter(|wallpaper| wallpaper.active && wallpaper.output_id == output.id)
                    .map(|wallpaper| wallpaper.id)
                    .collect();

                if wallpapers.is_empty() {
                    return Err(format!("No active wallpaper for output: {name}").into());
                }

                wallpapers
            }
        };

        Ok(wallpapers)
    }

    pub(crate) fn assign_source(
        &mut self,
        source_id: SourceId,
        target: &SourceTarget,
        wallpaper_ids: &[WallpaperId],
    ) {
        let managed_source = self
            .sources
            .get(source_id)
            .expect("Assigned source must exist");

        for wallpaper in &mut self.wallpapers {
            if !wallpaper.active {
                continue;
            }

            if !wallpaper_ids.contains(&wallpaper.id) {
                continue;
            }

            if wallpaper.source_id == source_id {
                continue;
            }

            let old_source_id = wallpaper.source_id;

            let renderer = managed_source.source.create_renderer();

            wallpaper.replace_renderer(renderer);

            wallpaper.source_id = source_id;

            println!(
                "Wallpaper {:?}: {:?} -> {:?}",
                wallpaper.id, old_source_id, source_id,
            );
        }

        if matches!(target, SourceTarget::All) && self.default_source_id != source_id {
            let old_source_id = self.default_source_id;

            self.default_source_id = source_id;

            println!("Default source: {:?} -> {:?}", old_source_id, source_id,);
        }
    }

    pub(crate) fn wallpapers_needing_source(
        &self,
        wallpaper_ids: &[WallpaperId],
        source_id: SourceId,
    ) -> Vec<WallpaperId> {
        self.wallpapers
            .iter()
            .filter(|wallpaper| {
                wallpaper.active
                    && wallpaper_ids.contains(&wallpaper.id)
                    && wallpaper.source_id != source_id
            })
            .map(|wallpaper| wallpaper.id)
            .collect()
    }

    pub(crate) fn has_pending_requests(&self) -> bool {
        !self.requests.is_empty()
    }
}
