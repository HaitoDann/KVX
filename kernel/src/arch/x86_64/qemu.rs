//! QEMU `isa-debug-exit` device (iobase 0xf4, iosize 4).
//!
//! Writing `v` makes QEMU exit with status `(v << 1) | 1`.

use super::port::Port32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
/// Status reported to QEMU by [`exit`].
pub enum ExitCode {
    /// QEMU status 33.
    Success = 0x10,
    /// QEMU status 35.
    Failure = 0x11,
}

/// Terminate QEMU. Halts if the device is absent (real hardware).
pub fn exit(code: ExitCode) -> ! {
    // SAFETY: 0xf4 is the isa-debug-exit port configured by our runner;
    // on a machine without it, the write is ignored.
    unsafe { Port32::new(0xf4) }.write(code as u32);
    super::halt_forever()
}
