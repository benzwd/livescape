use std::path::Path;

use crate::{
    AppResult,
    gpu::{
        egl::EglContext,
        texture::{Texture2D, TextureFormat},
    },
    video::{
        decoder::VideoDecoder,
        hwaccel::{FrameTransfer, HwDecode},
    },
};

use super::{context::RetainedContext, driver::CudaDriver, interop::with_mapped_texture};

pub(crate) fn test_cuda_lifetime(egl: &EglContext, path: &Path) -> AppResult<()> {
    egl.make_pbuffer_current()?;

    let driver = CudaDriver::new()?;

    let mut decoder = VideoDecoder::open_with_hwdec(path, HwDecode::Cuda)?;

    decoder.set_frame_transfer(FrameTransfer::KeepHardware);

    let decoded = decoder.next_frame()?.ok_or("No CUDA frame available")?;

    let context = RetainedContext::from_frame(&driver, &decoded.image)?;

    let previous = driver.current_context()?;

    // Verify the context before destroying
    // the original frame and decoder.
    {
        let _current = context.push()?;

        let current = driver.current_context()?;

        if current != context.raw() {
            return Err("Unexpected CUDA context".into());
        }

        driver.synchronize()?;

        println!("Initial CUDA context verified: {current:p}");
    }

    println!();
    println!("Dropping original CUDA frame");

    drop(decoded);

    println!("Original CUDA frame dropped");

    println!();
    println!("Dropping video decoder");

    drop(decoder);

    println!("Video decoder dropped");

    // The original frame and decoder no longer
    // exist. Only our device reference remains.
    {
        let _current = context.push()?;

        let current = driver.current_context()?;

        if current != context.raw() {
            return Err("Retained CUDA context mismatch".into());
        }

        driver.synchronize()?;

        println!("Retained CUDA context verified: {current:p}");

        let texture = Texture2D::new(&egl.gl, 64, 64, TextureFormat::R8)?;

        // SAFETY:
        // The retained FFmpeg device is alive.
        // Its CUDA context is current.
        // The OpenGL context is current.
        // No asynchronous work is submitted.
        unsafe {
            with_mapped_texture(&driver, &texture, |_| Ok(()))?;
        }

        println!("CUDA/OpenGL interoperability still functional");
    }

    if driver.current_context()? != previous {
        return Err("Previous CUDA context was not restored".into());
    }

    println!();
    println!("Releasing retained CUDA context");

    drop(context);

    println!("CUDA context lifetime test successful");

    Ok(())
}
