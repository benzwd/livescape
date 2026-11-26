mod buffer;
mod config;
mod output;
mod renderer;
mod scheduler;
mod state;
mod stats;
mod wallpaper;
mod wayland;

use std::time::Instant;

use calloop::EventLoop;
use calloop_wayland_source::WaylandSource;

use clap::Parser;
use wayland_client::Connection;

use crate::buffer::init_buffers;
use crate::config::Config;
use crate::renderer::{init_gradient, render_all};
use crate::state::AppState;
use crate::stats::RenderStats;
use crate::wayland::init_surfaces;

type AppResult<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> AppResult<()> {
    let config = Config::parse();

    let connection = Connection::connect_to_env()?;

    let mut state = AppState::new(config);

    let mut event_loop: EventLoop<AppState> = EventLoop::try_new()?;
    let mut event_queue = connection.new_event_queue();
    let qhandle = event_queue.handle();

    let _registry = connection.display().get_registry(&qhandle, ());

    event_queue.roundtrip(&mut state)?;

    println!("Outputs detected: {}", state.outputs.len());

    event_queue.roundtrip(&mut state)?;

    init_surfaces(&mut state, &qhandle)?;

    event_queue.roundtrip(&mut state)?;

    while state.running
        && state
            .wallpapers
            .iter()
            .any(|wallpaper| wallpaper.active && (wallpaper.width == 0 || wallpaper.height == 0))
    {
        event_queue.blocking_dispatch(&mut state)?;
    }

    if !state.running {
        return Ok(());
    }

    let shm = state.shm.as_ref().expect("Shm unavailable.");

    for wallpaper in &mut state.wallpapers {
        if !wallpaper.active {
            continue;
        }

        init_buffers(shm, wallpaper, &qhandle)?;

        init_gradient(wallpaper, 0);
        init_gradient(wallpaper, 1);
    }

    state.start_time = Instant::now();

    for wallpaper in &mut state.wallpapers {
        if !wallpaper.active {
            continue;
        }

        wallpaper.stats = RenderStats::new();
        wallpaper.frame_ready = true;
    }

    let wayland_source = WaylandSource::new(connection, event_queue);

    wayland_source.insert(event_loop.handle())?;

    while state.running {
        state.cleanup_inactive_wallpapers();

        render_all(&mut state, &qhandle);

        let timeout = scheduler::next_timeout(&state);

        event_loop.dispatch(timeout, &mut state)?;
    }

    for wallpaper in &mut state.wallpapers {
        wallpaper.destroy();
    }

    state.wallpapers.clear();

    Ok(())
}
