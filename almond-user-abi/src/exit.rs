
#[repr(transparent)]
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ExitCode {
    code: i32,
}

impl ExitCode {
    pub fn into_code(self) -> i32 {
        self.code
    }
}

impl From<i32> for ExitCode {
    fn from(value: i32) -> ExitCode {
        ExitCode { code: value }
    }
}

impl ExitCode {
    pub const SUCCESS: ExitCode = ExitCode { code: 0 };
    pub const FAILURE: ExitCode = ExitCode { code: -1 };
}

