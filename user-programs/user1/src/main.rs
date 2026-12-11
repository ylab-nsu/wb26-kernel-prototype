#![no_std]
#![no_main]

#[macro_use]
extern crate almond_rt;

use almond_rt::syscalls;

#[almond_rt::entry]
fn main() {
    println!("Hello, world!");
    let mut a = 0i64;
    for _ in 0i64..20000000 {
        a += 1;
    }
    println!("! Result: {}", a);
    syscalls::print_number(a as i32);

    syscalls::exit(10);
}
