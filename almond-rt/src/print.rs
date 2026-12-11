use core::fmt::Write;

pub struct SyscallPrinter;

impl Write for SyscallPrinter {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        crate::syscalls::print_str(s);
        Ok(())
    }
}

#[macro_export]
macro_rules! print {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        use almond_rt::print::SyscallPrinter;
        write!(SyscallPrinter, $($arg)*).ok();
    }};
}

#[macro_export]
macro_rules! println {
    ($($arg:tt)*) => {{
        use core::fmt::Write;
        use almond_rt::print::SyscallPrinter;
        writeln!(SyscallPrinter, $($arg)*).ok();
    }};
}
