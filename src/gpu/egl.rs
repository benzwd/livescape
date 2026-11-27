use std::ffi::c_void;

use glow::HasContext;

use khronos_egl as egl;

use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Proxy};

use super::window::EglWindow;
use crate::AppResult;

type EglApi = egl::DynamicInstance<egl::EGL1_5>;

pub(crate) struct EglContext {
    egl: EglApi,

    display: egl::Display,
    context: egl::Context,
    surface: egl::Surface,
    config: egl::Config,

    pub(crate) gl: glow::Context,

    // Keep the Wayland connection alive.
    _connection: Connection,
}

impl EglContext {
    pub(crate) fn new(connection: &Connection) -> AppResult<Self> {
        Self::new_with_size(connection, 64, 64)
    }

    pub(crate) fn new_with_size(
        connection: &Connection,
        width: i32,
        height: i32,
    ) -> AppResult<Self> {
        if width <= 0 || height <= 0 {
            return Err("Invalid Pbuffer dimensions".into());
        }
        let egl = unsafe { EglApi::load_required()? };

        let wl_display = connection.display().id().as_ptr();

        if wl_display.is_null() {
            return Err("Native Wayland display unavailable".into());
        }

        let display = unsafe { egl.get_display(wl_display.cast::<c_void>()) }
            .ok_or("Failed to obtain EGL display")?;

        let (major, minor) = egl.initialize(display)?;

        println!("EGL initialized: {}.{}", major, minor,);

        egl.bind_api(egl::OPENGL_ES_API)?;

        let config_attributes = [
            egl::SURFACE_TYPE,
            egl::PBUFFER_BIT | egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES3_BIT,
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::NONE,
        ];

        let config = egl
            .choose_first_config(display, &config_attributes)?
            .ok_or("No compatible EGL config")?;

        let context_attributes = [egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE];

        let context = egl.create_context(display, config, None, &context_attributes)?;

        let surface_attributes = [egl::WIDTH, width, egl::HEIGHT, height, egl::NONE];

        let surface = egl.create_pbuffer_surface(display, config, &surface_attributes)?;

        egl.make_current(display, Some(surface), Some(surface), Some(context))?;

        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                egl.get_proc_address(name)
                    .map(|address| address as *const c_void)
                    .unwrap_or(std::ptr::null())
            })
        };

        unsafe {
            println!("OpenGL vendor: {}", gl.get_parameter_string(glow::VENDOR),);

            println!(
                "OpenGL renderer: {}",
                gl.get_parameter_string(glow::RENDERER),
            );

            println!("OpenGL version: {}", gl.get_parameter_string(glow::VERSION),);

            println!(
                "GLSL version: {}",
                gl.get_parameter_string(glow::SHADING_LANGUAGE_VERSION),
            );

            println!(
                "Maximum texture size: {}",
                gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE),
            );
        }

        Ok(Self {
            egl,
            display,
            config,
            context,
            surface,
            gl,
            _connection: connection.clone(),
        })
    }

    pub(crate) fn create_window(
        &self,
        surface: &WlSurface,
        width: u32,
        height: u32,
    ) -> AppResult<EglWindow> {
        let native = EglWindow::create_native(surface, width, height)?;

        let attributes = [egl::NONE];

        let egl_surface = unsafe {
            self.egl.create_window_surface(
                self.display,
                self.config,
                native.ptr().cast_mut().cast::<c_void>(),
                Some(&attributes),
            )?
        };

        println!("EGL window created: {}x{}", width, height,);

        Ok(EglWindow::new(egl_surface, native, width, height))
    }

    pub(crate) fn make_window_current(&self, window: &EglWindow) -> AppResult<()> {
        self.egl.make_current(
            self.display,
            Some(window.surface),
            Some(window.surface),
            Some(self.context),
        )?;

        Ok(())
    }

    pub(crate) fn swap_buffers(&self, window: &EglWindow) -> AppResult<()> {
        self.egl.swap_buffers(self.display, window.surface)?;

        Ok(())
    }

    pub(crate) fn set_swap_interval(&self, interval: i32) -> AppResult<()> {
        self.egl.swap_interval(self.display, interval)?;

        Ok(())
    }

    pub(crate) fn destroy_window(&self, window: EglWindow) -> AppResult<()> {
        self.make_pbuffer_current()?;

        self.egl.destroy_surface(self.display, window.surface)?;

        drop(window);

        println!("EGL window destroyed");

        Ok(())
    }

    pub(crate) fn make_pbuffer_current(&self) -> AppResult<()> {
        self.egl.make_current(
            self.display,
            Some(self.surface),
            Some(self.surface),
            Some(self.context),
        )?;

        Ok(())
    }

    pub(crate) fn test_render(&self) -> AppResult<()> {
        let gl = &self.gl;

        let mut pixel = [0u8; 4];

        unsafe {
            gl.viewport(0, 0, 64, 64);

            gl.clear_color(1.0, 0.0, 0.0, 1.0);

            gl.clear(glow::COLOR_BUFFER_BIT);

            gl.read_pixels(
                32,
                32,
                1,
                1,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixel)),
            );

            let error = gl.get_error();

            if error != glow::NO_ERROR {
                return Err(format!("OpenGL error: 0x{error:04x}").into());
            }
        }

        println!("GPU pixel readback: {:?}", pixel);

        if pixel != [255, 0, 0, 255] {
            return Err("Unexpected GPU rendering result".into());
        }

        println!("GPU rendering test successful");

        Ok(())
    }
}

impl Drop for EglContext {
    fn drop(&mut self) {
        if let Err(error) = self.egl.make_current(self.display, None, None, None) {
            eprintln!("Failed to release EGL context: {error}");
        }

        if let Err(error) = self.egl.destroy_surface(self.display, self.surface) {
            eprintln!("Failed to destroy EGL surface: {error}");
        }

        if let Err(error) = self.egl.destroy_context(self.display, self.context) {
            eprintln!("Failed to destroy EGL context: {error}");
        }

        if let Err(error) = self.egl.terminate(self.display) {
            eprintln!("Failed to terminate EGL: {error}");
        }

        println!("EGL context destroyed");
    }
}
