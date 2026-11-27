use khronos_egl as egl;

use wayland_client::{Proxy, protocol::wl_surface::WlSurface};

use wayland_egl::WlEglSurface;

use crate::AppResult;

pub(crate) struct EglWindow {
    pub(crate) surface: egl::Surface,

    native: WlEglSurface,

    width: u32,
    height: u32,
}

impl EglWindow {
    pub(crate) fn create_native(
        surface: &WlSurface,
        width: u32,
        height: u32,
    ) -> AppResult<WlEglSurface> {
        let width = i32::try_from(width)?;
        let height = i32::try_from(height)?;

        if width <= 0 || height <= 0 {
            return Err("Invalid EGL window dimensions".into());
        }

        let native = WlEglSurface::new(surface.id(), width, height)?;

        Ok(native)
    }

    pub(crate) fn new(
        surface: egl::Surface,
        native: WlEglSurface,
        width: u32,
        height: u32,
    ) -> Self {
        Self {
            surface,
            native,
            width,
            height,
        }
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) -> AppResult<()> {
        if self.size() == (width, height) {
            return Ok(());
        }

        let w = i32::try_from(width)?;
        let h = i32::try_from(height)?;

        if w <= 0 || h <= 0 {
            return Err("Invalid EGL resize dimensions".into());
        }

        self.native.resize(w, h, 0, 0);

        self.width = width;
        self.height = height;

        println!("EGL window resized: {}x{}", width, height,);

        Ok(())
    }
}
