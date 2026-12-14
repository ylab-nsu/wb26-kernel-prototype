#![no_std]
#![no_main]

use almond_rt::{ syscalls, entry, println, ExitCode };

struct Program<'a> {
    path: &'a str,
    handle: Option<syscalls::ChildProcessHandle>,
    restart: bool,
}

#[entry]
fn main() -> ExitCode {
    let _ = println!("Init: Starting user programs...");

    let mut user_programs: [Program; 3] = [
        Program {
            path: "/usr/bin/user1",
            handle: None,
            restart: true,
        },
        Program {
            path: "/usr/bin/user2",
            handle: None,
            restart: false,
        },
        Program {
            path: "/usr/bin/user2",
            handle: None,
            restart: false,
        },
    ];

    for prog in user_programs.iter_mut() {
        prog.handle = match syscalls::exec(prog.path) {
            Ok(handle) => Some(handle),
            Err(err) => {
                let _ = println!("Init: Failed to start {}: {:?}", prog.path, err);
                None
            },
        };
    }

    let _ = println!("Init: Watching all of my children die");

    let mut any_child_alive = true;
    while any_child_alive {
        any_child_alive = false;

        for prog in user_programs.iter_mut() {
            if let Some(handle) = prog.handle.take() {
                match syscalls::wait(handle) {
                    Ok(status) => {
                        let _ = println!("Init: {} died with status: {:?}", prog.path, status);
                    },
                    Err(err) => {
                        let _ = println!("Init: failed to wait for {} death: {:?}", prog.path, err);
                    },
                }

                if prog.restart {
                    prog.handle = match syscalls::exec(prog.path) {
                        Ok(handle) => {
                            any_child_alive = true;
                            Some(handle)
                        },
                        Err(err) => {
                            let _ = println!("Init: Failed to start {}: {:?}", prog.path, err);
                            None
                        },
                    };
                }
            }
        }
    }

    ExitCode::SUCCESS
}
