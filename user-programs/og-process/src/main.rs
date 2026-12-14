#![no_std]
#![no_main]

use almond_rt::{ syscalls, entry, println, ExitCode };

#[entry]
fn main() -> ExitCode {
    let mut i: i32 = 200000;
    loop {
        let _ = println!("og_process2 calls print_number({i})");
        syscalls::print_number(i);
        for _ in 1..1_000_000 {}
        i += 1;
    }

    return ExitCode::SUCCESS;
}
