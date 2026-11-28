use std::path::PathBuf;
use std::time::{Duration, Instant};
use wayland_client::Proxy;
use wayland_client::protocol::{wl_compositor::WlCompositor, wl_shm::WlShm};

use wayland_protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    viewporter::client::wp_viewporter::WpViewporter,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;

use crate::backend::RenderBackend;
use crate::config::Config;
use crate::gpu::transfer::GpuTransfer;
use crate::loading::LoadingStatus;
use crate::output::{Output, OutputId};
use crate::source::WallpaperSource;
use crate::source_config::SourceConfig;
use crate::wallpaper::{WallpaperId, WallpaperSurface};
use crate::wallpaper_request::WallpaperRequest;

pub(crate) struct AppState {
    next_wallpaper_id: u64,
    latest_request_id: u64,

    pub(crate) source: WallpaperSource,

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
    pub(crate) pending_wallpaper: Option<WallpaperRequest>,
    pub(crate) source_start_time: Instant,
    pub(crate) source_config: SourceConfig,
    pub(crate) current_wallpaper: Option<PathBuf>,
    pub(crate) loading_status: LoadingStatus,
}

impl AppState {
    pub(crate) fn new(config: Config, source: WallpaperSource) -> Self {
        Self {
            next_wallpaper_id: 0,
            latest_request_id: 0,

            source,

            running: true,
            compositor: None,
            layer_shell: None,
            shm: None,

            outputs: Vec::new(),
            target_output: config.output,

            wallpapers: Vec::new(),

            start_time: Instant::now(),
            target_fps: config.fps,

            fractional_scale_manager: None,
            viewporter: None,
            backend: config.backend,

            gpu_transfer: config.gpu_transfer,
            pending_wallpaper: None,
            source_start_time: Instant::now(),
            source_config: SourceConfig {
                mode: config.mode,

                looping: !config.no_loop,

                hwdec: config.hwdec,

                transfer: config.gpu_transfer.frame_transfer(),
            },
            current_wallpaper: config.image.clone().or_else(|| config.video.clone()),
            loading_status: LoadingStatus::Idle,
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

    pub(crate) fn request_wallpaper(&mut self, path: PathBuf) -> u64 {
        self.latest_request_id += 1;

        let id = self.latest_request_id;

        self.loading_status = LoadingStatus::Pending {
            id,
            path: path.clone(),
        };

        self.pending_wallpaper = Some(WallpaperRequest { id, path });

        id
    }

    pub(crate) fn take_wallpaper_request(&mut self) -> Option<WallpaperRequest> {
        self.pending_wallpaper.take()
    }

    pub(crate) fn source_elapsed(&self) -> f64 {
        self.source_start_time.elapsed().as_secs_f64()
    }

    pub(crate) fn reset_source_clock(&mut self) {
        self.source_start_time = Instant::now();
    }

    pub(crate) fn replace_source(&mut self, source: WallpaperSource) {
        for wallpaper in &mut self.wallpapers {
            if !wallpaper.active {
                continue;
            }

            let renderer = source.create_renderer();

            wallpaper.replace_renderer(renderer);
        }

        self.source = source;

        self.reset_source_clock();
    }

    pub(crate) fn is_latest_request(&self, id: u64) -> bool {
        id == self.latest_request_id
    }

    pub(crate) fn mark_loading(&mut self, id: u64, path: PathBuf) {
        if self.is_latest_request(id) {
            self.loading_status = LoadingStatus::Loading { id, path };
        }
    }

    pub(crate) fn mark_completed(&mut self, id: u64, path: PathBuf) {
        if self.is_latest_request(id) {
            self.loading_status = LoadingStatus::Completed { id, path };
        }
    }

    pub(crate) fn mark_failed(&mut self, id: u64, path: PathBuf, message: String) {
        if self.is_latest_request(id) {
            self.loading_status = LoadingStatus::Failed { id, path, message };
        }
    }
}
