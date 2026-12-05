use crate::drivers::{put_into_queue, TestDriverMessage, TEST_DRIVER_QUEUE};
use crate::threading::process::{ExitStatus, Process};
use crate::threading::scheduler::reschedule;
use crate::threading::thread::with_current;
use alloc::sync::{Arc, Weak};

fn get_current_process() -> Arc<Process> {
    with_current(|current| current.process.as_ref().unwrap().clone())
}

fn get_current_process_weak() -> Weak<Process> {
    Arc::downgrade(&with_current(|current| {
        current.process.as_ref().unwrap().clone()
    }))
}

pub fn handle_syscall(syscall_number: usize, arg1: usize, arg2: usize, arg3: usize, _arg4: usize) {
    match syscall_number {
        1 => put_into_queue(
            TestDriverMessage::PrintNumber { number: arg1 },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        2 => put_into_queue(
            TestDriverMessage::PrintString {
                user_addr: arg1,
                len: arg2,
                process: get_current_process(),
            },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        3 => put_into_queue(
            TestDriverMessage::WriteScull {
                user_src: arg1,
                scull_dst: arg2,
                count: arg3,
                process: get_current_process(),
            },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        4 => put_into_queue(
            TestDriverMessage::ReadScull {
                user_dst: arg1,
                scull_src: arg2,
                count: arg3,
                process: get_current_process_weak(),
            },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        5 => reschedule(),
        6 => _ = get_current_process().terminate(ExitStatus::ExitCode(arg1 as i32)),
        _ => warn!("Unexpected syscall number: {}", syscall_number),
    }
}
