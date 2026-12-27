//! Where a user's configuration, history, and endpoint are when nothing else
//! is named.
//!
//! The daemon and its clients both use these, so a configuration that names no
//! directory needs no options on either side. Every function returns `None`
//! when the operating system reports no home directory.

use std::path::PathBuf;

const APP: &str = "observed-mqtt";

/// The configuration that `mqttd` reads: `~/.config/observed-mqtt/config.toml`
/// on Linux and macOS, `%APPDATA%\observed-mqtt\config.toml` on Windows.
#[must_use]
pub fn config_file() -> Option<PathBuf> {
    Some(config_home()?.join(APP).join("config.toml"))
}

/// Where history is stored: `~/.local/share/observed-mqtt/data` on Linux and
/// macOS, `%LOCALAPPDATA%\observed-mqtt\data` on Windows.
#[must_use]
pub fn data_dir() -> Option<PathBuf> {
    Some(data_home()?.join(APP).join("data"))
}

/// Where the daemon and its clients meet: `run`, beside [`data_dir`].
///
/// Not `XDG_RUNTIME_DIR`, which is removed when the user logs out while the
/// daemon may go on.
#[must_use]
pub fn runtime_dir() -> Option<PathBuf> {
    Some(data_home()?.join(APP).join("run"))
}

/// The directories of a configuration that names none.
///
/// A service manager starts the daemon without the variables of the user's
/// shell, so the standard places can differ there from the ones that the user's
/// commands expect. The service is therefore told what they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultDirs {
    pub data_dir: Option<PathBuf>,
    pub runtime_dir: Option<PathBuf>,
}

impl DefaultDirs {
    #[must_use]
    pub fn standard() -> Self {
        Self { data_dir: data_dir(), runtime_dir: runtime_dir() }
    }
}

/// Where programs that change the background service exclude each other.
#[must_use]
pub fn service_dir() -> Option<PathBuf> {
    Some(data_home()?.join(APP).join("service"))
}

#[cfg(not(target_os = "macos"))]
use dirs::{config_dir as config_home, data_local_dir as data_home};

// `dirs` answers `~/Library/Application Support` for both on macOS. These
// follow its Linux rules instead, so that the two systems share their paths.
#[cfg(target_os = "macos")]
fn config_home() -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME", ".config")
}

#[cfg(target_os = "macos")]
fn data_home() -> Option<PathBuf> {
    xdg("XDG_DATA_HOME", ".local/share")
}

#[cfg(target_os = "macos")]
fn xdg(variable: &str, fallback: &str) -> Option<PathBuf> {
    let named = std::env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute());
    named.or_else(|| Some(dirs::home_dir()?.join(fallback)))
}
