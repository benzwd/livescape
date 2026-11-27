use std::rc::Rc;

use image::DynamicImage;

use super::{
    Frame, WallpaperRenderer,
    scale::{ScaleMode, scale_image},
};

pub(crate) struct ImageRenderer {
    image: Rc<DynamicImage>,
    mode: ScaleMode,
}

impl ImageRenderer {
    pub(crate) fn new(image: Rc<DynamicImage>, mode: ScaleMode) -> Self {
        Self { image, mode }
    }
}

impl WallpaperRenderer for ImageRenderer {
    fn initialize(&mut self, frame: &mut Frame<'_>) {
        let resized = scale_image(
            self.image.as_ref(),
            frame.width as u32,
            frame.height as u32,
            self.mode,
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

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbImage;

    #[test]
    fn converts_rgb_to_xrgb8888() {
        let image = RgbImage::from_raw(2, 1, vec![255, 0, 0, 0, 255, 0]).unwrap();

        let mut renderer =
            ImageRenderer::new(Rc::new(DynamicImage::ImageRgb8(image)), ScaleMode::Stretch);

        let mut pixels = [0u8; 8];

        let mut frame = Frame {
            pixels: &mut pixels,
            width: 2,
            height: 1,
            stride: 8,
        };

        renderer.initialize(&mut frame);

        assert_eq!(pixels, [0, 0, 255, 0, 0, 255, 0, 0,],);
    }

    #[test]
    fn image_renderer_is_static() {
        let image = DynamicImage::new_rgb8(1, 1);

        let renderer = ImageRenderer::new(Rc::new(image), ScaleMode::Fill);

        assert!(!renderer.is_animated());
    }
}
