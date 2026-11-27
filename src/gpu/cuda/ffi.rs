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
