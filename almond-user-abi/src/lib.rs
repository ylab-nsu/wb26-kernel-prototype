#![no_std]

pub mod exec;
pub mod wait;
pub mod exit;
pub mod syscall_number;

pub use syscall_number::SyscallNumber;
