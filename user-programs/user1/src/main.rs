#![no_std]
#![no_main]

use almond_rt::{ syscalls, entry, println, ExitCode };

#[entry]
fn main() -> ExitCode {
    let _ = println!("Hello, world!");
    let mut a = 0i64;
    for _ in 0i64..20000000 {
        a += 1;
    }
    let _ = println!("! Result: {}", a);
    syscalls::print_number(a as i32);

    return ExitCode::from(10);
}
