//! KVX ABI: types shared between the kernel and userspace.
//!
//! Empty for now; it will hold syscall numbers, handle and rights types
//! (phase 5). It is a regular `no_std` crate so that its logic can be tested
//! on the host with plain `cargo test`.
#![no_std]

/// ABI version, bumped on every incompatible change.
pub const ABI_VERSION: u32 = 0;

#[cfg(test)]
mod tests {
    #[test]
    fn abi_version_is_initial() {
        assert_eq!(super::ABI_VERSION, 0);
    }
}
