use crate::arch::traits::TargetPlatform;
use crate::arch::Platform;
use crate::drivers::driver_task;
use crate::executor::executor;
use crate::initramfs::get_file_from_initramfs;
use crate::threading::exec::ProcessLoader;
use crate::threading::process::Process;
use crate::threading::scheduler::{schedule_thread, SchedulerPriority};
use crate::threading::thread::{ThreadBuilder, CURRENT_THREAD_SET};
use alloc::sync::Arc;
use core::sync::atomic::Ordering;

pub unsafe fn create_initial_invalid_thread() {
    let thread = ThreadBuilder::default()
        .not_valid(true)
        .initial_pc(1.try_into().unwrap())
        .priority(SchedulerPriority::P_LOWEST)
        .build();
    let thread = thread.try_claim().unwrap();
    let thread = thread.run();
    unsafe {
        Platform::set_current_thread_raw(thread.into_raw());
        (&*CURRENT_THREAD_SET.get()).store(true, Ordering::Relaxed)
    }
}

pub fn setup_threads(kernel_process: Arc<Process>) {
    let time = riscv::register::time::read64();
    info!("Current time: {}", time);
    println!();
    println!();

    unsafe { create_initial_invalid_thread() };

    let driver_task = kernel_process.spawn_kernel(driver_task, SchedulerPriority::P1);
    schedule_thread(driver_task);

    let executor = kernel_process.spawn_kernel(executor, SchedulerPriority::P1);
    info!("Spawned executor thread {}", executor.id);
    schedule_thread(executor);

    let loader = ProcessLoader::default();
    let file = match get_file_from_initramfs("/usr/bin/user1") {
        Ok(file) => file,
        Err(error) => {
            info!("Could not open init file: {:?}", error);
            return;
        }
    };

    let _ = match loader.exec(file) {
        Ok(thread) => thread,
        Err(error) => {
            info!("Could not start init process: {:?}", error);
            return;
        },
    };
}
