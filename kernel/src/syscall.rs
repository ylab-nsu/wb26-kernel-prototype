use crate::arch::traits::TargetAddressSpace;
use crate::drivers::{put_into_queue, TestDriverMessage, TEST_DRIVER_QUEUE};
use crate::threading::process::{ExitStatus, Process};
use crate::threading::scheduler::reschedule;
use crate::threading::thread::with_current;
use alloc::string::String;
use alloc::sync::{Arc, Weak};

fn copy_current_process() -> Arc<Process> {
    with_current(|current| current.process.as_ref().unwrap().clone())
}

fn copy_current_process_weak() -> Weak<Process> {
    Arc::downgrade(&copy_current_process())
}

pub fn handle_syscall(syscall_number: usize, arg1: usize, arg2: usize, arg3: usize, _arg4: usize) {
    match syscall_number {
        1 => put_into_queue(
            TestDriverMessage::PrintNumber { number: arg1 },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        2 => {
            let ptr = arg1 as *const u8;
            let len = arg2;

            // SAFETY: the user may spoof the address of the buffer, so this is unsound :(
            // TODO: check that the address actually belongs to the user process
            let string = unsafe {
                let slice = core::slice::from_raw_parts(ptr, len);
                core::str::from_utf8_unchecked(slice)
            };

            put_into_queue(
                TestDriverMessage::PrintString {
                    string: String::from(string),
                },
                TEST_DRIVER_QUEUE.as_view(),
            )
        }
        3 => put_into_queue(
            TestDriverMessage::WriteScull {
                user_src: arg1,
                scull_dst: arg2,
                count: arg3,
                process: copy_current_process(),
            },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        4 => put_into_queue(
            TestDriverMessage::ReadScull {
                user_dst: arg1,
                scull_src: arg2,
                count: arg3,
                process: copy_current_process_weak(),
            },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        5 => reschedule(),
        6 => _ = copy_current_process().terminate(ExitStatus::ExitCode(arg1 as i32)),
        _ => warn!("Unexpected syscall number: {}", syscall_number),
    }
}
