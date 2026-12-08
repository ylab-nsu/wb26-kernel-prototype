use cordyceps::Linked;
use cordyceps::{mpsc_queue::Links, MpscQueue};
use core::ptr::NonNull;

use crate::arch::traits::{TargetAddressSpace, TargetPlatform};
use crate::arch::Platform;
use crate::event_flag::{Async, EventFlag};
use crate::threading::process::Process;
use crate::threading::thread::with_current;
use alloc::{
    boxed::Box,
    sync::{Arc, Weak},
};

pub enum PrintDriverMessage {
    PrintNumber {
        number: usize,
    },
    PrintString {
        user_addr: usize,
        len: usize,
        process: Arc<Process>,
    }
}

pub enum SkullDriverMessage {
    WriteScull {
        user_src: usize,
        scull_dst: usize,
        count: usize,
        process: Arc<Process>,
    },
    ReadScull {
        user_dst: usize,
        scull_src: usize,
        count: usize,
        process: Weak<Process>, // If the process is dead, no need to read
    }
}

struct MessageNode<T> {
    links: Links<Self>,
    message: Option<T>, // None only for stub node
}

unsafe impl<T> Linked<Links<Self>> for MessageNode<T> {
    type Handle = Box<Self>;

    fn into_ptr(handle: Self::Handle) -> NonNull<Self> {
        unsafe { NonNull::new_unchecked(Box::into_raw(handle)) }
    }

    unsafe fn from_ptr(ptr: NonNull<Self>) -> Self::Handle {
        unsafe { Box::from_raw(ptr.as_ptr()) }
    }

    unsafe fn links(ptr: NonNull<Self>) -> NonNull<Links<Self>> {
        unsafe { NonNull::new_unchecked(&raw mut (*ptr.as_ptr()).links) }
    }
}

pub struct DriverMessageQueue<T> {
    queue: MpscQueue<MessageNode<T>>,
    ready: EventFlag<Async>,
}

impl<T> DriverMessageQueue<T> {
    pub fn enqueue(&self, message: T) {
        let node = Box::new(MessageNode {
            links: Links::new(),
            message: Some(message),
        });
        Platform::interrupt_free(|| self.queue.enqueue(node));
        self.ready.notify();
    }

    async fn dequeue(&self) -> T {
        loop {
            if let Some(node) = Platform::interrupt_free(|| self.queue.dequeue()) {
                return node.message.expect("the queue never returns None");
            }
            self.ready.notified().await;
        }
    }
}

static PRINT_DRIVER_QUEUE_STUB: MessageNode<PrintDriverMessage> = MessageNode {
    links: Links::new_stub(),
    message: None,
};
pub static PRINT_DRIVER_QUEUE: DriverMessageQueue<PrintDriverMessage> = DriverMessageQueue {
    queue: unsafe { MpscQueue::new_with_static_stub(&PRINT_DRIVER_QUEUE_STUB) },
    ready: EventFlag::new_async(),
};

static SCULL_DRIVER_QUEUE_STUB: MessageNode<SkullDriverMessage> = MessageNode {
    links: Links::new_stub(),
    message: None,
};
pub static SCULL_DRIVER_QUEUE: DriverMessageQueue<SkullDriverMessage> = DriverMessageQueue {
    queue: unsafe { MpscQueue::new_with_static_stub(&SCULL_DRIVER_QUEUE_STUB) },
    ready: EventFlag::new_async(),
};

static mut SCULL_AREA: [u8; 1024] = [0; _];

pub async fn driver_print() {
    loop {
        let message = PRINT_DRIVER_QUEUE.dequeue().await;
        match message {
            PrintDriverMessage::PrintNumber { number } => info!("PrintNumber: {}", number),
            PrintDriverMessage::PrintString {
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

pub async fn driver_scull() {
    loop {
        let message = SCULL_DRIVER_QUEUE.dequeue().await;
        match message {
            SkullDriverMessage::WriteScull {
                user_src,
                scull_dst,
                count: len,
                process,
            } => unsafe {
                process.address_space.switch();
                info!("WriteScull something");
                assert!(scull_dst + len <= SCULL_AREA.len());
                let src = user_src/*.wrapping_sub(Platform::get_user_va_offset())*/ as *const u8;
                let dst = SCULL_AREA.as_mut_ptr().add(scull_dst);
                core::ptr::copy(src, dst, len);
                with_current(|current| current.process.as_ref().unwrap().address_space.switch());
            },
            SkullDriverMessage::ReadScull {
                user_dst,
                scull_src,
                count: len,
                process,
            } => unsafe {
                if let Some(strong) = process.upgrade() {
                    strong.address_space.switch();
                    info!("ReadScull something");
                    assert!(scull_src + len <= SCULL_AREA.len());
                    let dst = user_dst/*.wrapping_sub(Platform::get_user_va_offset())*/ as *mut u8;
                    let src = SCULL_AREA.as_ptr().add(scull_src);
                    core::ptr::copy(src, dst, len);
                    with_current(|current| {
                        current.process.as_ref().unwrap().address_space.switch()
                    });
                } else {
                    info!("ReadScull is skipped because address space for result is dead");
                }
            }
        }
    }
}
