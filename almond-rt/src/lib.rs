#![no_std]
#![no_main]

use core::panic::PanicInfo;

mod arch;
pub use crate::arch::*;

pub const EXIT_SUCCESS: i32 = 0;
pub const EXIT_FAILURE: i32 = -1;

unsafe extern "C" {
    fn main() -> i32;
}

#[unsafe(export_name = "crt0")]
pub fn crt0() -> ! {
    exit(unsafe { main() });
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    exit(EXIT_FAILURE);
}
