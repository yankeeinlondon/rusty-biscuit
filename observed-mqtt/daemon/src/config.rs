//! Reading the configuration before anything is created or contacted.

use std::path::PathBuf;

use observed_mqtt::{Config, Error, ErrorCode, locations};

/// Load the file, or the one in the standard place, and confirm that every
/// credential file it names is usable.
pub fn load(path: Option<PathBuf>) -> Result<Config, Error> {
    let path = path.or_else(locations::config_file).ok_or_else(|| {
        Error::new(ErrorCode::ConfigInvalid, "name the configuration file with --config")
    })?;
    let config = Config::load(&path)?;
    config.check_files()?;
    Ok(config)
}
