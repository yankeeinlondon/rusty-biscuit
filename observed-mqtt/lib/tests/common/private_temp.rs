use tempfile::TempDir;

/// A temporary directory in which no other user can rename anything.
///
/// Software that runs commands as a restricted user may let that user change
/// the shared temporary directory of Windows, and editing a configuration
/// there is then refused.
pub fn private_temp() -> TempDir {
    let directory = match std::env::var_os("LOCALAPPDATA") {
        Some(own) if cfg!(windows) => tempfile::tempdir_in(own),
        _ => tempfile::tempdir(),
    };
    directory.expect("a temporary directory")
}
