//! Where a sequence error was authored.

use std::path::{Path, PathBuf};

/// Where a sequence error was authored: the file, the authored property in
/// it, and the task it belongs to.
///
/// Every `CompositionError::Sequence…` variant without its own `source_path`
/// and `property` carries one. A root-file error (the document's own
/// `sequence` value, its frontmatter) has no task. A layer that raises an
/// error without knowing its file leaves the site unlocated; the first
/// caller that knows it fills it in with
/// [`CompositionError::locate_sequence`](super::CompositionError::locate_sequence),
/// and a site already located keeps the innermost location.
///
/// A site never guesses: an unknown part stays `None` and is not rendered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SequenceSite {
    /// The file that authored the construct.
    pub file: Option<PathBuf>,
    /// The construct's authored property path in [`Self::file`], zero-based
    /// as written (`sequence[2]`, `sequence[0].prompt`, `tasks[1]` in a group
    /// file); `None` for the file as a whole.
    pub property: Option<String>,
    /// The display name of the task the construct belongs to: its authored
    /// `name`, else its generated label.
    pub task: Option<String>,
    /// The one-based line and column in [`Self::file`]'s frame where the
    /// failure was written, when the layer that raised it proved one (a
    /// parser's coordinate); `None` otherwise. Kept only beside the file it
    /// was proven in.
    pub position: Option<(usize, usize)>,
    /// The authored line at [`Self::position`], cut from the text the
    /// raising layer was reading when it proved the position and no longer
    /// holds; `None` when a holder of that text can show the line itself.
    pub captured: Option<Box<darkmatter::findings::DiagnosticExcerpt>>,
}

impl SequenceSite {
    /// A site whose file the raising layer does not know.
    #[must_use]
    pub fn unlocated() -> Self {
        Self::default()
    }

    /// The file `path` as a whole: a root-file error.
    #[must_use]
    pub fn file(path: &Path) -> Self {
        Self { file: Some(path.to_path_buf()), ..Self::default() }
    }

    /// `property` of `path`. An empty `property` is the file as a whole.
    #[must_use]
    pub fn at(path: &Path, property: &str) -> Self {
        Self {
            file: Some(path.to_path_buf()),
            property: (!property.is_empty()).then(|| property.to_string()),
            task: None,
            position: None,
            captured: None,
        }
    }

    /// This site, belonging to the task named `task`.
    #[must_use]
    pub fn in_task(mut self, task: impl Into<String>) -> Self {
        self.task = Some(task.into());
        self
    }

    /// This site, proven written at the one-based `line` and `column` of its
    /// file.
    #[must_use]
    pub fn at_position(mut self, line: usize, column: usize) -> Self {
        self.position = Some((line, column));
        self
    }

    /// Fill what this site does not know: the file and property together,
    /// and the task. A part already known is kept.
    pub fn fill(&mut self, file: &Path, property: &str, task: Option<&str>) {
        if self.file.is_none() {
            self.file = Some(file.to_path_buf());
            if self.property.is_none() && !property.is_empty() {
                self.property = Some(property.to_string());
            }
        }
        if self.task.is_none() {
            self.task = task.map(str::to_string);
        }
    }
}

/// Who supplied a launch setting that a refusal names (the session's
/// `interactive` mode, a timeout, the provider), so its block can say where
/// to change it.
///
/// A value is the document's only when the document writes the key and no
/// caller layered one over it; anything else is attributed to its supplier,
/// never to the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingOrigin {
    /// The frontmatter key `key` the document at `file` writes, at the
    /// one-based `line` and `column` of the key in that file.
    Document {
        /// The document that writes the key.
        file: PathBuf,
        /// The top-level frontmatter key.
        key: String,
        /// The key's line in `file`.
        line: usize,
        /// The key's column in `file`.
        column: usize,
    },
    /// A value supplied from outside the document.
    Supplied {
        /// Who supplied it, as a noun phrase that completes "supplied by …",
        /// for example ``the command line (`--timeout 5m`)``.
        supplier: String,
    },
}

impl SettingOrigin {
    /// A value supplied from outside the document by `supplier` (see
    /// [`Self::Supplied`]).
    #[must_use]
    pub fn supplied(supplier: impl Into<String>) -> Self {
        Self::Supplied { supplier: supplier.into() }
    }

    /// The document at `file`'s own top-level frontmatter `key`, located
    /// where the file writes it; `None` when the file cannot be read or does
    /// not write the key (a schema default, a value an `initialize` rewrite
    /// produced), which is then nobody's to name.
    #[must_use]
    pub fn document_key(file: &Path, key: &str) -> Option<Self> {
        let text = crate::composition::read_local_text(file).ok()?;
        let (frontmatter, first_line) = frontmatter_text(file, &text)?;
        let span = biscuit_file::yaml::locate_yaml_key(
            frontmatter,
            &[biscuit_file::yaml::YamlPathSegment::Key(key.to_string())],
        )?;
        let (line, column) = biscuit_file::source_position(frontmatter, span.start)?;
        Some(Self::Document { file: file.to_path_buf(), key: key.to_string(), line: line + first_line - 1, column })
    }
}

/// The YAML text of `file`'s frontmatter and the line of `text` it starts
/// on: a YAML source is all frontmatter; a Markdown document's is the block
/// between its `---` fences.
fn frontmatter_text<'t>(file: &Path, text: &'t str) -> Option<(&'t str, usize)> {
    if crate::composition::is_yaml_source(file) {
        return Some((text, 1));
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rest = text.strip_prefix("---\n").or_else(|| text.strip_prefix("---\r\n"))?;
    let end = rest.find("\n---").map_or(rest.len(), |index| index + 1);
    Some((&rest[..end], 2))
}


/// Identity of a sequence state diagnostic across planning and reporting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SequenceStateFinding {
    pub(super) code: &'static str,
    pub(super) site: SequenceSite,
    pub(super) related: Option<SequenceSite>,
    pub(super) row: Option<usize>,
    pub(super) property: Option<String>,
}
