#![no_std]
#![no_main]

use core::panic::PanicInfo;

mod arch;
pub mod print;

pub use crate::arch::syscalls;
pub use almond_rt_macros::entry;

#[repr(transparent)]
pub struct ExitCode {
    code: i32,
}

impl From<i32> for ExitCode {
    fn from(value: i32) -> ExitCode {
        ExitCode { code: value }
    }
}

impl From<ExitCode> for i32 {
    fn from(value: ExitCode) -> i32 {
        return value.code;
    }
}

impl ExitCode {
    pub const SUCCESS: ExitCode = ExitCode { code: 0 };
    pub const FAILURE: ExitCode = ExitCode { code: -1 };
}

#[unsafe(export_name = "_start")]
extern "C" fn _start() -> ! {
    unsafe extern "Rust" {
        fn main() -> ExitCode;
    }
    let code = unsafe { main() };
    syscalls::exit(i32::from(code))
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    syscalls::exit(i32::from(ExitCode::FAILURE))
}
