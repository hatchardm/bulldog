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