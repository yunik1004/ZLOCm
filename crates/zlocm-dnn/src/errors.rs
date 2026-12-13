//! MIOpen's exceptions as its C functions report them: `MIOPEN_THROW` (`errors.hpp:69`) prefixes the message with
//! the host name and the throwing source file and line (`Exception::SetContext`), and `try_` (`errors.hpp:94`)
//! prints `MIOpen Error: <that>` to stderr, whatever the logging level, and returns the exception's status.

use crate::entry::Status;

/// The directory of MIOpen's sources as `__FILE__` names them in ROCm 7.2.4's library.
const SRC: &str = "/longer_pathname_so_that_rpms_can_support_packaging_the_debug_info_for_all_os_profiles/src/\
                   rocm-libraries/projects/miopen/src/";

/// MIOpen's `MIOPEN_THROW(status, msg)` at `file:line` (relative to MIOpen's `src/`) caught by `try_`: prints the
/// error and gives the status.
pub fn throw(status: Status, file: &str, line: u32, msg: &str) -> Status {
    crate::log::emit(&format!("MIOpen Error: {}:{SRC}{file}:{line}: {msg}\n", crate::env::hostname()));
    status
}

/// `miopen::deref` of a null pointer (`errors.hpp:125`): `miopenStatusBadParm`, "Dereferencing nullptr".
pub fn null() -> Status {
    throw(crate::entry::BAD_PARM, "include/miopen/errors.hpp", 125, "Dereferencing nullptr")
}
