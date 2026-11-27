use ffmpeg_next as ffmpeg;

use ffmpeg::{
    format::Pixel,
    frame::Video,
    software::scaling::{context::Context, flag::Flags},
};

use image::RgbImage;

use crate::AppResult;
use crate::renderers::scale::ScaleMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ScalePlan {
    src_x: u32,
    src_y: u32,
    src_width: u32,
    src_height: u32,

    dst_x: u32,
    dst_y: u32,
    dst_width: u32,
    dst_height: u32,
}

impl ScalePlan {
    fn new(sw: u32, sh: u32, dw: u32, dh: u32, mode: ScaleMode) -> Self {
        let mut plan = Self {
            src_x: 0,
            src_y: 0,
            src_width: sw,
            src_height: sh,

            dst_x: 0,
            dst_y: 0,
            dst_width: dw,
            dst_height: dh,
        };

        match mode {
            ScaleMode::Stretch => {}

            ScaleMode::Fill => {
                let scale = (dw as f64 / sw as f64).max(dh as f64 / sh as f64);

                plan.src_width = ((dw as f64 / scale).round() as u32).clamp(1, sw);

                plan.src_height = ((dh as f64 / scale).round() as u32).clamp(1, sh);

                plan.src_x = (sw - plan.src_width) / 2;

                plan.src_y = (sh - plan.src_height) / 2;
            }

            ScaleMode::Fit => {
                let scale = (dw as f64 / sw as f64).min(dh as f64 / sh as f64);

                plan.dst_width = ((sw as f64 * scale).round() as u32).clamp(1, dw);

                plan.dst_height = ((sh as f64 * scale).round() as u32).clamp(1, dh);

                plan.dst_x = (dw - plan.dst_width) / 2;

                plan.dst_y = (dh - plan.dst_height) / 2;
            }

            ScaleMode::Center => {
                plan.src_width = sw.min(dw);
                plan.src_height = sh.min(dh);

                plan.dst_width = plan.src_width;
                plan.dst_height = plan.src_height;

                plan.src_x = (sw - plan.src_width) / 2;

                plan.src_y = (sh - plan.src_height) / 2;

                plan.dst_x = (dw - plan.dst_width) / 2;

                plan.dst_y = (dh - plan.dst_height) / 2;
            }
        }

        plan
    }
}

pub(crate) struct VideoScaler {
    plan: ScalePlan,
    context: Context,
    input: Video,
    output: Video,
    width: u32,
    height: u32,
}

impl VideoScaler {
    pub(crate) fn new(
        source_width: u32,
        source_height: u32,
        width: u32,
        height: u32,
        mode: ScaleMode,
    ) -> AppResult<Self> {
        if source_width == 0 || source_height == 0 || width == 0 || height == 0 {
            return Err("Invalid scaling dimensions".into());
        }

        let plan = ScalePlan::new(source_width, source_height, width, height, mode);

        let context = Context::get(
            Pixel::RGB24,
            plan.src_width,
            plan.src_height,
            Pixel::BGRZ,
            plan.dst_width,
            plan.dst_height,
            Flags::BILINEAR,
        )?;

        let input = Video::new(Pixel::RGB24, plan.src_width, plan.src_height);

        let output = Video::new(Pixel::BGRZ, plan.dst_width, plan.dst_height);

        Ok(Self {
            plan,
            context,
            input,
            output,
            width,
            height,
        })
    }

    pub(crate) fn scale(&mut self, image: &RgbImage) -> AppResult<()> {
        let plan = self.plan;

        let source = image.as_raw();
        let source_stride = image.width() as usize * 3;

        let input_stride = self.input.stride(0);
        let input = self.input.data_mut(0);

        let row_size = plan.src_width as usize * 3;

        for y in 0..plan.src_height as usize {
            let src_offset = (plan.src_y as usize + y) * source_stride + plan.src_x as usize * 3;

            let dst_offset = y * input_stride;

            input[dst_offset..dst_offset + row_size]
                .copy_from_slice(&source[src_offset..src_offset + row_size]);
        }

        self.context.run(&self.input, &mut self.output)?;

        Ok(())
    }

    pub(crate) fn copy_to(&self, pixels: &mut [u8], stride: usize) {
        let plan = self.plan;

        assert!(stride >= self.width as usize * 4);
        assert!(pixels.len() >= stride * self.height as usize);

        let covers_destination = plan.dst_x == 0
            && plan.dst_y == 0
            && plan.dst_width == self.width
            && plan.dst_height == self.height;

        if !covers_destination {
            pixels.fill(0);
        }

        let source = self.output.data(0);
        let source_stride = self.output.stride(0);

        let row_size = plan.dst_width as usize * 4;

        for y in 0..plan.dst_height as usize {
            let src_offset = y * source_stride;

            let dst_offset = (plan.dst_y as usize + y) * stride + plan.dst_x as usize * 4;

            pixels[dst_offset..dst_offset + row_size]
                .copy_from_slice(&source[src_offset..src_offset + row_size]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_crops_landscape_for_portrait() {
        let plan = ScalePlan::new(1280, 720, 1080, 1920, ScaleMode::Fill);

        assert_eq!(plan.src_width, 405);
        assert_eq!(plan.src_height, 720);
        assert_eq!(plan.src_x, 437);

        assert_eq!(plan.dst_width, 1080);
        assert_eq!(plan.dst_height, 1920);
    }

    #[test]
    fn fit_preserves_aspect_ratio() {
        let plan = ScalePlan::new(1280, 720, 1080, 1920, ScaleMode::Fit);

        assert_eq!(plan.dst_width, 1080);
        assert_eq!(plan.dst_height, 608);
        assert_eq!(plan.dst_y, 656);
    }

    #[test]
    fn stretch_uses_entire_source() {
        let plan = ScalePlan::new(1280, 720, 1080, 1920, ScaleMode::Stretch);

        assert_eq!(plan.src_width, 1280);
        assert_eq!(plan.src_height, 720);

        assert_eq!(plan.dst_width, 1080);
        assert_eq!(plan.dst_height, 1920);
    }

    #[test]
    fn center_does_not_resize() {
        let plan = ScalePlan::new(1280, 720, 1080, 1920, ScaleMode::Center);

        assert_eq!(plan.src_width, 1080);
        assert_eq!(plan.src_height, 720);
        assert_eq!(plan.src_x, 100);

        assert_eq!(plan.dst_width, 1080);
        assert_eq!(plan.dst_height, 720);
        assert_eq!(plan.dst_y, 600);
    }
}
