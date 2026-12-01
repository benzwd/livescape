use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::config::DaemonArgs;

#[derive(Debug, Parser)]
#[command(
    name = "livescape",
    version,
    about = "Animated wallpaper engine for Wayland"
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Start the wallpaper daemon
    Daemon(DaemonArgs),

    /// Check whether the daemon is responding
    Ping,

    /// Display the current daemon status
    Status,

    /// Change the current wallpaper
    Set {
        /// Path to the wallpaper file
        path: PathBuf,

        /// Target output (all outputs if omitted)
        #[arg(long)]
        output: Option<String>,
    },

    /// Request a graceful daemon shutdown
    Stop,

    /// Run technical diagnostics
    Debug {
        #[command(subcommand)]
        command: DebugCommand,
    },

    #[cfg(feature = "gui")]
    Gui,
}

#[derive(Debug, Subcommand)]
pub(crate) enum DebugCommand {
    /// Test EGL initialization
    Egl,

    /// Test OpenGL shader rendering
    Shader,

    /// Test NV12 texture uploads
    Nv12 {
        path: PathBuf,
    },

    /// Decode and save the first video frame
    DecodeVideo {
        path: PathBuf,
    },

    /// Test CUDA Driver API initialization
    Cuda,

    /// Inspect a CUDA hardware video frame
    CudaFrame {
        path: PathBuf,
    },

    /// Test CUDA/OpenGL interoperability
    CudaInterop,

    /// Test CUDA to OpenGL frame transfer
    CudaTransfer {
        path: PathBuf,
    },

    /// Test CUDA context lifetime management
    CudaLifetime {
        path: PathBuf,
    },

    /// Test persistent CUDA graphics resources
    CudaPersistent {
        path: PathBuf,
    },

    /// Test a sequence of CUDA frame transfers
    CudaSequence {
        path: PathBuf,
    },

    Framebuffer,
    Crossfade,
}
