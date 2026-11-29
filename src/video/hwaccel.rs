use std::ptr;

use clap::ValueEnum;

use ffmpeg_next as ffmpeg;

use ffmpeg::{codec, ffi, format::Pixel, frame::Video};
use serde::{Deserialize, Serialize};

use crate::AppResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HwDecode {
    None,
    Auto,
    Cuda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum FrameTransfer {
    #[default]
    Download,
    KeepHardware,
}

pub(crate) fn configure_cuda(context: &mut codec::context::Context) -> AppResult<()> {
    let mut device = ptr::null_mut();

    // SAFETY:
    // device is a valid output pointer.
    // FFmpeg initializes the hardware device reference.
    let result = unsafe {
        ffi::av_hwdevice_ctx_create(
            &mut device,
            ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_CUDA,
            ptr::null(),
            ptr::null_mut(),
            0,
        )
    };

    if result < 0 {
        return Err(ffmpeg::Error::from(result).into());
    }

    // SAFETY:
    // The codec context is valid and has not been opened.
    // Ownership of the device reference is transferred
    // to the codec context.
    unsafe {
        let context = context.as_mut_ptr();

        ffi::av_buffer_unref(&mut (*context).hw_device_ctx);

        (*context).hw_device_ctx = device;
        (*context).get_format = Some(select_cuda_format);
    }

    println!("CUDA hardware device initialized");

    Ok(())
}

unsafe extern "C" fn select_cuda_format(
    _context: *mut ffi::AVCodecContext,
    formats: *const ffi::AVPixelFormat,
) -> ffi::AVPixelFormat {
    if formats.is_null() {
        return ffi::AVPixelFormat::AV_PIX_FMT_NONE;
    }

    let mut current = formats;

    // SAFETY:
    // FFmpeg provides a valid array terminated
    // by AV_PIX_FMT_NONE.
    unsafe {
        while *current != ffi::AVPixelFormat::AV_PIX_FMT_NONE {
            if *current == ffi::AVPixelFormat::AV_PIX_FMT_CUDA {
                return *current;
            }

            current = current.add(1);
        }
    }

    ffi::AVPixelFormat::AV_PIX_FMT_NONE
}

pub(crate) fn download_frame(source: Video) -> AppResult<Video> {
    if source.format() != Pixel::CUDA {
        return Ok(source);
    }

    let mut target = Video::empty();

    // SAFETY:
    // Both AVFrame pointers are valid.
    // FFmpeg allocates the destination software buffers.
    unsafe {
        let result = ffi::av_hwframe_transfer_data(target.as_mut_ptr(), source.as_ptr(), 0);

        if result < 0 {
            return Err(ffmpeg::Error::from(result).into());
        }

        let result = ffi::av_frame_copy_props(target.as_mut_ptr(), source.as_ptr());

        if result < 0 {
            return Err(ffmpeg::Error::from(result).into());
        }
    }

    Ok(target)
}

pub(crate) fn prepare_frame(
    frame: ffmpeg_next::frame::Video,
    transfer: FrameTransfer,
) -> crate::AppResult<ffmpeg_next::frame::Video> {
    match transfer {
        FrameTransfer::Download => download_frame(frame),

        FrameTransfer::KeepHardware => Ok(frame),
    }
}
