use std::rc::Rc;

use image::DynamicImage;

use super::{
    Frame, WallpaperRenderer,
    pixels::copy_rgb_to_xrgb,
    scale::{ScaleMode, scale_image},
};

pub(crate) struct VideoRenderer {
    current_frame: Rc<DynamicImage>,
    mode: ScaleMode,
}

impl VideoRenderer {
    pub(crate) fn new(current_frame: Rc<DynamicImage>, mode: ScaleMode) -> Self {
        Self {
            current_frame,
            mode,
        }
    }
}

impl WallpaperRenderer for VideoRenderer {
    fn initialize(&mut self, frame: &mut Frame<'_>) {
        let resized = scale_image(
            self.current_frame.as_ref(),
            frame.width as u32,
            frame.height as u32,
            self.mode,
        );

        copy_rgb_to_xrgb(&resized, frame);
    }

    fn render(&mut self, _frame: &mut Frame<'_>, _time: f32) {
        // Video playback will be implemented next.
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
    fn initializes_video_frame() {
        let image = RgbImage::from_raw(2, 1, vec![255, 0, 0, 0, 0, 255]).unwrap();

        let mut renderer =
            VideoRenderer::new(Rc::new(DynamicImage::ImageRgb8(image)), ScaleMode::Stretch);

        let mut pixels = [0u8; 8];

        let mut frame = Frame {
            pixels: &mut pixels,
            width: 2,
            height: 1,
            stride: 8,
        };

        renderer.initialize(&mut frame);

        assert_eq!(pixels, [0, 0, 255, 0, 255, 0, 0, 0,],);
    }

    #[test]
    fn video_preview_is_static() {
        let image = DynamicImage::new_rgb8(1, 1);

        let renderer = VideoRenderer::new(Rc::new(image), ScaleMode::Fill);

        assert!(!renderer.is_animated());
    }
}
