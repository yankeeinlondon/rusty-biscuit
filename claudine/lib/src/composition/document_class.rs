//! Which kind of document a task target is, read from its file format and
//! its own authored frontmatter alone.
//!
//! The class decides which explicit executable may run a document: a
//! `compose:` task needs a [`DocumentClass::Compose`] document and an
//! `inline-compose:` task a [`DocumentClass::InlineCompose`] one. See
//! `claudine/docs/topics/flow-control/sequences.md` → *Document classes*.

use std::path::Path;

use darkmatter::markdown::Frontmatter;

/// The class of a document a task can target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentClass {
    /// Markdown with neither `sequence` nor `prompt`: composed whole.
    Compose,
    /// Markdown with `prompt` and no `sequence`: run inline.
    InlineCompose,
    /// Markdown with `sequence` and no `prompt`: each body step composes the
    /// document body.
    ComposeSequence,
    /// Markdown with both `sequence` and `prompt`: each body step runs the
    /// document inline.
    InlineSequence,
    /// A YAML, JSON, JSON5, JSONL, or NDJSON file: data for a sequence.
    DataSequence,
}

impl DocumentClass {
    /// What a person calls a document of this class in a diagnostic.
    #[must_use]
    pub fn noun(self) -> &'static str {
        match self {
            Self::Compose => "a compose document",
            Self::InlineCompose => "an inline-compose document",
            Self::ComposeSequence => "a compose sequence document",
            Self::InlineSequence => "an inline sequence document",
            Self::DataSequence => "a data file",
        }
    }
}

/// Classify the document at `path`.
///
/// `authored` is the loaded Markdown document's own frontmatter, never a
/// caller's values; pass `None` for a data format (and for a Markdown file
/// whose frontmatter is not yet read, which classifies as having none).
/// A key counts only when it holds a non-null value, so `prompt: null` is
/// absent. Only presence is read: a malformed non-null marker
/// (`prompt: 5`) still selects its class, and its shape is judged where the
/// document is prepared.
///
/// Returns `None` for a format no task can target.
#[must_use]
pub fn classify_document(path: &Path, authored: Option<&Frontmatter>) -> Option<DocumentClass> {
    if super::sequence::data::is_markdown(path) {
        let present = |key: &str| {
            authored.and_then(|frontmatter| frontmatter.as_map().get(key)).is_some_and(|value| !value.is_null())
        };
        // `sections` stays a compose document until inline sections run:
        // the inline marker becomes `present("prompt") || present("sections")`.
        let inline = present("prompt");
        return Some(match (present("sequence"), inline) {
            (false, false) => DocumentClass::Compose,
            (false, true) => DocumentClass::InlineCompose,
            (true, false) => DocumentClass::ComposeSequence,
            (true, true) => DocumentClass::InlineSequence,
        });
    }
    let extension = path.extension().map(|extension| extension.to_string_lossy().to_ascii_lowercase());
    match extension.as_deref() {
        // An extensionless sequence reference is read as YAML, as
        // `SourceFormat::for_path` reads it.
        None | Some("yaml" | "yml" | "json" | "json5" | "jsonl" | "ndjson") => Some(DocumentClass::DataSequence),
        Some(_) => None,
    }
}
