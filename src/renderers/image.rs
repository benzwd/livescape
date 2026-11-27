use std::rc::Rc;

use image::{
    RgbImage,
    imageops::{self, FilterType},
};

use super::{Frame, WallpaperRenderer};

pub(crate) struct ImageRenderer {
    image: Rc<RgbImage>,
}

impl ImageRenderer {
    pub(crate) fn new(image: Rc<RgbImage>) -> Self {
        Self { image }
    }
}

impl WallpaperRenderer for ImageRenderer {
    fn initialize(&mut self, frame: &mut Frame<'_>) {
        let resized = imageops::resize(
            self.image.as_ref(),
            frame.width as u32,
            frame.height as u32,
            FilterType::Triangle,
        );

        for (x, y, pixel) in resized.enumerate_pixels() {
            let offset = y as usize * frame.stride + x as usize * 4;

            let [r, g, b] = pixel.0;

            frame.pixels[offset..offset + 4].copy_from_slice(&[b, g, r, 0]);
        }
    }

    fn render(&mut self, _frame: &mut Frame<'_>, _time: f32) {
        // Static image: pixels are already initialized.
    }

    fn is_animated(&self) -> bool {
        false
    }
}
