#![no_std]
#![no_main]

#[macro_use]
extern crate almond_rt;

use almond_rt::syscalls;

#[almond_rt::entry]
fn main() {
    let mut i: i32 = 200000;
    loop {
        println!("og_process2 calls print_number({i})");
        syscalls::print_number(i);
        for _ in 1..1_000_000 {}
        i += 1;
    }
}
