use std::path::Path;

use crate::{
    AppResult,
    gpu::egl::EglContext,
    video::{
        decoder::VideoDecoder,
        hwaccel::{FrameTransfer, HwDecode},
    },
};

use super::{driver::CudaDriver, resources::RegisteredResources};

pub(crate) fn test_cuda_persistent(egl: &EglContext, path: &Path) -> AppResult<()> {
    egl.make_pbuffer_current()?;

    let driver = CudaDriver::new()?;

    let mut decoder = VideoDecoder::open_with_hwdec(path, HwDecode::Cuda)?;

    decoder.set_frame_transfer(FrameTransfer::KeepHardware);

    let decoded = decoder.next_frame()?.ok_or("No CUDA frame available")?;

    let mut resources = RegisteredResources::new(&driver, &egl.gl, &decoded.image)?;

    let (width, height) = resources.size();

    println!("Persistent NV12 resources: {}x{}", width, height,);

    for iteration in 0..3 {
        println!();
        println!("Persistent transfer #{}", iteration + 1,);

        resources.upload(&decoded.image)?;

        let textures = resources.textures()?;

        println!("Textures available for OpenGL: {:?}", textures.size(),);
    }

    println!();
    println!("Dropping original frame");

    drop(decoded);

    println!("Dropping video decoder");

    drop(decoder);

    println!("Dropping persistent CUDA resources");

    drop(resources);

    println!();
    println!("Persistent CUDA resources test successful");

    Ok(())
}
