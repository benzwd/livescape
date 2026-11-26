use std::time::Instant;

use wayland_client::QueueHandle;

use crate::state::AppState;
use crate::wallpaper::{WallpaperId, WallpaperSurface};

pub(crate) fn init_gradient(wallpaper: &mut WallpaperSurface, index: usize) {
    let width = wallpaper.buffer_width as usize;
    let height = wallpaper.buffer_height as usize;
    let stride = wallpaper.stride;

    let buffer = &wallpaper.buffers[index];

    assert!(!buffer.busy, "Buffer is busy");

    let buffer_offset = buffer.offset;

    let mmap = wallpaper.mmap.as_mut().expect("Memory unavailable.");

    for y in 0..height {
        for x in 0..width {
            let offset = buffer_offset + y * stride + x * 4;

            let r = (x * 255 / (width - 1).max(1)) as u8;
            let g = (y * 255 / (height - 1).max(1)) as u8;
            let b = 0u8;

            let bytes = [b, g, r, 0];

            mmap[offset..offset + 4].copy_from_slice(&bytes);
        }
    }
}

fn render_gradient(wallpaper: &mut WallpaperSurface, index: usize, time: f32) {
    let b = ((time.sin() + 1.0) * 127.5) as u8;

    let buffer = &wallpaper.buffers[index];

    assert!(!buffer.busy, "Buffer is busy");

    let start = buffer.offset;
    let end = start + wallpaper.buffer_size;

    let mmap = wallpaper.mmap.as_mut().expect("Memory unavailable");

    let pixels = &mut mmap[start..end];

    let (chunks, _) = pixels.as_chunks_mut::<4>();

    for pixel in chunks {
        pixel[0] = b;
    }
}

pub(crate) fn render_frame(state: &mut AppState, qhandle: &QueueHandle<AppState>, id: WallpaperId) {
    if !state.running {
        return;
    }

    let frame_interval = state.frame_interval();
    let time = state.start_time.elapsed().as_secs_f32();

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

    wallpaper.advance_frame(now, frame_interval);

    let render_start = Instant::now();

    render_gradient(wallpaper, index, time);

    let render_time = render_start.elapsed();

    let surface = wallpaper.surface.as_ref().expect("Surface unavailable");

    let buffer = &mut wallpaper.buffers[index];

    if let Some(viewport) = wallpaper.viewport.as_ref() {
        surface.set_buffer_scale(1);

        viewport.set_destination(wallpaper.width as i32, wallpaper.height as i32);
    } else {
        surface.set_buffer_scale(wallpaper.scale);
    }

    surface.attach(Some(&buffer.buffer), 0, 0);

    surface.damage_buffer(
        0,
        0,
        wallpaper.buffer_width as i32,
        wallpaper.buffer_height as i32,
    );

    buffer.busy = true;
    wallpaper.frame_ready = false;

    surface.frame(qhandle, wallpaper.id);
    surface.commit();

    wallpaper
        .stats
        .record_frame(render_time, wallpaper.buffer_size / 4, wallpaper.id);
}

pub(crate) fn render_all(state: &mut AppState, qhandle: &QueueHandle<AppState>) {
    for index in 0..state.wallpapers.len() {
        let id = state.wallpapers[index].id;

        render_frame(state, qhandle, id);
    }
}
