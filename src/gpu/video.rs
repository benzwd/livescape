use ffmpeg_next::{
    format::Pixel,
    util::color::{Range, Space},
};

use glow::HasContext;

use crate::{AppResult, renderers::scale::ScaleMode, video::player::VideoPlayer};

use super::{egl::EglContext, nv12::Nv12Textures, shader::create_program};

const VERTEX_SOURCE: &str = include_str!("shaders/fullscreen.vert");

const FRAGMENT_SOURCE: &str = include_str!("shaders/video.frag");

struct VideoUniforms {
    y: glow::UniformLocation,
    uv: glow::UniformLocation,

    source_size: glow::UniformLocation,
    target_size: glow::UniformLocation,

    scale_mode: glow::UniformLocation,
    full_range: glow::UniformLocation,
    bt601: glow::UniformLocation,
}

impl VideoUniforms {
    fn new(gl: &glow::Context, program: glow::Program) -> AppResult<Self> {
        let location = |name: &str| {
            unsafe { gl.get_uniform_location(program, name) }
                .ok_or_else(|| format!("Uniform {name} not found"))
        };

        Ok(Self {
            y: location("u_y")?,
            uv: location("u_uv")?,

            source_size: location("u_source_size")?,

            target_size: location("u_target_size")?,

            scale_mode: location("u_scale_mode")?,

            full_range: location("u_full_range")?,

            bt601: location("u_bt601")?,
        })
    }
}

pub(crate) struct GpuVideoRenderer<'a> {
    gl: &'a glow::Context,

    program: glow::Program,
    vao: glow::VertexArray,

    uniforms: VideoUniforms,

    textures: Option<Nv12Textures<'a>>,

    cached_generation: Option<u64>,

    mode: ScaleMode,

    full_range: bool,
    bt601: bool,
}

impl<'a> GpuVideoRenderer<'a> {
    pub(crate) fn new(egl: &'a EglContext, mode: ScaleMode) -> AppResult<Self> {
        let gl = &egl.gl;

        let program = create_program(gl, VERTEX_SOURCE, FRAGMENT_SOURCE)?;

        let uniforms = match VideoUniforms::new(gl, program) {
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

        println!("GPU video shader compiled");
        println!("GPU video program linked");

        Ok(Self {
            gl,
            program,
            vao,
            uniforms,
            textures: None,
            cached_generation: None,
            mode,
            full_range: false,
            bt601: false,
        })
    }

    pub(crate) fn update(&mut self, player: &VideoPlayer) -> AppResult<bool> {
        let generation = player.generation();

        if self.cached_generation == Some(generation) {
            return Ok(false);
        }

        let frame = player.current_frame();

        if frame.format() != Pixel::NV12 {
            return Err(
                format!("GPU renderer requires NV12, received {:?}", frame.format(),).into(),
            );
        }

        let size = (frame.width(), frame.height());

        let needs_textures = self
            .textures
            .as_ref()
            .is_none_or(|textures| textures.size() != size);

        if needs_textures {
            self.textures = Some(Nv12Textures::new(self.gl, size.0, size.1)?);

            println!("GPU video textures initialized: {}x{}", size.0, size.1,);
        }

        let full_range = frame.color_range() == Range::JPEG;

        let bt601 = match frame.color_space() {
            Space::BT709 => false,

            Space::BT470BG | Space::SMPTE170M => true,

            Space::Unspecified => frame.height() <= 576,

            space => {
                return Err(format!("Unsupported video color space: {space:?}").into());
            }
        };

        if self.cached_generation.is_none() || self.full_range != full_range || self.bt601 != bt601
        {
            println!("Video color range: {:?}", frame.color_range(),);

            println!("Video color space: {:?}", frame.color_space(),);

            println!(
                "GPU conversion: {} / {} range",
                if bt601 { "BT.601" } else { "BT.709" },
                if full_range { "full" } else { "limited" },
            );
        }

        self.full_range = full_range;
        self.bt601 = bt601;

        let textures = self.textures.as_ref().expect("Video textures unavailable");

        textures.upload(frame.as_ref())?;

        self.cached_generation = Some(generation);

        Ok(true)
    }

    pub(crate) fn render(&self, width: i32, height: i32) -> AppResult<()> {
        let textures = self.textures.as_ref().ok_or("No NV12 textures available")?;

        self.render_textures(textures, width, height, self.full_range, self.bt601)
    }

    pub(crate) fn render_textures(
        &self,
        textures: &Nv12Textures<'_>,
        width: i32,
        height: i32,
        full_range: bool,
        bt601: bool,
    ) -> AppResult<()> {
        if width <= 0 || height <= 0 {
            return Err("Invalid rendering dimensions".into());
        }

        let (source_width, source_height) = textures.size();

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

            textures.bind();

            self.gl.uniform_1_i32(Some(&self.uniforms.y), 0);

            self.gl.uniform_1_i32(Some(&self.uniforms.uv), 1);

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

            self.gl
                .uniform_1_i32(Some(&self.uniforms.full_range), i32::from(full_range));

            self.gl
                .uniform_1_i32(Some(&self.uniforms.bt601), i32::from(bt601));

            self.gl.draw_arrays(glow::TRIANGLES, 0, 3);

            self.gl.bind_vertex_array(None);
            self.gl.use_program(None);
        }

        Ok(())
    }

    pub(crate) fn set_external_textures(
        &mut self,
        textures: Nv12Textures<'a>,
        full_range: bool,
        bt601: bool,
    ) {
        self.textures = Some(textures);
        self.full_range = full_range;
        self.bt601 = bt601;
        self.cached_generation = None;
    }
}

impl Drop for GpuVideoRenderer<'_> {
    fn drop(&mut self) {
        self.textures = None;

        unsafe {
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
        }

        println!("GPU video renderer destroyed");
    }
}
