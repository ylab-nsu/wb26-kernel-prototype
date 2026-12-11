
cfg_select! {
    target_arch = "riscv64" => {
        mod riscv;

        pub use crate::arch::riscv::print_number;
        pub use crate::arch::riscv::print_str;
        pub use crate::arch::riscv::write_scull;
        pub use crate::arch::riscv::read_scull;
        pub use crate::arch::riscv::sched_yield;
        pub use crate::arch::riscv::exit;
    },
    _ => {
        compile_error!("Unsupported platform");
    }
}
