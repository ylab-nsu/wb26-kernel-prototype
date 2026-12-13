use crate::drivers::{put_into_queue, TestDriverMessage, TEST_DRIVER_QUEUE};
use crate::initramfs::get_file_from_initramfs;
use crate::threading::exec::{ExecError, ProcessLoader};
use crate::threading::process::{ExitStatus, Process};
use crate::threading::scheduler::reschedule;
use crate::threading::thread::with_current;
use alloc::string::String;
use alloc::sync::{Arc, Weak};
use almond_user_abi::SyscallNumber;
use almond_user_abi::exec::{ExecResult, ExecSyscallError};
use almond_user_abi::wait::{WaitResult, WaitSyscallError};
use almond_user_abi::exit::ExitCode;

fn copy_current_process() -> Arc<Process> {
    with_current(|current| current.process.as_ref().unwrap().clone())
}

fn copy_current_process_weak() -> Weak<Process> {
    Arc::downgrade(&copy_current_process())
}

pub fn handle_syscall(syscall_number: usize, arg1: usize, arg2: usize, arg3: usize, _arg4: usize) {
    let syscall = match SyscallNumber::try_from(syscall_number) {
        Ok(res) => res,
        Err(_) => {
            warn!("Unexpected syscall number: {}", syscall_number);
            return;
        }
    };

    match syscall {
        SyscallNumber::PrintNumber => put_into_queue(
            TestDriverMessage::PrintNumber { number: arg1 },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        SyscallNumber::PrintStr => {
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
        SyscallNumber::WriteScull => put_into_queue(
            TestDriverMessage::WriteScull {
                user_src: arg1,
                scull_dst: arg2,
                count: arg3,
                process: copy_current_process(),
            },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        SyscallNumber::ReadScull => put_into_queue(
            TestDriverMessage::ReadScull {
                user_dst: arg1,
                scull_src: arg2,
                count: arg3,
                process: copy_current_process_weak(),
            },
            TEST_DRIVER_QUEUE.as_view(),
        ),
        SyscallNumber::SchedYield => reschedule(),
        SyscallNumber::Exit => {
            _ = copy_current_process().terminate(ExitStatus::ExitCode(ExitCode::from(arg1 as i32)))
        },
        SyscallNumber::Exec => {
            let path_ptr = arg1 as *const u8;
            let path_len = arg2;
            let res_ptr = arg3 as *mut ExecResult;

            // SAFETY: the user may spoof the address of the buffer, so this is unsound :(
            // TODO: check that the address actually belongs to the user process
            let path = unsafe {
                let slice = core::slice::from_raw_parts(path_ptr, path_len);
                core::str::from_utf8_unchecked(slice)
            };
            let path = String::from(path);

            // SAFETY: Same as above
            unsafe {
                res_ptr.write(ExecResult::from(exec_syscall(
                    &path,
                    copy_current_process(),
                )));
            }
        },
        SyscallNumber::Wait => {
            let child_id = arg1;
            let res_ptr = arg2 as *mut WaitResult;

            // SAFETY: the user may spoof the address of the buffer, so this is unsound :(
            // TODO: check that the address actually belongs to the user process
            unsafe {
                res_ptr.write(WaitResult::from(wait_syscall(
                    child_id,
                    copy_current_process(),
                )));
            }
        },
    }
}

fn exec_syscall(path: &str, process: Arc<Process>) -> Result<usize, ExecSyscallError> {
    let loader = ProcessLoader::default();
    let file = match get_file_from_initramfs(&path) {
        Ok(file) => file,
        Err(error) => {
            info!("Could not open file: {:?}", error);
            return Err(ExecSyscallError::FileNotFound);
        }
    };

    let thread = match loader.exec(file) {
        Ok(thread) => thread,
        Err(error) => {
            info!("Could not start process: {:?}", error);
            return match error {
                ExecError::InvalidFile(_) => Err(ExecSyscallError::InvalidFile),
                ExecError::UnknownFormat => Err(ExecSyscallError::UnknownFormat),
                ExecError::FileReadError => Err(ExecSyscallError::FileReadError),
                ExecError::OutOfMemory => Err(ExecSyscallError::OutOfMemory),
            };
        }
    };

    return Ok(process.add_child(thread.process.clone().unwrap().result.clone()));
}

fn wait_syscall(child_id: usize, process: Arc<Process>) -> Result<ExitStatus, WaitSyscallError> {
    process.wait_child(child_id).ok_or(WaitSyscallError::NoSuchChild)
}
