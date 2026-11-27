use std::{path::Path, rc::Rc};

use image::DynamicImage;

use crate::AppResult;

use crate::renderers::{
    WallpaperRenderer, gradient::GradientRenderer, image::ImageRenderer, scale::ScaleMode,
};

pub(crate) enum WallpaperSource {
    Gradient,

    Image {
        image: Rc<DynamicImage>,
        mode: ScaleMode,
    },
}

impl WallpaperSource {
    pub(crate) fn load(path: Option<&Path>, mode: ScaleMode) -> AppResult<Self> {
        match path {
            Some(path) => {
                println!("Loading image: {}", path.display(),);

                let image = DynamicImage::ImageRgb8(image::open(path)?.into_rgb8());

                println!("Image loaded: {}x{}", image.width(), image.height(),);

                println!("Scale mode: {:?}", mode);

                Ok(Self::Image {
                    image: Rc::new(image),
                    mode,
                })
            }

            None => Ok(Self::Gradient),
        }
    }

    pub(crate) fn create_renderer(&self) -> Box<dyn WallpaperRenderer> {
        match self {
            Self::Gradient => Box::new(GradientRenderer),

            Self::Image { image, mode } => Box::new(ImageRenderer::new(Rc::clone(image), *mode)),
        }
    }
}
