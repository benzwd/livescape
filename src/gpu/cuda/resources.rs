use std::{mem::ManuallyDrop, ptr};

use ffmpeg_next::frame::Video;

use crate::{AppResult, gpu::nv12::Nv12Textures};

use super::{
    context::{RetainedContext, push_raw_context},
    copy::copy_plane_to_array,
    driver::CudaDriver,
    ffi::*,
    frame::CudaFrameInfo,
};

pub(super) struct RegisteredResources<'a> {
    driver: &'a CudaDriver,
    context: RetainedContext<'a>,

    textures: ManuallyDrop<Nv12Textures<'a>>,

    resources: [CuGraphicsResource; 2],

    mapped: bool,
    poisoned: bool,
}

pub(super) struct MappedResources<'r, 'a> {
    owner: &'r mut RegisteredResources<'a>,
    finished: bool,
}

impl<'a> RegisteredResources<'a> {
    pub(super) fn new(
        driver: &'a CudaDriver,
        gl: &'a glow::Context,
        frame: &Video,
    ) -> AppResult<Self> {
        let info = CudaFrameInfo::inspect(frame)?;

        let context = RetainedContext::from_frame(driver, frame)?;

        let textures = Nv12Textures::new(gl, info.width, info.height)?;

        let mut owner = Self {
            driver,
            context,
            textures: ManuallyDrop::new(textures),
            resources: [ptr::null_mut(); 2],
            mapped: false,
            poisoned: false,
        };

        owner.register()?;

        Ok(owner)
    }

    fn register(&mut self) -> AppResult<()> {
        let _current = self.context.push()?;

        let texture_ids = [
            self.textures.y_texture().raw_id(),
            self.textures.uv_texture().raw_id(),
        ];

        for (index, texture_id) in texture_ids.into_iter().enumerate() {
            let result = unsafe {
                (self.driver.cu_graphics_gl_register_image)(
                    &mut self.resources[index],
                    texture_id,
                    glow::TEXTURE_2D,
                    CU_GRAPHICS_REGISTER_FLAGS_NONE,
                )
            };

            self.driver.check(result)?;

            if self.resources[index].is_null() {
                return Err("CUDA returned a null graphics resource".into());
            }

            println!(
                "Persistent CUDA resource registered: \
                 texture {}, resource {:p}",
                texture_id, self.resources[index],
            );
        }

        Ok(())
    }

    pub(super) fn size(&self) -> (u32, u32) {
        self.textures.size()
    }

    pub(super) fn textures(&self) -> AppResult<&Nv12Textures<'a>> {
        if self.mapped || self.poisoned {
            return Err("CUDA textures are not available for rendering".into());
        }

        Ok(&self.textures)
    }
}

impl<'a> RegisteredResources<'a> {
    fn map(&mut self) -> AppResult<MappedResources<'_, 'a>> {
        if self.poisoned {
            return Err("CUDA resources are poisoned".into());
        }

        if self.mapped {
            return Err("CUDA resources are already mapped".into());
        }

        let result = unsafe {
            (self.driver.cu_graphics_map_resources)(
                self.resources.len() as u32,
                self.resources.as_mut_ptr(),
                ptr::null_mut(),
            )
        };

        if let Err(error) = self.driver.check(result) {
            self.poisoned = true;
            return Err(error);
        }

        self.mapped = true;

        println!("CUDA resources mapped: Y + UV");

        Ok(MappedResources {
            owner: self,
            finished: false,
        })
    }

    fn unmap(&mut self) -> AppResult<()> {
        if !self.mapped {
            return Ok(());
        }

        let result = unsafe {
            (self.driver.cu_graphics_unmap_resources)(
                self.resources.len() as u32,
                self.resources.as_mut_ptr(),
                ptr::null_mut(),
            )
        };

        match self.driver.check(result) {
            Ok(()) => {
                self.mapped = false;

                println!("CUDA resources unmapped: Y + UV");

                Ok(())
            }

            Err(error) => {
                self.poisoned = true;
                Err(error)
            }
        }
    }
}

impl MappedResources<'_, '_> {
    fn array(&self, index: usize) -> AppResult<CuArray> {
        let resource = *self
            .owner
            .resources
            .get(index)
            .ok_or("Invalid CUDA resource index")?;

        let mut array: CuArray = ptr::null_mut();

        let result = unsafe {
            (self.owner.driver.cu_graphics_sub_resource_get_mapped_array)(
                &mut array, resource, 0, 0,
            )
        };

        self.owner.driver.check(result)?;

        if array.is_null() {
            return Err("CUDA returned a null mapped array".into());
        }

        Ok(array)
    }

    fn copy_frame(&self, info: &CudaFrameInfo<'_>) -> AppResult<()> {
        let y_array = self.array(0)?;
        let uv_array = self.array(1)?;

        // SAFETY:
        // Both destination arrays are mapped.
        // The source frame remains alive.
        // The caller has validated the context
        // and frame dimensions.
        unsafe {
            copy_plane_to_array(self.owner.driver, &info.y, y_array)?;

            copy_plane_to_array(self.owner.driver, &info.uv, uv_array)?;
        }

        Ok(())
    }

    fn finish(mut self) -> AppResult<()> {
        let sync_result = self.owner.driver.synchronize();

        if sync_result.is_err() {
            self.owner.poisoned = true;
        }

        let unmap_result = self.owner.unmap();

        self.finished = true;

        sync_result?;
        unmap_result?;

        Ok(())
    }
}

impl Drop for MappedResources<'_, '_> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }

        if let Err(error) = self.owner.driver.synchronize() {
            self.owner.poisoned = true;

            eprintln!(
                "CUDA mapping synchronization failed: \
                 {error}"
            );
        }

        if let Err(error) = self.owner.unmap() {
            eprintln!("CUDA mapping cleanup failed: {error}");
        }
    }
}

impl RegisteredResources<'_> {
    pub(super) fn upload(&mut self, frame: &Video) -> AppResult<()> {
        if self.poisoned {
            return Err("Cannot upload to poisoned CUDA resources".into());
        }

        let info = CudaFrameInfo::inspect(frame)?;

        if self.size() != (info.width, info.height) {
            return Err("CUDA frame dimensions mismatch".into());
        }

        let driver = self.context.driver();
        let expected_context = self.context.raw();

        // SAFETY:
        // self.context retains the FFmpeg hardware device.
        // It is not replaced or destroyed during this method.
        // The guard is dropped before this method returns.
        let _current = unsafe { push_raw_context(driver, expected_context)? };

        // Verify that both source planes belong
        // to the context used by our resources.
        let y_context = driver.pointer_context(info.y.device_ptr)?;

        let uv_context = driver.pointer_context(info.uv.device_ptr)?;

        if y_context != expected_context || uv_context != expected_context {
            return Err("CUDA frame belongs to another context".into());
        }

        // Wait for decoding to complete.
        driver.synchronize()?;

        let mapped = self.map()?;

        let copy_result = mapped.copy_frame(&info);

        let finish_result = mapped.finish();

        copy_result?;
        finish_result?;

        Ok(())
    }
}

impl RegisteredResources<'_> {
    fn unregister(driver: &CudaDriver, resources: &mut [CuGraphicsResource; 2]) -> AppResult<()> {
        let mut first_error = None;

        for resource in resources {
            if resource.is_null() {
                continue;
            }

            let result = unsafe { (driver.cu_graphics_unregister_resource)(*resource) };

            match driver.check(result) {
                Ok(()) => {
                    println!("Persistent CUDA resource unregistered: {:p}", *resource,);

                    *resource = ptr::null_mut();
                }

                Err(error) => {
                    eprintln!("CUDA unregister failed: {error}");

                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
        }

        match first_error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

impl Drop for RegisteredResources<'_> {
    fn drop(&mut self) {
        let cleanup_result = (|| -> AppResult<()> {
            let _current = self.context.push()?;

            self.driver.synchronize()?;

            if self.mapped {
                let result = unsafe {
                    (self.driver.cu_graphics_unmap_resources)(
                        self.resources.len() as u32,
                        self.resources.as_mut_ptr(),
                        ptr::null_mut(),
                    )
                };

                self.driver.check(result)?;

                self.mapped = false;
            }

            Self::unregister(self.driver, &mut self.resources)
        })();

        match cleanup_result {
            Ok(()) => {
                unsafe {
                    ManuallyDrop::drop(&mut self.textures);
                }

                println!("Persistent CUDA resources destroyed");
            }

            Err(error) => {
                eprintln!("Critical CUDA cleanup failure: {error}");

                eprintln!("OpenGL textures intentionally leaked");
            }
        }
    }
}
