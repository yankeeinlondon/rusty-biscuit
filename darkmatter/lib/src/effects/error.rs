//! Error type for the side-effect engine.

use std::path::PathBuf;
use thiserror::Error;

/// Errors raised by [`crate::effects::EffectEngine`] operations.
#[derive(Debug, Error)]
pub enum EffectError {
    #[error("invalid file path: {0}")]
    InvalidFilePath(String),

    #[error("invalid state key {0:?}: keys must be a single top-level name (no empty or dotted-path keys)")]
    InvalidKey(String),

    #[error("refusing to write outside the mutation root: {} (root: {})", path.display(), root.display())]
    OutsideMutationRoot { path: PathBuf, root: PathBuf },

    #[error("network host not allowed: {0}")]
    HostNotAllowed(String),

    #[error("invalid URL: {0}")]
    InvalidUrl(#[source] url::ParseError),

    #[error("network request failed: {source}")]
    Network {
        url: String,
        #[source]
        source: biscuit_file::FetchError,
    },

    #[error("frontmatter property {prop:?} has the wrong type for {op}")]
    PropertyType { op: &'static str, prop: String },

    #[error("could not read {}: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("could not write {}: {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("markdown error in {}: {source}", path.display())]
    Markdown {
        path: PathBuf,
        #[source]
        source: Box<crate::markdown::MarkdownError>,
    },

    #[error("could not serialize the JSON Lines entry: {0}")]
    SerializeJson(#[source] serde_json::Error),

    /// No reference stored in `destination` would select the file a value
    /// bound, so nothing was written. `property` is a JSON Pointer into the
    /// structured payload; `reference` is the file reference as authored.
    #[error("no reference written to {} at {property:?} would select the file `{reference}`", destination.display())]
    UnrepresentableFileReference {
        destination: PathBuf,
        property: String,
        reference: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_variants_render_messages() {
        let e = EffectError::OutsideMutationRoot {
            path: "/etc/passwd".into(),
            root: "/repo".into(),
        };
        let msg = e.to_string();
        assert!(msg.contains("/etc/passwd"));
        assert!(msg.contains("/repo"));
    }

    #[test]
    fn unrepresentable_file_reference_names_destination_property_and_reference() {
        let msg = EffectError::UnrepresentableFileReference {
            destination: "/repo/docs/other.md".into(),
            property: "/spec".into(),
            reference: "%deep.md".into(),
        }
        .to_string();
        assert!(msg.contains("/repo/docs/other.md"), "{msg}");
        assert!(msg.contains("\"/spec\""), "{msg}");
        assert!(msg.contains("%deep.md"), "{msg}");
    }
}
