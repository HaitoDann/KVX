//! Minimal kernel logging to the serial port.
//!
//! Phase 1 will add log levels and the framebuffer as a second sink.

use core::fmt::{self, Write};

struct SerialSink;

impl Write for SerialSink {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        crate::arch::serial_write_str(s);
        Ok(())
    }
}

#[doc(hidden)]
pub fn _print(args: fmt::Arguments) {
    // Writing to the serial port cannot fail.
    let _ = SerialSink.write_fmt(args);
}

/// Print to the kernel log (serial port).
#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => { $crate::log::_print(format_args!($($arg)*)) };
}

/// Print a line to the kernel log (serial port).
#[macro_export]
macro_rules! kprintln {
    () => { $crate::kprint!("\n") };
    ($($arg:tt)*) => { $crate::log::_print(format_args!("{}\n", format_args!($($arg)*))) };
}
