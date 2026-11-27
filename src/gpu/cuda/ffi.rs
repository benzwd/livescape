use std::ffi::c_void;
use std::ffi::{c_char, c_int, c_uint};

pub(super) const CU_MEMORYTYPE_DEVICE: c_uint = 2;
pub(super) const CU_MEMORYTYPE_ARRAY: c_uint = 3;

pub(super) type CuResult = c_int;
pub(super) type CuDevice = c_int;

pub(super) const CUDA_SUCCESS: CuResult = 0;

pub(super) type CuInit = unsafe extern "C" fn(flags: c_uint) -> CuResult;

pub(super) type CuDriverGetVersion = unsafe extern "C" fn(driver_version: *mut c_int) -> CuResult;

pub(super) type CuDeviceGetCount = unsafe extern "C" fn(count: *mut c_int) -> CuResult;

pub(super) type CuDeviceGet =
    unsafe extern "C" fn(device: *mut CuDevice, ordinal: c_int) -> CuResult;

pub(super) type CuDeviceGetName =
    unsafe extern "C" fn(name: *mut c_char, len: c_int, device: CuDevice) -> CuResult;

pub(super) type CuGetErrorName =
    unsafe extern "C" fn(error: CuResult, name: *mut *const c_char) -> CuResult;

pub(super) type CuGetErrorString =
    unsafe extern "C" fn(error: CuResult, description: *mut *const c_char) -> CuResult;

pub(super) type CuContext = *mut c_void;
pub(super) type CuStream = *mut c_void;
pub(super) type CuGraphicsResource = *mut c_void;
pub(super) type CuArray = *mut c_void;

pub(super) const CU_GRAPHICS_REGISTER_FLAGS_NONE: c_uint = 0;

pub(super) type CuDevicePrimaryCtxRetain =
    unsafe extern "C" fn(context: *mut CuContext, device: CuDevice) -> CuResult;

pub(super) type CuDevicePrimaryCtxRelease = unsafe extern "C" fn(device: CuDevice) -> CuResult;

pub(super) type CuCtxPushCurrent = unsafe extern "C" fn(context: CuContext) -> CuResult;

pub(super) type CuCtxPopCurrent = unsafe extern "C" fn(context: *mut CuContext) -> CuResult;

pub(super) type CuGraphicsGLRegisterImage = unsafe extern "C" fn(
    resource: *mut CuGraphicsResource,
    image: c_uint,
    target: c_uint,
    flags: c_uint,
) -> CuResult;

pub(super) type CuGraphicsMapResources = unsafe extern "C" fn(
    count: c_uint,
    resources: *mut CuGraphicsResource,
    stream: CuStream,
) -> CuResult;

pub(super) type CuGraphicsSubResourceGetMappedArray = unsafe extern "C" fn(
    array: *mut CuArray,
    resource: CuGraphicsResource,
    array_index: c_uint,
    mip_level: c_uint,
) -> CuResult;

pub(super) type CuGraphicsUnmapResources = unsafe extern "C" fn(
    count: c_uint,
    resources: *mut CuGraphicsResource,
    stream: CuStream,
) -> CuResult;

pub(super) type CuGraphicsUnregisterResource =
    unsafe extern "C" fn(resource: CuGraphicsResource) -> CuResult;

pub(super) type CuDevicePtr = u64;

pub(super) const CU_POINTER_ATTRIBUTE_CONTEXT: c_uint = 1;

pub(super) type CuPointerGetAttribute =
    unsafe extern "C" fn(data: *mut c_void, attribute: c_uint, pointer: CuDevicePtr) -> CuResult;

pub(super) type CuCtxGetCurrent = unsafe extern "C" fn(context: *mut CuContext) -> CuResult;

pub(super) type CuCtxSynchronize = unsafe extern "C" fn() -> CuResult;

#[repr(C)]
pub(super) struct CudaMemcpy2D {
    pub(super) src_x_in_bytes: usize,
    pub(super) src_y: usize,
    pub(super) src_memory_type: c_uint,
    pub(super) src_host: *const c_void,
    pub(super) src_device: CuDevicePtr,
    pub(super) src_array: CuArray,
    pub(super) src_pitch: usize,

    pub(super) dst_x_in_bytes: usize,
    pub(super) dst_y: usize,
    pub(super) dst_memory_type: c_uint,
    pub(super) dst_host: *mut c_void,
    pub(super) dst_device: CuDevicePtr,
    pub(super) dst_array: CuArray,
    pub(super) dst_pitch: usize,

    pub(super) width_in_bytes: usize,
    pub(super) height: usize,
}

pub(super) type CuMemcpy2D = unsafe extern "C" fn(copy: *const CudaMemcpy2D) -> CuResult;

#[cfg(target_pointer_width = "64")]
const _: () = {
    use std::mem::{align_of, offset_of, size_of};

    assert!(size_of::<CudaMemcpy2D>() == 128);
    assert!(align_of::<CudaMemcpy2D>() == 8);

    assert!(offset_of!(CudaMemcpy2D, src_device) == 32);

    assert!(offset_of!(CudaMemcpy2D, src_pitch) == 48);

    assert!(offset_of!(CudaMemcpy2D, dst_array) == 96);

    assert!(offset_of!(CudaMemcpy2D, width_in_bytes) == 112);

    assert!(offset_of!(CudaMemcpy2D, height) == 120);
};
