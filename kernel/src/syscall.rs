use crate::drivers::{PrintDriverMessage, SkullDriverMessage, PRINT_DRIVER_QUEUE, SCULL_DRIVER_QUEUE};
use crate::threading::process::{ExitStatus, Process};
use crate::threading::scheduler::reschedule;
use crate::threading::thread::with_current;
use alloc::sync::{Arc, Weak};

fn copy_current_process() -> Arc<Process> {
    with_current(|current| current.process.as_ref().unwrap().clone())
}

fn copy_current_process_weak() -> Weak<Process> {
    Arc::downgrade(&copy_current_process())
}

pub fn handle_syscall(syscall_number: usize, arg1: usize, arg2: usize, arg3: usize, _arg4: usize) {
    match syscall_number {
        1 => PRINT_DRIVER_QUEUE.enqueue(PrintDriverMessage::PrintNumber { number: arg1 }),
        2 => PRINT_DRIVER_QUEUE.enqueue(PrintDriverMessage::PrintString {
            user_addr: arg1,
            len: arg2,
            process: copy_current_process(),
        }),
        3 => SCULL_DRIVER_QUEUE.enqueue(SkullDriverMessage::WriteScull {
            user_src: arg1,
            scull_dst: arg2,
            count: arg3,
            process: copy_current_process(),
        }),
        4 => SCULL_DRIVER_QUEUE.enqueue(SkullDriverMessage::ReadScull {
            user_dst: arg1,
            scull_src: arg2,
            count: arg3,
            process: copy_current_process_weak(),
        }),
        5 => reschedule(),
        6 => _ = copy_current_process().terminate(ExitStatus::ExitCode(arg1 as i32)),
        _ => warn!("Unexpected syscall number: {}", syscall_number),
    }
}
