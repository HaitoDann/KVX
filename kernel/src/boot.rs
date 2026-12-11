//! Limine boot protocol requests.
//!
//! Requests are statics placed in the `.requests` section, between the two
//! markers; Limine scans the kernel image for them and fills in responses
//! before jumping to `kmain`.

use limine::{BaseRevision, RequestsEndMarker, RequestsStartMarker};

/// Highest protocol revision this kernel was written against.
#[used]
#[unsafe(link_section = ".requests")]
pub static BASE_REVISION: BaseRevision = BaseRevision::new();

#[used]
#[unsafe(link_section = ".requests_start_marker")]
static _START_MARKER: RequestsStartMarker = RequestsStartMarker::new();

#[used]
#[unsafe(link_section = ".requests_end_marker")]
static _END_MARKER: RequestsEndMarker = RequestsEndMarker::new();

/// Abort boot if the bootloader does not speak our protocol revision.
pub fn check_protocol() {
    assert!(
        BASE_REVISION.is_supported(),
        "Limine base revision {} unsupported (bootloader provides {:?})",
        BaseRevision::MAX_SUPPORTED,
        BASE_REVISION.actual_revision()
    );
}
