//! Reading the configuration before anything is created or contacted.

use std::path::Path;

use mqtt::{Config, Error};

/// Load the file and confirm that every credential file it names is usable.
pub fn load(path: &Path) -> Result<Config, Error> {
    let config = Config::load(path)?;
    config.check_files()?;
    Ok(config)
}
