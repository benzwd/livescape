use crate::{
    AppResult,
    backend::RenderBackend,
    buffer::{init_pending_buffers, resize_pending_buffers},
    config::Config,
    gpu::{cuda::driver::CudaDriver, egl::EglContext, engine::GpuEngine, transfer::GpuTransfer},
    hotplug::HotplugTracker,
    ipc::event_loop::init_ipc,
    paths::AppPaths,
    persistent_store::PersistentStore,
    renderer::render_all,
    scheduler,
    signals::init_signals,
    source_loader::{LoadRequest, SourceLoader},
    source_switch,
    source_target::SourceTarget,
    startup,
    state::AppState,
    wallpaper_request::RequestOrigin,
    wayland::sync_surfaces,
};

use calloop::{EventLoop, ping::make_ping};
use calloop_wayland_source::WaylandSource;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Instant;
use wayland_client::Connection;

pub(crate) fn run(mut config: Config) -> AppResult<()> {
    config.validate()?;

    println!("Starting Livescape daemon");

    println!("Rendering backend: {:?}", config.backend,);

    println!("GPU transfer strategy: {:?}", config.gpu_transfer,);

    let paths = AppPaths::discover()?;

    let mut persistent_store = PersistentStore::load(paths.state_file())?;
    // -------------------------------------------------
    // Event loop
    // -------------------------------------------------

    let mut event_loop: EventLoop<AppState> = EventLoop::try_new()?;

    let handle = event_loop.handle();

    // Initialize signals before spawning
    // the video decoding worker.

    init_signals(&handle)?;

    // -------------------------------------------------
    // IPC initialization
    // -------------------------------------------------

    let mut ipc_runtime = init_ipc(&handle)?;

    // -------------------------------------------------
    // Wallpaper source
    // -------------------------------------------------

    let explicit_media = startup::has_explicit_media(&config);

    let source = startup::load_initial_source(&mut config, persistent_store.state())?;

    // -------------------------------------------------
    // Wayland connection
    // -------------------------------------------------

    let connection = Connection::connect_to_env()?;

    let backend = config.backend;

    let gpu_transfer = config.gpu_transfer;

    let transition_config = config.transition_config();

    let mut state = AppState::new(config, source);

    let mut event_queue = connection.new_event_queue();

    let qhandle = event_queue.handle();

    let _registry = connection.display().get_registry(&qhandle, ());

    event_queue.roundtrip(&mut state)?;

    event_queue.roundtrip(&mut state)?;

    // -------------------------------------------------
    // Output validation
    // -------------------------------------------------

    if let Some(target) = state.target_output.as_deref()
        && !state
            .outputs
            .iter()
            .any(|output| output.ready && output.name.as_deref() == Some(target))
    {
        return Err(format!("Output not found: {target}").into());
    }

    state.start_time = Instant::now();
    state.reset_source_clock();

    // -------------------------------------------------
    // Wayland event source
    // -------------------------------------------------

    let wayland_source = WaylandSource::new(connection.clone(), event_queue);

    wayland_source.insert(handle.clone())?;

    // -------------------------------------------------
    // EGL initialization
    // -------------------------------------------------

    let egl = match backend {
        RenderBackend::Shm => None,

        RenderBackend::Egl => Some(EglContext::new(&connection)?),
    };

    // -------------------------------------------------
    // CUDA Driver API initialization
    // -------------------------------------------------

    let cuda_driver = match gpu_transfer {
        GpuTransfer::Download => None,

        GpuTransfer::Direct => Some(CudaDriver::new()?),
    };

    // -------------------------------------------------
    // GPU rendering engine
    // -------------------------------------------------

    let mut gpu = match egl.as_ref() {
        Some(egl) => Some(GpuEngine::new(
            egl,
            state.default_source_id,
            &state.default_source().source,
            gpu_transfer,
            cuda_driver.as_ref(),
            transition_config,
        )?),

        None => None,
    };

    println!("Livescape daemon initialized");

    let (loader_ping, loader_ping_source) = make_ping()?;

    handle.insert_source(loader_ping_source, |_, _, _state| {
        // Wake up the main event loop.
    })?;

    let loader = SourceLoader::new(Some(loader_ping))?;

    let mut loading = false;

    // -------------------------------------------------
    // Main event loop
    // -------------------------------------------------
    sync_surfaces(&mut state, &qhandle)?;

    startup::restore_output_assignments(
        &mut state,
        gpu.as_mut(),
        persistent_store.state(),
        explicit_media,
    );

    let mut hotplug = HotplugTracker::new(&state);

    // -------------------------------------------------
    // Main event loop
    // -------------------------------------------------

    while state.running {
        // -------------------------------------------------
        // Receive prepared wallpaper
        // -------------------------------------------------

        match loader.receiver().try_recv() {
            Ok(message) => {
                loading = false;

                let id = message.id;

                let target = message.target;

                let origin = message.origin;

                if !state.is_latest_request(id, &target) {
                    println!("Ignoring obsolete wallpaper request #{id}");
                } else {
                    match message.result {
                        Ok(prepared) => {
                            let result = source_switch::apply_prepared_to(
                                &mut state,
                                gpu.as_mut(),
                                message.path.clone(),
                                prepared,
                                target.clone(),
                            );

                            match result {
                                Ok(()) => {
                                    complete_wallpaper_request(
                                        &mut state,
                                        &mut persistent_store,
                                        id,
                                        message.path,
                                        &target,
                                        origin,
                                    );
                                }

                                Err(error) => {
                                    eprintln!("Wallpaper activation failed: {error}");

                                    state.mark_failed(id, message.path, &target, error.to_string());
                                }
                            }
                        }

                        Err(error) => {
                            eprintln!("Wallpaper loading failed: {error}");

                            state.mark_failed(id, message.path, &target, error);
                        }
                    }
                }
            }

            Err(crossbeam_channel::TryRecvError::Empty) => {}

            Err(crossbeam_channel::TryRecvError::Disconnected) => {
                eprintln!("Source loader disconnected");

                state.running = false;

                break;
            }
        }

        // -------------------------------------------------
        // Submit pending wallpaper request
        // -------------------------------------------------

        while !loading {
            let Some(request) = state.take_wallpaper_request() else {
                break;
            };

            let id = request.id;

            let path = request.path;

            let target = request.target;

            let origin = request.origin;

            if let Some(source_id) = state.sources.find_by_path(&path) {
                println!(
                    "Request #{id}: reusing {:?} for {}",
                    source_id,
                    path.display(),
                );

                let result = source_switch::apply_existing_source(
                    &mut state,
                    gpu.as_mut(),
                    source_id,
                    target.clone(),
                );

                match result {
                    Ok(()) => {
                        complete_wallpaper_request(
                            &mut state,
                            &mut persistent_store,
                            id,
                            path,
                            &target,
                            origin,
                        );
                    }

                    Err(error) => {
                        eprintln!("Failed to reuse wallpaper source: {error}");

                        state.mark_failed(id, path, &target, error.to_string());
                    }
                }

                continue;
            }

            println!("Submitting wallpaper request #{id}: {}", path.display(),);

            let request = LoadRequest {
                id,
                path: path.clone(),
                target: target.clone(),
                config: state.source_config,
                origin,
            };

            match loader.submit(request) {
                Ok(()) => {
                    loading = true;

                    state.mark_loading(id, path, &target);
                }

                Err(error) => {
                    eprintln!("Wallpaper submission failed: {error}");

                    state.mark_failed(id, path, &target, error.to_string());
                }
            }
        }

        // -------------------------------------------------
        // Clean up inactive wallpapers
        // -------------------------------------------------

        if let Some(gpu) = gpu.as_mut() {
            gpu.cleanup_inactive(&state)?;
        }

        state.cleanup_inactive_wallpapers();

        // -------------------------------------------------
        // Synchronize Wayland surfaces
        // -------------------------------------------------

        sync_surfaces(&mut state, &qhandle)?;

        hotplug.update(&state);

        if !explicit_media && !loading && !state.has_pending_requests() {
            hotplug.restore_pending(&mut state, gpu.as_mut(), persistent_store.state());
        }

        // -------------------------------------------------
        // Update current source
        // -------------------------------------------------

        state.update_sources(Instant::now())?;

        // -------------------------------------------------
        // Rendering
        // -------------------------------------------------

        let timeout = if let Some(gpu) = gpu.as_mut() {
            // EGL / OpenGL backend.

            gpu.sync_renderers(&state)?;

            gpu.sync_windows(&mut state)?;

            if gpu.update()? {
                for wallpaper in &mut state.wallpapers {
                    wallpaper.dirty = true;
                }
            }

            // Preserve sources referenced by transitions.

            let transition_sources = gpu.transition_source_ids();

            state.cleanup_unused_sources(&transition_sources);

            // Destroy GPU renderers whose sources
            // are no longer needed.

            gpu.sync_renderers(&state)?;

            gpu.render_all(&mut state, &qhandle)?;

            gpu.next_timeout(&state)
        } else {
            // Shared memory backend.

            state.cleanup_unused_sources(&HashSet::new());

            resize_pending_buffers(&mut state);

            init_pending_buffers(&mut state, &qhandle)?;

            for wallpaper in &mut state.wallpapers {
                wallpaper.cleanup_retired_buffers();
            }

            render_all(&mut state, &qhandle);

            scheduler::next_timeout(&state)
        };

        // -------------------------------------------------
        // Dispatch events
        // -------------------------------------------------

        let timeout = if !loading && state.has_pending_requests() {
            Some(std::time::Duration::ZERO)
        } else {
            timeout
        };

        event_loop.dispatch(timeout, &mut state)?;
    }

    // -------------------------------------------------
    // IPC shutdown
    // -------------------------------------------------

    ipc_runtime.shutdown();

    drop(ipc_runtime);

    drop(loader);

    // -------------------------------------------------
    // GPU shutdown
    // -------------------------------------------------

    if let Some(mut engine) = gpu.take() {
        engine.shutdown()?;

        drop(engine);
    }

    drop(gpu);

    drop(cuda_driver);

    drop(egl);

    // -------------------------------------------------
    // Wayland shutdown
    // -------------------------------------------------

    println!("Cleaning up wallpapers...");

    for wallpaper in &mut state.wallpapers {
        wallpaper.destroy();
    }

    state.wallpapers.clear();

    if let Err(error) = connection.flush() {
        eprintln!(
            "Failed to flush final Wayland requests: \
             {error}"
        );
    }

    // -------------------------------------------------
    // Application shutdown
    // -------------------------------------------------

    drop(state);

    drop(handle);

    drop(event_loop);

    println!("Livescape stopped successfully");

    Ok(())
}

fn complete_wallpaper_request(
    state: &mut AppState,
    persistent_store: &mut PersistentStore,
    id: u64,
    path: PathBuf,
    target: &SourceTarget,
    origin: RequestOrigin,
) {
    state.mark_completed(id, path.clone(), target);

    if origin == RequestOrigin::Restore {
        return;
    }

    match persistent_store.record_assignment(target, Some(path), origin) {
        Ok(()) => {
            println!(
                "Wallpaper assignment saved to {}",
                persistent_store.path().display(),
            );
        }

        Err(error) => {
            eprintln!("Failed to save wallpaper assignment: {error}");

            eprintln!("Wallpaper remains active, but persistence is not guaranteed");
        }
    }
}
