//! Checks that a panic reaches the panic handler and that it can report
//! through the test protocol. Uses `harness = false`: the panic itself is
//! the expected outcome, so the handler reports success.
#![no_std]
#![no_main]

use kvx_kernel::arch::qemu::{self, ExitCode};
use kvx_kernel::kprintln;

const NAME: &str = "should_panic::panic_reaches_handler";

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    kvx_kernel::init();
    kprintln!("KVX-TEST BEGIN 1");
    kprintln!("KVX-TEST START {NAME}");
    panic!("expected panic");
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    let ok = info.message().as_str() == Some("expected panic");
    if ok {
        kprintln!("KVX-TEST PASS {NAME}");
        kprintln!("KVX-TEST DONE");
        qemu::exit(ExitCode::Success)
    } else {
        kprintln!("KVX-TEST FAIL unexpected panic: {info}");
        qemu::exit(ExitCode::Failure)
    }
}
