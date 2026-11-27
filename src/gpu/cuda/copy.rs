use std::ptr;

use crate::AppResult;

use super::{driver::CudaDriver, ffi::*, frame::CudaPlane};

/// # Safety
///
/// The source plane must remain valid until
/// the CUDA copy has completed.
///
/// The destination must be a mapped CUDA array
/// with sufficient capacity.
///
/// Both resources must be accessible from
/// the current CUDA context.
pub(super) unsafe fn copy_plane_to_array(
    driver: &CudaDriver,
    plane: &CudaPlane,
    array: CuArray,
) -> AppResult<()> {
    if plane.device_ptr == 0 {
        return Err("Invalid CUDA source pointer".into());
    }

    if array.is_null() {
        return Err("Invalid CUDA destination array".into());
    }

    if plane.row_bytes == 0 || plane.height == 0 {
        return Err("Invalid CUDA copy dimensions".into());
    }

    if plane.pitch < plane.row_bytes {
        return Err("CUDA pitch is smaller than row width".into());
    }

    let copy = CudaMemcpy2D {
        // Source: CUDA device memory
        src_x_in_bytes: 0,
        src_y: 0,
        src_memory_type: CU_MEMORYTYPE_DEVICE,
        src_host: ptr::null(),
        src_device: plane.device_ptr,
        src_array: ptr::null_mut(),
        src_pitch: plane.pitch,

        // Destination: mapped OpenGL texture
        dst_x_in_bytes: 0,
        dst_y: 0,
        dst_memory_type: CU_MEMORYTYPE_ARRAY,
        dst_host: ptr::null_mut(),
        dst_device: 0,
        dst_array: array,
        dst_pitch: 0,

        // Copy dimensions
        width_in_bytes: plane.row_bytes,
        height: plane.height,
    };

    println!(
        "CUDA copy: {} bytes x {} rows, pitch {}",
        copy.width_in_bytes, copy.height, copy.src_pitch,
    );

    unsafe {
        driver.memcpy_2d(&copy)?;
    }

    driver.synchronize()?;

    println!("CUDA plane copied successfully");

    Ok(())
}
