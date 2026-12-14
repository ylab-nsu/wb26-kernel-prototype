#![no_std]
#![no_main]

use almond_rt::{ syscalls, entry, ExitCode };

#[entry]
fn main() -> ExitCode {

    loop {
        let _ = syscalls::exec("/usr/bin/fork-bomb");
    }

    return ExitCode::from(10);
}
