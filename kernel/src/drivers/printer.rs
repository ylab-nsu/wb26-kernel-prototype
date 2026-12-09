use alloc::sync::Arc;

use super::queue::{DriverMessageQueue, MessageNode};
use crate::arch::traits::TargetAddressSpace;
use crate::threading::{process::Process, thread::with_current};

pub enum PrintDriverMessage {
    Number {
        number: usize,
    },
    String {
        user_addr: usize,
        len: usize,
        process: Arc<Process>,
    },
}

static PRINT_DRIVER_QUEUE_STUB: MessageNode<PrintDriverMessage> = MessageNode::new_stub();
pub static PRINT_DRIVER_QUEUE: DriverMessageQueue<PrintDriverMessage> = unsafe {
    DriverMessageQueue::new(&PRINT_DRIVER_QUEUE_STUB)
};

pub async fn driver_print() {
    loop {
        let message = PRINT_DRIVER_QUEUE.dequeue().await;
        match message {
            PrintDriverMessage::Number { number } => info!("PrintNumber: {}", number),
            PrintDriverMessage::String {
                user_addr,
                len,
                process,
            } => unsafe {
                process.address_space.switch();
                let ptr = user_addr/*.wrapping_sub(Platform::get_user_va_offset())*/ as *const u8;
                let s = core::slice::from_raw_parts(ptr, len);
                info!("PrintString");
                print!("`");
                print!("{}", core::str::from_utf8_unchecked(s));
                println!("`");
                with_current(|current| current.process.as_ref().unwrap().address_space.switch());
            }
        }
    }
}
