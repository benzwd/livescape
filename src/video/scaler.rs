use ffmpeg_next as ffmpeg;

use ffmpeg::{
    ffi,
    format::Pixel,
    frame::Video,
    software::scaling::{context::Context, flag::Flags},
};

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

    fn align_source(&mut self, format: Pixel, sw: u32, sh: u32, mode: ScaleMode) -> AppResult<()> {
        let descriptor = format.descriptor().ok_or("Unknown pixel format")?;

        let align_x = 1u32 << descriptor.log2_chroma_w();

        let align_y = 1u32 << descriptor.log2_chroma_h();

        if self.src_width != sw {
            self.src_width = (self.src_width / align_x * align_x).max(1);

            self.src_x = ((sw - self.src_width) / 2) / align_x * align_x;
        }

        if self.src_height != sh {
            self.src_height = (self.src_height / align_y * align_y).max(1);

            self.src_y = ((sh - self.src_height) / 2) / align_y * align_y;
        }

        if mode == ScaleMode::Center {
            self.dst_x += (self.dst_width - self.src_width) / 2;

            self.dst_y += (self.dst_height - self.src_height) / 2;

            self.dst_width = self.src_width;
            self.dst_height = self.src_height;
        }

        Ok(())
    }

    fn needs_crop(&self, width: u32, height: u32) -> bool {
        self.src_x != 0 || self.src_y != 0 || self.src_width != width || self.src_height != height
    }
}

pub(crate) struct VideoScaler {
    plan: ScalePlan,

    context: Context,
    output: Video,

    width: u32,
    height: u32,
}

impl VideoScaler {
    pub(crate) fn new(source: &Video, width: u32, height: u32, mode: ScaleMode) -> AppResult<Self> {
        if source.width() == 0 || source.height() == 0 || width == 0 || height == 0 {
            return Err("Invalid scaling dimensions".into());
        }

        let mut plan = ScalePlan::new(source.width(), source.height(), width, height, mode);

        plan.align_source(source.format(), source.width(), source.height(), mode)?;

        let context = Context::get(
            source.format(),
            plan.src_width,
            plan.src_height,
            Pixel::BGRZ,
            plan.dst_width,
            plan.dst_height,
            Flags::BILINEAR,
        )?;

        let output = Video::new(Pixel::BGRZ, plan.dst_width, plan.dst_height);

        Ok(Self {
            plan,
            context,
            output,
            width,
            height,
        })
    }

    pub(crate) fn scale(&mut self, source: &Video) -> AppResult<()> {
        if self.plan.needs_crop(source.width(), source.height()) {
            let cropped = crop_frame(source, self.plan)?;

            self.context.run(&cropped, &mut self.output)?;
        } else {
            self.context.run(source, &mut self.output)?;
        }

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

fn crop_frame(source: &Video, plan: ScalePlan) -> AppResult<Video> {
    let mut cropped = Video::empty();

    // SAFETY:
    // Both pointers refer to valid AVFrame objects.
    // The destination frame is empty.
    // av_frame_ref creates references to the source buffers.
    // Only the destination frame metadata is modified.
    unsafe {
        let result = ffi::av_frame_ref(cropped.as_mut_ptr(), source.as_ptr());

        if result < 0 {
            return Err(ffmpeg::Error::from(result).into());
        }

        let frame = cropped.as_mut_ptr();

        (*frame).crop_left = plan.src_x as usize;

        (*frame).crop_top = plan.src_y as usize;

        (*frame).crop_right = (source.width() - plan.src_x - plan.src_width) as usize;

        (*frame).crop_bottom = (source.height() - plan.src_y - plan.src_height) as usize;

        let result = ffi::av_frame_apply_cropping(frame, ffi::AV_FRAME_CROP_UNALIGNED as i32);

        if result < 0 {
            return Err(ffmpeg::Error::from(result).into());
        }
    }

    if cropped.width() != plan.src_width || cropped.height() != plan.src_height {
        return Err("Unexpected cropped frame dimensions".into());
    }

    Ok(cropped)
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
    fn fill_aligns_yuv420p_crop() {
        let mut plan = ScalePlan::new(3840, 2160, 1080, 1920, ScaleMode::Fill);

        plan.align_source(Pixel::YUV420P, 3840, 2160, ScaleMode::Fill)
            .unwrap();

        assert_eq!(plan.src_width, 1214);
        assert_eq!(plan.src_height, 2160);
        assert_eq!(plan.src_x, 1312);

        assert_eq!(plan.src_x % 2, 0);
        assert_eq!(plan.src_width % 2, 0);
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

        assert!(!plan.needs_crop(1280, 720));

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

    #[test]
    fn crop_preserves_original_frame() {
        let source = Video::new(Pixel::YUV420P, 128, 72);

        let mut plan = ScalePlan::new(128, 72, 40, 72, ScaleMode::Fill);

        plan.align_source(Pixel::YUV420P, 128, 72, ScaleMode::Fill)
            .unwrap();

        let cropped = crop_frame(&source, plan).unwrap();

        assert_eq!(source.width(), 128);
        assert_eq!(source.height(), 72);

        assert_eq!(cropped.width(), 40);
        assert_eq!(cropped.height(), 72);
    }
}
