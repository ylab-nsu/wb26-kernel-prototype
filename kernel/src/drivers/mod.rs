use crate::arch::traits::{TargetAddressSpace, TargetPlatform};
use crate::arch::{AddressSpace, Platform};
use crate::threading::scheduler::reschedule;
use alloc::sync::{Arc, Weak};
use heapless::mpmc;

pub enum TestDriverMessage {
    PrintNumber {
        number: usize,
    },
    PrintString {
        user_addr: usize,
        len: usize,
        address_space: Arc<AddressSpace>,
    },
    WriteScull {
        user_src: usize,
        scull_dst: usize,
        count: usize,
        address_space: Arc<AddressSpace>,
    },
    ReadScull {
        user_dst: usize,
        scull_src: usize,
        count: usize,
        address_space: Weak<AddressSpace>, // If the address space is dead, no need to read
    },
    UartRx {
        uart: &'static uart::UART16550,
        data: [u8; 64],
        len: usize,
    },
    UartTx {
        uart: &'static uart::UART16550,
        data: [u8; 64],
        len: usize,
    },
    UartLineStatus {
        uart: &'static uart::UART16550,
        lsr: u8,
    },
    UartModemStatus {
        uart: &'static uart::UART16550,
        msr: u8,
    },
}

#[allow(deprecated)]
pub static TEST_DRIVER_QUEUE: mpmc::Queue<TestDriverMessage, 32> = mpmc::Queue::new();
pub static mut TEST_DRIVER_ANY: bool = false;

static mut SCULL_AREA: [u8; 1024] = [0; _];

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
    unsafe { TEST_DRIVER_ANY = true };
}

pub extern "C" fn driver_task() -> ! {
    loop {
        let message = Platform::interrupt_free(|| TEST_DRIVER_QUEUE.dequeue());
        match message {
            None => {
                info!("Driver task yields");
                unsafe {
                    TEST_DRIVER_ANY = false;
                }
                reschedule();
                info!("Driver back to work");
            }
            Some(TestDriverMessage::PrintNumber { number }) => info!("PrintNumber: {}", number),
            Some(TestDriverMessage::PrintString {
                user_addr,
                len,
                address_space,
            }) => unsafe {
                address_space.switch();
                let ptr = user_addr/*.wrapping_sub(Platform::get_user_va_offset())*/ as *const u8;
                let s = core::slice::from_raw_parts(ptr, len);
                info!("PrintString");
                print!("`");
                print!("{}", core::str::from_utf8_unchecked(s));
                println!("`");
            },
            Some(TestDriverMessage::WriteScull {
                user_src,
                scull_dst,
                count: len,
                address_space,
            }) => unsafe {
                address_space.switch();
                info!("WriteScull something");
                assert!(scull_dst + len <= SCULL_AREA.len());
                let src = user_src/*.wrapping_sub(Platform::get_user_va_offset())*/ as *const u8;
                let dst = SCULL_AREA.as_mut_ptr().add(scull_dst);
                core::ptr::copy(src, dst, len);
            },
            Some(TestDriverMessage::ReadScull {
                user_dst,
                scull_src,
                count: len,
                address_space,
            }) => unsafe {
                if let Some(strong) = address_space.upgrade() {
                    strong.switch();
                    info!("ReadScull something");
                    assert!(scull_src + len <= SCULL_AREA.len());
                    let dst = user_dst/*.wrapping_sub(Platform::get_user_va_offset())*/ as *mut u8;
                    let src = SCULL_AREA.as_ptr().add(scull_src);
                    core::ptr::copy(src, dst, len);
                } else {
                    info!("ReadScull is skipped because address space for result is dead");
                }
            },
            Some(TestDriverMessage::UartRx { uart: _, data, len }) => {
                if let Ok(s) = core::str::from_utf8(&data[..len]) {
                    info!("UART RX: `{}`", s);
                } else {
                    info!("UART RX (non-utf8, {} bytes): {:02x?}", len, &data[..len]);
                }
            },
            Some(TestDriverMessage::UartTx { uart, data, len }) => {
                uart.write(&data[..len]);
            },
            Some(TestDriverMessage::UartLineStatus { uart: _, lsr }) => {
                info!("UART line status: {:#04x}", lsr);
            },
            Some(TestDriverMessage::UartModemStatus { uart: _, msr }) => {
                info!("UART modem status: {:#04x}", msr);
            },
        }
    }
}

pub mod uart;
