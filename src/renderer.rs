use std::time::Instant;

use wayland_client::QueueHandle;

use crate::state::AppState;
use crate::wallpaper::WallpaperId;

pub(crate) fn render_frame(state: &mut AppState, qhandle: &QueueHandle<AppState>, id: WallpaperId) {
    if !state.running {
        return;
    }

    let frame_interval = state.frame_interval();
    let now = Instant::now();

    let Some(source) = state.source_for_wallpaper(id) else {
        return;
    };

    let time = source.elapsed(now) as f32;

    let Some(wallpaper) = state.wallpaper_mut(id) else {
        return;
    };

    if !wallpaper.can_render() {
        return;
    }

    let now = Instant::now();

    if let Some(deadline) = wallpaper.next_frame
        && now < deadline
    {
        return;
    }

    let index = wallpaper.buffers.iter().position(|buffer| !buffer.busy);

    let Some(index) = index else {
        return;
    };

    let needs_initialization =
        wallpaper.buffers[index].renderer_generation != Some(wallpaper.renderer_generation);

    if needs_initialization {
        wallpaper.initialize_buffer(index);

        wallpaper.buffers[index].renderer_generation = Some(wallpaper.renderer_generation);
    }

    wallpaper.advance_frame(now, frame_interval);

    // Render into the available buffer.
    let render_start = Instant::now();

    wallpaper.render_buffer(index, time);

    let render_time = render_start.elapsed();

    let surface = wallpaper.surface.as_ref().expect("Surface unavailable");

    let buffer = &mut wallpaper.buffers[index];

    // Configure integer or fractional scaling.
    if let Some(viewport) = wallpaper.viewport.as_ref() {
        surface.set_buffer_scale(1);

        viewport.set_destination(wallpaper.width as i32, wallpaper.height as i32);
    } else {
        surface.set_buffer_scale(wallpaper.scale);
    }

    // Attach the rendered buffer.
    surface.attach(Some(&buffer.buffer), 0, 0);

    surface.damage_buffer(
        0,
        0,
        wallpaper.buffer_width as i32,
        wallpaper.buffer_height as i32,
    );

    // Prevent reuse until the compositor releases it.
    buffer.busy = true;
    wallpaper.frame_ready = false;

    // Request the next frame callback.
    surface.frame(qhandle, wallpaper.id);

    // Submit the buffer to the compositor.
    surface.commit();

    wallpaper.dirty = false;

    // Record rendering statistics.
    if wallpaper.renderer.is_animated() {
        wallpaper
            .stats
            .record_frame(render_time, wallpaper.buffer_size, wallpaper.id);
    } else {
        println!("Static wallpaper presented: {:?}", wallpaper.id,);
    }
}

pub(crate) fn render_all(state: &mut AppState, qhandle: &QueueHandle<AppState>) {
    for index in 0..state.wallpapers.len() {
        let id = state.wallpapers[index].id;

        render_frame(state, qhandle, id);
    }
}
