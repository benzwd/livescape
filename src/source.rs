use std::{path::Path, rc::Rc};

use image::DynamicImage;

use crate::AppResult;

use crate::renderers::{
    WallpaperRenderer, gradient::GradientRenderer, image::ImageRenderer, scale::ScaleMode,
    video::VideoRenderer,
};

use crate::video::decoder::VideoDecoder;

pub(crate) enum WallpaperSource {
    Gradient,

    Image {
        image: Rc<DynamicImage>,
        mode: ScaleMode,
    },

    Video {
        first_frame: Rc<DynamicImage>,
        mode: ScaleMode,
    },
}

impl WallpaperSource {
    pub(crate) fn load(
        image_path: Option<&Path>,
        video_path: Option<&Path>,
        mode: ScaleMode,
    ) -> AppResult<Self> {
        match (image_path, video_path) {
            (Some(path), None) => {
                println!("Loading image: {}", path.display(),);

                let image = DynamicImage::ImageRgb8(image::open(path)?.into_rgb8());

                println!("Image loaded: {}x{}", image.width(), image.height(),);

                println!("Scale mode: {:?}", mode);

                Ok(Self::Image {
                    image: Rc::new(image),
                    mode,
                })
            }

            (None, Some(path)) => {
                println!("Loading video: {}", path.display(),);

                let mut decoder = VideoDecoder::open(path)?;

                let first_frame = decoder.decode_first_frame()?;

                println!(
                    "First video frame decoded: {}x{}",
                    first_frame.width(),
                    first_frame.height(),
                );

                println!("Scale mode: {:?}", mode);

                Ok(Self::Video {
                    first_frame: Rc::new(DynamicImage::ImageRgb8(first_frame)),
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

            Self::Video { first_frame, mode } => {
                Box::new(VideoRenderer::new(Rc::clone(first_frame), *mode))
            }
        }
    }
}
