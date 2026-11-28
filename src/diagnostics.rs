use wayland_client::Connection;

use crate::{
    AppResult,
    cli::DebugCommand,
    gpu::{
        cuda::{
            driver::test_cuda,
            frame::test_cuda_frame,
            interop::test_cuda_interop,
            lifetime::test_cuda_lifetime,
            persistent::test_cuda_persistent,
            sequence,
            transfer::{TEST_HEIGHT, TEST_WIDTH, test_cuda_transfer},
        },
        egl::EglContext,
        gradient::test_gradient,
        nv12::test_nv12,
    },
    video::decoder::VideoDecoder,
};

pub(crate) fn run(command: DebugCommand) -> AppResult<()> {
    match command {
        DebugCommand::Egl => {
            let connection = Connection::connect_to_env()?;

            let egl = EglContext::new(&connection)?;

            egl.test_render()?;

            Ok(())
        }

        DebugCommand::Shader => {
            let connection = Connection::connect_to_env()?;

            let egl = EglContext::new(&connection)?;

            test_gradient(&egl)?;

            Ok(())
        }

        DebugCommand::Nv12 { path } => {
            let connection = Connection::connect_to_env()?;

            let egl = EglContext::new_with_size(&connection, 960, 180)?;

            test_nv12(&egl, &path)?;

            Ok(())
        }

        DebugCommand::DecodeVideo { path } => {
            let mut decoder = VideoDecoder::open(&path)?;

            let image = decoder.decode_first_frame()?;

            println!("Decoded frame: {}x{}", image.width(), image.height(),);

            image.save("first-frame.png")?;

            println!("Frame saved to first-frame.png");

            Ok(())
        }

        DebugCommand::Cuda => test_cuda(),

        DebugCommand::CudaFrame { path } => test_cuda_frame(&path),

        DebugCommand::CudaInterop => {
            let connection = Connection::connect_to_env()?;

            let egl = EglContext::new(&connection)?;

            test_cuda_interop(&egl)
        }

        DebugCommand::CudaTransfer { path } => {
            let connection = Connection::connect_to_env()?;

            let egl =
                EglContext::new_with_size(&connection, TEST_WIDTH as i32, TEST_HEIGHT as i32)?;

            test_cuda_transfer(&egl, &path)
        }

        DebugCommand::CudaLifetime { path } => {
            let connection = Connection::connect_to_env()?;

            let egl = EglContext::new(&connection)?;

            test_cuda_lifetime(&egl, &path)
        }

        DebugCommand::CudaPersistent { path } => {
            let connection = Connection::connect_to_env()?;

            let egl = EglContext::new(&connection)?;

            test_cuda_persistent(&egl, &path)
        }

        DebugCommand::CudaSequence { path } => {
            let connection = Connection::connect_to_env()?;

            let egl = EglContext::new_with_size(
                &connection,
                sequence::TEST_WIDTH as i32,
                sequence::TEST_HEIGHT as i32,
            )?;

            sequence::test_cuda_sequence(&egl, &path)
        }

        DebugCommand::Framebuffer => crate::gpu::framebuffer_test::test_framebuffer(),
        DebugCommand::Crossfade => crate::gpu::crossfade_test::test_crossfade(),
    }
}
