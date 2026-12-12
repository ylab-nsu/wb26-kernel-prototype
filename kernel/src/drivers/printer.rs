use alloc::sync::Arc;

use super::queue::{static_driver_msg_queue, DriverMessageQueue, MessageNode};
use crate::arch::traits::TargetAddressSpace;
use crate::threading::{process::Process, thread::with_current};

pub enum PrintDriverMessage {
    Number {
        number: usize,
        process: Arc<Process>,
    },
    String {
        user_addr: usize,
        len: usize,
        process: Arc<Process>,
    },
}

pub static PRINT_DRIVER_QUEUE: DriverMessageQueue<PrintDriverMessage> =
    static_driver_msg_queue!(PrintDriverMessage);

pub async fn driver_print() {
    loop {
        let message = PRINT_DRIVER_QUEUE.dequeue().await;
        match message {
            PrintDriverMessage::Number { number, process } => {
                print!("[{}] {}\n", process.id, number)
            }
            PrintDriverMessage::String {
                user_addr,
                len,
                process,
            } => unsafe {
                process.address_space.switch();
                let ptr = user_addr/*.wrapping_sub(Platform::get_user_va_offset())*/ as *const u8;
                let s = core::slice::from_raw_parts(ptr, len);
                print!("[{}] {}\n", process.id, core::str::from_utf8_unchecked(s));
                with_current(|current| current.process.as_ref().unwrap().address_space.switch());
            },
        }
    }
}
