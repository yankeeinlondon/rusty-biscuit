//! Which registration format a publish that keeps the installed one writes:
//! the format of Claudine's manifest installed now, and the compiled
//! inventory that matches it.

use std::fs;
use std::path::Path;

use super::{Entry, HOST_ID, Layout, MANIFEST_FILE, RegistrationInventory, access_log};

/// The format of Claudine's manifest installed under `home` (3 or 4), when
/// Darkmatter's installed reader admits it
/// ([`bundle::admit_installed_manifest`](darkmatter::config::registration::bundle::admit_installed_manifest))
/// as a manifest of [`HOST_ID`]; `None` when there is none, it is reached
/// through a link or is not a regular file, it cannot be read, or it is not
/// admitted (a cleanup-only format 2 manifest, an unsupported future format,
/// or a malformed one). Members are not read.
///
/// A publish that keeps the installed format calls it under the publisher
/// lock ([`Publisher::retained_inventory`]); doctor's check calls it to
/// choose what it compares the installation with.
pub(crate) fn installed_format(home: &Path, context: &biscuit_file::FileResolutionContext) -> Option<u64> {
    let layout = Layout::new(home);
    if layout.route(&Layout::output_names(MANIFEST_FILE)).ok()? != Entry::File {
        return None;
    }
    let path = layout.destination(MANIFEST_FILE);
    access_log::note("read", &path);
    let bytes = fs::read(&path).ok()?;
    match darkmatter::config::registration::bundle::admit_installed_manifest(&path, &bytes, context) {
        Ok(admitted) if admitted.host() == HOST_ID => Some(admitted.format_version()),
        Ok(admitted) => {
            tracing::debug!(manifest = %path.display(), host = admitted.host(), "the installed manifest is not Claudine's");
            None
        }
        Err(refusal) => {
            tracing::debug!(manifest = %path.display(), ?refusal, "the installed manifest's format is not admitted");
            None
        }
    }
}

/// What a publish that keeps the installed format chooses from: Claudine's
/// compiled inventories ([`RegistrationInventory::retaining`]), or, for a
/// test, one inventory whatever is installed.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Inventories<'a> {
    Compiled,
    Only(&'a RegistrationInventory),
}

impl<'a> Inventories<'a> {
    /// The inventory to write over an installation of format `installed`
    /// ([`installed_format`]).
    pub(crate) fn retaining(self, installed: Option<u64>) -> &'a RegistrationInventory {
        match self {
            Self::Compiled => RegistrationInventory::retaining(installed),
            Self::Only(inventory) => inventory,
        }
    }
}

impl<'a> From<&'a RegistrationInventory> for Inventories<'a> {
    fn from(inventory: &'a RegistrationInventory) -> Self {
        Self::Only(inventory)
    }
}
