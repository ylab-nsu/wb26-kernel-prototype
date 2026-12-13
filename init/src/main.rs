#![no_std]
#![no_main]

use almond_rt::{ syscalls, entry, println, ExitCode };

#[entry]
fn main() -> ExitCode {
    println!("Init: Starting user programs...");

    let mut user_programs: [(&str, Option<syscalls::ChildProcessHandle>); 3] = [
        ("/usr/bin/user1", None),
        ("/usr/bin/og-process", None),
        ("/usr/bin/scull-user", None)
    ];

    for (path, handle) in user_programs.iter_mut() {
        *handle = match syscalls::exec(path) {
            Ok(handle) => Some(handle),
            Err(err) => {
                println!("Init: Failed to start {}: {:?}", path, err);
                None
            },
        };
    }

    println!("Init: Watching all of my children die");

    for (path, handle) in user_programs.iter_mut() {
        if let Some(handle) = handle.take() {
            match syscalls::wait(handle) {
                Ok(status) => {
                    println!("Init: {} died with status: {:?}", path, status);
                },
                Err(err) => {
                    println!("Init: failed to wait for {} death: {:?}", path, err);
                },
            }
        }
    }

    ExitCode::SUCCESS
}
