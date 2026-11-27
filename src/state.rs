use std::time::{Duration, Instant};

use wayland_client::Proxy;
use wayland_client::protocol::{wl_compositor::WlCompositor, wl_shm::WlShm};

use wayland_protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    viewporter::client::wp_viewporter::WpViewporter,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;

use crate::config::Config;
use crate::output::{Output, OutputId};
use crate::source::WallpaperSource;
use crate::wallpaper::{WallpaperId, WallpaperSurface};

pub(crate) struct AppState {
    next_wallpaper_id: u64,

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
}

impl AppState {
    pub(crate) fn new(config: Config, source: WallpaperSource) -> Self {
        Self {
            next_wallpaper_id: 0,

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
}
