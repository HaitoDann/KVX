//! Architecture abstraction layer.
//!
//! Everything that touches hardware lives under `arch/<name>/`. The rest of
//! the kernel only uses the functions re-exported here, so a future
//! `arch/aarch64` only has to provide the same set of items.

#[cfg(target_arch = "x86_64")]
mod x86_64;
#[cfg(target_arch = "x86_64")]
pub use self::x86_64::*;
