#![no_std]
#![no_main]

use core::panic::PanicInfo;

mod arch;
pub mod print;

pub use crate::arch::syscalls;
pub use almond_rt_macros::entry;
pub use syscalls::ExitCode;

#[unsafe(export_name = "_start")]
extern "C" fn _start() -> ! {
    unsafe extern "Rust" {
        fn main() -> ExitCode;
    }
    syscalls::exit(unsafe { main() });
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    syscalls::exit(ExitCode::FAILURE)
}
