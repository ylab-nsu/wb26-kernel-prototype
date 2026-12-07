use cordyceps::Linked;
use cordyceps::{mpsc_queue::Links, MpscQueue};
use core::{
    future::poll_fn,
    ptr::NonNull,
    task::{Poll, Waker},
};

use crate::arch::traits::{TargetAddressSpace, TargetPlatform};
use crate::arch::Platform;
use crate::sync::Mutex;
use crate::threading::process::Process;
use crate::threading::thread::with_current;
use alloc::{
    boxed::Box,
    sync::{Arc, Weak},
};

pub enum TestDriverMessage {
    PrintNumber {
        number: usize,
    },
    PrintString {
        user_addr: usize,
        len: usize,
        process: Arc<Process>,
    },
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
    },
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
    waker: Mutex<Option<Waker>>,
}

impl<T> DriverMessageQueue<T> {
    pub fn enqueue(&self, message: T) {
        let node = Box::new(MessageNode {
            links: Links::new(),
            message: Some(message),
        });
        Platform::interrupt_free(|| {
            self.queue.enqueue(node);
            let waker_from_mutex = self.waker.lock().take();
            if let Some(waker) = waker_from_mutex {
                waker.wake();
            }
        });
    }

    async fn dequeue(&self) -> T {
        let node = poll_fn(|cx| {
            let waker = cx.waker().clone();
            Platform::interrupt_free(|| {
                let mut waker_under_mutex = self.waker.lock();
                if let Some(node) = self.queue.dequeue() {
                    return Poll::Ready(node);
                }
                waker_under_mutex.replace(waker);
                Poll::Pending
            })
        })
        .await;
        node.message.expect("the queue never returns its stub")
    }
}

static TEST_DRIVER_QUEUE_STUB: MessageNode<TestDriverMessage> = MessageNode {
    links: Links::new_stub(),
    message: None,
};

pub static TEST_DRIVER_QUEUE: DriverMessageQueue<TestDriverMessage> = DriverMessageQueue {
    queue: unsafe { MpscQueue::new_with_static_stub(&TEST_DRIVER_QUEUE_STUB) },
    waker: Mutex::new(None),
};

static mut SCULL_AREA: [u8; 1024] = [0; _];

pub async fn driver_task() {
    loop {
        let message = TEST_DRIVER_QUEUE.dequeue().await;
        match message {
            TestDriverMessage::PrintNumber { number } => info!("PrintNumber: {}", number),
            TestDriverMessage::PrintString {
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
            },
            TestDriverMessage::WriteScull {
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
            TestDriverMessage::ReadScull {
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
            },
        }
    }
}
