// kernel/src/context.rs

//! CPU execution context definitions.
//!
//! Milestone 13, Checkpoint B.
//!
//! This module defines the register state required
//! for cooperative kernel context switching.
//!
//! No actual context switching occurs here.

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct KernelContext {
    pub rsp: u64,
    pub rbx: u64,
    pub rbp: u64,
    pub r12: u64,
    pub r13: u64,
    pub r14: u64,
    pub r15: u64,
}

impl KernelContext {
    pub const fn new() -> Self {
        Self {
            rsp: 0,
            rbx: 0,
            rbp: 0,
            r12: 0,
            r13: 0,
            r14: 0,
            r15: 0,
        }
    }
}

impl Default for KernelContext {
    fn default() -> Self {
        Self::new()
    }
}

const _: () = {
    assert!(core::mem::size_of::<KernelContext>() == 56);
    assert!(core::mem::align_of::<KernelContext>() == 8);

    assert!(core::mem::offset_of!(KernelContext, rsp) == 0);
    assert!(core::mem::offset_of!(KernelContext, rbx) == 8);
    assert!(core::mem::offset_of!(KernelContext, rbp) == 16);
    assert!(core::mem::offset_of!(KernelContext, r12) == 24);
    assert!(core::mem::offset_of!(KernelContext, r13) == 32);
    assert!(core::mem::offset_of!(KernelContext, r14) == 40);
    assert!(core::mem::offset_of!(KernelContext, r15) == 48);
};

use alloc::boxed::Box;
use alloc::alloc::{alloc_zeroed, dealloc, handle_alloc_error};
use core::alloc::Layout;
use core::ptr::NonNull;

pub const KERNEL_STACK_SIZE: usize = 64 * 1024;
pub const KERNEL_STACK_ALIGN: usize = 16;

/// Owns a dedicated, aligned kernel stack.
///
/// The allocation remains at a stable address
/// until KernelStack is dropped.
#[derive(Debug)]
pub struct KernelStack {
    base: NonNull<u8>,
}

// SAFETY:
// KernelStack exclusively owns its allocation.
// Moving ownership between threads does not invalidate
// the backing memory.
//
// Access to Process instances is synchronized through
// the process-table mutex.
//
// The stack must never be freed while actively in use.
unsafe impl Send for KernelStack {}

impl KernelStack {
    pub fn new() -> Self {
        let layout = Layout::from_size_align(
            KERNEL_STACK_SIZE,
            KERNEL_STACK_ALIGN,
        )
        .expect("Invalid kernel stack layout");

        let ptr = unsafe { alloc_zeroed(layout) };

        let base = NonNull::new(ptr)
            .unwrap_or_else(|| handle_alloc_error(layout));

        Self { base }
    }

    pub fn base(&self) -> u64 {
        self.base.as_ptr() as u64
    }

    pub fn top(&self) -> u64 {
        self.base() + KERNEL_STACK_SIZE as u64
    }

    pub fn size(&self) -> usize {
        KERNEL_STACK_SIZE
    }
}

impl Drop for KernelStack {
    fn drop(&mut self) {
        let layout = Layout::from_size_align(
            KERNEL_STACK_SIZE,
            KERNEL_STACK_ALIGN,
        )
        .expect("Invalid kernel stack layout");

        unsafe {
            dealloc(self.base.as_ptr(), layout);
        }
    }
}
