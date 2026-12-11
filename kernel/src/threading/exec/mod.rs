use alloc::{vec, vec::Vec};

use crate::threading::{
    exec::binfmt::{BinaryFormat, ProcessImage},
    process::ProcessBuilder,
    scheduler::{schedule_thread, SchedulerPriority},
    thread::ThreadRef,
};

pub mod binfmt;

// Files are currently stored in memory.
// TODO: replace with file type when available.
pub type ImageReader = [u8];

pub struct ProcessLoader {
    formats: Vec<&'static dyn BinaryFormat>,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ExecError {
    InvalidFile(&'static str),
    UnknownFormat,
    FileReadError,
    OutOfMemory,
}

impl From<binfmt::LoadError> for ExecError {
    fn from(value: binfmt::LoadError) -> Self {
        match value {
            binfmt::LoadError::InvalidFile(message) => ExecError::InvalidFile(message),
            binfmt::LoadError::FileReadError => ExecError::FileReadError,
            binfmt::LoadError::OutOfMemory => ExecError::OutOfMemory,
        }
    }
}

impl Default for ProcessLoader {
    fn default() -> Self {
        Self {
            formats: vec![&binfmt::elf::Elf],
        }
    }
}

impl ProcessLoader {
    pub fn exec(&self, reader: &ImageReader) -> Result<ThreadRef, ExecError> {
        for format in &self.formats {
            if !format.match_format(reader) {
                continue;
            }
            let ProcessImage {
                address_space,
                user_pc,
                user_sp,
            } = format.load(reader)?;

            let process = ProcessBuilder::default()
                .address_space(address_space)
                .is_kernel(false)
                .build()
                .unwrap();
            let thread = process.spawn_user(user_pc, user_sp, 0, SchedulerPriority::P1);

            schedule_thread(thread.clone());
            return Ok(thread);
        }
        Err(ExecError::UnknownFormat)
    }
}
