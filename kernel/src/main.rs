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
pub mod initramfs;

use core::panic::PanicInfo;

use crate::arch::{traits::TargetPlatform, Platform};
use crate::boot::BootContext;
use crate::threading::init::setup_threads;
use crate::threading::process::ProcessBuilder;
use crate::time::Duration;
use crate::timer_queue::TimerQueue;
use crate::initramfs::{ setup_initramfs, get_file_from_initramfs };

pub static TIMER_QUEUE: TimerQueue = TimerQueue::new(arch::time::Alarm::get());

fn setup_reschedule_timer() {
    TIMER_QUEUE.enqueue_reschedule(Duration::from_secs(1));
}

pub fn kernel_main(ctx: BootContext) -> ! {
    info!("Starting kernel (kernel_main())");

    let BootContext { address_space } = ctx;
    let kernel_process = ProcessBuilder::default()
        .address_space(address_space)
        .is_kernel(true)
        .build()
        .unwrap();

    setup_initramfs().unwrap();
    setup_threads(kernel_process);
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
