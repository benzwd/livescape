mod backend;
mod buffer;
mod config;
mod gpu;
mod output;
mod renderer;
mod renderers;
mod scheduler;
mod signals;
mod source;
mod state;
mod stats;
mod video;
mod wallpaper;
mod wayland;

use std::time::Instant;

use calloop::EventLoop;
use calloop_wayland_source::WaylandSource;
use clap::Parser;
use wayland_client::Connection;

use crate::buffer::{init_pending_buffers, resize_pending_buffers};

use crate::backend::RenderBackend;
use crate::config::Config;
use crate::gpu::cuda::driver::test_cuda;
use crate::gpu::cuda::frame::test_cuda_frame;
use crate::gpu::cuda::interop::test_cuda_interop;
use crate::gpu::cuda::lifetime::test_cuda_lifetime;
use crate::gpu::cuda::persistent::test_cuda_persistent;
use crate::gpu::cuda::sequence;
use crate::gpu::cuda::transfer::{TEST_HEIGHT, TEST_WIDTH, test_cuda_transfer};
use crate::gpu::egl::EglContext;
use crate::gpu::engine::GpuEngine;
use crate::gpu::gradient::test_gradient;
use crate::gpu::nv12::test_nv12;
use crate::gpu::{cuda::driver::CudaDriver, transfer::GpuTransfer};
use crate::renderer::render_all;
use crate::signals::init_signals;
use crate::source::WallpaperSource;
use crate::state::AppState;
use crate::video::decoder::VideoDecoder;
use crate::wayland::sync_surfaces;

type AppResult<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> AppResult<()> {
    let config = Config::parse();
    config.validate()?;

    println!("Rendering backend: {:?}", config.backend,);

    println!("GPU transfer strategy: {:?}", config.gpu_transfer,);

    if config.test_cuda {
        return test_cuda();
    }

    if let Some(path) = config.test_cuda_sequence.as_deref() {
        let connection = Connection::connect_to_env()?;

        let egl = EglContext::new_with_size(
            &connection,
            sequence::TEST_WIDTH as i32,
            sequence::TEST_HEIGHT as i32,
        )?;

        return sequence::test_cuda_sequence(&egl, path);
    }

    if let Some(path) = config.test_cuda_persistent.as_deref() {
        let connection = Connection::connect_to_env()?;

        let egl = EglContext::new(&connection)?;

        return test_cuda_persistent(&egl, path);
    }

    if let Some(path) = config.test_cuda_lifetime.as_deref() {
        let connection = Connection::connect_to_env()?;

        let egl = EglContext::new(&connection)?;

        return test_cuda_lifetime(&egl, path);
    }

    if let Some(path) = config.test_cuda_transfer.as_deref() {
        let connection = Connection::connect_to_env()?;

        let egl = EglContext::new_with_size(&connection, TEST_WIDTH as i32, TEST_HEIGHT as i32)?;

        return test_cuda_transfer(&egl, path);
    }

    if config.test_cuda_interop {
        let connection = Connection::connect_to_env()?;

        let egl = EglContext::new(&connection)?;

        return test_cuda_interop(&egl);
    }

    if let Some(path) = config.test_cuda_frame.as_deref() {
        return test_cuda_frame(path);
    }

    println!("Rendering backend: {:?}", config.backend);
    if config.test_egl {
        let connection = Connection::connect_to_env()?;

        let egl = EglContext::new(&connection)?;

        egl.test_render()?;

        return Ok(());
    }

    if config.test_shader {
        let connection = Connection::connect_to_env()?;

        let egl = EglContext::new(&connection)?;

        test_gradient(&egl)?;

        return Ok(());
    }

    if let Some(path) = config.decode_video.as_deref() {
        let mut decoder = VideoDecoder::open(path)?;

        let image = decoder.decode_first_frame()?;

        println!("Decoded frame: {}x{}", image.width(), image.height(),);

        image.save("first-frame.png")?;

        println!("Frame saved to first-frame.png");

        return Ok(());
    }

    let mut event_loop: EventLoop<AppState> = EventLoop::try_new()?;

    init_signals(&event_loop.handle())?;

    let source = WallpaperSource::load(
        config.image.as_deref(),
        config.video.as_deref(),
        config.mode,
        !config.no_loop,
        config.hwdec,
        config.gpu_transfer.frame_transfer(),
    )?;

    if let Some(path) = config.test_nv12.as_deref() {
        let connection = Connection::connect_to_env()?;

        let egl = EglContext::new_with_size(&connection, 960, 180)?;

        test_nv12(&egl, path)?;

        return Ok(());
    }

    let connection = Connection::connect_to_env()?;
    let backend = config.backend;
    let gpu_transfer = config.gpu_transfer;
    let mut state = AppState::new(config, source);

    let mut event_queue = connection.new_event_queue();

    let qhandle = event_queue.handle();

    let _registry = connection.display().get_registry(&qhandle, ());

    event_queue.roundtrip(&mut state)?;
    event_queue.roundtrip(&mut state)?;

    if let Some(target) = state.target_output.as_deref()
        && !state
            .outputs
            .iter()
            .any(|output| output.ready && output.name.as_deref() == Some(target))
    {
        return Err(format!("Output not found: {target}").into());
    }

    state.start_time = Instant::now();

    let wayland_source = WaylandSource::new(connection.clone(), event_queue);

    wayland_source.insert(event_loop.handle())?;
    let egl = match backend {
        RenderBackend::Shm => None,

        RenderBackend::Egl => Some(EglContext::new(&connection)?),
    };

    let cuda_driver = match gpu_transfer {
        GpuTransfer::Download => None,

        GpuTransfer::Direct => Some(CudaDriver::new()?),
    };

    let mut gpu = match egl.as_ref() {
        Some(egl) => Some(GpuEngine::new(
            egl,
            &state.source,
            gpu_transfer,
            cuda_driver.as_ref(),
        )?),

        None => None,
    };

    while state.running {
        if let Some(gpu) = gpu.as_mut() {
            gpu.cleanup_inactive(&state)?;
        }

        state.cleanup_inactive_wallpapers();

        sync_surfaces(&mut state, &qhandle)?;

        let time = state.start_time.elapsed().as_secs_f64();

        if state.source.update(time)? {
            for wallpaper in &mut state.wallpapers {
                wallpaper.dirty = true;
            }
        }

        let timeout = if let Some(gpu) = gpu.as_mut() {
            gpu.sync_windows(&mut state)?;

            if gpu.update()? {
                for wallpaper in &mut state.wallpapers {
                    wallpaper.dirty = true;
                }
            }

            gpu.render_all(&mut state, &qhandle)?;

            gpu.next_timeout(&state)
        } else {
            resize_pending_buffers(&mut state);

            init_pending_buffers(&mut state, &qhandle)?;

            for wallpaper in &mut state.wallpapers {
                wallpaper.cleanup_retired_buffers();
            }

            render_all(&mut state, &qhandle);

            scheduler::next_timeout(&state)
        };

        event_loop.dispatch(timeout, &mut state)?;
    }

    if let Some(mut engine) = gpu.take() {
        engine.shutdown()?;
        drop(engine);
    }

    drop(gpu);
    drop(cuda_driver);
    drop(egl);

    println!("Cleaning up wallpapers...");

    for wallpaper in &mut state.wallpapers {
        wallpaper.destroy();
    }

    state.wallpapers.clear();

    if let Err(error) = connection.flush() {
        eprintln!("Failed to flush final Wayland requests: {error}");
    }

    drop(state);

    println!("Rustwall stopped successfully");

    Ok(())
}
