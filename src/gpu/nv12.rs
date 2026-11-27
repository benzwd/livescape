use ffmpeg_next::{format::Pixel, frame::Video};

use crate::AppResult;

use super::texture::{Texture2D, TextureFormat};

use std::path::Path;

use glow::HasContext;
use image::RgbaImage;

use crate::video::{decoder::VideoDecoder, hwaccel::HwDecode};

use super::{egl::EglContext, shader::create_program};

pub(crate) struct Nv12Textures<'a> {
    y: Texture2D<'a>,
    uv: Texture2D<'a>,
}

impl<'a> Nv12Textures<'a> {
    pub(crate) fn new(gl: &'a glow::Context, width: u32, height: u32) -> AppResult<Self> {
        let y = Texture2D::new(gl, width, height, TextureFormat::R8)?;

        let uv = Texture2D::new(
            gl,
            width.div_ceil(2),
            height.div_ceil(2),
            TextureFormat::Rg8,
        )?;

        Ok(Self { y, uv })
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        self.y.size()
    }

    pub(crate) fn upload(&self, frame: &Video) -> AppResult<()> {
        if frame.format() != Pixel::NV12 {
            return Err(format!("Expected NV12, received {:?}", frame.format(),).into());
        }

        if self.size() != (frame.width(), frame.height()) {
            return Err("NV12 frame dimensions mismatch".into());
        }

        self.y.upload(frame.data(0), frame.stride(0))?;

        self.uv.upload(frame.data(1), frame.stride(1))?;

        Ok(())
    }

    pub(crate) fn bind(&self) {
        self.y.bind(0);
        self.uv.bind(1);
    }

    pub(crate) fn y_texture(&self) -> &Texture2D<'a> {
        &self.y
    }

    pub(crate) fn uv_texture(&self) -> &Texture2D<'a> {
        &self.uv
    }
}

const VERTEX_SOURCE: &str = include_str!("shaders/fullscreen.vert");

const FRAGMENT_SOURCE: &str = include_str!("shaders/nv12_debug.frag");

pub(crate) fn test_nv12(egl: &EglContext, path: &Path) -> AppResult<()> {
    const WIDTH: i32 = 960;
    const HEIGHT: i32 = 180;

    let mut decoder = VideoDecoder::open_with_hwdec(path, HwDecode::Cuda)?;

    let decoded = decoder.next_frame()?.ok_or("No video frame available")?;

    let frame = &decoded.image;

    println!(
        "NV12 diagnostic frame: {}x{} {:?}",
        frame.width(),
        frame.height(),
        frame.format(),
    );

    if frame.format() != Pixel::NV12 {
        return Err("Diagnostic requires an NV12 frame".into());
    }

    println!("Y stride: {} bytes", frame.stride(0),);

    println!("UV stride: {} bytes", frame.stride(1),);

    let gl = &egl.gl;

    let textures = Nv12Textures::new(gl, frame.width(), frame.height())?;

    textures.upload(frame)?;

    println!("NV12 textures uploaded");

    let program = create_program(gl, VERTEX_SOURCE, FRAGMENT_SOURCE)?;

    let vao = unsafe {
        match gl.create_vertex_array() {
            Ok(vao) => vao,

            Err(error) => {
                gl.delete_program(program);

                return Err(error.into());
            }
        }
    };

    let result = (|| -> AppResult<()> {
        let mut pixels = vec![0u8; WIDTH as usize * HEIGHT as usize * 4];

        unsafe {
            let y_location = gl
                .get_uniform_location(program, "u_y")
                .ok_or("Uniform u_y not found")?;

            let uv_location = gl
                .get_uniform_location(program, "u_uv")
                .ok_or("Uniform u_uv not found")?;

            gl.viewport(0, 0, WIDTH, HEIGHT);

            gl.use_program(Some(program));

            gl.bind_vertex_array(Some(vao));

            textures.bind();

            gl.uniform_1_i32(Some(&y_location), 0);

            gl.uniform_1_i32(Some(&uv_location), 1);

            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            gl.read_pixels(
                0,
                0,
                WIDTH,
                HEIGHT,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );

            let error = gl.get_error();

            if error != glow::NO_ERROR {
                return Err(format!("NV12 rendering failed: 0x{error:04x}").into());
            }
        }

        let mut image = RgbaImage::from_raw(WIDTH as u32, HEIGHT as u32, pixels)
            .ok_or("Invalid NV12 diagnostic image")?;

        image::imageops::flip_vertical_in_place(&mut image);

        image.save("gpu-nv12.png")?;

        println!("NV12 diagnostic saved to gpu-nv12.png");

        Ok(())
    })();

    unsafe {
        gl.bind_vertex_array(None);
        gl.use_program(None);

        gl.active_texture(glow::TEXTURE1);
        gl.bind_texture(glow::TEXTURE_2D, None);

        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, None);

        gl.delete_vertex_array(vao);
        gl.delete_program(program);
    }

    result
}
