use super::{Frame, WallpaperRenderer};

pub(crate) struct GradientRenderer;

impl WallpaperRenderer for GradientRenderer {
    fn initialize(&mut self, frame: &mut Frame<'_>) {
        let width = frame.width;
        let height = frame.height;
        let stride = frame.stride;

        for y in 0..height {
            for x in 0..width {
                let offset = y * stride + x * 4;

                let r = (x * 255 / (width - 1).max(1)) as u8;

                let g = (y * 255 / (height - 1).max(1)) as u8;

                let bytes = [0, g, r, 0];

                frame.pixels[offset..offset + 4].copy_from_slice(&bytes);
            }
        }
    }

    fn render(&mut self, frame: &mut Frame<'_>, time: f32) {
        let b = ((time.sin() + 1.0) * 127.5) as u8;

        let (chunks, _) = frame.pixels.as_chunks_mut::<4>();

        for pixel in chunks {
            pixel[0] = b;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_gradient() {
        let mut pixels = [0u8; 16];

        let mut frame = Frame {
            pixels: &mut pixels,
            width: 2,
            height: 2,
            stride: 8,
        };

        let mut renderer = GradientRenderer;

        renderer.initialize(&mut frame);

        assert_eq!(
            pixels,
            [0, 0, 0, 0, 0, 0, 255, 0, 0, 255, 0, 0, 0, 255, 255, 0,],
        );
    }

    #[test]
    fn renders_blue_channel() {
        let mut pixels = [0u8; 16];

        let mut frame = Frame {
            pixels: &mut pixels,
            width: 2,
            height: 2,
            stride: 8,
        };

        let mut renderer = GradientRenderer;

        renderer.initialize(&mut frame);
        renderer.render(&mut frame, 0.0);

        assert_eq!(
            pixels,
            [
                127, 0, 0, 0, 127, 0, 255, 0, 127, 255, 0, 0, 127, 255, 255, 0,
            ],
        );
    }
}
