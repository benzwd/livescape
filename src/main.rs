mod backend;
mod buffer;
mod cli;
mod config;
mod daemon;
mod diagnostics;
mod gpu;
mod ipc;
mod loading;
mod loading_tracker;
mod media;
mod output;
mod prepared_source;
mod renderer;
mod renderers;
mod request_queue;
mod scheduler;
mod signals;
mod source;
mod source_config;
mod source_loader;
mod source_manager;
mod source_switch;
mod source_target;
mod state;
mod stats;
mod transition;
mod video;
mod wallpaper;
mod wallpaper_request;
mod wayland;

use clap::Parser;

use crate::cli::{Cli, Command};

type AppResult<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> AppResult<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Daemon(config) => daemon::run(config),

        Command::Ping => ipc::client::ping(),

        Command::Status => ipc::client::status(),

        Command::Set { path, output } => ipc::client::set_wallpaper(&path, output.as_deref()),

        Command::Stop => ipc::client::stop(),

        Command::Debug { command } => diagnostics::run(command),
    }
}
