use core::{future::poll_fn, task::{Poll, Waker}};

use crate::arch::traits::{TargetAddressSpace, TargetPlatform};
use crate::arch::Platform;
use crate::sync::{Mutex};
use crate::threading::process::Process;
use crate::threading::scheduler::reschedule;
use crate::threading::thread::with_current;
use alloc::sync::{Arc, Weak};
use heapless::mpmc;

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

#[allow(deprecated)]
pub static TEST_DRIVER_QUEUE: mpmc::Queue<TestDriverMessage, 32> = mpmc::Queue::new();

static mut SCULL_AREA: [u8; 1024] = [0; _];

static DRIVER_WAKER: Mutex<Option<Waker>> = Mutex::new(None);

pub fn put_into_queue(message: TestDriverMessage, queue: &mpmc::QueueView<TestDriverMessage>) {
    let mut message = message;
    loop {
        match Platform::interrupt_free(|| {
            let mut res = queue.enqueue(message);
            if let Err(v) = res {
                res = queue.enqueue(v);
            }
            res
        }) {
            Ok(_) => break,
            Err(v) => {
                message = v;
                info!("Cannot put element into queue, park current thread and reschedule");
                reschedule();
            }
        }
    }
    if let Some(waker) = DRIVER_WAKER.lock().take() {
        waker.wake();
    }
}

async fn take_from_queue() -> TestDriverMessage {
    poll_fn(|cx| {
        if let Some(message) = Platform::interrupt_free(|| TEST_DRIVER_QUEUE.dequeue()) {
            return Poll::Ready(message);
        }

        DRIVER_WAKER.lock().replace(cx.waker().clone());
        Poll::Pending
    })
    .await
}

pub async fn driver_task() {
    loop {
        let message = take_from_queue().await;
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
