//! 16550 UART on COM1 (0x3F8), polled, 115200 8N1.
//!
//! Temporary in-kernel driver: it only serves debug logging. A real console
//! will be a userspace server (phase 6).

use super::port::Port;
use spin::Mutex;

const COM1: u16 = 0x3F8;

struct Uart {
    data: Port,
    int_enable: Port,
    fifo_ctrl: Port,
    line_ctrl: Port,
    modem_ctrl: Port,
    line_status: Port,
    ready: bool,
}

// SAFETY: COM1's ports (0x3F8..=0x3FF) belong to the UART and are only
// used through this module, which serialises access with a mutex.
static UART: Mutex<Uart> = Mutex::new(unsafe { Uart::new(COM1) });

impl Uart {
    /// # Safety
    /// `base` must be the base port of a 16550 owned by the caller.
    const unsafe fn new(base: u16) -> Self {
        // SAFETY: forwarded from this function's contract.
        unsafe {
            Self {
                data: Port::new(base),
                int_enable: Port::new(base + 1),
                fifo_ctrl: Port::new(base + 2),
                line_ctrl: Port::new(base + 3),
                modem_ctrl: Port::new(base + 4),
                line_status: Port::new(base + 5),
                ready: false,
            }
        }
    }

    fn init(&mut self) {
        self.int_enable.write(0x00); // no interrupts: we poll
        self.line_ctrl.write(0x80); // DLAB on: set baud divisor
        self.data.write(0x01); // divisor low = 1 -> 115200 baud
        self.int_enable.write(0x00); // divisor high
        self.line_ctrl.write(0x03); // DLAB off, 8 bits, no parity, 1 stop
        self.fifo_ctrl.write(0xC7); // enable + clear FIFOs, 14-byte threshold
        self.modem_ctrl.write(0x03); // DTR + RTS
        self.ready = true;
    }

    fn put(&mut self, byte: u8) {
        // Wait for "transmit holding register empty" (bit 5).
        while self.line_status.read() & 0x20 == 0 {
            core::hint::spin_loop();
        }
        self.data.write(byte);
    }
}

pub fn init() {
    UART.lock().init();
}

/// Write a string to the serial port (`\n` becomes `\r\n`).
pub fn write_str(s: &str) {
    let mut uart = UART.lock();
    if !uart.ready {
        uart.init();
    }
    for b in s.bytes() {
        if b == b'\n' {
            uart.put(b'\r');
        }
        uart.put(b);
    }
}

/// Write even if the lock is held, for the panic path: if the panic
/// happened while the lock was held, waiting for it would deadlock.
///
/// # Safety
/// No other CPU may be using the UART (true while we are single-core).
pub unsafe fn write_str_unlocked(s: &str) {
    if UART.is_locked() {
        // SAFETY: the caller guarantees nobody else is running UART code;
        // the holder of the lock is the code that panicked and will never
        // resume, so releasing it cannot create a second live writer.
        unsafe { UART.force_unlock() };
    }
    write_str(s);
}
