use glow::HasContext;

use crate::AppResult;

use super::{egl::EglContext, shader::create_program};

use image::RgbaImage;

const VERTEX_SOURCE: &str = include_str!("shaders/fullscreen.vert");

const FRAGMENT_SOURCE: &str = include_str!("shaders/gradient.frag");

pub(crate) struct GpuGradientRenderer<'a> {
    gl: &'a glow::Context,

    program: glow::Program,
    vao: glow::VertexArray,

    time_location: glow::UniformLocation,
}

impl<'a> GpuGradientRenderer<'a> {
    pub(crate) fn new(egl: &'a EglContext) -> AppResult<Self> {
        let gl = &egl.gl;

        let program = create_program(gl, VERTEX_SOURCE, FRAGMENT_SOURCE)?;

        unsafe {
            let Some(time_location) = gl.get_uniform_location(program, "u_time") else {
                gl.delete_program(program);

                return Err("Uniform u_time not found".into());
            };

            let vao = match gl.create_vertex_array() {
                Ok(vao) => vao,

                Err(error) => {
                    gl.delete_program(program);

                    return Err(error.into());
                }
            };

            println!("Gradient shader compiled");
            println!("Gradient program linked");

            Ok(Self {
                gl,
                program,
                vao,
                time_location,
            })
        }
    }

    pub(crate) fn render(&self, width: i32, height: i32, time: f32) {
        let gl = self.gl;

        unsafe {
            gl.viewport(0, 0, width, height);

            gl.use_program(Some(self.program));

            gl.bind_vertex_array(Some(self.vao));

            gl.uniform_1_f32(Some(&self.time_location), time);

            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            gl.bind_vertex_array(None);
            gl.use_program(None);
        }
    }
}

impl Drop for GpuGradientRenderer<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
        }

        println!("GPU gradient renderer destroyed");
    }
}

pub(crate) fn test_gradient(egl: &EglContext) -> AppResult<()> {
    const WIDTH: usize = 64;
    const HEIGHT: usize = 64;

    let renderer = GpuGradientRenderer::new(egl)?;

    renderer.render(WIDTH as i32, HEIGHT as i32, 0.0);

    let mut pixels = vec![0u8; WIDTH * HEIGHT * 4];

    unsafe {
        egl.gl.read_pixels(
            0,
            0,
            WIDTH as i32,
            HEIGHT as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut pixels)),
        );

        let error = egl.gl.get_error();

        if error != glow::NO_ERROR {
            return Err(format!("OpenGL error: 0x{error:04x}").into());
        }
    }

    let mut image = RgbaImage::from_raw(WIDTH as u32, HEIGHT as u32, pixels)
        .ok_or("Invalid GPU image dimensions")?;

    image::imageops::flip_vertical_in_place(&mut image);

    println!("Top-left pixel: {:?}", image.get_pixel(0, 0).0,);

    println!(
        "Bottom-right pixel: {:?}",
        image.get_pixel(WIDTH as u32 - 1, HEIGHT as u32 - 1,).0,
    );

    image.save("gpu-gradient.png")?;

    println!("GPU gradient saved to gpu-gradient.png");

    Ok(())
}
