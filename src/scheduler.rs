use std::time::{Duration, Instant};

use crate::state::AppState;

pub(crate) fn next_timeout(state: &AppState) -> Option<Duration> {
    let now = Instant::now();

    let frame_timeout = state
        .next_frame_deadline()
        .map(|deadline| deadline.saturating_duration_since(now));

    let source_timeout = state.sources.next_timeout(now);

    [frame_timeout, source_timeout].into_iter().flatten().min()
}
