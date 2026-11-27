use image::RgbImage;

use super::Frame;

pub(crate) fn copy_rgb_to_xrgb(image: &RgbImage, frame: &mut Frame<'_>) {
    assert_eq!(image.width() as usize, frame.width);
    assert_eq!(image.height() as usize, frame.height);

    for (x, y, pixel) in image.enumerate_pixels() {
        let offset = y as usize * frame.stride + x as usize * 4;

        let [r, g, b] = pixel.0;

        frame.pixels[offset..offset + 4].copy_from_slice(&[b, g, r, 0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_rgb_to_xrgb_with_stride() {
        let image = RgbImage::from_raw(1, 2, vec![255, 0, 0, 0, 0, 255]).unwrap();

        let mut pixels = [0u8; 16];

        let mut frame = Frame {
            pixels: &mut pixels,
            width: 1,
            height: 2,
            stride: 8,
        };

        copy_rgb_to_xrgb(&image, &mut frame);

        assert_eq!(
            pixels,
            [0, 0, 255, 0, 0, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0,],
        );
    }
}
