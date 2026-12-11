//! In-kernel test framework (runs under QEMU).
//!
//! Serial protocol, parsed by `tools/runner`:
//! ```text
//! KVX-TEST BEGIN <count>
//! KVX-TEST START <name>
//! KVX-TEST PASS <name>
//! ...
//! KVX-TEST DONE
//! ```
//! A panic prints `KVX-TEST FAIL <message>` and QEMU exits with status 35.
//! The runner applies a deadline per test (between START and PASS) and a
//! global one, so a hung test is named explicitly.

use crate::arch::qemu::{self, ExitCode};
use crate::kprintln;
use core::fmt::Write;

/// Something runnable as a test, named after its Rust path.
pub trait Testable {
    /// Run the test, reporting START/PASS on the serial port.
    fn run(&self);
}

impl<T: Fn()> Testable for T {
    fn run(&self) {
        let name = core::any::type_name::<T>();
        kprintln!("KVX-TEST START {name}");
        self();
        kprintln!("KVX-TEST PASS {name}");
    }
}

/// Runner used by `#![test_runner]` in every kernel test binary.
pub fn run_tests(tests: &[&dyn Testable]) {
    kprintln!("KVX-TEST BEGIN {}", tests.len());
    for test in tests {
        test.run();
    }
    kprintln!("KVX-TEST DONE");
    qemu::exit(ExitCode::Success)
}

/// Panic handler for test binaries: report and exit with failure.
pub fn test_panic(info: &core::panic::PanicInfo) -> ! {
    let _ = writeln!(crate::panic::PanicSink, "KVX-TEST FAIL {info}");
    qemu::exit(ExitCode::Failure)
}
