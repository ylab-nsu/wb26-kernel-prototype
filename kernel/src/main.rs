#![no_std]
#![no_main]
#![warn(unsafe_op_in_unsafe_fn)]

extern crate alloc;

#[macro_use]
mod print;

pub mod allocator;
pub mod arch;
pub mod boot;
pub mod drivers;
pub mod executor;
pub mod sync;
mod syscall;
pub mod threading;
pub mod time;
pub mod timer_queue;
pub mod vm;

use alloc::sync::Arc;
use core::panic::PanicInfo;

use crate::arch::{traits::TargetPlatform, Platform};
use crate::boot::BootContext;
use crate::threading::init::setup_threads;
use crate::time::Duration;
use crate::timer_queue::TimerQueue;

pub static TIMER_QUEUE: TimerQueue = TimerQueue::new(arch::time::Alarm::get());

fn setup_reschedule_timer() {
    TIMER_QUEUE.enqueue_reschedule(Duration::from_secs(1));
}

const UART_VADDR: usize = 0xffff_ffff_1000_0000;

pub fn kernel_main(ctx: BootContext) -> ! {
    info!("Starting kernel (kernel_main())");

    let BootContext { address_space } = ctx;
    let kernel_address_space = Arc::new(address_space);

    // Initialize UART and print a message via UART MMIO.
    drivers::uart::uart_init(UART_VADDR, 14);
    drivers::uart::uart_write_str(UART_VADDR, "UART: hello from uart_write_str()\n");

    setup_threads(kernel_address_space);
    setup_reschedule_timer();

    unsafe {
        Platform::enable_interrupts();
    }

    error!("You returned to the thread 0, this shouldn't happen!");

    loop {
        Platform::wfi();
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    error!("Something went wrong.");
    error!("{}", info);
    error!("Shutting down...");
    riscv::asm::wfi();
    error!("After shutting down...");
    // sbi::system_reset::system_reset(ResetType::, ResetReason::SystemFailure).unwrap();

    loop {
        riscv::asm::wfi();
    }
}
