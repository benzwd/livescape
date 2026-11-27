use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "rustwall", version, about)]
pub(crate) struct Config {
    #[arg(long, default_value_t = 60, value_parser = clap::value_parser!(u32).range(1..=240))]
    pub(crate) fps: u32,

    #[arg(long)]
    pub(crate) output: Option<String>,

    #[arg(long)]
    pub(crate) image: Option<PathBuf>,
}
