//! Boots the real kernel init path and checks the early environment.
#![no_std]
#![no_main]
#![feature(custom_test_frameworks)]
#![test_runner(kvx_kernel::testing::run_tests)]
#![reexport_test_harness_main = "test_main"]

use kvx_kernel::{arch, boot, kprintln};

#[unsafe(no_mangle)]
extern "C" fn kmain() -> ! {
    kvx_kernel::init();
    test_main();
    arch::qemu::exit(arch::qemu::ExitCode::Success)
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    kvx_kernel::testing::test_panic(info)
}

#[test_case]
fn serial_output_works() {
    // Reaching PASS proves the line went out; also exercise formatting.
    kprintln!("serial check: {} {:#x} {:?}", 42, 0xdead_u32, Some("kvx"));
}

#[test_case]
fn limine_base_revision_is_supported() {
    assert!(boot::BASE_REVISION.is_supported());
}

#[test_case]
fn kernel_runs_in_higher_half() {
    let here = kmain as *const () as usize;
    assert!(here >= 0xffff_ffff_8000_0000, "kmain mapped at {here:#x}");
}
