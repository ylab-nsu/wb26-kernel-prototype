use super::queue::{DriverMessageQueue, MessageNode};
use alloc::string::String;

pub enum PrintDriverMessage {
    Number { number: usize },
    String { string: String },
}

static PRINT_DRIVER_QUEUE_STUB: MessageNode<PrintDriverMessage> = MessageNode::new_stub();
pub static PRINT_DRIVER_QUEUE: DriverMessageQueue<PrintDriverMessage> =
    unsafe { DriverMessageQueue::new(&PRINT_DRIVER_QUEUE_STUB) };

pub async fn driver_print() {
    loop {
        let message = PRINT_DRIVER_QUEUE.dequeue().await;
        match message {
            PrintDriverMessage::Number { number } => info!("PrintNumber: {}", number),
            PrintDriverMessage::String { string } => print!("{}", string),
        }
    }
}
