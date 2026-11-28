use crate::{
    renderers::scale::ScaleMode,
    video::hwaccel::{FrameTransfer, HwDecode},
};

#[derive(Debug, Clone, Copy)]
pub(crate) struct SourceConfig {
    pub(crate) mode: ScaleMode,

    pub(crate) looping: bool,

    pub(crate) hwdec: HwDecode,

    pub(crate) transfer: FrameTransfer,
}
