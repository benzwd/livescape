use crate::wallpaper::WallpaperId;
use std::time::{Duration, Instant};

pub(crate) struct RenderStats {
    frame_count: u64,
    last_report: Instant,
    total_render_time: Duration,
}

impl RenderStats {
    pub(crate) fn new() -> Self {
        Self {
            frame_count: 0,
            last_report: Instant::now(),
            total_render_time: Duration::ZERO,
        }
    }

    pub(crate) fn record_frame(
        &mut self,
        render_time: Duration,
        buffer_size: usize,
        id: WallpaperId,
    ) {
        self.frame_count += 1;
        self.total_render_time += render_time;

        let elapsed = self.last_report.elapsed();

        if elapsed.as_secs_f64() >= 1.0 {
            let fps = self.frame_count as f64 / elapsed.as_secs_f64();

            let avg_render_ms =
                self.total_render_time.as_secs_f64() * 1000.0 / self.frame_count as f64;

            let bandwidth = fps * buffer_size as f64 / (1024.0 * 1024.0);

            println!(
                "{:?} | FPS: {:.1} | Render: {:.2}ms | bandwidth: {:.2} MiB/s",
                id, fps, avg_render_ms, bandwidth
            );

            self.frame_count = 0;
            self.total_render_time = Duration::ZERO;
            self.last_report = Instant::now();
        }
    }
}
