use glow::HasContext;
use image::RgbaImage;
use wayland_client::Connection;

use crate::{
    AppResult,
    gpu::{egl::EglContext, framebuffer::Framebuffer, gradient::GpuGradientRenderer},
};

pub(crate) fn test_framebuffer() -> AppResult<()> {
    const WIDTH: u32 = 1280;
    const HEIGHT: u32 = 720;

    println!("Testing GPU framebuffer");

    // -------------------------------------------------
    // Initialize EGL
    // -------------------------------------------------

    let connection = Connection::connect_to_env()?;

    let egl = EglContext::new(&connection)?;

    egl.make_pbuffer_current()?;

    let gl = &egl.gl;

    // -------------------------------------------------
    // Create offscreen framebuffer
    // -------------------------------------------------

    let framebuffer = Framebuffer::new(gl, WIDTH, HEIGHT)?;

    let renderer = GpuGradientRenderer::new(&egl)?;

    // -------------------------------------------------
    // Bind framebuffer
    // -------------------------------------------------

    framebuffer.bind();

    // Clear with a distinctive color.

    unsafe {
        gl.clear_color(1.0, 0.0, 1.0, 1.0);

        gl.clear(glow::COLOR_BUFFER_BIT);
    }

    // -------------------------------------------------
    // Render gradient into framebuffer
    // -------------------------------------------------

    renderer.render(WIDTH as i32, HEIGHT as i32, 0.0);

    // -------------------------------------------------
    // Read framebuffer pixels
    // -------------------------------------------------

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

    // Restore default framebuffer.

    Framebuffer::bind_default(gl);

    unsafe {
        gl.viewport(0, 0, 64, 64);
    }

    // -------------------------------------------------
    // Check OpenGL errors
    // -------------------------------------------------

    let error = unsafe { gl.get_error() };

    if error != glow::NO_ERROR {
        return Err(format!("OpenGL error: 0x{error:04x}").into());
    }

    // -------------------------------------------------
    // Convert pixels to image
    // -------------------------------------------------

    let mut image =
        RgbaImage::from_raw(WIDTH, HEIGHT, pixels).ok_or("Invalid framebuffer pixel data")?;

    // OpenGL uses a bottom-left origin.

    image::imageops::flip_vertical_in_place(&mut image);

    // -------------------------------------------------
    // Inspect pixels
    // -------------------------------------------------

    let top_left = image.get_pixel(0, 0).0;

    let top_right = image.get_pixel(WIDTH - 1, 0).0;

    let bottom_left = image.get_pixel(0, HEIGHT - 1).0;

    let bottom_right = image.get_pixel(WIDTH - 1, HEIGHT - 1).0;

    println!("Framebuffer size: {:?}", framebuffer.size());

    println!("Top-left pixel:     {top_left:?}");
    println!("Top-right pixel:    {top_right:?}");
    println!("Bottom-left pixel:  {bottom_left:?}");
    println!("Bottom-right pixel: {bottom_right:?}");

    // -------------------------------------------------
    // Save diagnostic image
    // -------------------------------------------------

    image.save("gpu-framebuffer.png")?;

    println!("Saved gpu-framebuffer.png");

    // -------------------------------------------------
    // Cleanup
    // -------------------------------------------------

    drop(renderer);

    drop(framebuffer);

    drop(egl);

    println!("Framebuffer test completed");

    Ok(())
}
