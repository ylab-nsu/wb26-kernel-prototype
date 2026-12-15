use alloc::boxed::Box;
use cordyceps::{mpsc_queue::Links, Linked, MpscQueue};
use core::ptr::NonNull;

use crate::event_flag::{Async, EventFlag};

pub(super) struct MessageNode<T> {
    links: Links<Self>,
    message: Option<T>, // None only for stub node
}

impl<T> MessageNode<T> {
    pub const fn new_stub() -> Self {
        Self {
            links: Links::new_stub(),
            message: None,
        }
    }
}

impl<T> Default for MessageNode<T> {
    fn default() -> Self {
        Self::new_stub()
    }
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
    pub(super) fn new() -> Self {
        Self {
            queue: MpscQueue::new(),
            ready: EventFlag::new_async(),
        }
    }

    pub(super) const unsafe fn new_with_static_stub(stub: &'static MessageNode<T>) -> Self {
        Self {
            queue: unsafe { MpscQueue::new_with_static_stub(stub) },
            ready: EventFlag::new_async(),
        }
    }

    pub fn enqueue(&self, message: T) {
        let node = Box::new(MessageNode {
            links: Links::new(),
            message: Some(message),
        });
        self.queue.enqueue(node);
        self.ready.notify();
    }

    pub(super) async fn dequeue(&self) -> T {
        loop {
            if let Some(node) = self.queue.dequeue() {
                return node.message.expect("the queue never returns None");
            }
            self.ready.notified().await;
        }
    }
}

macro_rules! static_driver_msg_queue {
    ($type:ty) => {{
        static STUB: $crate::drivers::queue::MessageNode<$type> = $crate::drivers::queue::MessageNode::new_stub();
        unsafe { $crate::drivers::queue::DriverMessageQueue::new_with_static_stub(&STUB) }
    }};
}

pub(super) use static_driver_msg_queue;
