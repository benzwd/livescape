use wayland_client::protocol::wl_shm::WlShm;

use std::fs::File;
use std::os::fd::AsFd;

use memmap2::MmapMut;
use rustix::fs::{MemfdFlags, memfd_create};

use wayland_client::{
    QueueHandle,
    protocol::{wl_buffer::WlBuffer, wl_shm},
};

use crate::AppResult;
use crate::renderer::init_gradient;
use crate::state::AppState;
use crate::stats::RenderStats;
use crate::wallpaper::WallpaperSurface;

pub(crate) struct RenderBuffer {
    pub(crate) buffer: WlBuffer,
    pub(crate) offset: usize,
    pub(crate) busy: bool,
}

pub(crate) fn init_buffers(
    shm: &WlShm,
    wallpaper: &mut WallpaperSurface,
    qhandle: &QueueHandle<AppState>,
) -> AppResult<()> {
    let width = wallpaper.width as usize;
    let height = wallpaper.height as usize;

    let stride = width * 4;
    let buffer_size = stride * height;
    let pool_size = buffer_size * 2;

    let fd = memfd_create("rustwall-buffer", MemfdFlags::CLOEXEC)?;

    let file = File::from(fd);

    file.set_len(pool_size as u64)?;

    let mmap = unsafe { MmapMut::map_mut(&file)? };

    let pool = shm.create_pool(file.as_fd(), pool_size as i32, qhandle, ());

    for i in 0..2 {
        let offset = i * buffer_size;

        let buffer = pool.create_buffer(
            offset as i32,
            width as i32,
            height as i32,
            stride as i32,
            wl_shm::Format::Xrgb8888,
            qhandle,
            wallpaper.id,
        );

        wallpaper.buffers.push(RenderBuffer {
            buffer,
            offset,
            busy: false,
        });
    }

    pool.destroy();

    wallpaper.mmap = Some(mmap);
    wallpaper.stride = stride;
    wallpaper.buffer_size = buffer_size;

    println!("Buffers initialized for {:?}", wallpaper.id,);

    println!("Stride: {} bytes", stride);
    println!("Buffer size: {} bytes", buffer_size);
    println!("Pool size: {} bytes", pool_size);

    Ok(())
}

pub(crate) fn init_pending_buffers(
    state: &mut AppState,
    qhandle: &QueueHandle<AppState>,
) -> AppResult<()> {
    let shm = state.shm.as_ref().expect("Shm unavailable");

    for wallpaper in &mut state.wallpapers {
        if !wallpaper.needs_buffers() {
            continue;
        }

        init_buffers(shm, wallpaper, qhandle)?;

        init_gradient(wallpaper, 0);
        init_gradient(wallpaper, 1);

        wallpaper.stats = RenderStats::new();
        wallpaper.frame_ready = true;

        println!("Wallpaper ready: {:?}", wallpaper.id);
    }

    Ok(())
}
