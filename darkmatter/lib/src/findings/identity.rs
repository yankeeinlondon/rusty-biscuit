//! Which occurrence a finding reports, and its cause.
//!
//! Two stages can meet one problem: the reference check reports a missing
//! inclusion, and composition, which recovers it, warns about the same
//! inclusion again. Their rendered records differ (grade, message, hint), and
//! two different inclusions can render identically (two list entries naming
//! the same file, two inclusions of one child). So the rendered record is not
//! the identity. A [`FindingKey`] is: the occurrence (the document, the slot
//! in it, the enclosing inclusion slots, and the position among findings that
//! agree on all of those) plus a typed [`Cause`].
//!
//! The slot parts are recorded where the traversal meets the construct (the
//! reference graph's trail steps, composition's [`InclusionSite`]); the
//! ordinal is numbered over one traversal's findings with
//! [`number_occurrences`], which every batch projection calls. A
//! [`FindingSink`](super::FindingSink) keys on `(subject, key)`.
//!
//! The key is never serialized: data outputs keep their shape, and the
//! authored line and column stay display attributes.
//!
//! [`InclusionSite`]: crate::markdown::compose::transclusion::InclusionSite

use crate::markdown::compose::ComposeSource;

/// The identity of one finding: its occurrence and its cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindingKey {
    occurrence: Occurrence,
    cause: Cause,
}

/// Where a finding occurs: a slot of a document, reached through `enclosing`
/// inclusion slots, outermost first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    document: ComposeSource,
    slot: Slot,
    enclosing: Vec<EnclosingSlot>,
    /// The position of this finding among the earlier findings of the same
    /// traversal that agree on everything else: copies a `::map` repeats from
    /// one directive, or entries of one supplied list, share every other
    /// coordinate.
    ordinal: usize,
}

/// One inclusion on the way to a finding's document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnclosingSlot {
    /// The including document.
    pub file: ComposeSource,
    /// The inclusion's slot in it.
    pub slot: Slot,
}

/// A construct's slot in its document.
///
/// The slot is not the supplier of its value: a `prologue:` a setter wrote is
/// still the document's `prologue` slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    /// Authored text at this byte offset of the document's file.
    Authored(usize),
    /// Text an expression or command inserted, at this byte offset of the
    /// construct that inserted it.
    Inserted(usize),
    /// A `prologue:` or `epilogue:` value no authored position proves (a
    /// supplied value, or one the locator could not place).
    Section(SectionKey),
    /// A construct only its one-based line places.
    Line(usize),
    /// A construct no traversal could place.
    Unplaced,
}

/// The frontmatter key of a section inclusion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionKey {
    #[allow(missing_docs)]
    Prologue,
    #[allow(missing_docs)]
    Epilogue,
}

impl SectionKey {
    /// The section named by a frontmatter key or construct phrase
    /// (`prologue`, `prologue:`); `None` for any other.
    pub fn named(name: &str) -> Option<Self> {
        match name.trim_end_matches(':') {
            "prologue" => Some(Self::Prologue),
            "epilogue" => Some(Self::Epilogue),
            _ => None,
        }
    }
}

/// What went wrong, typed: the part of a finding's identity that tells two
/// problems at one occurrence apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// A reference-family problem (`dm.reference.*`) with this code, about
    /// the reference spelled `reference`, when the producer knows it.
    Reference {
        #[allow(missing_docs)]
        code: String,
        #[allow(missing_docs)]
        reference: Option<String>,
    },
    /// A finding with no typed cause, identified by what it renders. Only a
    /// collector that must keep repeated records apart assigns it
    /// ([`FindingKey::rendered`]).
    Rendered {
        #[allow(missing_docs)]
        code: String,
        #[allow(missing_docs)]
        message: String,
        /// The displayed line and column.
        position: Option<(usize, Option<usize>)>,
        #[allow(missing_docs)]
        trail: super::Trail,
    },
}

impl FindingKey {
    /// The key of `cause` at `slot` of `document`, reached through
    /// `enclosing` (outermost first). Its ordinal is zero until
    /// [`number_occurrences`] numbers the traversal it belongs to.
    pub fn new(document: ComposeSource, slot: Slot, enclosing: Vec<EnclosingSlot>, cause: Cause) -> Self {
        Self { occurrence: Occurrence { document, slot, enclosing, ordinal: 0 }, cause }
    }

    /// Reference traversal and composition can reach one local document
    /// through different path spellings. Match local aliases in the key
    /// while preserving the paths and inclusion sites the report displays.
    pub(crate) fn for_reference(
        document: ComposeSource, slot: Slot, enclosing: Vec<EnclosingSlot>,
        code: &str, reference: Option<String>,
    ) -> Self {
        Self::new(document, slot, enclosing, Cause::Reference { code: code.to_string(), reference }).with_local_aliases_resolved()
    }

    /// This key with its local absolute paths canonicalized, so it equals
    /// the key [`for_reference`](Self::for_reference) gives the same
    /// occurrence reached through a symbolic link.
    pub(crate) fn with_local_aliases_resolved(mut self) -> Self {
        fn canonicalize(source: &mut ComposeSource) {
            let ComposeSource::File(path) = source else { return; };
            #[cfg(windows)]
            {
                use std::path::{Component, Prefix};

                // Canonicalizing a UNC name can contact its server.
                let disk = matches!(path.components().next(), Some(Component::Prefix(prefix))
                    if matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)));
                if !disk {
                    return;
                }
            }
            if path.is_absolute() && let Ok(canonical) = biscuit_file::canonicalize_simplified(path) {
                *path = canonical;
            }
        }

        canonicalize(&mut self.occurrence.document);
        for step in &mut self.occurrence.enclosing {
            canonicalize(&mut step.file);
        }
        self
    }

    /// A key for a record no producer identified, from what it renders: its
    /// code, message, file, position, and trail. Two such records are one
    /// finding only when they render alike and hold the same ordinal.
    pub fn rendered(diagnostic: &super::Diagnostic) -> Self {
        let source = diagnostic.source.as_ref();
        let document = match source.and_then(|source| source.file.clone()) {
            Some(file) => ComposeSource::File(file),
            None => ComposeSource::Unknown,
        };
        let slot = diagnostic.span.as_ref().map_or(Slot::Unplaced, |span| Slot::Authored(span.start));
        Self::new(
            document,
            slot,
            Vec::new(),
            Cause::Rendered {
                code: diagnostic.code.clone(),
                message: diagnostic.message.clone(),
                position: source.and_then(|source| source.line.map(|line| (line, source.column))),
                trail: diagnostic.trail.clone(),
            },
        )
    }

    /// The key of a reference record whose producer located it but met it
    /// outside a reference traversal (a host's document reference, a
    /// composition failure's target): its file, its slot (span, else line),
    /// the inclusions its trail names, its code, and the reference it names.
    /// Use the paths supplied by the producer without opening them.
    pub fn of_reference(diagnostic: &super::Diagnostic) -> Self {
        let source = diagnostic.source.as_ref();
        let document = match source.and_then(|source| source.file.clone()) {
            Some(file) => ComposeSource::File(file),
            None => ComposeSource::Unknown,
        };
        let slot = match (&diagnostic.span, source.and_then(|source| source.line)) {
            (Some(span), _) if source.is_some_and(|source| source.inserted) => Slot::Inserted(span.start),
            (Some(span), _) => Slot::Authored(span.start),
            (None, Some(line)) => Slot::Line(line),
            (None, None) => Slot::Unplaced,
        };
        let enclosing = diagnostic
            .trail
            .frames()
            .iter()
            .filter_map(|frame| match frame {
                super::TrailFrame::Included { file, line } => {
                    Some(EnclosingSlot { file: file.clone(), slot: line.map_or(Slot::Unplaced, Slot::Line) })
                }
                _ => None,
            })
            .collect();
        let reference = diagnostic.reference_details.as_ref().and_then(|details| details.reference.clone());
        Self::new(document, slot, enclosing, Cause::Reference { code: diagnostic.code.clone(), reference })
    }

    #[allow(missing_docs)]
    pub fn occurrence(&self) -> &Occurrence {
        &self.occurrence
    }

    #[allow(missing_docs)]
    pub fn cause(&self) -> &Cause {
        &self.cause
    }

    /// Whether `self` and `other` name one occurrence and cause, ordinal
    /// aside.
    fn same_base(&self, other: &Self) -> bool {
        self.cause == other.cause
            && self.occurrence.document == other.occurrence.document
            && self.occurrence.slot == other.occurrence.slot
            && self.occurrence.enclosing == other.occurrence.enclosing
    }
}

#[allow(missing_docs)]
impl Occurrence {
    pub fn document(&self) -> &ComposeSource {
        &self.document
    }

    pub fn slot(&self) -> Slot {
        self.slot
    }

    pub fn enclosing(&self) -> &[EnclosingSlot] {
        &self.enclosing
    }

    pub fn ordinal(&self) -> usize {
        self.ordinal
    }
}

/// A diagnostic's identity, when its producer assigned one.
///
/// Not part of a record's equality: two records compare by what they render,
/// and the [`FindingSink`](super::FindingSink) compares identities itself.
#[derive(Debug, Clone, Default)]
pub struct FindingIdentity(Option<FindingKey>);

impl FindingIdentity {
    /// No identity: the sink falls back to comparing rendered records.
    pub const NONE: Self = Self(None);

    #[allow(missing_docs)]
    pub fn key(&self) -> Option<&FindingKey> {
        self.0.as_ref()
    }

    #[allow(missing_docs)]
    pub fn is_some(&self) -> bool {
        self.0.is_some()
    }
}

impl From<FindingKey> for FindingIdentity {
    fn from(key: FindingKey) -> Self {
        Self(Some(key))
    }
}

impl From<Option<FindingKey>> for FindingIdentity {
    fn from(key: Option<FindingKey>) -> Self {
        Self(key)
    }
}

impl PartialEq for FindingIdentity {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for FindingIdentity {}

/// Numbers the keyed findings of one traversal: each takes the count of
/// earlier findings in `findings` with the same occurrence and cause as its
/// ordinal, so repeated occurrences stay apart and the same occurrence met by
/// another traversal (numbered the same way) is the same finding.
pub fn number_occurrences<'a>(findings: impl IntoIterator<Item = &'a mut super::Diagnostic>) {
    let mut seen: Vec<(FindingKey, usize)> = Vec::new();
    for finding in findings {
        let Some(key) = finding.identity.0.as_mut() else { continue };
        key.occurrence.ordinal = match seen.iter_mut().find(|(held, _)| held.same_base(key)) {
            Some((_, count)) => {
                *count += 1;
                *count - 1
            }
            None => {
                seen.push((key.clone(), 1));
                0
            }
        };
    }
}

/// Gives each of `findings` with no identity its [`FindingKey::rendered`]
/// key, then numbers them all ([`number_occurrences`]): for a collector whose
/// batches must keep repeated rendered records apart.
pub fn number_rendered<'a>(findings: impl IntoIterator<Item = &'a mut super::Diagnostic>) {
    let mut findings: Vec<&mut super::Diagnostic> = findings.into_iter().collect();
    for finding in &mut findings {
        if !finding.identity.is_some() {
            finding.identity = FindingKey::rendered(finding).into();
        }
    }
    number_occurrences(findings);
}
