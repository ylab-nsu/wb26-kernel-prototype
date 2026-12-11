
cfg_select! {
    target_arch = "riscv64" => {
        mod riscv;

        pub use crate::arch::riscv::syscalls;
    },
    _ => {
        compile_error!("Unsupported platform");
    }
}
