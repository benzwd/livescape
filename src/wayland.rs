use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    protocol::{
        wl_buffer::{self, WlBuffer},
        wl_callback::{self, WlCallback},
        wl_compositor::WlCompositor,
        wl_output::{self, WlOutput},
        wl_registry::{self, WlRegistry},
        wl_shm::{self, WlShm},
        wl_shm_pool::WlShmPool,
        wl_surface::{self, WlSurface},
    },
};

use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{Layer, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, Anchor, ZwlrLayerSurfaceV1},
};

use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};

use crate::output::{Output, OutputId};
use crate::state::AppState;
use crate::{
    AppResult,
    wallpaper::{WallpaperId, WallpaperSurface},
};

wayland_client::delegate_noop!(AppState: ignore WlCompositor);
wayland_client::delegate_noop!(AppState: ignore ZwlrLayerShellV1);
wayland_client::delegate_noop!(AppState: ignore WlShmPool);
wayland_client::delegate_noop!(AppState: ignore WpFractionalScaleManagerV1);
wayland_client::delegate_noop!(AppState: ignore WpViewporter);
wayland_client::delegate_noop!(AppState: ignore WpViewport);

fn init_surface(
    compositor: &WlCompositor,
    layer_shell: &ZwlrLayerShellV1,

    fractional_scale_manager: Option<&WpFractionalScaleManagerV1>,

    viewporter: Option<&WpViewporter>,

    output: &WlOutput,
    wallpaper: &mut WallpaperSurface,
    qhandle: &QueueHandle<AppState>,
) {
    let surface = compositor.create_surface(qhandle, wallpaper.id);

    let layer_surface = layer_shell.get_layer_surface(
        &surface,
        Some(output),
        Layer::Background,
        String::from("livescape"),
        qhandle,
        wallpaper.id,
    );

    if let (Some(manager), Some(viewporter)) = (fractional_scale_manager, viewporter) {
        let fractional_scale = manager.get_fractional_scale(&surface, qhandle, wallpaper.id);

        let viewport = viewporter.get_viewport(&surface, qhandle, ());

        wallpaper.fractional_scale = Some(fractional_scale);

        wallpaper.viewport = Some(viewport);

        println!("Fractional scaling enabled for {:?}", wallpaper.id,);
    } else {
        println!("Using integer scaling for {:?}", wallpaper.id,);
    }

    layer_surface.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);

    layer_surface.set_size(0, 0);
    layer_surface.set_exclusive_zone(-1);

    surface.commit();

    wallpaper.surface = Some(surface);
    wallpaper.layer_surface = Some(layer_surface);
}

pub(crate) fn sync_surfaces(
    state: &mut AppState,
    qhandle: &QueueHandle<AppState>,
) -> AppResult<()> {
    let selected_outputs: Vec<_> = state
        .outputs
        .iter()
        .filter(|output| output.ready)
        .filter(|output| match state.target_output.as_deref() {
            Some(target) => output.name.as_deref() == Some(target),
            None => true,
        })
        .filter(|output| {
            !state
                .wallpapers
                .iter()
                .any(|wallpaper| wallpaper.output_id == output.id && wallpaper.active)
        })
        .map(|output| {
            (
                output.id,
                output.proxy.clone(),
                output.name.clone(),
                output.scale,
            )
        })
        .collect();

    for (output_id, output_proxy, output_name, scale) in selected_outputs {
        let id = state.allocate_wallpaper_id();

        let source_id = state.default_source_id;

        let renderer = state.default_source().source.create_renderer();

        let mut wallpaper = WallpaperSurface::new(id, output_id, source_id, renderer);

        println!(
            "Wallpaper {:?} assigned to source {:?}",
            wallpaper.id, wallpaper.source_id,
        );

        wallpaper.scale = scale.max(1);

        let compositor = state.compositor.as_ref().expect("Compositor unavailable");

        let layer_shell = state.layer_shell.as_ref().expect("Layer shell unavailable");

        init_surface(
            compositor,
            layer_shell,
            state.fractional_scale_manager.as_ref(),
            state.viewporter.as_ref(),
            &output_proxy,
            &mut wallpaper,
            qhandle,
        );

        println!(
            "Created {:?} for {} ({:?})",
            id,
            output_name.as_deref().unwrap_or("Unknown"),
            wallpaper.output_id,
        );

        state.wallpapers.push(wallpaper);
    }

    Ok(())
}

impl Dispatch<WlRegistry, ()> for AppState {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        qhandle: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global {
                name,
                interface,
                version,
            } => match interface.as_str() {
                "wl_compositor" => {
                    let client_version = WlCompositor::interface().version;
                    let bind_version = version.min(client_version);

                    let compositor: WlCompositor = registry
                        .send_constructor(
                            wl_registry::Request::Bind {
                                name,
                                id: (WlCompositor::interface(), bind_version),
                            },
                            qhandle.make_data::<WlCompositor, _>(()),
                        )
                        .expect("Impossible de binder wl_compositor");

                    state.compositor = Some(compositor);
                    println!("Binding wl_compositor OK (version {})", bind_version);
                }

                "zwlr_layer_shell_v1" => {
                    let layer_shell_version = ZwlrLayerShellV1::interface().version;
                    let bind_version = version.min(layer_shell_version);

                    let layer_shell: ZwlrLayerShellV1 = registry
                        .send_constructor(
                            wl_registry::Request::Bind {
                                name,
                                id: (ZwlrLayerShellV1::interface(), bind_version),
                            },
                            qhandle.make_data::<ZwlrLayerShellV1, _>(()),
                        )
                        .expect("Impossible de binder zwlr_layer_shell_v1");

                    state.layer_shell = Some(layer_shell);
                    println!("Binding zwlr_layer_shell_v1 OK (version {})", bind_version);
                }

                "wl_shm" => {
                    let client_version = WlShm::interface().version;
                    let bind_version = version.min(client_version);

                    let shm: WlShm = registry
                        .send_constructor(
                            wl_registry::Request::Bind {
                                name,
                                id: (WlShm::interface(), bind_version),
                            },
                            qhandle.make_data::<WlShm, _>(()),
                        )
                        .expect("Impossible de binder wl_shm");

                    state.shm = Some(shm);
                    println!("Binding wl_shm OK (version {})", bind_version);
                }

                "wl_output" => {
                    let bind_version = version.min(4);

                    let output: WlOutput = registry
                        .send_constructor(
                            wl_registry::Request::Bind {
                                name,
                                id: (WlOutput::interface(), bind_version),
                            },
                            qhandle.make_data::<WlOutput, _>(()),
                        )
                        .expect("Failed to bind output.");

                    println!(
                        "Output discovered: global={}, version={}",
                        name, bind_version
                    );

                    state.outputs.push(Output::new(OutputId(name), output));
                }

                "wp_fractional_scale_manager_v1" => {
                    let manager: WpFractionalScaleManagerV1 = registry
                        .send_constructor(
                            wl_registry::Request::Bind {
                                name,
                                id: (WpFractionalScaleManagerV1::interface(), version.min(1)),
                            },
                            qhandle.make_data::<WpFractionalScaleManagerV1, ()>(()),
                        )
                        .expect("Failed to bind fractional scale manager");

                    state.fractional_scale_manager = Some(manager);

                    println!("Binding wp_fractional_scale_manager_v1 OK");
                }

                "wp_viewporter" => {
                    let viewporter: WpViewporter = registry
                        .send_constructor(
                            wl_registry::Request::Bind {
                                name,
                                id: (WpViewporter::interface(), version.min(1)),
                            },
                            qhandle.make_data::<WpViewporter, ()>(()),
                        )
                        .expect("Failed to bind viewporter");

                    state.viewporter = Some(viewporter);

                    println!("Binding wp_viewporter OK");
                }

                _ => {}
            },

            wl_registry::Event::GlobalRemove { name } => {
                state.remove_output(OutputId(name));
            }

            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, WallpaperId> for AppState {
    fn event(
        state: &mut Self,
        proxy: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        data: &WallpaperId,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        let Some(wallpaper) = state.wallpaper_mut(*data) else {
            return;
        };

        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                println!(
                    "Configure {:?}: {}x{} (serial {})",
                    wallpaper.id, width, height, serial,
                );

                wallpaper.width = width;
                wallpaper.height = height;

                wallpaper.dirty = true;

                if let Some(scale) = wallpaper.pending_output_scale.take()
                    && wallpaper.scale != scale
                {
                    println!(
                        "Applying output scale for {:?}: {} -> {}",
                        wallpaper.id, wallpaper.scale, scale,
                    );

                    wallpaper.scale = scale;
                }

                proxy.ack_configure(serial);
            }
            zwlr_layer_surface_v1::Event::Closed => {
                println!("Layer surface closed: {:?}", wallpaper.id);

                wallpaper.deactivate();
            }
            _ => {}
        }
    }
}

impl Dispatch<WlShm, ()> for AppState {
    fn event(
        _state: &mut Self,
        _proxy: &WlShm,
        event: <WlShm as Proxy>::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        if let wl_shm::Event::Format { format } = event {
            println!("Available format : {:?}", format);
        }
    }
}

impl Dispatch<WlBuffer, WallpaperId> for AppState {
    fn event(
        state: &mut Self,
        proxy: &WlBuffer,
        event: wl_buffer::Event,
        data: &WallpaperId,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        if let wl_buffer::Event::Release = event {
            let Some(wallpaper) = state.wallpaper_mut(*data) else {
                return;
            };

            wallpaper.release_buffer(proxy);
        }
    }
}

impl Dispatch<WlCallback, WallpaperId> for AppState {
    fn event(
        state: &mut Self,
        _proxy: &WlCallback,
        event: <WlCallback as Proxy>::Event,
        data: &WallpaperId,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            let Some(wallpaper) = state.wallpaper_mut(*data) else {
                return;
            };

            if wallpaper.active {
                wallpaper.frame_ready = true;
            }
        }
    }
}

impl Dispatch<WlOutput, ()> for AppState {
    fn event(
        state: &mut Self,
        proxy: &WlOutput,
        event: wl_output::Event,
        _data: &(),
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        let output = state
            .outputs
            .iter_mut()
            .find(|output| &output.proxy == proxy);

        let Some(output) = output else {
            return;
        };

        match event {
            wl_output::Event::Name { name } => {
                output.name = Some(name);
            }

            wl_output::Event::Description { description } => {
                output.description = Some(description);
            }

            wl_output::Event::Scale { factor } => {
                let scale = factor.max(1);

                if output.scale != scale {
                    output.scale = scale;

                    let output_id = output.id;

                    state.update_output_scale(output_id, scale);
                }
            }

            wl_output::Event::Mode {
                flags,
                width,
                height,
                refresh,
            } => {
                if let WEnum::Value(flags) = flags
                    && flags.contains(wl_output::Mode::Current)
                {
                    output.width = width;
                    output.height = height;
                    output.refresh = refresh;
                }
            }

            wl_output::Event::Geometry {
                x, y, transform, ..
            } => {
                output.x = x;
                output.y = y;

                if let WEnum::Value(transform) = transform {
                    output.transform = transform;
                }
            }

            wl_output::Event::Done => {
                output.ready = true;

                let (width, height) = output.oriented_size();

                println!(
                    "Output ready: {} (global={}) | {}x{} @ {:.3} Hz",
                    output.name.as_deref().unwrap_or("Unknown"),
                    output.id.0,
                    width,
                    height,
                    output.refresh_hz(),
                );
            }

            _ => {}
        }
    }
}

impl Dispatch<WlSurface, WallpaperId> for AppState {
    fn event(
        state: &mut Self,
        _proxy: &WlSurface,
        event: wl_surface::Event,
        data: &WallpaperId,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        let Some(wallpaper) = state.wallpaper_mut(*data) else {
            return;
        };

        if !wallpaper.active {
            return;
        }

        if wallpaper.uses_fractional_scaling() {
            return;
        }

        if let wl_surface::Event::PreferredBufferScale { factor } = event {
            let scale = factor.max(1);

            wallpaper.pending_output_scale = None;
            wallpaper.dirty = true;

            if wallpaper.scale != scale {
                println!(
                    "Scale changed for {:?}: {} -> {}",
                    wallpaper.id, wallpaper.scale, scale,
                );

                wallpaper.scale = scale;
            } else {
                println!(
                    "Preferred scale confirmed for {:?}: {}",
                    wallpaper.id, scale,
                );
            }
        }
    }
}

impl Dispatch<WpFractionalScaleV1, WallpaperId> for AppState {
    fn event(
        state: &mut Self,
        _proxy: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        data: &WallpaperId,
        _conn: &Connection,
        _qhandle: &QueueHandle<Self>,
    ) {
        let Some(wallpaper) = state.wallpaper_mut(*data) else {
            return;
        };

        if !wallpaper.active {
            return;
        }

        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            if scale == 0 {
                return;
            }

            if wallpaper.preferred_scale_120 != Some(scale) {
                println!(
                    "Fractional scale for {:?}: {} ({:.3}x)",
                    wallpaper.id,
                    scale,
                    f64::from(scale) / 120.0,
                );

                wallpaper.preferred_scale_120 = Some(scale);
                wallpaper.dirty = true;
            }
        }
    }
}
