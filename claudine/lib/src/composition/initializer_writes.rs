//! What a lifecycle stack's file-writing side effects write, as a dry run
//! declares it without running them.
//!
//! [`darkmatter::lifecycle::created_files`] lists the writes a parsed stack
//! names. A dry run turns them into observations two ways: the frontmatter
//! keys a stack rewrites in the document that runs it
//! ([`writes_to_document`]), which a live run rereads afterwards, and the
//! files a stack writes before a later reader ([`declare_writes`]), with
//! the affected keys for a document that reader composes from a cached copy.

use std::collections::BTreeSet;
use std::path::Path;

use biscuit_file::{FileResolutionContext, PathIdentity};
use darkmatter::lifecycle::CreatedFile;
use darkmatter::markdown::compose::passive::{DeferralReason, InitializerChange, PassiveSession};

/// The frontmatter keys a stack's frontmatter verbs write into one document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentWrites {
    /// Each key a verb writes (`set_frontmatter: [doc.md, ready, true]` →
    /// `ready`), as its operand names it.
    pub keys: BTreeSet<String>,
    /// Whether a verb writing the document names keys known only when it
    /// runs (a templated key, a `merge_frontmatter` of a value that is not
    /// an object literal): any of the document's values may change.
    pub unknown_keys: bool,
}

impl DocumentWrites {
    /// Whether no verb writes the document.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.keys.is_empty() && !self.unknown_keys
    }
}

/// The frontmatter keys `created` (one stack's writes) rewrites in the
/// document at `document`, which runs the stack in `context` under the
/// mutation root `mutation_root`. A write counts when its destination
/// resolves to that document, or, for a destination known only when the
/// event runs, when the locations it may name
/// ([`CreatedFile::pattern`]) include it: the dry run cannot prove it
/// names another file. An action under a `when:` counts too.
#[must_use]
pub fn writes_to_document(created: &[CreatedFile], document: &Path, context: &FileResolutionContext, mutation_root: &Path) -> DocumentWrites {
    let identity = |path: &Path| PathIdentity::new(&biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf()));
    let own = identity(document);
    let mut writes = DocumentWrites::default();
    for write in created.iter().filter(|write| write.change() == InitializerChange::ChangesExisting) {
        let targets_document = if write.template {
            write.pattern(document, context, mutation_root).is_some_and(|pattern| pattern.matches(document))
        } else {
            write.target(document, context, mutation_root).is_some_and(|target| identity(&target) == own)
        };
        if !targets_document {
            continue;
        }
        match &write.properties {
            Some(keys) => writes.keys.extend(keys.iter().cloned()),
            None => writes.unknown_keys = true,
        }
    }
    writes
}

/// Declares on `session` each file `created` (one stack's writes, authored
/// in the document at `source`) writes, with the effect each makes: a
/// literal destination resolved as the effect resolves it, a templated one
/// as every location its fixed text allows ([`CreatedFile::pattern`]),
/// since a value the stack reads is known only when it runs. A destination
/// the effect refuses (outside `mutation_root`) is not declared. A
/// frontmatter write also records the keys a later composition would reread.
pub fn declare_writes(session: &PassiveSession, created: &[CreatedFile], source: &Path, context: &FileResolutionContext, mutation_root: &Path) {
    for write in created {
        let reason = DeferralReason::CreatedAtLaunch { path: write.reference.clone() };
        let fields = write.properties.iter().flatten().map(|key| Some(key.as_str()))
            .chain(write.properties.is_none().then_some(None));
        let field_reason = |key: Option<&str>| match key {
            Some(name) => DeferralReason::WrittenAtLaunch { name: name.to_string() },
            None => DeferralReason::ChangedAtLaunch { path: write.reference.clone() },
        };
        if write.template {
            if let Some(pattern) = write.pattern(source, context, mutation_root) {
                for key in fields {
                    session.declare_unresolved_rewrite(pattern.clone(), key, field_reason(key));
                }
                session.declare_unresolved_write(pattern, write.change(), reason);
            }
        } else if let Some(target) = write.target(source, context, mutation_root) {
            for key in fields {
                session.declare_rewritten_field(&target, key, field_reason(key));
            }
            session.declare_initializer_write(&target, write.change(), reason);
        }
    }
}
