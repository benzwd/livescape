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
