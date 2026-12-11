//! Kernel binary: entry point called by Limine.
#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(kvx_kernel::testing::run_tests)]
#![reexport_test_harness_main = "test_main"]

use kvx_kernel::{arch, kprintln};

/// Entry point. Limine jumps here in long mode, with interrupts disabled,
/// on a stack it provides, with the kernel mapped at its link address.
#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    kvx_kernel::init();

    #[cfg(test)]
    test_main();

    kprintln!("KVX booting (Kernel VinX v{})", env!("CARGO_PKG_VERSION"));
    kprintln!("phase 0: nothing else to do yet, halting");
    arch::halt_forever()
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    #[cfg(test)]
    kvx_kernel::testing::test_panic(info);
    #[cfg(not(test))]
    kvx_kernel::panic::kernel_panic(info)
}
