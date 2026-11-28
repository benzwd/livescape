use glow::HasContext;

use crate::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TextureFormat {
    R8,
    Rg8,
    Rgba8,
}

impl TextureFormat {
    fn internal_format(self) -> u32 {
        match self {
            Self::R8 => glow::R8,
            Self::Rg8 => glow::RG8,
            Self::Rgba8 => glow::RGBA8,
        }
    }

    fn external_format(self) -> u32 {
        match self {
            Self::R8 => glow::RED,
            Self::Rg8 => glow::RG,
            Self::Rgba8 => glow::RGBA,
        }
    }

    fn bytes_per_pixel(self) -> usize {
        match self {
            Self::R8 => 1,
            Self::Rg8 => 2,
            Self::Rgba8 => 4,
        }
    }
}

pub(crate) struct Texture2D<'a> {
    gl: &'a glow::Context,

    texture: glow::Texture,

    width: u32,
    height: u32,

    format: TextureFormat,
}

impl<'a> Texture2D<'a> {
    pub(crate) fn id(&self) -> glow::Texture {
        self.texture
    }

    pub(crate) fn new(
        gl: &'a glow::Context,
        width: u32,
        height: u32,
        format: TextureFormat,
    ) -> AppResult<Self> {
        if width == 0 || height == 0 {
            return Err("Invalid texture dimensions".into());
        }

        let w = i32::try_from(width)?;
        let h = i32::try_from(height)?;

        unsafe {
            let texture = gl.create_texture()?;

            gl.bind_texture(glow::TEXTURE_2D, Some(texture));

            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );

            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );

            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );

            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );

            gl.tex_storage_2d(glow::TEXTURE_2D, 1, format.internal_format(), w, h);

            gl.bind_texture(glow::TEXTURE_2D, None);

            let error = gl.get_error();

            if error != glow::NO_ERROR {
                gl.delete_texture(texture);

                return Err(format!("Texture allocation failed: 0x{error:04x}").into());
            }

            println!("GPU texture allocated: {}x{} {:?}", width, height, format,);

            Ok(Self {
                gl,
                texture,
                width,
                height,
                format,
            })
        }
    }

    pub(crate) fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub(crate) fn bind(&self, unit: u32) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0 + unit);

            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
        }
    }

    pub(crate) fn upload(&self, pixels: &[u8], stride: usize) -> AppResult<()> {
        let bpp = self.format.bytes_per_pixel();

        let row_bytes = self.width as usize * bpp;

        if stride < row_bytes || !stride.is_multiple_of(bpp) {
            return Err("Invalid texture stride".into());
        }

        let required = stride
            .checked_mul(self.height as usize - 1)
            .and_then(|size| size.checked_add(row_bytes))
            .ok_or("Texture size overflow")?;

        if pixels.len() < required {
            return Err("Texture source buffer too small".into());
        }

        let row_length = i32::try_from(stride / bpp)?;

        let gl = self.gl;

        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));

            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);

            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, row_length);

            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                self.width as i32,
                self.height as i32,
                self.format.external_format(),
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(pixels)),
            );

            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);

            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);

            gl.bind_texture(glow::TEXTURE_2D, None);

            let error = gl.get_error();

            if error != glow::NO_ERROR {
                return Err(format!("Texture upload failed: 0x{error:04x}").into());
            }
        }

        Ok(())
    }

    pub(crate) fn raw_id(&self) -> u32 {
        self.texture.0.get()
    }
}

impl Drop for Texture2D<'_> {
    fn drop(&mut self) {
        unsafe {
            self.gl.delete_texture(self.texture);
        }

        println!(
            "GPU texture destroyed: {}x{} {:?}",
            self.width, self.height, self.format,
        );
    }
}
