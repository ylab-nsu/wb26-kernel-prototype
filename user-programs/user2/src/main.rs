#![no_std]
#![no_main]

use almond_rt::{ entry, println, ExitCode };

#[entry]
fn main() -> ExitCode {
    println!("Change da world... my final message. Good bye");
    return ExitCode::from(10);
}
