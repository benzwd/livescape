use std::path::Path;

use ffmpeg_next::util::color::{Range, Space};

use crate::{
    AppResult,
    gpu::{egl::EglContext, readback::save_framebuffer_png, video::GpuVideoRenderer},
    renderers::scale::ScaleMode,
    video::{
        decoder::VideoDecoder,
        hwaccel::{FrameTransfer, HwDecode},
    },
};

use super::{driver::CudaDriver, frame::CudaFrameInfo, resources::RegisteredResources};

pub(crate) const TEST_WIDTH: u32 = 1280;
pub(crate) const TEST_HEIGHT: u32 = 720;

const FRAME_COUNT: usize = 60;

pub(crate) fn test_cuda_sequence(egl: &EglContext, path: &Path) -> AppResult<()> {
    egl.make_pbuffer_current()?;

    let driver = CudaDriver::new()?;

    let previous_context = driver.current_context()?;

    let mut decoder = VideoDecoder::open_with_hwdec(path, HwDecode::Cuda)?;

    decoder.set_frame_transfer(FrameTransfer::KeepHardware);

    let first_frame = decoder.next_frame()?.ok_or("No CUDA frame available")?;

    let mut resources = RegisteredResources::new(&driver, &egl.gl, &first_frame.image)?;

    let renderer = GpuVideoRenderer::new(egl, ScaleMode::Fit)?;

    let mut pending_frame = Some(first_frame);

    let mut processed_frames = 0usize;
    let mut total_bytes = 0usize;

    println!();
    println!("Starting CUDA sequence test: {} frames", FRAME_COUNT,);

    for index in 0..FRAME_COUNT {
        let decoded = match pending_frame.take() {
            Some(frame) => frame,

            None => match decoder.next_frame()? {
                Some(frame) => frame,

                None => {
                    println!("End of video reached");
                    break;
                }
            },
        };

        let info = CudaFrameInfo::inspect(&decoded.image)?;

        let frame_bytes = info.y.row_bytes * info.y.height + info.uv.row_bytes * info.uv.height;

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

        println!();
        println!("Frame #{index}: timestamp={:.6}s", decoded.timestamp,);

        println!(
            "CUDA source: Y=0x{:x}, UV=0x{:x}",
            info.y.device_ptr, info.uv.device_ptr,
        );

        // Transfer both NV12 planes directly
        // from CUDA memory to OpenGL textures.
        resources.upload(&decoded.image)?;

        // The source frame is no longer needed.
        // Both copies have completed.
        drop(decoded);

        // CUDA has unmapped the textures.
        // OpenGL can now use them.
        renderer.render_textures(
            resources.textures()?,
            TEST_WIDTH as i32,
            TEST_HEIGHT as i32,
            full_range,
            bt601,
        )?;

        if matches!(index, 0 | 30 | 59) {
            let filename = format!("gpu-cuda-frame-{index:03}.png");

            save_framebuffer_png(&egl.gl, TEST_WIDTH, TEST_HEIGHT, Path::new(&filename))?;

            println!("Saved rendered frame: {filename}");
        }

        processed_frames += 1;
        total_bytes += frame_bytes;
    }

    println!();
    println!("CUDA sequence summary");
    println!("Frames processed: {processed_frames}");
    println!(
        "Total GPU-to-GPU data copied: {:.2} MiB",
        total_bytes as f64 / 1048576.0,
    );

    if processed_frames != FRAME_COUNT {
        return Err(format!(
            "Expected {FRAME_COUNT} frames, \
                 processed {processed_frames}"
        )
        .into());
    }

    println!();
    println!("Dropping video decoder");

    drop(decoder);

    println!("Dropping GPU video renderer");

    drop(renderer);

    println!("Dropping persistent CUDA resources");

    drop(resources);

    if driver.current_context()? != previous_context {
        return Err("Previous CUDA context was not restored".into());
    }

    println!("Previous CUDA context restored");

    println!();
    println!("CUDA sequence test successful");

    Ok(())
}
