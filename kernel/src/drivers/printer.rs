use alloc::string::String;
use super::queue::{static_driver_msg_queue, DriverMessageQueue, MessageNode};

pub enum PrintDriverMessage {
    Number { number: usize },
    String { string: String },
}

pub static PRINT_DRIVER_QUEUE: DriverMessageQueue<PrintDriverMessage> =
    static_driver_msg_queue!(PrintDriverMessage);

pub async fn driver_print() {
    loop {
        let message = PRINT_DRIVER_QUEUE.dequeue().await;
        match message {
            PrintDriverMessage::Number { number } => info!("PrintNumber: {}", number),
            PrintDriverMessage::String { string } => print!("{}", string),
        }
    }
}
