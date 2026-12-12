#[derive(Debug)]
pub enum ExecSyscallError {
    FileNotFound,
    InvalidFile,
    UnknownFormat,
    FileReadError,
    OutOfMemory,
    UnknownError,
}

impl From<ExecSyscallError> for usize {
    fn from(value: ExecSyscallError) -> usize {
        match value {
           ExecSyscallError::FileNotFound => 1,
           ExecSyscallError::InvalidFile => 2,
           ExecSyscallError::UnknownFormat => 3,
           ExecSyscallError::FileReadError => 4,
           ExecSyscallError::OutOfMemory => 5,
           ExecSyscallError::UnknownError => 1337,
        }
    }
}

impl From<usize> for ExecSyscallError {
    fn from(value: usize) -> ExecSyscallError {
        match value {
           1 => ExecSyscallError::FileNotFound,
           2 => ExecSyscallError::InvalidFile,
           3 => ExecSyscallError::UnknownFormat,
           4 => ExecSyscallError::FileReadError,
           5 => ExecSyscallError::OutOfMemory,
           _ => ExecSyscallError::UnknownError,
        }
    }
}

#[repr(transparent)]
pub struct ChildProcessHandle {
    id: usize,
}

#[repr(C)]
pub struct ExecResult {
    child_id: usize,
    error: usize,
}

impl ExecResult {
    pub fn into_result(self) -> Result<ChildProcessHandle, ExecSyscallError> {
        if self.error == 0 {
            Ok(ChildProcessHandle{ id: self.child_id })
        }
        else {
            Err(ExecSyscallError::from(self.error))
        }
    }
}

impl From<Result<usize, ExecSyscallError>> for ExecResult {
    fn from(value: Result<usize, ExecSyscallError>) -> ExecResult {
        match value {
            Ok(id) => ExecResult {
                child_id: id,
                error: 0,
            },
            Err(err) => ExecResult { 
                child_id: 0, 
                error: usize::from(err),
            }
        }
    }
}
