use core::ptr::{read_volatile, write_volatile};

use heapless::Deque;

use crate::sync::Mutex;

// The following definitions are taken from: https://github.com/torvalds/linux/blob/master/include/uapi/linux/serial_reg.h

/*
 * DLAB=0
 */
pub const UART_RX: usize = 0; /* In:  Receive buffer */
pub const UART_TX: usize = 0; /* Out: Transmit buffer */

pub const UART_IER: usize = 1; /* Out: Interrupt Enable Register */
pub const UART_IER_MSI: u8 = 0x08; /* Enable Modem status interrupt */
pub const UART_IER_RLSI: u8 = 0x04; /* Enable receiver line status interrupt */
pub const UART_IER_THRI: u8 = 0x02; /* Enable Transmitter holding register int. */
pub const UART_IER_RDI: u8 = 0x01; /* Enable receiver data interrupt */
/*
 * Sleep mode for ST16650 and TI16750.  For the ST16650, EFR[4]=1
 */
pub const UART_IERX_SLEEP: u8 = 0x10; /* Enable sleep mode */

pub const UART_IIR: usize = 2; /* In:  Interrupt ID Register */
pub const UART_IIR_NO_INT: u8 = 0x01; /* No interrupts pending */
pub const UART_IIR_ID: u8 = 0x0e; /* Mask for the interrupt ID */
pub const UART_IIR_MSI: u8 = 0x00; /* Modem status interrupt */
pub const UART_IIR_THRI: u8 = 0x02; /* Transmitter holding register empty */
pub const UART_IIR_RDI: u8 = 0x04; /* Receiver data interrupt */
pub const UART_IIR_RLSI: u8 = 0x06; /* Receiver line status interrupt */

pub const UART_IIR_BUSY: u8 = 0x07; /* DesignWare APB Busy Detect */

pub const UART_IIR_RX_TIMEOUT: u8 = 0x0c; /* OMAP RX Timeout interrupt */
pub const UART_IIR_XOFF: u8 = 0x10; /* OMAP XOFF/Special Character */
pub const UART_IIR_CTS_RTS_DSR: u8 = 0x20; /* OMAP CTS/RTS/DSR Change */

pub const UART_FCR: usize = 2; /* Out: FIFO Control Register */
pub const UART_FCR_ENABLE_FIFO: u8 = 0x01; /* Enable the FIFO */
pub const UART_FCR_CLEAR_RCVR: u8 = 0x02; /* Clear the RCVR FIFO */
pub const UART_FCR_CLEAR_XMIT: u8 = 0x04; /* Clear the XMIT FIFO */
pub const UART_FCR_DMA_SELECT: u8 = 0x08; /* For DMA applications */
pub const UART_FCR_R_TRIG_00: u8 = 0x00;
pub const UART_FCR_R_TRIG_01: u8 = 0x40;
pub const UART_FCR_R_TRIG_10: u8 = 0x80;
pub const UART_FCR_R_TRIG_11: u8 = 0xc0;
pub const UART_FCR_T_TRIG_00: u8 = 0x00;
pub const UART_FCR_T_TRIG_01: u8 = 0x10;
pub const UART_FCR_T_TRIG_10: u8 = 0x20;
pub const UART_FCR_T_TRIG_11: u8 = 0x30;

pub const UART_FCR_TRIGGER_MASK: u8 = 0xC0; /* Mask for the FIFO trigger range */
pub const UART_FCR_TRIGGER_1: u8 = 0x00; /* Mask for trigger set at 1 */
pub const UART_FCR_TRIGGER_4: u8 = 0x40; /* Mask for trigger set at 4 */
pub const UART_FCR_TRIGGER_8: u8 = 0x80; /* Mask for trigger set at 8 */
pub const UART_FCR_TRIGGER_14: u8 = 0xC0; /* Mask for trigger set at 14 */

pub const UART_LCR: usize = 3; /* Out: Line Control Register */
pub const UART_LCR_DLAB: u8 = 0x80; /* Divisor latch access bit */
pub const UART_LCR_SBC: u8 = 0x40; /* Set break control */
pub const UART_LCR_SPAR: u8 = 0x20; /* Stick parity (?) */
pub const UART_LCR_EPAR: u8 = 0x10; /* Even parity select */
pub const UART_LCR_PARITY: u8 = 0x08; /* Parity Enable */
pub const UART_LCR_STOP: u8 = 0x04; /* Stop bits: 0=1 bit, 1=2 bits */
pub const UART_LCR_WLEN5: u8 = 0x00; /* Wordlength: 5 bits */
pub const UART_LCR_WLEN6: u8 = 0x01; /* Wordlength: 6 bits */
pub const UART_LCR_WLEN7: u8 = 0x02; /* Wordlength: 7 bits */
pub const UART_LCR_WLEN8: u8 = 0x03; /* Wordlength: 8 bits */

pub const UART_MCR: usize = 4; /* Out: Modem Control Register */
pub const UART_MCR_CLKSEL: u8 = 0x80; /* Divide clock by 4 (TI16C752, EFR[4]=1) */
pub const UART_MCR_TCRTLR: u8 = 0x40; /* Access TCR/TLR (TI16C752, EFR[4]=1) */
pub const UART_MCR_XONANY: u8 = 0x20; /* Enable Xon Any (TI16C752, EFR[4]=1) */
pub const UART_MCR_AFE: u8 = 0x20; /* Enable auto-RTS/CTS (TI16C550C/TI16C750) */
pub const UART_MCR_LOOP: u8 = 0x10; /* Enable loopback test mode */
pub const UART_MCR_OUT2: u8 = 0x08; /* Out2 complement */
pub const UART_MCR_OUT1: u8 = 0x04; /* Out1 complement */
pub const UART_MCR_RTS: u8 = 0x02; /* RTS complement */
pub const UART_MCR_DTR: u8 = 0x01; /* DTR complement */

pub const UART_LSR: usize = 5; /* In:  Line Status Register */
pub const UART_LSR_FIFOE: u8 = 0x80; /* Fifo error */
pub const UART_LSR_TEMT: u8 = 0x40; /* Transmitter empty */
pub const UART_LSR_THRE: u8 = 0x20; /* Transmit-hold-register empty */
pub const UART_LSR_BI: u8 = 0x10; /* Break interrupt indicator */
pub const UART_LSR_FE: u8 = 0x08; /* Frame error indicator */
pub const UART_LSR_PE: u8 = 0x04; /* Parity error indicator */
pub const UART_LSR_OE: u8 = 0x02; /* Overrun error indicator */
pub const UART_LSR_DR: u8 = 0x01; /* Receiver data ready */
pub const UART_LSR_BRK_ERROR_BITS: u8 = UART_LSR_BI | UART_LSR_FE | UART_LSR_PE | UART_LSR_OE;

pub const UART_MSR: usize = 6; /* In:  Modem Status Register */
pub const UART_MSR_DCD: u8 = 0x80; /* Data Carrier Detect */
pub const UART_MSR_RI: u8 = 0x40; /* Ring Indicator */
pub const UART_MSR_DSR: u8 = 0x20; /* Data Set Ready */
pub const UART_MSR_CTS: u8 = 0x10; /* Clear to Send */
pub const UART_MSR_DDCD: u8 = 0x08; /* Delta DCD */
pub const UART_MSR_TERI: u8 = 0x04; /* Trailing edge ring indicator */
pub const UART_MSR_DDSR: u8 = 0x02; /* Delta DSR */
pub const UART_MSR_DCTS: u8 = 0x01; /* Delta CTS */
pub const UART_MSR_ANY_DELTA: u8 = UART_MSR_DDCD | UART_MSR_TERI | UART_MSR_DDSR | UART_MSR_DCTS;

pub const UART_SCR: usize = 7; /* I/O: Scratch Register */

/*
 * DLAB=1
 */
pub const UART_DLL: usize = 0; /* Out: Divisor Latch Low */
pub const UART_DLM: usize = 1; /* Out: Divisor Latch High */
pub const UART_DIV_MAX: u16 = 0xFFFF; /* Max divisor value */

pub const TX_FIFO_SIZE: usize = 16;

struct UartState {
    tx: Deque<u8, 512>,
}

pub struct UART16550 {
    pub vaddr: usize,
    pub paddr: usize,
    state: Mutex<UartState>,
}

impl UART16550 {
    pub const fn new(vaddr: usize, paddr: usize) -> Self {
        Self {
            vaddr,
            paddr,
            state: Mutex::new(UartState { tx: Deque::new() }),
        }
    }

    pub fn read_reg(&self, reg: usize) -> u8 {
        unsafe { read_volatile((self.vaddr + reg) as *mut u8) }
    }

    pub fn write_reg(&self, reg: usize, value: u8) {
        unsafe { write_volatile((self.vaddr + reg) as *mut u8, value) }
    }

    pub fn init(&self, trigger_level: u8) {
        // Trigger level is irrelevant for now,
        // until UART is managed through interrupts rather than polling
        let trigger_mask = match trigger_level {
            1 => UART_FCR_TRIGGER_1,
            4 => UART_FCR_TRIGGER_4,
            8 => UART_FCR_TRIGGER_8,
            14 => UART_FCR_TRIGGER_14,
            _ => UART_FCR_TRIGGER_14,
        };
        self.write_reg(
            UART_FCR,
            UART_FCR_ENABLE_FIFO | UART_FCR_CLEAR_RCVR | UART_FCR_CLEAR_XMIT | trigger_mask,
        );
        self.write_reg(UART_DLL, 2);
        self.write_reg(UART_IER, 0);
    }

    pub fn enable_rx_intr(&self) {
        let ier = self.read_reg(UART_IER);
        self.write_reg(UART_IER, ier | UART_IER_RDI);
    }

    pub fn disable_rx_intr(&self) {
        let ier = self.read_reg(UART_IER);
        self.write_reg(UART_IER, ier & !UART_IER_RDI);
    }

    pub fn enable_tx_intr(&self) {
        let ier = self.read_reg(UART_IER);
        self.write_reg(UART_IER, ier | UART_IER_THRI);
    }

    pub fn disable_tx_intr(&self) {
        let ier = self.read_reg(UART_IER);
        self.write_reg(UART_IER, ier & !UART_IER_THRI);
    }

    fn fill_tx_fifo_locked(&self, state: &mut UartState) {
        for _ in 0..TX_FIFO_SIZE {
            if (self.read_reg(UART_LSR) & UART_LSR_THRE) == 0 {
                return;
            }
            match state.tx.pop_front() {
                Some(byte) => self.write_reg(UART_TX, byte),
                None => return,
            }
        }
    }

    pub fn fill_tx_fifo(&self) {
        let mut state = self.state.lock();
        self.fill_tx_fifo_locked(&mut state);
    }

    pub fn putc(&self, byte: u8) {
        {
            let mut state = self.state.lock();
            let _ = state.tx.push_back(byte);
            self.fill_tx_fifo_locked(&mut state);
        }
        while !self.state.lock().tx.is_empty() {
            self.fill_tx_fifo();
        }
    }

    pub fn write(&self, data: &[u8]) {
        {
            let mut state = self.state.lock();
            for &byte in data {
                let _ = state.tx.push_back(byte);
            }
            self.fill_tx_fifo_locked(&mut state);
        }
        while !self.state.lock().tx.is_empty() {
            self.fill_tx_fifo();
        }
    }

    pub fn write_str(&self, s: &str) {
        self.write(s.as_bytes());
    }

    pub fn try_read(&self) -> Option<u8> {
        if (self.read_reg(UART_LSR) & UART_LSR_DR) == 0 {
            None
        } else {
            Some(self.read_reg(UART_RX))
        }
    }
}

pub static UART0: UART16550 = UART16550::new(0xffff_ffff_1000_0000, 0x1000_0000);
pub static UARTS: &[&UART16550] = &[&UART0];

