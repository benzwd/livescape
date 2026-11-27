use std::ptr::NonNull;

use ffmpeg_next::{ffi, format::Pixel, frame::Video};

use crate::AppResult;

pub(crate) struct HardwareDeviceRef {
    reference: NonNull<ffi::AVBufferRef>,
}

impl HardwareDeviceRef {
    pub(crate) fn from_cuda_frame(frame: &Video) -> AppResult<Self> {
        if frame.format() != Pixel::CUDA {
            return Err("Expected a CUDA hardware frame".into());
        }

        unsafe {
            let raw_frame = &*frame.as_ptr();

            let frames_ref = raw_frame
                .hw_frames_ctx
                .as_ref()
                .ok_or("Missing hardware frames context")?;

            let frames_context = frames_ref
                .data
                .cast::<ffi::AVHWFramesContext>()
                .as_ref()
                .ok_or("Invalid hardware frames context")?;

            let device_ref = frames_context.device_ref;

            if device_ref.is_null() {
                return Err("Missing hardware device reference".into());
            }

            let device_context = frames_context
                .device_ctx
                .as_ref()
                .ok_or("Missing hardware device context")?;

            if device_context.type_ != ffi::AVHWDeviceType::AV_HWDEVICE_TYPE_CUDA {
                return Err("Expected a CUDA hardware device".into());
            }

            let reference = ffi::av_buffer_ref(device_ref);

            let reference = NonNull::new(reference).ok_or("Failed to retain hardware device")?;

            println!("FFmpeg hardware device retained");

            Ok(Self { reference })
        }
    }
}

impl Drop for HardwareDeviceRef {
    fn drop(&mut self) {
        let mut reference = self.reference.as_ptr();

        unsafe {
            ffi::av_buffer_unref(&mut reference);
        }

        println!("FFmpeg hardware device released");
    }
}
