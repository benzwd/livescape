use glow::HasContext;

use crate::{
    AppResult,
    gpu::{egl::EglContext, shader::create_program, texture::Texture2D},
};

const VERTEX_SOURCE: &str = include_str!("shaders/fullscreen.vert");

const FRAGMENT_SOURCE: &str = include_str!("shaders/crossfade.frag");

struct CrossfadeUniforms {
    old_texture: glow::UniformLocation,

    new_texture: glow::UniformLocation,

    progress: glow::UniformLocation,
}

pub(crate) struct CrossfadeRenderer<'a> {
    gl: &'a glow::Context,

    program: glow::Program,

    vao: glow::VertexArray,

    uniforms: CrossfadeUniforms,
}

impl<'a> CrossfadeRenderer<'a> {
    pub(crate) fn new(egl: &'a EglContext) -> AppResult<Self> {
        let gl = &egl.gl;

        let program = create_program(gl, VERTEX_SOURCE, FRAGMENT_SOURCE)?;

        let uniforms = match Self::load_uniforms(gl, program) {
            Ok(uniforms) => uniforms,

            Err(error) => {
                unsafe {
                    gl.delete_program(program);
                }

                return Err(error);
            }
        };

        let vao = match unsafe { gl.create_vertex_array() } {
            Ok(vao) => vao,

            Err(error) => {
                unsafe {
                    gl.delete_program(program);
                }

                return Err(error.into());
            }
        };

        println!("GPU crossfade renderer initialized");

        Ok(Self {
            gl,
            program,
            vao,
            uniforms,
        })
    }

    fn load_uniforms(gl: &glow::Context, program: glow::Program) -> AppResult<CrossfadeUniforms> {
        unsafe {
            Ok(CrossfadeUniforms {
                old_texture: gl
                    .get_uniform_location(program, "u_old_texture")
                    .ok_or("Missing u_old_texture uniform")?,

                new_texture: gl
                    .get_uniform_location(program, "u_new_texture")
                    .ok_or("Missing u_new_texture uniform")?,

                progress: gl
                    .get_uniform_location(program, "u_progress")
                    .ok_or("Missing u_progress uniform")?,
            })
        }
    }

    pub(crate) fn render(
        &self,
        old_texture: &Texture2D<'_>,
        new_texture: &Texture2D<'_>,
        width: i32,
        height: i32,
        progress: f32,
    ) -> AppResult<()> {
        if width <= 0 || height <= 0 {
            return Err("Invalid crossfade dimensions".into());
        }

        if !progress.is_finite() {
            return Err("Invalid crossfade progress".into());
        }

        let progress = progress.clamp(0.0, 1.0);

        unsafe {
            self.gl.viewport(0, 0, width, height);

            self.gl.use_program(Some(self.program));

            self.gl.bind_vertex_array(Some(self.vao));

            // Bind source textures.

            old_texture.bind(0);

            new_texture.bind(1);

            // Configure sampler uniforms.

            self.gl.uniform_1_i32(Some(&self.uniforms.old_texture), 0);

            self.gl.uniform_1_i32(Some(&self.uniforms.new_texture), 1);

            // Configure transition progress.

            self.gl
                .uniform_1_f32(Some(&self.uniforms.progress), progress);

            // Draw fullscreen triangle.

            self.gl.draw_arrays(glow::TRIANGLES, 0, 3);

            // Unbind textures.

            self.gl.active_texture(glow::TEXTURE1);

            self.gl.bind_texture(glow::TEXTURE_2D, None);

            self.gl.active_texture(glow::TEXTURE0);

            self.gl.bind_texture(glow::TEXTURE_2D, None);

            self.gl.bind_vertex_array(None);

            self.gl.use_program(None);
        }

        Ok(())
    }
}

impl Drop for CrossfadeRenderer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_vertex_array(self.vao);

            self.gl.delete_program(self.program);
        }

        println!("GPU crossfade renderer destroyed");
    }
}
