use std::time::{Duration, Instant};

use wayland_client::protocol::{wl_compositor::WlCompositor, wl_shm::WlShm};

use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;

use crate::config::Config;
use crate::output::Output;
use crate::wallpaper::{WallpaperId, WallpaperSurface};

pub(crate) struct AppState {
    pub(crate) running: bool,
    pub(crate) compositor: Option<WlCompositor>,
    pub(crate) layer_shell: Option<ZwlrLayerShellV1>,
    pub(crate) shm: Option<WlShm>,

    pub(crate) outputs: Vec<Output>,
    pub(crate) target_output: Option<String>,

    pub(crate) wallpapers: Vec<WallpaperSurface>,

    pub(crate) start_time: Instant,
    pub(crate) target_fps: u32,
}

impl AppState {
    pub(crate) fn new(config: Config) -> Self {
        Self {
            running: true,
            compositor: None,
            layer_shell: None,
            shm: None,

            outputs: Vec::new(),
            target_output: config.output,

            wallpapers: Vec::new(),

            start_time: Instant::now(),
            target_fps: config.fps,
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
}
