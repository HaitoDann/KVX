//! Raw I/O port access. The only place where `in`/`out` instructions live.

/// An 8-bit I/O port.
#[derive(Clone, Copy)]
pub struct Port(u16);

impl Port {
    /// Create a handle to `port`.
    ///
    /// # Safety
    /// The caller guarantees that `port` designates a device for which 8-bit
    /// reads and writes have no effect on memory safety (e.g. a UART, the
    /// QEMU debug-exit device), and that it owns the device.
    pub const unsafe fn new(port: u16) -> Self {
        Self(port)
    }

    pub fn write(self, value: u8) {
        // SAFETY: `Port::new`'s contract guarantees this port is safe to
        // write; `out` does not access memory or the stack.
        unsafe {
            core::arch::asm!("out dx, al", in("dx") self.0, in("al") value,
                options(nomem, nostack, preserves_flags));
        }
    }

    pub fn read(self) -> u8 {
        let value: u8;
        // SAFETY: as for `write`; `in` only reads the device register.
        unsafe {
            core::arch::asm!("in al, dx", out("al") value, in("dx") self.0,
                options(nomem, nostack, preserves_flags));
        }
        value
    }
}

/// A 32-bit I/O port (write-only use for now).
#[derive(Clone, Copy)]
pub struct Port32(u16);

impl Port32 {
    /// # Safety
    /// Same contract as [`Port::new`], for 32-bit accesses.
    pub const unsafe fn new(port: u16) -> Self {
        Self(port)
    }

    pub fn write(self, value: u32) {
        // SAFETY: guaranteed by `Port32::new`'s contract.
        unsafe {
            core::arch::asm!("out dx, eax", in("dx") self.0, in("eax") value,
                options(nomem, nostack, preserves_flags));
        }
    }
}
