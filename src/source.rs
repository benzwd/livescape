use crate::source_config::SourceConfig;
use image::DynamicImage;
use std::{cell::RefCell, path::Path, rc::Rc, time::Duration};

use crate::{
    AppResult,
    prepared_source::PreparedSource,
    renderers::{
        WallpaperRenderer, gradient::GradientRenderer, image::ImageRenderer, scale::ScaleMode,
        video::VideoRenderer,
    },
    video::{
        hwaccel::{FrameTransfer, HwDecode},
        player::VideoPlayer,
    },
};

pub(crate) enum WallpaperSource {
    Gradient,

    Image {
        image: Rc<DynamicImage>,
        mode: ScaleMode,
    },

    Video {
        player: Rc<RefCell<VideoPlayer>>,
        mode: ScaleMode,
    },
}

impl WallpaperSource {
    pub(crate) fn load(
        image_path: Option<&Path>,
        video_path: Option<&Path>,
        mode: ScaleMode,
        looping: bool,
        hwdec: HwDecode,
        transfer: FrameTransfer,
    ) -> AppResult<Self> {
        let config = SourceConfig {
            mode,
            looping,
            hwdec,
            transfer,
        };

        let prepared = PreparedSource::load(image_path, video_path, config)?;

        Ok(Self::from_prepared(prepared))
    }

    pub(crate) fn create_renderer(&self) -> Box<dyn WallpaperRenderer> {
        match self {
            Self::Gradient => Box::new(GradientRenderer),

            Self::Image { image, mode } => Box::new(ImageRenderer::new(Rc::clone(image), *mode)),

            Self::Video { player, mode } => Box::new(VideoRenderer::new(Rc::clone(player), *mode)),
        }
    }

    pub(crate) fn video_player(&self) -> Option<(Rc<RefCell<VideoPlayer>>, ScaleMode)> {
        match self {
            Self::Video { player, mode } => Some((Rc::clone(player), *mode)),

            _ => None,
        }
    }

    pub(crate) fn update(&self, time: f64) -> AppResult<bool> {
        match self {
            Self::Video { player, .. } => {
                let mut player = player.borrow_mut();

                let previous = player.generation();

                player.update(time)?;

                Ok(previous != player.generation())
            }

            _ => Ok(false),
        }
    }

    pub(crate) fn next_timeout(&self, time: f64) -> Option<Duration> {
        match self {
            Self::Video { player, .. } => player.borrow().next_timeout(time),

            _ => None,
        }
    }

    pub(crate) fn from_prepared(prepared: PreparedSource) -> Self {
        match prepared {
            PreparedSource::Gradient => Self::Gradient,

            PreparedSource::Image { image, mode } => Self::Image {
                image: Rc::new(image),
                mode,
            },

            PreparedSource::Video { video, mode } => {
                let player = VideoPlayer::from_prepared(video);

                Self::Video {
                    player: Rc::new(RefCell::new(player)),

                    mode,
                }
            }
        }
    }

    pub(crate) fn is_reusable(&self) -> bool {
        match self {
            Self::Gradient => true,

            Self::Image { .. } => true,

            Self::Video { player, .. } => !player.borrow().is_finished(),
        }
    }
}
