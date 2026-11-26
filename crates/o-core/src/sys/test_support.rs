//! Where Cargo put the helper binary, for unit tests that start the real handle owner.

use std::path::PathBuf;

const NAME: &str = "o-handle-owner.exe";

/// The `o-handle-owner` binary of this build.
pub(crate) fn handle_owner() -> PathBuf {
    let exe = std::env::current_exe().expect("test executable");
    // Cargo prepends the target profile directory to PATH even when the unit test
    // is in a separate build directory. CARGO_BIN_EXE_* is only for integration tests.
    let profile = exe.ancestors()
        .find(|dir| dir.file_name().is_some_and(|name| name == "deps" || name == "build"))
        .and_then(|dir| dir.parent())
        .expect("Cargo build profile directory");
    let path = std::env::var_os("PATH").unwrap_or_default();
    let helper = std::env::split_paths(&path)
        .find(|dir| dir.is_absolute() && dir.file_name() == profile.file_name())
        .unwrap_or_else(|| profile.to_owned())
        .join(NAME);
    assert!(helper.is_file(), "Cargo handle owner was not found at {}", helper.display());
    helper
}
