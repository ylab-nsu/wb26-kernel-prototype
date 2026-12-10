use crate::drivers::{put_into_queue, TestDriverMessage};
use heapless::mpmc;

/// Print a string to the test driver queue for later processing by driver_task
pub fn driver_print_string(user_addr: usize, len: usize, address_space: &'static alloc::sync::Arc<crate::arch::AddressSpace>) {
    let _ = put_into_queue(
        TestDriverMessage::PrintString {
            user_addr,
            len,
            address_space: address_space.clone(),
        },
        &crate::TEST_DRIVER_QUEUE,
    );
}

/// Print a number to the test driver queue
pub fn driver_print_number(number: usize) {
    let _ = put_into_queue(
        TestDriverMessage::PrintNumber { number },
        &crate::TEST_DRIVER_QUEUE,
    );
}
