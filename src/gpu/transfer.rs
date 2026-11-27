use clap::ValueEnum;

use crate::video::hwaccel::FrameTransfer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub(crate) enum GpuTransfer {
    #[default]
    Download,

    Direct,
}

impl GpuTransfer {
    pub(crate) fn frame_transfer(self) -> FrameTransfer {
        match self {
            Self::Download => FrameTransfer::Download,

            Self::Direct => FrameTransfer::KeepHardware,
        }
    }
}
