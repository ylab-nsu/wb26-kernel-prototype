pub use crate::exec::ChildProcessHandle;
pub use crate::exit::ExitCode;

#[derive(Debug)]
#[repr(usize)]
pub enum WaitSyscallError {
    NoSuchChild = 1,
    UnknownError = 1337,
}

impl From<usize> for WaitSyscallError {
    fn from(value: usize) -> WaitSyscallError {
        match value {
            1 => WaitSyscallError::NoSuchChild,
            _ => WaitSyscallError::UnknownError,
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ExitStatus {
    ExitCode(ExitCode),
    Aborted,
}

#[repr(C)]
pub struct WaitResult {
    code: i32,
    is_aborted: bool,
    error: usize,
}

impl WaitResult {
    pub fn into_result(self) -> Result<ExitStatus, WaitSyscallError> {
        if self.error != 0 {
            Err(WaitSyscallError::from(self.error))
        }
        else if self.is_aborted {
            Ok(ExitStatus::Aborted)
        }
        else {
            Ok(ExitStatus::ExitCode(ExitCode::from(self.code)))
        }
    }
}

impl From<Result<ExitStatus, WaitSyscallError>> for WaitResult {
    fn from(value: Result<ExitStatus, WaitSyscallError>) -> WaitResult {
        match value {
            Ok(status) => match status {
                ExitStatus::Aborted => WaitResult { 
                    code: 0,
                    is_aborted: true,
                    error: 0,
                },
                ExitStatus::ExitCode(code) => WaitResult {
                    code: code.into_code(),
                    is_aborted: false,
                    error: 0,
                }
            },
            Err(err) => WaitResult { 
                    code: 0,
                    is_aborted: false,
                    error: err as usize,
            },
        }
    }
}
