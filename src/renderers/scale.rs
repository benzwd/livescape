use clap::ValueEnum;

use image::{
    DynamicImage, RgbImage,
    imageops::{self, FilterType},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ScaleMode {
    Fill,
    Fit,
    Stretch,
    Center,
}

pub(crate) fn scale_image(
    source: &DynamicImage,
    width: u32,
    height: u32,
    mode: ScaleMode,
) -> RgbImage {
    let filter = FilterType::Triangle;

    match mode {
        ScaleMode::Fill => source.resize_to_fill(width, height, filter).into_rgb8(),

        ScaleMode::Fit => {
            let resized = source.resize(width, height, filter).into_rgb8();

            center_image(&resized, width, height)
        }

        ScaleMode::Stretch => source.resize_exact(width, height, filter).into_rgb8(),

        ScaleMode::Center => center_image(&source.to_rgb8(), width, height),
    }
}

fn center_image(source: &RgbImage, width: u32, height: u32) -> RgbImage {
    let mut target = RgbImage::new(width, height);

    let copy_width = source.width().min(width);
    let copy_height = source.height().min(height);

    let source_x = source.width().saturating_sub(width) / 2;

    let source_y = source.height().saturating_sub(height) / 2;

    let target_x = width.saturating_sub(source.width()) / 2;

    let target_y = height.saturating_sub(source.height()) / 2;

    let cropped = imageops::crop_imm(source, source_x, source_y, copy_width, copy_height);

    imageops::replace(
        &mut target,
        &*cropped,
        i64::from(target_x),
        i64::from(target_y),
    );

    target
}
