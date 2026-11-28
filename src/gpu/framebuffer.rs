use glow::HasContext;

use crate::{
    AppResult,
    gpu::texture::{Texture2D, TextureFormat},
};

pub(crate) struct Framebuffer<'a> {
    gl: &'a glow::Context,

    framebuffer: glow::Framebuffer,

    color: Texture2D<'a>,
}

impl<'a> Framebuffer<'a> {
    pub(crate) fn new(gl: &'a glow::Context, width: u32, height: u32) -> AppResult<Self> {
        let color = Texture2D::new(gl, width, height, TextureFormat::Rgba8)?;

        unsafe {
            let framebuffer = gl.create_framebuffer()?;

            let previous = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);

            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, Some(framebuffer));

            gl.framebuffer_texture_2d(
                glow::DRAW_FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(color.id()),
                0,
            );

            let status = gl.check_framebuffer_status(glow::DRAW_FRAMEBUFFER);

            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, previous);

            if status != glow::FRAMEBUFFER_COMPLETE {
                gl.delete_framebuffer(framebuffer);

                return Err(format!("Incomplete framebuffer: 0x{status:04x}").into());
            }

            println!("GPU framebuffer allocated: {}x{}", width, height,);

            Ok(Self {
                gl,
                framebuffer,
                color,
            })
        }
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        self.color.size()
    }

    pub(crate) fn color(&self) -> &Texture2D<'a> {
        &self.color
    }

    pub(crate) fn bind(&self) {
        let (width, height) = self.size();

        unsafe {
            self.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(self.framebuffer));

            self.gl.viewport(0, 0, width as i32, height as i32);
        }
    }

    pub(crate) fn bind_default(gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }
}

impl Drop for Framebuffer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_framebuffer(self.framebuffer);
        }

        let (width, height) = self.size();

        println!("GPU framebuffer destroyed: {}x{}", width, height,);
    }
}
