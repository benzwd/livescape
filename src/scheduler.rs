use std::time::{Duration, Instant};

use crate::state::AppState;

pub(crate) fn next_timeout(state: &AppState) -> Option<Duration> {
    state
        .next_frame_deadline()
        .map(|deadline| deadline.saturating_duration_since(Instant::now()))
}
