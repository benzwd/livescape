use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::video::hwaccel::FrameTransfer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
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
