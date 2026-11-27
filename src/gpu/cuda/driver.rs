use std::{
    ffi::{CStr, c_char, c_int},
    ptr,
};

use libloading::Library;

use crate::AppResult;

use super::ffi::*;

pub(crate) struct CudaDriver {
    pub(super) cu_device_primary_ctx_retain: CuDevicePrimaryCtxRetain,

    pub(super) cu_device_primary_ctx_release: CuDevicePrimaryCtxRelease,

    pub(super) cu_ctx_push_current: CuCtxPushCurrent,

    pub(super) cu_ctx_pop_current: CuCtxPopCurrent,

    pub(super) cu_graphics_gl_register_image: CuGraphicsGLRegisterImage,

    pub(super) cu_graphics_map_resources: CuGraphicsMapResources,

    pub(super) cu_graphics_sub_resource_get_mapped_array: CuGraphicsSubResourceGetMappedArray,

    pub(super) cu_graphics_unmap_resources: CuGraphicsUnmapResources,

    pub(super) cu_graphics_unregister_resource: CuGraphicsUnregisterResource,
    cu_init: CuInit,
    cu_driver_get_version: CuDriverGetVersion,
    cu_device_get_count: CuDeviceGetCount,
    cu_device_get: CuDeviceGet,
    cu_device_get_name: CuDeviceGetName,
    cu_get_error_name: CuGetErrorName,
    cu_get_error_string: CuGetErrorString,
    cu_pointer_get_attribute: CuPointerGetAttribute,
    cu_ctx_get_current: CuCtxGetCurrent,
    cu_ctx_synchronize: CuCtxSynchronize,
    cu_memcpy_2d: CuMemcpy2D,

    _library: Library,
}

impl CudaDriver {
    pub(crate) fn new() -> AppResult<Self> {
        let library = unsafe { Library::new("libcuda.so.1")? };

        let driver = unsafe {
            Self {
                cu_init: *library.get::<CuInit>(b"cuInit\0")?,

                cu_driver_get_version: *library
                    .get::<CuDriverGetVersion>(b"cuDriverGetVersion\0")?,

                cu_device_get_count: *library.get::<CuDeviceGetCount>(b"cuDeviceGetCount\0")?,

                cu_device_get: *library.get::<CuDeviceGet>(b"cuDeviceGet\0")?,

                cu_device_get_name: *library.get::<CuDeviceGetName>(b"cuDeviceGetName\0")?,

                cu_get_error_name: *library.get::<CuGetErrorName>(b"cuGetErrorName\0")?,

                cu_get_error_string: *library.get::<CuGetErrorString>(b"cuGetErrorString\0")?,

                cu_device_primary_ctx_retain: *library
                    .get::<CuDevicePrimaryCtxRetain>(b"cuDevicePrimaryCtxRetain\0")?,

                cu_device_primary_ctx_release: *library
                    .get::<CuDevicePrimaryCtxRelease>(b"cuDevicePrimaryCtxRelease_v2\0")?,

                cu_ctx_push_current: *library.get::<CuCtxPushCurrent>(b"cuCtxPushCurrent_v2\0")?,

                cu_ctx_pop_current: *library.get::<CuCtxPopCurrent>(b"cuCtxPopCurrent_v2\0")?,

                cu_graphics_gl_register_image: *library
                    .get::<CuGraphicsGLRegisterImage>(b"cuGraphicsGLRegisterImage\0")?,

                cu_graphics_map_resources: *library
                    .get::<CuGraphicsMapResources>(b"cuGraphicsMapResources\0")?,

                cu_graphics_sub_resource_get_mapped_array: *library
                    .get::<CuGraphicsSubResourceGetMappedArray>(
                    b"cuGraphicsSubResourceGetMappedArray\0",
                )?,

                cu_graphics_unmap_resources: *library
                    .get::<CuGraphicsUnmapResources>(b"cuGraphicsUnmapResources\0")?,

                cu_graphics_unregister_resource: *library
                    .get::<CuGraphicsUnregisterResource>(b"cuGraphicsUnregisterResource\0")?,

                cu_pointer_get_attribute: *library
                    .get::<CuPointerGetAttribute>(b"cuPointerGetAttribute\0")?,

                cu_ctx_get_current: *library.get::<CuCtxGetCurrent>(b"cuCtxGetCurrent\0")?,

                cu_ctx_synchronize: *library.get::<CuCtxSynchronize>(b"cuCtxSynchronize\0")?,

                cu_memcpy_2d: *library.get::<CuMemcpy2D>(b"cuMemcpy2D_v2\0")?,

                _library: library,
            }
        };

        let result = unsafe { (driver.cu_init)(0) };

        driver.check(result)?;

        println!("CUDA Driver API initialized");

        Ok(driver)
    }

    pub(super) fn check(&self, result: CuResult) -> AppResult<()> {
        if result == CUDA_SUCCESS {
            return Ok(());
        }

        let mut name: *const c_char = ptr::null();
        let mut description: *const c_char = ptr::null();

        let name_result = unsafe { (self.cu_get_error_name)(result, &mut name) };

        let description_result = unsafe { (self.cu_get_error_string)(result, &mut description) };

        let name = if name_result == CUDA_SUCCESS && !name.is_null() {
            unsafe { CStr::from_ptr(name) }
                .to_string_lossy()
                .into_owned()
        } else {
            "UNKNOWN_CUDA_ERROR".to_owned()
        };

        let description = if description_result == CUDA_SUCCESS && !description.is_null() {
            unsafe { CStr::from_ptr(description) }
                .to_string_lossy()
                .into_owned()
        } else {
            "Unknown CUDA error".to_owned()
        };

        Err(format!("CUDA error {result}: {name} ({description})").into())
    }

    pub(crate) fn driver_version(&self) -> AppResult<i32> {
        let mut version: c_int = 0;

        let result = unsafe { (self.cu_driver_get_version)(&mut version) };

        self.check(result)?;

        Ok(version)
    }

    pub(crate) fn device_count(&self) -> AppResult<i32> {
        let mut count: c_int = 0;

        let result = unsafe { (self.cu_device_get_count)(&mut count) };

        self.check(result)?;

        Ok(count)
    }

    pub(crate) fn device_name(&self, ordinal: i32) -> AppResult<String> {
        let mut device: CuDevice = 0;

        let result = unsafe { (self.cu_device_get)(&mut device, ordinal) };

        self.check(result)?;

        let mut name = [0 as c_char; 256];

        let result =
            unsafe { (self.cu_device_get_name)(name.as_mut_ptr(), name.len() as c_int, device) };

        self.check(result)?;

        name[255] = 0;

        let name = unsafe { CStr::from_ptr(name.as_ptr()) };

        Ok(name.to_string_lossy().into_owned())
    }

    pub(super) fn device(&self, ordinal: i32) -> AppResult<CuDevice> {
        let mut device: CuDevice = 0;

        let result = unsafe { (self.cu_device_get)(&mut device, ordinal) };

        self.check(result)?;

        Ok(device)
    }

    pub(super) fn pointer_context(&self, pointer: CuDevicePtr) -> AppResult<CuContext> {
        let mut context: CuContext = ptr::null_mut();

        let result = unsafe {
            (self.cu_pointer_get_attribute)(
                (&mut context as *mut CuContext).cast(),
                CU_POINTER_ATTRIBUTE_CONTEXT,
                pointer,
            )
        };

        self.check(result)?;

        if context.is_null() {
            return Err("CUDA pointer has no associated context".into());
        }

        Ok(context)
    }

    pub(super) fn current_context(&self) -> AppResult<CuContext> {
        let mut context: CuContext = ptr::null_mut();

        let result = unsafe { (self.cu_ctx_get_current)(&mut context) };

        self.check(result)?;

        Ok(context)
    }

    pub(super) fn synchronize(&self) -> AppResult<()> {
        let result = unsafe { (self.cu_ctx_synchronize)() };

        self.check(result)
    }

    pub(super) unsafe fn memcpy_2d(&self, copy: &CudaMemcpy2D) -> AppResult<()> {
        let result = unsafe { (self.cu_memcpy_2d)(copy) };

        self.check(result)
    }
}

pub(crate) fn test_cuda() -> AppResult<()> {
    let driver = CudaDriver::new()?;

    let version = driver.driver_version()?;

    let major = version / 1000;
    let minor = (version % 1000) / 10;

    println!("CUDA Driver API version: {major}.{minor}");
    println!("Raw CUDA version: {version}");

    let count = driver.device_count()?;

    println!("CUDA devices detected: {count}");

    for ordinal in 0..count {
        let name = driver.device_name(ordinal)?;

        println!("CUDA device {ordinal}: {name}");
    }

    if count == 0 {
        return Err("No CUDA device available".into());
    }

    println!("CUDA Driver API test successful");

    Ok(())
}
