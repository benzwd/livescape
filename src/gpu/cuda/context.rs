use std::{marker::PhantomData, ptr, rc::Rc};

use crate::AppResult;

use super::frame::CudaFrameInfo;
use super::{
    driver::CudaDriver,
    ffi::{CuContext, CuDevice},
};

pub(super) struct PrimaryContext<'a> {
    driver: &'a CudaDriver,
    device: CuDevice,
    context: CuContext,
}

impl<'a> PrimaryContext<'a> {
    pub(super) fn new(driver: &'a CudaDriver, ordinal: i32) -> AppResult<Self> {
        let device = driver.device(ordinal)?;

        let mut context: CuContext = ptr::null_mut();

        let result = unsafe { (driver.cu_device_primary_ctx_retain)(&mut context, device) };

        driver.check(result)?;

        println!("CUDA primary context retained: {context:p}");

        Ok(Self {
            driver,
            device,
            context,
        })
    }

    pub(super) fn push(&self) -> AppResult<CurrentContext<'_>> {
        let result = unsafe { (self.driver.cu_ctx_push_current)(self.context) };

        self.driver.check(result)?;

        println!("CUDA context pushed");

        Ok(CurrentContext {
            driver: self.driver,
            expected: self.context,
            _not_send: PhantomData,
        })
    }

    pub(super) fn raw(&self) -> CuContext {
        self.context
    }
}

impl Drop for PrimaryContext<'_> {
    fn drop(&mut self) {
        let result = unsafe { (self.driver.cu_device_primary_ctx_release)(self.device) };

        match self.driver.check(result) {
            Ok(()) => {
                println!("CUDA primary context released");
            }

            Err(error) => {
                eprintln!("Failed to release CUDA context: {error}");
            }
        }
    }
}

pub(super) struct CurrentContext<'a> {
    driver: &'a CudaDriver,
    expected: CuContext,

    _not_send: PhantomData<Rc<()>>,
}

impl Drop for CurrentContext<'_> {
    fn drop(&mut self) {
        let mut context: CuContext = ptr::null_mut();

        let result = unsafe { (self.driver.cu_ctx_pop_current)(&mut context) };

        if let Err(error) = self.driver.check(result) {
            eprintln!("Failed to pop CUDA context: {error}");

            return;
        }

        if context != self.expected {
            eprintln!("Unexpected CUDA context popped");
        }

        println!("CUDA context popped");
    }
}

pub(super) struct BorrowedContext<'a> {
    driver: &'a CudaDriver,
    context: CuContext,

    _frame: PhantomData<&'a CudaFrameInfo<'a>>,
}

impl<'a> BorrowedContext<'a> {
    pub(super) fn from_frame(
        driver: &'a CudaDriver,
        frame: &'a CudaFrameInfo<'a>,
    ) -> AppResult<Self> {
        let y_context = driver.pointer_context(frame.y.device_ptr)?;

        let uv_context = driver.pointer_context(frame.uv.device_ptr)?;

        if y_context != uv_context {
            return Err("CUDA planes belong to different contexts".into());
        }

        println!("FFmpeg CUDA context: {y_context:p}");

        Ok(Self {
            driver,
            context: y_context,
            _frame: PhantomData,
        })
    }

    pub(super) fn raw(&self) -> CuContext {
        self.context
    }

    pub(super) fn push(&self) -> AppResult<CurrentContext<'_>> {
        let result = unsafe { (self.driver.cu_ctx_push_current)(self.context) };

        self.driver.check(result)?;

        println!("FFmpeg CUDA context pushed");

        Ok(CurrentContext {
            driver: self.driver,
            expected: self.context,
            _not_send: PhantomData,
        })
    }
}
