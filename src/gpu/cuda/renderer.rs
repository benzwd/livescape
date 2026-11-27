use ffmpeg_next::{
    format::Pixel,
    util::color::{Range, Space},
};

use crate::{
    AppResult,
    gpu::{egl::EglContext, video::GpuVideoRenderer},
    renderers::scale::ScaleMode,
    video::player::VideoPlayer,
};

use super::{driver::CudaDriver, resources::RegisteredResources};

pub(crate) struct CudaVideoRenderer<'a> {
    driver: &'a CudaDriver,

    egl: &'a EglContext,

    resources: Option<RegisteredResources<'a>>,

    renderer: GpuVideoRenderer<'a>,

    cached_generation: Option<u64>,

    full_range: bool,

    bt601: bool,
}

impl<'a> CudaVideoRenderer<'a> {
    pub(crate) fn new(
        egl: &'a EglContext,
        driver: &'a CudaDriver,
        mode: ScaleMode,
    ) -> AppResult<Self> {
        let renderer = GpuVideoRenderer::new(egl, mode)?;

        println!("Direct CUDA video renderer initialized");

        Ok(Self {
            driver,
            egl,
            resources: None,
            renderer,
            cached_generation: None,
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

        if frame.format() != Pixel::CUDA {
            return Err(format!(
                "Direct GPU transfer requires CUDA frames, got {:?}",
                frame.format(),
            )
            .into());
        }

        let width = frame.width();
        let height = frame.height();

        let full_range = frame.color_range() == Range::JPEG;

        let bt601 = match frame.color_space() {
            Space::BT709 => false,

            Space::BT470BG | Space::SMPTE170M => true,

            Space::Unspecified => height <= 576,

            other => {
                return Err(format!("Unsupported video color space: {other:?}").into());
            }
        };

        let needs_resources = self
            .resources
            .as_ref()
            .is_none_or(|resources| resources.size() != (width, height));

        if needs_resources {
            // Destroy the previous resources before
            // registering a new pair of textures.
            self.resources = None;

            self.cached_generation = None;

            let resources = RegisteredResources::new(self.driver, &self.egl.gl, frame.as_ref())?;

            self.resources = Some(resources);

            println!(
                "Direct CUDA video textures initialized: \
                 {width}x{height}"
            );
        }

        let resources = self
            .resources
            .as_mut()
            .ok_or("Missing CUDA video resources")?;

        resources.upload(frame.as_ref())?;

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

        self.cached_generation = Some(generation);

        Ok(true)
    }

    pub(crate) fn render(&self, width: i32, height: i32) -> AppResult<()> {
        let resources = self
            .resources
            .as_ref()
            .ok_or("No CUDA video textures available")?;

        self.renderer.render_textures(
            resources.textures()?,
            width,
            height,
            self.full_range,
            self.bt601,
        )
    }
}

impl Drop for CudaVideoRenderer<'_> {
    fn drop(&mut self) {
        // Unregister CUDA resources and destroy their
        // textures before destroying the GLSL renderer.
        self.resources = None;

        println!("Direct CUDA video renderer destroyed");
    }
}
