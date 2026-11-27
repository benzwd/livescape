use std::path::Path;

use ffmpeg_next::util::color::{Range, Space};

use crate::{
    AppResult,
    gpu::{
        egl::EglContext, nv12::Nv12Textures, readback::save_framebuffer_png,
        video::GpuVideoRenderer,
    },
    renderers::scale::ScaleMode,
    video::{
        decoder::VideoDecoder,
        hwaccel::{FrameTransfer, HwDecode},
    },
};

use super::{
    context::{BorrowedContext, PrimaryContext},
    copy::copy_plane_to_array,
    driver::CudaDriver,
    frame::CudaFrameInfo,
    interop::with_mapped_texture,
};

pub(crate) const TEST_WIDTH: u32 = 1280;
pub(crate) const TEST_HEIGHT: u32 = 720;

pub(crate) fn test_cuda_transfer(egl: &EglContext, path: &Path) -> AppResult<()> {
    egl.make_pbuffer_current()?;

    let driver = CudaDriver::new()?;

    let mut decoder = VideoDecoder::open_with_hwdec(path, HwDecode::Cuda)?;

    decoder.set_frame_transfer(FrameTransfer::KeepHardware);

    let decoded = decoder.next_frame()?.ok_or("No CUDA frame available")?;

    let info = CudaFrameInfo::inspect(&decoded.image)?;

    info.print();

    // Read color metadata directly from
    // the hardware-decoded AVFrame.
    let color_range = decoded.image.color_range();
    let color_space = decoded.image.color_space();

    let full_range = color_range == Range::JPEG;

    let bt601 = match color_space {
        Space::BT709 => false,

        Space::BT470BG | Space::SMPTE170M => true,

        Space::Unspecified => info.height <= 576,

        other => {
            return Err(format!("Unsupported video color space: {other:?}").into());
        }
    };

    println!("Video color range: {color_range:?}");
    println!("Video color space: {color_space:?}");

    let primary = PrimaryContext::new(&driver, 0)?;

    let borrowed = {
        let _current = primary.push()?;

        BorrowedContext::from_frame(&driver, &info)?
    };

    println!("Primary context: {:p}", primary.raw(),);

    println!("FFmpeg context:  {:p}", borrowed.raw(),);

    println!("Same context: {}", primary.raw() == borrowed.raw(),);

    let previous = driver.current_context()?;

    // Allocate both OpenGL textures.
    let textures = Nv12Textures::new(&egl.gl, info.width, info.height)?;

    // CUDA transfer scope.
    {
        let _current = borrowed.push()?;

        let current = driver.current_context()?;

        if current != borrowed.raw() {
            return Err("Unexpected current CUDA context".into());
        }

        // Ensure decoding has completed.
        driver.synchronize()?;

        println!();
        println!("Copying CUDA Y plane to OpenGL");

        // SAFETY:
        // The source frame is alive.
        // Its CUDA context is current.
        // The destination matches the plane size.
        // Synchronization is attempted before unmapping.
        unsafe {
            with_mapped_texture(&driver, textures.y_texture(), |array| {
                let copy_result = copy_plane_to_array(&driver, &info.y, array);

                let sync_result = driver.synchronize();

                copy_result?;
                sync_result
            })?;
        }

        println!();
        println!("Copying CUDA UV plane to OpenGL");

        unsafe {
            with_mapped_texture(&driver, textures.uv_texture(), |array| {
                let copy_result = copy_plane_to_array(&driver, &info.uv, array);

                let sync_result = driver.synchronize();

                copy_result?;
                sync_result
            })?;
        }

        let total_bytes = info.y.row_bytes * info.y.height + info.uv.row_bytes * info.uv.height;

        println!();

        println!("Total GPU-to-GPU data copied: {} bytes", total_bytes,);

        println!(
            "Total GPU-to-GPU data copied: {:.2} MiB",
            total_bytes as f64 / 1048576.0,
        );

        println!("NV12 GPU-to-GPU transfer completed");
    }

    // CUDA no longer owns access to the textures.
    let restored = driver.current_context()?;

    if restored != previous {
        return Err("Previous CUDA context was not restored".into());
    }

    println!("Previous CUDA context restored");

    // Create our existing video renderer.
    let mut renderer = GpuVideoRenderer::new(egl, ScaleMode::Fit)?;

    // Move the already populated textures
    // into the renderer.
    renderer.set_external_textures(textures, full_range, bt601);

    println!();

    println!("Rendering CUDA-transferred NV12 textures");

    renderer.render(TEST_WIDTH as i32, TEST_HEIGHT as i32)?;

    save_framebuffer_png(
        &egl.gl,
        TEST_WIDTH,
        TEST_HEIGHT,
        Path::new("gpu-cuda-transfer.png"),
    )?;

    println!();

    println!("CUDA video transfer and rendering test successful");

    Ok(())
}
