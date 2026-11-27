use std::ffi::c_void;

use glow::HasContext;

use khronos_egl as egl;

use wayland_client::{Connection, Proxy};

use crate::AppResult;

type EglApi = egl::DynamicInstance<egl::EGL1_5>;

pub(crate) struct EglContext {
    egl: EglApi,

    display: egl::Display,
    context: egl::Context,
    surface: egl::Surface,

    pub(crate) gl: glow::Context,

    // Keep the Wayland connection alive.
    _connection: Connection,
}

impl EglContext {
    pub(crate) fn new(connection: &Connection) -> AppResult<Self> {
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
            egl::PBUFFER_BIT,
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

        let surface_attributes = [egl::WIDTH, 64, egl::HEIGHT, 64, egl::NONE];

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
            context,
            surface,
            gl,
            _connection: connection.clone(),
        })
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
