use glow::HasContext;
use image::DynamicImage;

use crate::{AppResult, renderers::scale::ScaleMode};

use super::{
    egl::EglContext,
    shader::create_program,
    texture::{Texture2D, TextureFormat},
};

const VERTEX_SOURCE: &str = include_str!("shaders/fullscreen.vert");

const FRAGMENT_SOURCE: &str = include_str!("shaders/image.frag");

struct ImageUniforms {
    image: glow::UniformLocation,

    source_size: glow::UniformLocation,
    target_size: glow::UniformLocation,

    scale_mode: glow::UniformLocation,
}

impl ImageUniforms {
    fn new(gl: &glow::Context, program: glow::Program) -> AppResult<Self> {
        let location = |name: &str| {
            unsafe { gl.get_uniform_location(program, name) }
                .ok_or_else(|| format!("Uniform {name} not found"))
        };

        Ok(Self {
            image: location("u_image")?,

            source_size: location("u_source_size")?,
            target_size: location("u_target_size")?,

            scale_mode: location("u_scale_mode")?,
        })
    }
}

pub(crate) struct GpuImageRenderer<'a> {
    gl: &'a glow::Context,

    program: glow::Program,
    vao: glow::VertexArray,

    uniforms: ImageUniforms,

    texture: Texture2D<'a>,

    mode: ScaleMode,
}

impl<'a> GpuImageRenderer<'a> {
    pub(crate) fn new(
        egl: &'a EglContext,
        image: &DynamicImage,
        mode: ScaleMode,
    ) -> AppResult<Self> {
        let gl = &egl.gl;

        let rgba = image.to_rgba8();

        let width = rgba.width();
        let height = rgba.height();

        let texture = Texture2D::new(gl, width, height, TextureFormat::Rgba8)?;

        texture.upload(rgba.as_raw(), width as usize * 4)?;

        let program = create_program(gl, VERTEX_SOURCE, FRAGMENT_SOURCE)?;

        let uniforms = match ImageUniforms::new(gl, program) {
            Ok(uniforms) => uniforms,

            Err(error) => {
                unsafe {
                    gl.delete_program(program);
                }

                return Err(error);
            }
        };

        let vao = unsafe {
            match gl.create_vertex_array() {
                Ok(vao) => vao,

                Err(error) => {
                    gl.delete_program(program);

                    return Err(error.into());
                }
            }
        };

        println!("GPU image shader compiled");
        println!("GPU image program linked");

        println!("GPU image texture uploaded: {}x{}", width, height,);

        Ok(Self {
            gl,

            program,
            vao,

            uniforms,

            texture,

            mode,
        })
    }

    pub(crate) fn render(&self, width: i32, height: i32) -> AppResult<()> {
        if width <= 0 || height <= 0 {
            return Err("Invalid rendering dimensions".into());
        }

        let (source_width, source_height) = self.texture.size();

        let scale_mode = match self.mode {
            ScaleMode::Fill => 0,
            ScaleMode::Fit => 1,
            ScaleMode::Stretch => 2,
            ScaleMode::Center => 3,
        };

        unsafe {
            self.gl.viewport(0, 0, width, height);

            self.gl.use_program(Some(self.program));

            self.gl.bind_vertex_array(Some(self.vao));

            self.texture.bind(0);

            self.gl.uniform_1_i32(Some(&self.uniforms.image), 0);

            self.gl.uniform_2_f32(
                Some(&self.uniforms.source_size),
                source_width as f32,
                source_height as f32,
            );

            self.gl.uniform_2_f32(
                Some(&self.uniforms.target_size),
                width as f32,
                height as f32,
            );

            self.gl
                .uniform_1_i32(Some(&self.uniforms.scale_mode), scale_mode);

            self.gl.draw_arrays(glow::TRIANGLES, 0, 3);

            self.gl.bind_vertex_array(None);
            self.gl.use_program(None);
        }

        Ok(())
    }
}

impl Drop for GpuImageRenderer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
        }

        println!("GPU image renderer destroyed");
    }
}
