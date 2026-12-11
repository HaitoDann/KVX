//! Kernel panic handling.

use core::fmt::{self, Write};

/// Writes on the serial port without taking its lock (see
/// `serial::write_str_unlocked`): the panic may come from code holding it.
pub(crate) struct PanicSink;

impl Write for PanicSink {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        // SAFETY: KVX is single-core for now, so no other CPU can be using
        // the UART while this one is panicking.
        unsafe { crate::arch::serial_write_str_unlocked(s) };
        Ok(())
    }
}

/// Report a panic and stop the machine.
pub fn kernel_panic(info: &core::panic::PanicInfo) -> ! {
    let _ = writeln!(PanicSink, "\n*** KVX KERNEL PANIC ***\n{info}");
    crate::arch::halt_forever()
}
