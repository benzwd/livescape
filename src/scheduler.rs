use std::time::{Duration, Instant};

use crate::state::AppState;

pub(crate) fn next_timeout(state: &AppState) -> Option<Duration> {
    let now = Instant::now();

    let render_timeout = state
        .next_frame_deadline()
        .map(|deadline| deadline.saturating_duration_since(now));

    let time = state.start_time.elapsed().as_secs_f64();

    let video_timeout = state.source.next_timeout(time);

    match (render_timeout, video_timeout) {
        (Some(render), Some(video)) => Some(render.min(video)),

        (Some(render), None) => Some(render),

        (None, Some(video)) => Some(video),

        (None, None) => None,
    }
}
