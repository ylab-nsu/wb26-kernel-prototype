use alloc::sync::{Arc, Weak};

use super::queue::{static_driver_msg_queue, DriverMessageQueue};
use crate::arch::traits::TargetAddressSpace;
use crate::threading::{process::Process};

pub enum ScullDriverMessage {
    Write {
        user_src: usize,
        scull_dst: usize,
        count: usize,
        process: Arc<Process>,
    },
    Read {
        user_dst: usize,
        scull_src: usize,
        count: usize,
        process: Weak<Process>, // If the process is dead, no need to read
    },
}

pub static SCULL_DRIVER_QUEUE: DriverMessageQueue<ScullDriverMessage> =
    static_driver_msg_queue!(ScullDriverMessage);

static mut SCULL_AREA: [u8; 1024] = [0; _];

pub async fn driver_scull() {
    loop {
        let message = SCULL_DRIVER_QUEUE.dequeue().await;
        match message {
            ScullDriverMessage::Write {
                user_src,
                scull_dst,
                count: len,
                process,
            } => unsafe {
                let _guard = process.address_space.switch_guarded();
                info!("WriteScull something");
                assert!(scull_dst + len <= SCULL_AREA.len());
                let src = user_src as *const u8;
                let dst = SCULL_AREA.as_mut_ptr().add(scull_dst);
                core::ptr::copy(src, dst, len);
            },
            ScullDriverMessage::Read {
                user_dst,
                scull_src,
                count: len,
                process,
            } => unsafe {
                if let Some(strong) = process.upgrade() {
                    let _guard = strong.address_space.switch_guarded();
                    info!("ReadScull something");
                    assert!(scull_src + len <= SCULL_AREA.len());
                    let dst = user_dst as *mut u8;
                    let src = SCULL_AREA.as_ptr().add(scull_src);
                    core::ptr::copy(src, dst, len);
                } else {
                    info!("ReadScull is skipped because address space for result is dead");
                }
            },
        }
    }
}
