use std::{path::Path, rc::Rc};

use image::RgbImage;

use crate::AppResult;

use crate::renderers::{WallpaperRenderer, gradient::GradientRenderer, image::ImageRenderer};

pub(crate) enum WallpaperSource {
    Gradient,
    Image(Rc<RgbImage>),
}

impl WallpaperSource {
    pub(crate) fn load(path: Option<&Path>) -> AppResult<Self> {
        match path {
            Some(path) => {
                println!("Loading image: {}", path.display(),);

                let image = image::open(path)?.into_rgb8();

                println!("Image loaded: {}x{}", image.width(), image.height(),);

                Ok(Self::Image(Rc::new(image)))
            }

            None => Ok(Self::Gradient),
        }
    }

    pub(crate) fn create_renderer(&self) -> Box<dyn WallpaperRenderer> {
        match self {
            Self::Gradient => Box::new(GradientRenderer),

            Self::Image(image) => Box::new(ImageRenderer::new(Rc::clone(image))),
        }
    }
}
