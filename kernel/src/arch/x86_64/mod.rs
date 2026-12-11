//! x86_64 support.
//!
//! Interface provided to the portable kernel:
//! - [`early_init`]: bring up what is needed for logging.
//! - [`serial_write_str`]: raw debug output.
//! - [`halt_forever`]: stop the current CPU.
//! - [`qemu::exit`]: terminate QEMU with a status (tests only).

mod port;
pub mod qemu;
mod serial;

pub use serial::{write_str as serial_write_str, write_str_unlocked as serial_write_str_unlocked};

/// Initialise the hardware needed for early logging.
pub fn early_init() {
    serial::init();
}

/// Stop the current CPU for good (interrupts disabled, then `hlt` in a loop).
pub fn halt_forever() -> ! {
    loop {
        // SAFETY: `cli; hlt` only stops this CPU; it touches no memory and
        // is always valid in ring 0. Looping guards against NMIs waking us.
        unsafe { core::arch::asm!("cli; hlt", options(nomem, nostack)) };
    }
}
