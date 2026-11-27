use ffmpeg_next::{ffi, format::Pixel, frame::Video};

use crate::AppResult;

#[derive(Debug)]
pub(crate) struct CudaPlane {
    pub(crate) device_ptr: u64,
    pub(crate) pitch: usize,
    pub(crate) row_bytes: usize,
    pub(crate) height: usize,
}

pub(crate) struct CudaFrameInfo<'a> {
    pub(crate) width: u32,
    pub(crate) height: u32,

    pub(crate) y: CudaPlane,
    pub(crate) uv: CudaPlane,

    _frame: &'a Video,
}

impl<'a> CudaFrameInfo<'a> {
    pub(crate) fn inspect(frame: &'a Video) -> AppResult<Self> {
        if frame.format() != Pixel::CUDA {
            return Err(format!("Expected CUDA frame, got {:?}", frame.format(),).into());
        }

        let width = frame.width();
        let height = frame.height();

        if width == 0 || height == 0 {
            return Err("Invalid CUDA frame dimensions".into());
        }

        let raw = unsafe { &*frame.as_ptr() };

        if raw.hw_frames_ctx.is_null() {
            return Err("CUDA frame has no hardware frames context".into());
        }

        let frames_ref = unsafe { &*raw.hw_frames_ctx };

        if frames_ref.data.is_null() {
            return Err("Hardware frames context has no data".into());
        }

        let frames_ctx = unsafe { &*frames_ref.data.cast::<ffi::AVHWFramesContext>() };

        if frames_ctx.sw_format != ffi::AVPixelFormat::AV_PIX_FMT_NV12 {
            return Err(format!(
                "Unsupported CUDA software format: {:?}",
                frames_ctx.sw_format,
            )
            .into());
        }

        if frames_ctx.device_ctx.is_null() {
            return Err("Missing hardware device context".into());
        }

        let device_ctx = unsafe { &*frames_ctx.device_ctx };

        if device_ctx.type_ != ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_CUDA {
            return Err("Hardware device is not CUDA".into());
        }

        let y = Self::inspect_plane(raw, 0, width as usize, height as usize)?;

        let uv = Self::inspect_plane(
            raw,
            1,
            width.div_ceil(2) as usize * 2,
            height.div_ceil(2) as usize,
        )?;

        Ok(Self {
            width,
            height,
            y,
            uv,
            _frame: frame,
        })
    }

    fn inspect_plane(
        frame: &ffi::AVFrame,
        index: usize,
        row_bytes: usize,
        height: usize,
    ) -> AppResult<CudaPlane> {
        let pointer = frame.data[index];

        if pointer.is_null() {
            return Err(format!("CUDA plane {index} has a null pointer").into());
        }

        let pitch = usize::try_from(frame.linesize[index])?;

        if pitch < row_bytes {
            return Err(format!(
                "Invalid pitch for CUDA plane {index}: \
                 {pitch} < {row_bytes}"
            )
            .into());
        }

        Ok(CudaPlane {
            device_ptr: pointer as usize as u64,
            pitch,
            row_bytes,
            height,
        })
    }

    pub(crate) fn print(&self) {
        println!("CUDA frame: {}x{}", self.width, self.height,);

        println!("Underlying format: NV12");

        Self::print_plane("Y", &self.y);
        Self::print_plane("UV", &self.uv);
    }

    fn print_plane(name: &str, plane: &CudaPlane) {
        println!("Plane {name}:");

        println!("  Device pointer: 0x{:016x}", plane.device_ptr,);

        println!("  Pitch: {} bytes", plane.pitch,);

        println!("  Visible row: {} bytes", plane.row_bytes,);

        println!("  Height: {}", plane.height,);

        println!(
            "  Visible data: {:.2} MiB",
            plane.row_bytes as f64 * plane.height as f64 / 1048576.0,
        );
    }
}

pub(crate) fn test_cuda_frame(path: &std::path::Path) -> AppResult<()> {
    use crate::video::{
        decoder::VideoDecoder,
        hwaccel::{FrameTransfer, HwDecode},
    };

    println!("Testing CUDA frames: {}", path.display(),);

    let mut decoder = VideoDecoder::open_with_hwdec(path, HwDecode::Cuda)?;

    decoder.set_frame_transfer(FrameTransfer::KeepHardware);

    const FRAME_COUNT: usize = 5;

    for index in 0..FRAME_COUNT {
        let decoded = decoder.next_frame()?.ok_or("Unexpected end of video")?;

        println!();
        println!("Frame {index}:");

        println!("Timestamp: {:.6}s", decoded.timestamp,);

        println!("Pixel format: {:?}", decoded.image.format(),);

        let info = CudaFrameInfo::inspect(&decoded.image)?;

        info.print();
    }

    println!();
    println!("CUDA frame test successful");

    Ok(())
}
