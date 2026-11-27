use std::ptr;

use crate::{
    AppResult,
    gpu::{
        egl::EglContext,
        texture::{Texture2D, TextureFormat},
    },
};

use super::{context::PrimaryContext, driver::CudaDriver, ffi::*};

/// # Safety
///
/// A compatible CUDA context must remain current.
///
/// The OpenGL context and texture must remain valid.
///
/// The callback must not retain the CUDA array
/// or leave unfinished accesses to it.
pub(super) unsafe fn with_mapped_texture<F>(
    driver: &CudaDriver,
    texture: &Texture2D<'_>,
    operation: F,
) -> AppResult<()>
where
    F: FnOnce(CuArray) -> AppResult<()>,
{
    let texture_id = texture.raw_id();

    println!("Registering OpenGL texture: {texture_id}");

    let mut resource: CuGraphicsResource = ptr::null_mut();

    let result = unsafe {
        (driver.cu_graphics_gl_register_image)(
            &mut resource,
            texture_id,
            glow::TEXTURE_2D,
            CU_GRAPHICS_REGISTER_FLAGS_NONE,
        )
    };

    driver.check(result)?;

    println!("CUDA graphics resource registered: {resource:p}");

    let operation_result = map_resource(driver, resource, operation);

    let result = unsafe { (driver.cu_graphics_unregister_resource)(resource) };

    let unregister_result = driver.check(result);

    match &unregister_result {
        Ok(()) => {
            println!("CUDA graphics resource unregistered");
        }

        Err(error) => {
            eprintln!("CUDA unregister failed: {error}");
        }
    }

    operation_result?;
    unregister_result?;

    Ok(())
}

fn map_resource<F>(
    driver: &CudaDriver,
    mut resource: CuGraphicsResource,
    operation: F,
) -> AppResult<()>
where
    F: FnOnce(CuArray) -> AppResult<()>,
{
    let stream: CuStream = ptr::null_mut();

    let result = unsafe { (driver.cu_graphics_map_resources)(1, &mut resource, stream) };

    driver.check(result)?;

    println!("CUDA graphics resource mapped");

    let mut array: CuArray = ptr::null_mut();

    let result =
        unsafe { (driver.cu_graphics_sub_resource_get_mapped_array)(&mut array, resource, 0, 0) };

    let operation_result = driver.check(result).and_then(|()| {
        if array.is_null() {
            return Err("CUDA returned a null array".into());
        }

        println!("Mapped CUDA array: {array:p}");

        operation(array)
    });

    // Toujours tenter l'unmapping,
    // même si l'opération a échoué.
    let result = unsafe { (driver.cu_graphics_unmap_resources)(1, &mut resource, stream) };

    let unmap_result = driver.check(result);

    match &unmap_result {
        Ok(()) => {
            println!("CUDA graphics resource unmapped");
        }

        Err(error) => {
            eprintln!("CUDA unmap failed: {error}");
        }
    }

    operation_result?;
    unmap_result?;

    Ok(())
}

pub(crate) fn test_cuda_interop(egl: &EglContext) -> AppResult<()> {
    egl.make_pbuffer_current()?;

    let driver = CudaDriver::new()?;

    println!("CUDA device: {}", driver.device_name(0)?,);

    let context = PrimaryContext::new(&driver, 0)?;

    let _current = context.push()?;

    println!();
    println!("Testing R8 texture");

    {
        let texture = Texture2D::new(&egl.gl, 64, 64, TextureFormat::R8)?;

        unsafe {
            with_mapped_texture(&driver, &texture, |_| Ok(()))?;
        }
    }

    println!();
    println!("Testing RG8 texture");

    {
        let texture = Texture2D::new(&egl.gl, 32, 32, TextureFormat::Rg8)?;

        unsafe {
            with_mapped_texture(&driver, &texture, |_| Ok(()))?;
        }
    }

    println!();
    println!("CUDA/OpenGL interoperability test successful");

    Ok(())
}
