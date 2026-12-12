
pub enum SyscallNumber {
    PrintNumber,
    PrintStr,
    WriteScull,
    ReadScull,
    SchedYield,
    Exit,
    Exec,
}

pub struct InvalidSyscallNumberError;

impl From<SyscallNumber> for usize {
    fn from(value: SyscallNumber) -> usize {
        match value {
            SyscallNumber::PrintNumber => 1,
            SyscallNumber::PrintStr => 2,
            SyscallNumber::WriteScull => 3,
            SyscallNumber::ReadScull => 4,
            SyscallNumber::SchedYield => 5,
            SyscallNumber::Exit => 6,
            SyscallNumber::Exec => 7,
        }
    }
}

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
            _ => Err(InvalidSyscallNumberError),
        }
    }
}
