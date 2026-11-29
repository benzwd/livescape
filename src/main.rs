mod atomic_write;
mod backend;
mod buffer;
mod cli;
mod config;
mod daemon;
mod diagnostics;
mod gpu;
#[cfg(feature = "gui")]
mod gui;
mod hotplug;
mod ipc;
mod library;
mod loading;
mod loading_tracker;
mod media;
mod media_path;
mod output;
mod paths;
mod persistent_config;
mod persistent_state;
mod persistent_store;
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
mod startup;
mod state;
mod stats;
mod transition;
mod video;
mod wallpaper;
mod wallpaper_request;
mod wayland;

use clap::Parser;

use crate::cli::{Cli, Command};
use crate::{config::Config, paths::AppPaths, persistent_config::PersistentConfig};

type AppResult<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> AppResult<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Daemon(args) => {
            let paths = AppPaths::discover()?;

            let persistent = PersistentConfig::load(&paths.config_file())?;

            let config = Config::resolve(args, persistent)?;

            daemon::run(config)
        }

        Command::Ping => ipc::client::ping(),

        Command::Status => ipc::client::status(),

        Command::Set { path, output } => ipc::client::set_wallpaper(&path, output.as_deref()),

        Command::Stop => ipc::client::stop(),

        Command::Debug { command } => diagnostics::run(command),

        #[cfg(feature = "gui")]
        Command::Gui => gui::run(),
    }
}
