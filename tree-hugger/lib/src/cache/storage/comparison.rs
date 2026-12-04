//! The `Comparison` section: a file's [`ComparisonFacts`] in positional
//! form, with byte ranges as `(start, end)` pairs. Path-free like every
//! section: declarations are matched to records by position and locator,
//! never by ID.

use serde::{Deserialize, Serialize};

use super::{DecodeError, record_locator};
use crate::change::{Atom, ComparisonFacts, DeclarationFacts, FileFacts, Fingerprint};
use crate::shared::{SymbolKindV2, SymbolRecord, SymbolScope};

/// The revision of the fact extraction a stored section was made by. A
/// change to how any fact is computed bumps it, so a section from earlier
/// code is refused and recomputed rather than compared with new facts.
pub(crate) const COMPARISON_REVISION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct StoredComparison {
    pub(crate) revision: u32,
    pub(crate) facts: StoredFacts,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum StoredFacts {
    Analyzable {
        declarations: Vec<StoredDeclaration>,
        /// `(hash, start, end)`.
        file_atoms: Vec<(u64, u32, u32)>,
        file_text: Fingerprint,
    },
    Unanalyzable {
        reason: String,
        byte: u32,
    },
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct StoredDeclaration {
    pub(crate) kind: SymbolKindV2,
    pub(crate) scope: SymbolScope,
    pub(crate) name: String,
    pub(crate) qualified_name: String,
    pub(crate) ordinal: u32,
    pub(crate) impl_trait: Option<String>,
    pub(crate) context: Option<Fingerprint>,
    pub(crate) parent: Option<u32>,
    pub(crate) declaration: (u32, u32),
    pub(crate) name_span: (u32, u32),
    pub(crate) doc_span: Option<(u32, u32)>,
    pub(crate) header: Fingerprint,
    pub(crate) body: Fingerprint,
    pub(crate) docs: Fingerprint,
    pub(crate) text: Fingerprint,
    pub(crate) body_significant: bool,
}

type Range = std::ops::Range<u32>;

fn pair(range: &Range) -> (u32, u32) {
    (range.start, range.end)
}

fn range((start, end): (u32, u32)) -> Result<Range, DecodeError> {
    if start > end {
        return Err(DecodeError::new("a comparison range that ends before it starts"));
    }
    Ok(start..end)
}

impl StoredComparison {
    pub(crate) fn encode(facts: &ComparisonFacts) -> Self {
        let facts = match facts {
            ComparisonFacts::Unanalyzable { reason, byte } => {
                StoredFacts::Unanalyzable { reason: reason.clone(), byte: *byte }
            }
            ComparisonFacts::Analyzable(facts) => StoredFacts::Analyzable {
                declarations: facts
                    .declarations
                    .iter()
                    .map(|declaration| StoredDeclaration {
                        kind: declaration.kind,
                        scope: declaration.scope,
                        name: declaration.name.clone(),
                        qualified_name: declaration.qualified_name.clone(),
                        ordinal: declaration.ordinal,
                        impl_trait: declaration.impl_trait.clone(),
                        context: declaration.context,
                        parent: declaration.parent,
                        declaration: pair(&declaration.declaration),
                        name_span: pair(&declaration.name_span),
                        doc_span: declaration.doc_span.as_ref().map(pair),
                        header: declaration.header,
                        body: declaration.body,
                        docs: declaration.docs,
                        text: declaration.text,
                        body_significant: declaration.body_significant,
                    })
                    .collect(),
                file_atoms: facts.file_atoms.iter().map(|atom| (atom.hash, atom.range.start, atom.range.end)).collect(),
                file_text: facts.file_text,
            },
        };
        Self { revision: COMPARISON_REVISION, facts }
    }

    /// The facts, after the checks that need no source: the revision,
    /// ordered ranges, a parent before its child, a name inside its
    /// declaration and a doc span ending inside it, file atoms in source
    /// order.
    pub(crate) fn decode(self) -> Result<ComparisonFacts, DecodeError> {
        if self.revision != COMPARISON_REVISION {
            return Err(DecodeError::new("a comparison section of another revision"));
        }
        let (declarations, file_atoms, file_text) = match self.facts {
            StoredFacts::Unanalyzable { reason, byte } => return Ok(ComparisonFacts::Unanalyzable { reason, byte }),
            StoredFacts::Analyzable { declarations, file_atoms, file_text } => (declarations, file_atoms, file_text),
        };
        let mut decoded = Vec::with_capacity(declarations.len());
        for (index, stored) in declarations.into_iter().enumerate() {
            let declaration = range(stored.declaration)?;
            let name_span = range(stored.name_span)?;
            let doc_span = stored.doc_span.map(range).transpose()?;
            if name_span.start < declaration.start || name_span.end > declaration.end {
                return Err(DecodeError::new("a comparison name span outside its declaration"));
            }
            if doc_span.as_ref().is_some_and(|doc| doc.end > declaration.end) {
                return Err(DecodeError::new("a comparison doc span past its declaration"));
            }
            if stored.parent.is_some_and(|parent| parent as usize >= index) {
                return Err(DecodeError::new("a comparison parent that is not an earlier declaration"));
            }
            if stored.impl_trait.is_some() && stored.context.is_none() {
                return Err(DecodeError::new("a comparison impl trait without its impl context"));
            }
            decoded.push(DeclarationFacts {
                kind: stored.kind,
                scope: stored.scope,
                name: stored.name,
                qualified_name: stored.qualified_name,
                ordinal: stored.ordinal,
                impl_trait: stored.impl_trait,
                context: stored.context,
                parent: stored.parent,
                declaration,
                name_span,
                doc_span,
                header: stored.header,
                body: stored.body,
                docs: stored.docs,
                text: stored.text,
                body_significant: stored.body_significant,
            });
        }
        let mut atoms = Vec::with_capacity(file_atoms.len());
        let mut last_end = 0;
        for (hash, start, end) in file_atoms {
            let range = range((start, end))?;
            if range.start < last_end || range.is_empty() {
                return Err(DecodeError::new("comparison file atoms out of source order"));
            }
            last_end = range.end;
            atoms.push(Atom { hash, range });
        }
        Ok(ComparisonFacts::Analyzable(FileFacts { declarations: decoded, file_atoms: atoms, file_text }))
    }
}

/// Checks `facts` against the source they describe and the records read
/// with them: every range within `source_len`, and the declarations of the
/// covered kinds (`kinds`, `None` for all) and read scopes (locals only when
/// `with_locals`) agreeing with `records`, in order, by kind, scope and
/// locator.
pub(crate) fn validate(
    facts: &ComparisonFacts,
    source_len: usize,
    records: &[SymbolRecord],
    kinds: Option<&std::collections::BTreeSet<SymbolKindV2>>,
    with_locals: bool,
) -> Result<(), &'static str> {
    let within = |range: &Range| range.end as usize <= source_len;
    let facts = match facts {
        ComparisonFacts::Unanalyzable { byte, .. } => {
            return if *byte as usize <= source_len { Ok(()) } else { Err("a comparison failure past the source") };
        }
        ComparisonFacts::Analyzable(facts) => facts,
    };
    let ranges_within = facts.declarations.iter().all(|declaration| {
        within(&declaration.declaration) && declaration.doc_span.as_ref().is_none_or(within)
    }) && facts.file_atoms.iter().all(|atom| within(&atom.range));
    if !ranges_within {
        return Err("a comparison range past the source");
    }
    let expected = facts.declarations.iter().filter(|declaration| {
        kinds.is_none_or(|kinds| kinds.contains(&declaration.kind))
            && (with_locals || declaration.scope != SymbolScope::Local)
    });
    let mut records = records.iter();
    for declaration in expected {
        let Some(record) = records.next() else {
            return Err("comparison declarations that disagree with the records");
        };
        let locator = record_locator(record).map_err(|_| "a record without a locator")?;
        if record.scope != declaration.scope
            || locator.kind != declaration.kind
            || locator.qualified_name != declaration.qualified_name
            || locator.ordinal != declaration.ordinal
        {
            return Err("comparison declarations that disagree with the records");
        }
    }
    if records.next().is_some() {
        return Err("comparison declarations that disagree with the records");
    }
    Ok(())
}
