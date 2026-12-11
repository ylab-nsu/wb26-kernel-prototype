use core::num::NonZeroUsize;

use crate::{arch::AddressSpace};

use super::ImageReader;

pub mod elf;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum LoadError {
    InvalidFile(&'static str),
    FileReadError,
    OutOfMemory,
}

/// Trait for binary formats that handle loading processes from object files.
pub trait BinaryFormat {
    /// Checks if the format matches the file by inspecting its header.
    fn match_format(&self, reader: &ImageReader) -> bool;

    /// Loads the process image from the object file. Sets up a new userspace process with a single thread
    /// and returns the reference to the thread without starting it.
    fn load(&self, reader: &ImageReader) -> Result<ProcessImage, LoadError>;
}

#[derive(Debug)]
pub struct ProcessImage {
    pub address_space: AddressSpace,
    pub user_pc: NonZeroUsize,
    pub user_sp: NonZeroUsize,
}
