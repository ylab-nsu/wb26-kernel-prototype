#![no_std]
#![no_main]

use core::panic::PanicInfo;

mod arch;
#[macro_use]
pub mod print;

pub use crate::arch::syscalls;
pub use almond_rt_macros::entry;

pub const EXIT_SUCCESS: i32 = 0;
pub const EXIT_FAILURE: i32 = -1;

#[unsafe(export_name = "crt0")]
pub extern "C" fn crt0() -> ! {
    unsafe extern "Rust" {
        fn main();
    }
    unsafe { main() }
    syscalls::exit(EXIT_SUCCESS)
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    syscalls::exit(EXIT_FAILURE)
}
