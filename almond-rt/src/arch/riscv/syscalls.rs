use almond_syscalls_api::SyscallNumber;
use almond_syscalls_api::types::ExecResult;
pub use almond_syscalls_api::types::ExecSyscallError;
pub use almond_syscalls_api::types::ChildProcessHandle;
use core::arch::asm;

pub fn print_number(number: i32) {
    unsafe {
        asm!(
        "ecall",
        in("a0") number,
        in("a7") SyscallNumber::PrintNumber as usize,
        options(nostack),
        );
    }
}

pub fn print_str(s: &str) {
    unsafe {
        asm!(
        "ecall",
        in("a0") s.as_ptr(),
        in("a1") s.len(),
        in("a7") SyscallNumber::PrintStr as usize,
        options(nostack),
        );
    }
}

// WriteScull { user_src: usize, scull_dst: usize, len: usize },
// ReadScull { user_dst: usize, scull_src: usize, len: usize },

pub fn write_scull(src: &[u8], scull_dst: usize) {
    unsafe {
        asm!(
        "ecall",
        in("a0") src.as_ptr(),
        in("a1") scull_dst,
        in("a2") src.len(),
        in("a7") SyscallNumber::WriteScull as usize,
        options(nostack),
        );
    }
}

pub fn read_scull(dst: &mut [u8], scull_src: usize) {
    unsafe {
        asm!(
        "ecall",
        in("a0") dst.as_ptr(),
        in("a1") scull_src,
        in("a2") dst.len(),
        in("a7") SyscallNumber::ReadScull as usize,
        options(nostack),
        );
    }
}

pub fn sched_yield() {
    unsafe {
        asm!(
        "ecall",
        in("a7") SyscallNumber::SchedYield as usize,
        options(nostack),
        );
    }
}

pub fn exit(code: i32) -> ! {
    unsafe {
        asm!(
        "ecall",
        in("a0") code,
        in("a7") SyscallNumber::Exit as usize,
        options(nostack, noreturn),
        );
    }
}

pub fn exec(path: &str) -> Result<ChildProcessHandle, ExecSyscallError> {
    let mut res: ExecResult = ExecResult::from(Err(ExecSyscallError::UnknownError));

    unsafe {
        asm!(
        "ecall",
        in("a0") path.as_ptr(),
        in("a1") path.len(),
        in("a2") &mut res,
        in("a7") SyscallNumber::Exec as usize,
        options(nostack),
        );
    }

    return res.into_result();
}
