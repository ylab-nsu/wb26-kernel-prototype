
#[repr(usize)]
pub enum SyscallNumber {
    PrintNumber = 1,
    PrintStr = 2,
    WriteScull = 3,
    ReadScull = 4,
    SchedYield = 5,
    Exit = 6,
    Exec = 7,
    Wait = 8,
}

pub struct InvalidSyscallNumberError;

impl TryFrom<usize> for SyscallNumber {
    type Error = InvalidSyscallNumberError;

    fn try_from(value: usize) -> Result<SyscallNumber, Self::Error> {
        match value {
            1 => Ok(SyscallNumber::PrintNumber),
            2 => Ok(SyscallNumber::PrintStr),
            3 => Ok(SyscallNumber::WriteScull),
            4 => Ok(SyscallNumber::ReadScull),
            5 => Ok(SyscallNumber::SchedYield),
            6 => Ok(SyscallNumber::Exit),
            7 => Ok(SyscallNumber::Exec),
            8 => Ok(SyscallNumber::Wait),
            _ => Err(InvalidSyscallNumberError),
        }
    }
}
