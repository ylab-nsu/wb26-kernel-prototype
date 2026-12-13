
#[derive(Debug)]
#[repr(usize)]
pub enum ExecSyscallError {
    FileNotFound = 1,
    InvalidFile = 2,
    UnknownFormat = 3,
    FileReadError = 4,
    OutOfMemory = 5,
    UnknownError = 1337,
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

impl ChildProcessHandle {
    pub fn into_id(self) -> usize {
        self.id
    }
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
                error: err as usize,
            }
        }
    }
}
