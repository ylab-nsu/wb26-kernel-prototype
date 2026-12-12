use core::fmt::Write;
use heapless::String;

pub struct SyscallPrintBuffer(String<1024>);

impl Write for SyscallPrintBuffer {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        self.0.write_str(s)
    }
}

impl SyscallPrintBuffer {
    pub fn new() -> Self {
        SyscallPrintBuffer(String::new())
    }

    pub fn print(&self) {
        crate::syscalls::print_str(&self.0);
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
        use almond_rt::print::SyscallPrintBuffer;
        let mut buffer = SyscallPrintBuffer::new();
        match writeln!(buffer, $($arg)*) {
            Ok(_) => { 
                buffer.print(); 
                Ok(())
            },
            Err(error) => Err(error),
        }
    }};
}
