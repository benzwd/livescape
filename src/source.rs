use std::{cell::RefCell, path::Path, rc::Rc, time::Duration};

use image::DynamicImage;

use crate::{
    AppResult,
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
        match (image_path, video_path) {
            (Some(path), None) => {
                println!("Loading image: {}", path.display(),);

                let image = DynamicImage::ImageRgb8(image::open(path)?.into_rgb8());

                println!("Image loaded: {}x{}", image.width(), image.height(),);

                println!("Scale mode: {mode:?}");

                Ok(Self::Image {
                    image: Rc::new(image),
                    mode,
                })
            }

            (None, Some(path)) => {
                println!("Loading video: {}", path.display(),);

                println!("Video frame transfer: {transfer:?}");

                let player = VideoPlayer::open(path, looping, hwdec, transfer)?;

                println!("Scale mode: {mode:?}");

                Ok(Self::Video {
                    player: Rc::new(RefCell::new(player)),
                    mode,
                })
            }

            (None, None) => Ok(Self::Gradient),

            (Some(_), Some(_)) => Err("Cannot load an image and a video simultaneously".into()),
        }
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
}
