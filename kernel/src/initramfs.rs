use tar_no_std::{ TarArchiveRef, CorruptDataError };
use crate::sync::Once;

static INITRAMFS_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/initramfs.tar"));

static INITRAMFS: Once<TarArchiveRef> = Once::new();

pub fn setup_initramfs() -> Result<(), CorruptDataError> {
    INITRAMFS.try_call_once(|| TarArchiveRef::new(INITRAMFS_BYTES)).map(|_| ())
}

#[derive(Debug)]
pub enum GetFileError {
    NoInitramfs,
    FileNotFound,
}

pub fn get_file_from_initramfs(path: &str) -> Result<&'static [u8], GetFileError> {
    if let Some(initramfs) = INITRAMFS.get() {
        initramfs.entries()
            .find(|entry| entry.filename().as_str() == Ok(path))
            .map(|entry| entry.data())
            .ok_or(GetFileError::FileNotFound)
    }
    else {
        Err(GetFileError::NoInitramfs)
    }
}
