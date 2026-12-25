//! Typed records of the schema triggers automatic discovery skipped.
//!
//! Discovery recovers per trigger: a trigger whose envelope or payload fails
//! to load is left out of the registry and reported as an
//! [`InvalidTriggerFinding`] instead of failing the scan. The library never
//! prints one; each host delivers them through its own warning surface under
//! [`SCHEMA_INVALID_TRIGGER_CODE`](crate::triggers::SCHEMA_INVALID_TRIGGER_CODE).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::SchemaAdvisory;
use crate::errors::SchemaError;

use super::discovery::TriggerSource;

/// One schema trigger automatic discovery skipped, with the first failure
/// encountered while loading it.
///
/// A registry holds its findings in discovery order. Two findings report the
/// same trigger exactly when their [`identity`](Self::identity) is equal;
/// hosts deduplicate display by it, never by file name.
#[derive(Debug, Clone)]
pub struct InvalidTriggerFinding {
    source: TriggerSource,
    identity: TriggerSource,
    name: Option<String>,
    cause: Arc<SchemaError>,
    cause_path: Option<PathBuf>,
    position: Option<(usize, usize)>,
    /// Files a failed payload resolution read before it stopped; the
    /// registry's dependencies, so editing one refreshes the result.
    pub(crate) read: Vec<PathBuf>,
    /// Locations a failed payload resolution probed, present or absent; the
    /// registry's searched locations, so creating one refreshes the result.
    pub(crate) searched: Vec<PathBuf>,
}

impl InvalidTriggerFinding {
    /// Shared diagnostic code of every skipped-trigger warning.
    pub const CODE: &'static str = crate::triggers::SCHEMA_INVALID_TRIGGER_CODE;
    /// Diagnostic source family, shared with the schema advisories.
    pub const SOURCE: &'static str = SchemaAdvisory::SOURCE;

    /// The finding for `source`, skipped because of `cause`.
    ///
    /// `cause` is the underlying error, never a `TriggerLoad` wrapper. A
    /// [`SchemaError::TriggerEnvelopeYaml`] cause with a complete location
    /// gives the finding its [`position`](Self::position); a payload or import
    /// path the cause names gives its [`cause_path`](Self::cause_path).
    pub fn new(source: TriggerSource, cause: SchemaError) -> Self {
        let identity = match &source {
            TriggerSource::File(path) => {
                TriggerSource::File(biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.clone()))
            }
            embedded @ TriggerSource::Embedded { .. } => embedded.clone(),
        };
        let position = match &cause {
            SchemaError::TriggerEnvelopeYaml {
                line: Some(line),
                column: Some(column),
                ..
            } => Some((*line, *column)),
            _ => None,
        };
        let cause_path = match &identity {
            TriggerSource::File(trigger) => related_path(&cause, trigger),
            TriggerSource::Embedded { .. } => None,
        };
        Self {
            source,
            identity,
            name: None,
            cause: Arc::new(cause),
            cause_path,
            position,
            read: Vec::new(),
            searched: Vec::new(),
        }
    }

    /// This finding positioned, in the trigger file's text `positions`
    /// locates in, at the node its envelope or match-grammar cause is about,
    /// when it has no position yet.
    #[must_use]
    pub(crate) fn located_in(mut self, positions: &super::envelope::TriggerSourcePositions<'_>) -> Self {
        if self.position.is_none()
            && let Some(span) = positions.span(&self.cause)
        {
            self.position = Some(crate::line_col_of_offset(positions.source(), span.start));
        }
        self
    }

    /// This finding with the observations of the failed payload resolution.
    #[must_use]
    pub(crate) fn with_observations(mut self, read: Vec<PathBuf>, searched: Vec<PathBuf>) -> Self {
        self.read = read;
        self.searched = searched;
        self
    }

    /// This finding for a file whose `name` label is `name`, so its human
    /// message shows `name (path)`.
    #[must_use]
    pub(crate) fn with_name(mut self, name: Option<String>) -> Self {
        self.name = name;
        self
    }

    /// The skipped trigger: a schema-root file or an embedded bundle document.
    #[must_use]
    pub fn source(&self) -> &TriggerSource {
        &self.source
    }

    /// The valid `name` label the skipped file declares; it may be the
    /// duplicated name the cause reports.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The file as a human diagnostic names it: `name (source)` for a
    /// labeled file, its source alone otherwise.
    #[must_use]
    pub fn label(&self) -> String {
        match &self.name {
            Some(name) => format!("{name} ({})", self.source),
            None => self.source.to_string(),
        }
    }

    /// The trigger's full identity: its normalized path (see
    /// [`biscuit_file::canonicalize_simplified`]) for a file, the
    /// `(bundle, document)` pair for an embedded trigger.
    #[must_use]
    pub fn identity(&self) -> &TriggerSource {
        &self.identity
    }

    /// The first failure encountered while loading the trigger.
    #[must_use]
    pub fn cause(&self) -> &SchemaError {
        &self.cause
    }

    /// Consumes the finding into its cause.
    #[must_use]
    pub fn into_cause(self) -> Arc<SchemaError> {
        self.cause
    }

    /// The payload or import file the cause points into, when it is not the
    /// trigger file itself, in the spelling resolution reached it by.
    /// Through a chain of schema files it is the one that wrote the rejected
    /// schema. `None` when the cause names no file (a payload or import that
    /// does not exist), and always for an embedded trigger, whose documents
    /// are never host files.
    #[must_use]
    pub fn cause_path(&self) -> Option<&Path> {
        self.cause_path.as_deref()
    }

    /// The 1-based `(line, column)` in the trigger file of a malformed
    /// envelope's YAML error, or of the node an envelope or match-grammar
    /// error is about (the field a [`SchemaError::TriggerMatch`] or
    /// [`SchemaError::TriggerRenamed`] names, `match` for a vacuous or mixed
    /// match); `None` for every other cause.
    #[must_use]
    pub fn position(&self) -> Option<(usize, usize)> {
        self.position
    }

    #[allow(missing_docs)]
    #[must_use]
    pub fn code(&self) -> &'static str {
        Self::CODE
    }

    #[allow(missing_docs)]
    #[must_use]
    pub fn source_family(&self) -> &'static str {
        Self::SOURCE
    }

    /// The one-line explanation: the trigger (as [`Self::label`]), that it
    /// was ignored, and why.
    #[must_use]
    pub fn message(&self) -> String {
        let reason = reason(&self.cause);
        let label = self.label();
        match &self.cause_path {
            Some(path) if !reason.contains(&path.display().to_string()) => {
                format!("ignoring invalid schema trigger {label}: {reason} (in {})", path.display())
            }
            _ => format!("ignoring invalid schema trigger {label}: {reason}"),
        }
    }
}

impl PartialEq for InvalidTriggerFinding {
    /// Equal findings name the same trigger, cause text, and locations.
    fn eq(&self, other: &Self) -> bool {
        self.source == other.source
            && self.identity == other.identity
            && self.name == other.name
            && self.cause_path == other.cause_path
            && self.position == other.position
            && self.cause.to_string() == other.cause.to_string()
    }
}

/// The cause's own text, with a YAML error's location spelled out.
fn reason(cause: &SchemaError) -> String {
    match cause {
        SchemaError::TriggerEnvelopeYaml { message, line, column } => match (line, column) {
            (Some(line), Some(column)) => format!("not valid YAML at line {line}, column {column}: {message}"),
            _ => format!("not valid YAML: {message}"),
        },
        other => other.to_string(),
    }
}

/// The file other than `trigger` (the trigger's canonical identity) that
/// `cause` names as the failure's location: the payload or import a
/// resolution failure stopped in.
///
/// Every variant is classified, so a new one must decide whether it names a
/// file. A named-type failure names the file that wrote the reference, or,
/// for a reference written in the trigger, the import whose types were
/// searched. An unresolved template names the file defining its first slot
/// written in a file, and a refused slot value its slot's file. Variants without a typed path name none: a missing reference
/// (`NoMatch`, `Unresolved`) or a bundle-refused one (`BundleBoundary`,
/// whose target was never read) has no file to point at, and a chain or count
/// (`ReferenceCycle`, `ImportCycle`, `Aggregate`) is spelled out in the
/// message instead.
fn related_path(cause: &SchemaError, trigger: &Path) -> Option<PathBuf> {
    let path = match cause {
        SchemaError::Io { path, .. }
        | SchemaError::ReferencedSchema { path, .. }
        | SchemaError::SchemaDocument { path, .. }
        | SchemaError::CallableCatalog { path, .. }
        | SchemaError::NotASchemaDocument { path, .. }
        | SchemaError::UnsupportedJsonDialect { path, .. }
        | SchemaError::InvalidJsonSchema { path, .. } => path,
        SchemaError::TriggerPayloadCycle { payload_path, .. } => payload_path,
        SchemaError::NamespaceCategory(error) => &error.site.file,
        // A slot reached through an import names the file that defined it.
        SchemaError::UnresolvedSlots(unresolved) => unresolved.slots.iter().find_map(|slot| slot.origin.as_ref())?,
        // A refused slot value names the file the slot was written in.
        SchemaError::SlotResult { slot, .. } | SchemaError::SlotReadRefused { slot, .. } => slot.origin.as_ref()?,
        // A failed resolution names the file of the first slot it reports.
        SchemaError::SlotResolution(failure) => {
            let slot = match failure.error.as_ref() {
                crate::slots::SlotResolutionError::Refused(refused) => refused.first().map(|(slot, _)| slot),
                crate::slots::SlotResolutionError::Failed(failed) => failed.first().map(|(slot, _)| slot),
                crate::slots::SlotResolutionError::Schema(schema) => return related_path(schema, trigger),
                _ => None,
            };
            slot?.origin.as_ref()?
        }
        SchemaError::TriggerPayloadCompile { payload_path, .. }
        | SchemaError::TriggerPayloadNotMergeable { payload_path, .. } => payload_path.as_ref()?,
        SchemaError::UnknownNamedType { site, namespace, .. } => {
            return host_file(&site.source, trigger).or_else(|| host_file(namespace, trigger));
        }
        SchemaError::ConstraintConflict { site, .. } | SchemaError::UnionReference { site, .. } => {
            return host_file(&site.source, trigger);
        }
        SchemaError::NonDescendingCycle { cycles } => {
            let first = cycles.first()?.first()?;
            return host_file(&first.site.source, trigger);
        }
        // An operand written in the trigger names the file whose target
        // failed: the declaration it reached, or the cause's own file.
        SchemaError::InvalidCompositionTarget { site, definition, .. } => {
            return host_file(&site.source, trigger).or_else(|| host_file(&definition.source, trigger));
        }
        SchemaError::CompositionReference { site, source, .. } => {
            return host_file(&site.source, trigger).or_else(|| related_path(source, trigger));
        }
        SchemaError::ComposedMember { site, source } => {
            return host_file(&site.source, trigger).or_else(|| related_path(source, trigger));
        }
        SchemaError::TriggerLoad { source, .. } => return related_path(source, trigger),
        // Never a discovery finding: it is raised when a document's matches
        // meet, and names both triggers itself.
        SchemaError::HostTriggerConflict(conflict) => &conflict.second,
        SchemaError::Aggregate { .. }
        | SchemaError::Grammar { .. }
        | SchemaError::Convert { .. }
        | SchemaError::Unresolved { .. }
        | SchemaError::NoMatch { .. }
        | SchemaError::RemoteUnsupported { .. }
        | SchemaError::BundleBoundary { .. }
        | SchemaError::Baseline { .. }
        | SchemaError::BuildValidator { .. }
        | SchemaError::FrontmatterShape { .. }
        | SchemaError::ImportCycle { .. }
        | SchemaError::UnresolvedReference { .. }
        | SchemaError::UnsupportedMergeReference { .. }
        | SchemaError::ReferenceCycle { .. }
        | SchemaError::ReferenceDepthExceeded { .. }
        | SchemaError::InvalidExample { .. }
        | SchemaError::TriggerMatch { .. }
        | SchemaError::KindSelection { .. }
        | SchemaError::TriggerRenamed { .. }
        | SchemaError::TriggerEnvelopeYaml { .. }
        | SchemaError::TriggerForbiddenConstraint { .. }
        | SchemaError::TriggerMixedMapping { .. }
        | SchemaError::TriggerVacuousMatch
        | SchemaError::TriggerCaseFoldCollision { .. }
        | SchemaError::EmbeddedTriggerLoad { .. }
        | SchemaError::EmbeddedBundle { .. }
        | SchemaError::BareNameSiblingExists { .. }
        | SchemaError::TriggerSchemaReferenced { .. }
        | SchemaError::InvalidDefault { .. }
        | SchemaError::ConflictingDefaults { .. }
        | SchemaError::RecursiveDefault { .. } => return None,
    };
    other_file(path, trigger)
}

/// `source`'s host file when it is one other than `trigger`; never an
/// embedded document, which names no host file.
fn host_file(source: &crate::SchemaSourceId, trigger: &Path) -> Option<PathBuf> {
    match source {
        crate::SchemaSourceId::File(path) => other_file(path, trigger),
        crate::SchemaSourceId::InlineDocument
        | crate::SchemaSourceId::Embedded(_) => None,
    }
}

/// `path`, in the spelling the cause gave it, unless it is the file
/// `trigger` (the trigger's canonical identity) names. A cause spells a path
/// as resolution reached it, canonical or not, so the comparison is made on
/// canonical forms.
fn other_file(path: &Path, trigger: &Path) -> Option<PathBuf> {
    let canonical = biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf());
    (canonical != trigger).then(|| path.to_path_buf())
}
