use std::ffi::{c_char, c_int, c_uint};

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

use std::ffi::c_void;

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
