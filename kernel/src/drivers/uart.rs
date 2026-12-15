use core::ptr::{read_volatile, write_volatile};

/// Virtual address of UART0 MMIO on QEMU virt (mapped in kernel address space).
pub const UART0_VADDR: usize = 0xffff_ffff_1000_0000;

// UART register offsets - all caps after REG_
pub const REG_RBR: usize = 0;
pub const REG_THR: usize = 0;
pub const REG_DLL: usize = 0;
pub const REG_IER: usize = 1;
pub const REG_DLM: usize = 1;
pub const REG_IIr: usize = 2;
pub const REG_Fcr: usize = 2;
pub const REG_Lcr: usize = 3;
pub const REG_Mcr: usize = 4;
pub const REG_Lsr: usize = 5;
pub const REG_Msr: usize = 6;
pub const REG_Scr: usize = 7;

// UART registers
pub struct UART16550 {
    addr: usize,
    rx_buffer: heapless::Vec<u8, 64>,
    tx_buffer: heapless::Vec<u8, 64>,
}

pub const TX_FIFO_SIZE: usize = 16;

// Trigger level masks
pub const FCR_ENABLE_FIFO: u8 = 0x01;
pub const FCR_RX_CLEAR_FIFO: u8 = 0x02;
pub const FCR_TX_CLEAR_FIFO: u8 = 0x04;
pub const FCR_RX_TRIGGER_1: u8 = 0x00;
pub const FCR_RX_TRIGGER_4: u8 = 0x01;
pub const FCR_RX_TRIGGER_8: u8 = 0x02;
pub const FCR_RX_TRIGGER_14: u8 = 0x03;

// LCR bits
pub const LCR_DLAB: u8 = 1 << 7;
pub const LCR_DATA_BITS_5: u8 = 0b00;
pub const LCR_DATA_BITS_6: u8 = 0b01;
pub const LCR_DATA_BITS_7: u8 = 0b10;
pub const LCR_DATA_BITS_8: u8 = 0b11;
pub const LCR_STOP_BITS_1: u8 = 0;
pub const LCR_STOP_BITS_2: u8 = 1 << 2;
pub const LCR_PARITY_NONE: u8 = 0;
pub const LCR_PARITY_EVEN: u8 = 0b11 << 3;
pub const LCR_PARITY_ODD: u8 = 0b01 << 3;

// MCR bits
pub const MCR_LOOPBACK: u8 = 1 << 4;

// IER bits
pub const IER_RX_AVAILABLE: u8 = 0x01;
pub const IER_TX_EMPTY: u8 = 0x02;

// LSR bits
pub const LSR_DATA_READY: u8 = 0x01;
pub const LSR_TX_EMPTY: u8 = 0x20;

// IIR bits
pub const IIR_NO_INTERRUPT: u8 = 0x01;
pub const IIR_REASON_MASK: u8 = 0x0E;
pub const IIR_RECEIVED_DATA_AVAILABLE: u8 = 0x02;
pub const IIR_CHARACTER_TIMEOUT: u8 = 0x0C;
pub const IIR_THR_EMPTY: u8 = 0x02;
pub const IIR_LINE_STATUS: u8 = 0x06;
pub const IIR_MODEM_STATUS: u8 = 0x00;

// Read a register
pub fn read_reg(addr: usize, reg: usize) -> u8 {
    unsafe {
        let reg_ptr = (addr + reg) as *mut u8;
        read_volatile(reg_ptr)
    }
}

// Write a register
pub fn write_reg(addr: usize, reg: usize, value: u8) {
    unsafe {
        let reg_ptr = (addr + reg) as *mut u8;
        write_volatile(reg_ptr, value);
    }
}

// Initialize UART at given addr with trigger level
pub fn uart_init(addr: usize, trigger_level: u8) {
    let trigger_mask = match trigger_level {
        1 => FCR_RX_TRIGGER_1,
        4 => FCR_RX_TRIGGER_4,
        8 => FCR_RX_TRIGGER_8,
        14 => FCR_RX_TRIGGER_14,
        _ => FCR_RX_TRIGGER_14,
    };
    write_reg(addr, REG_Fcr, FCR_ENABLE_FIFO | FCR_RX_CLEAR_FIFO | FCR_TX_CLEAR_FIFO | trigger_mask);
    // Set baud rate divisor for 115200 @ 3.6864MHz
    // divisor = clock / (16 * baud) = 3_686_400 / (16 * 115_200) = 2
    write_reg(addr, REG_DLL, 2);
    write_reg(addr, REG_IER, 0); // Disable interrupts initially
}

// Enable RX interrupt
pub fn uart_enable_rx_intr(addr: usize) {
    let ier = read_reg(addr, REG_IER);
    write_reg(addr, REG_IER, ier | IER_RX_AVAILABLE);
}

// Disable RX interrupt
pub fn uart_disable_rx_intr(addr: usize) {
    let ier = read_reg(addr, REG_IER);
    write_reg(addr, REG_IER, ier & !IER_RX_AVAILABLE);
}

// Enable TX interrupt
pub fn uart_enable_tx_intr(addr: usize) {
    let ier = read_reg(addr, REG_IER);
    write_reg(addr, REG_IER, ier | IER_TX_EMPTY);
}

// Disable TX interrupt
pub fn uart_disable_tx_intr(addr: usize) {
    let ier = read_reg(addr, REG_IER);
    write_reg(addr, REG_IER, ier & !IER_TX_EMPTY);
}

// Write data to UART
pub fn uart_write(addr: usize, data: &[u8]) {
    for &byte in data {
        // Wait for THR to be empty
        while (read_reg(addr, REG_Lsr) & LSR_TX_EMPTY) == 0 {
            // wait
        }
        write_reg(addr, REG_THR, byte);
    }
}

/// Write a single character to UART (polled mode)
pub fn uart_putc(addr: usize, byte: u8) {
    while (read_reg(addr, REG_Lsr) & LSR_TX_EMPTY) == 0 {
        // wait
    }
    write_reg(addr, REG_THR, byte);
}

/// Write a string to UART (polled mode)
pub fn uart_write_str(addr: usize, s: &str) {
    for byte in s.bytes() {
        uart_putc(addr, byte);
    }
}

// Handle RX interrupt - read data into buffer
pub fn uart_handle_rx_intr(addr: usize, data: &mut heapless::Vec<u8, 64>) {
    while (read_reg(addr, REG_Lsr) & LSR_DATA_READY) != 0 { // LSR_DATA_READY
        let byte = read_reg(addr, REG_RBR);
        if data.push(byte).is_ok() {
            // byte received
        } else {
            break;
        }
    }
}
