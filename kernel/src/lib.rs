//! KVX — Kernel VinX.
//!
//! This library holds the whole kernel; `main.rs` and each integration test
//! under `tests/` are thin binaries that link it, so tests run the real
//! boot path under QEMU.
#![no_std]
#![feature(custom_test_frameworks)]
#![test_runner(crate::testing::run_tests)]
#![reexport_test_harness_main = "test_main"]

pub mod arch;
pub mod boot;
pub mod log;
pub mod panic;
pub mod testing;

/// Common early initialisation, shared by the kernel and test binaries.
pub fn init() {
    arch::early_init();
    boot::check_protocol();
}

#[cfg(test)]
#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    init();
    test_main();
    arch::qemu::exit(arch::qemu::ExitCode::Success)
}

#[cfg(test)]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    testing::test_panic(info)
}

#[cfg(test)]
mod tests {
    #[test_case]
    fn trivial_assertion() {
        assert_eq!(1 + 1, 2);
    }
}
