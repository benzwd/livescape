use std::ptr;

use crate::{
    AppResult,
    gpu::{
        egl::EglContext,
        texture::{Texture2D, TextureFormat},
    },
};

use super::{context::PrimaryContext, driver::CudaDriver, ffi::*};

fn test_texture(driver: &CudaDriver, texture: &Texture2D<'_>) -> AppResult<()> {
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

    let test_result = test_mapping(driver, resource);

    // Toujours tenter le désenregistrement,
    // même si le test de mapping échoue.
    let result = unsafe { (driver.cu_graphics_unregister_resource)(resource) };

    let unregister_result = driver.check(result);

    if unregister_result.is_ok() {
        println!("CUDA graphics resource unregistered");
    } else if let Err(error) = &unregister_result {
        eprintln!("CUDA unregister failed: {error}");
    }

    test_result?;
    unregister_result?;

    Ok(())
}

fn test_mapping(driver: &CudaDriver, mut resource: CuGraphicsResource) -> AppResult<()> {
    let stream: CuStream = ptr::null_mut();

    let result = unsafe { (driver.cu_graphics_map_resources)(1, &mut resource, stream) };

    driver.check(result)?;

    println!("CUDA graphics resource mapped");

    let mut array: CuArray = ptr::null_mut();

    let result =
        unsafe { (driver.cu_graphics_sub_resource_get_mapped_array)(&mut array, resource, 0, 0) };

    let array_result = driver.check(result).and_then(|()| {
        if array.is_null() {
            Err("CUDA returned a null array".into())
        } else {
            println!("Mapped CUDA array: {array:p}");

            Ok(())
        }
    });

    // Toujours tenter l'unmapping,
    // même si la récupération du CUarray échoue.
    let result = unsafe { (driver.cu_graphics_unmap_resources)(1, &mut resource, stream) };

    let unmap_result = driver.check(result);

    if unmap_result.is_ok() {
        println!("CUDA graphics resource unmapped");
    } else if let Err(error) = &unmap_result {
        eprintln!("CUDA unmap failed: {error}");
    }

    array_result?;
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

        test_texture(&driver, &texture)?;
    }

    println!();
    println!("Testing RG8 texture");

    {
        let texture = Texture2D::new(&egl.gl, 32, 32, TextureFormat::Rg8)?;

        test_texture(&driver, &texture)?;
    }

    println!();
    println!("CUDA/OpenGL interoperability test successful");

    Ok(())
}
