#![no_std]
#![no_main]

use almond_rt::{ syscalls, entry, println, ExitCode };

// User of SCULL device (Simple Character Utility for Loading Localities)

#[entry]
fn main() -> ExitCode {
    let mut arr: [u8; 128] = [0; _];
    for i in 0..128 {
        arr[i] = i as u8;
    }
    let _ = println!("scull_user wants to write data to device");
    syscalls::write_scull(&arr, 50);
    syscalls::sched_yield();

    let mut in_buf: [u8; _] = [64; 20];
    let _ = println!("scull_user wants to read data from device");
    syscalls::read_scull(&mut in_buf, 137);
    let _ = println!("but before we yield, the read syscall is still in queue");
    let _ = println!("if we clone the buffer and print, the data is still uninitialized");
    let in_buf_copy = in_buf.clone();
    syscalls::print_str(unsafe { core::str::from_utf8_unchecked(&in_buf_copy) });
    syscalls::sched_yield(); // In current implementation you should yield for your syscalls to be processed

    let _ = println!("scull_user now has right data in the buffer");
    syscalls::print_str(unsafe { core::str::from_utf8_unchecked(&in_buf) });
    syscalls::sched_yield();

    return ExitCode::SUCCESS;
}
