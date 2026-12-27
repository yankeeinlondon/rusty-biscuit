//! Reading the configuration before anything is created or contacted.

use std::path::PathBuf;

use observed_mqtt::locations::{self, DefaultDirs};
use observed_mqtt::{Config, Error, ErrorCode};

/// Load the file, or the one in the standard place, and confirm that every
/// credential file it names is usable.
pub fn load(path: Option<PathBuf>, defaults: &DefaultDirs) -> Result<Config, Error> {
    let path = path.or_else(locations::config_file).ok_or_else(unnamed)?;
    let config = Config::load_with(&path, defaults)?;
    config.check_files()?;
    Ok(config)
}

/// This system has no standard place for a configuration.
pub fn unnamed() -> Error {
    Error::new(ErrorCode::ConfigInvalid, "name the configuration file with --config")
}
