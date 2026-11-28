use glow::HasContext;
use image::RgbaImage;
use wayland_client::Connection;

use crate::{
    AppResult,
    gpu::{crossfade::CrossfadeRenderer, egl::EglContext, framebuffer::Framebuffer},
};

pub(crate) fn test_crossfade() -> AppResult<()> {
    const WIDTH: u32 = 640;
    const HEIGHT: u32 = 360;

    println!("Testing GPU crossfade");

    let connection = Connection::connect_to_env()?;

    let egl = EglContext::new(&connection)?;

    egl.make_pbuffer_current()?;

    let gl = &egl.gl;

    // -------------------------------------------------
    // Allocate framebuffers
    // -------------------------------------------------

    let old_framebuffer = Framebuffer::new(gl, WIDTH, HEIGHT)?;

    let new_framebuffer = Framebuffer::new(gl, WIDTH, HEIGHT)?;

    let result_framebuffer = Framebuffer::new(gl, WIDTH, HEIGHT)?;

    // -------------------------------------------------
    // Fill old texture with blue
    // -------------------------------------------------

    old_framebuffer.bind();

    unsafe {
        gl.clear_color(0.0, 0.0, 1.0, 1.0);

        gl.clear(glow::COLOR_BUFFER_BIT);
    }

    // -------------------------------------------------
    // Fill new texture with red
    // -------------------------------------------------

    new_framebuffer.bind();

    unsafe {
        gl.clear_color(1.0, 0.0, 0.0, 1.0);

        gl.clear(glow::COLOR_BUFFER_BIT);
    }

    // -------------------------------------------------
    // Initialize crossfade renderer
    // -------------------------------------------------

    let renderer = CrossfadeRenderer::new(&egl)?;

    // -------------------------------------------------
    // Test transition progress
    // -------------------------------------------------

    let steps = [0.0f32, 0.25, 0.5, 0.75, 1.0];

    let mut preview = RgbaImage::new(WIDTH * steps.len() as u32, HEIGHT);

    for (index, progress) in steps.into_iter().enumerate() {
        result_framebuffer.bind();

        renderer.render(
            old_framebuffer.color(),
            new_framebuffer.color(),
            WIDTH as i32,
            HEIGHT as i32,
            progress,
        )?;

        let mut pixels = vec![0u8; WIDTH as usize * HEIGHT as usize * 4];

        unsafe {
            gl.read_pixels(
                0,
                0,
                WIDTH as i32,
                HEIGHT as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
        }

        let error = unsafe { gl.get_error() };

        if error != glow::NO_ERROR {
            Framebuffer::bind_default(gl);

            return Err(format!("Crossfade OpenGL error: 0x{error:04x}").into());
        }

        let mut image =
            RgbaImage::from_raw(WIDTH, HEIGHT, pixels).ok_or("Invalid crossfade pixel data")?;

        image::imageops::flip_vertical_in_place(&mut image);

        let pixel = image.get_pixel(WIDTH / 2, HEIGHT / 2).0;

        let expected = [
            (progress * 255.0).round() as u8,
            0,
            ((1.0 - progress) * 255.0).round() as u8,
            255,
        ];

        println!(
            "Progress: {:.2} | Actual: {:?} | Expected: {:?}",
            progress, pixel, expected,
        );

        // Allow one unit of rounding difference.

        if pixel
            .iter()
            .zip(expected.iter())
            .any(|(&actual, &expected)| actual.abs_diff(expected) > 1)
        {
            Framebuffer::bind_default(gl);

            return Err(format!("Crossfade pixel mismatch at {progress}").into());
        }

        image::imageops::replace(&mut preview, &image, index as i64 * WIDTH as i64, 0);
    }

    // -------------------------------------------------
    // Restore default framebuffer
    // -------------------------------------------------

    Framebuffer::bind_default(gl);

    unsafe {
        gl.viewport(0, 0, 64, 64);
    }

    // -------------------------------------------------
    // Save diagnostic image
    // -------------------------------------------------

    preview.save("gpu-crossfade.png")?;

    println!("Saved gpu-crossfade.png");

    // -------------------------------------------------
    // Cleanup
    // -------------------------------------------------

    drop(renderer);

    drop(result_framebuffer);

    drop(new_framebuffer);

    drop(old_framebuffer);

    drop(egl);

    println!("GPU crossfade test passed");

    Ok(())
}
