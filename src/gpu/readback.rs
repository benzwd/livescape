use std::path::Path;

use glow::HasContext;
use image::RgbaImage;

use crate::AppResult;

pub(crate) fn save_framebuffer_png(
    gl: &glow::Context,
    width: u32,
    height: u32,
    path: &Path,
) -> AppResult<()> {
    if width == 0 || height == 0 {
        return Err("Invalid framebuffer dimensions".into());
    }

    let gl_width = i32::try_from(width)?;
    let gl_height = i32::try_from(height)?;

    let row_bytes = (width as usize)
        .checked_mul(4)
        .ok_or("Framebuffer row size overflow")?;

    let buffer_size = row_bytes
        .checked_mul(height as usize)
        .ok_or("Framebuffer size overflow")?;

    let mut pixels = vec![0u8; buffer_size];

    unsafe {
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);

        gl.read_pixels(
            0,
            0,
            gl_width,
            gl_height,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut pixels)),
        );

        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);

        let error = gl.get_error();

        if error != glow::NO_ERROR {
            return Err(format!("OpenGL readback failed: 0x{error:04x}").into());
        }
    }

    let mut image =
        RgbaImage::from_raw(width, height, pixels).ok_or("Invalid framebuffer pixel data")?;

    image::imageops::flip_vertical_in_place(&mut image);

    image.save(path)?;

    println!(
        "Framebuffer saved: {} ({}x{})",
        path.display(),
        width,
        height,
    );

    Ok(())
}
