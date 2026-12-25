//! What the invocation document's own `initialize` leaves for every later
//! check: the one post-initialize state the passive check reads.
//!
//! A real `compose`, `inline-compose`, or `sequence` runs the root's
//! `initialize` before it reads anything else, so a check made after that
//! point must judge the state the run then holds. Two runs reach the check:
//!
//! - a dry run, where `initialize` has not run: a key it assigns or a field
//!   it rewrites in the document is known only at launch, and every check
//!   that reads one is `not checked`, never judged on the value written
//!   before the run ([`RootInitialize::pending`]);
//! - a real sequence that stopped at preflight ([`super::RunState`]), where it
//!   has run: what it assigned is among the check's values and what it wrote
//!   is on disk, so nothing is deferred on its account
//!   ([`RootInitialize::ran`]).
//!
//! Whether a `set` reaches the document's own composition depends on the
//! route: a sequence composes every pass over the run's state, and so does a
//! looping `compose` or `inline-compose` (its first pass included), while a
//! `compose` or `inline-compose` without a loop composes the document and the
//! caller's values alone ([`RootInitialize::composed_with_run_state`]).
//!
//! The keys come from one derivation ([`RootInitialize::pending`]); no other
//! check reads the root's `initialize` stack (a source guard,
//! `cli/tests/l1/document_check_initialize_guard.rs`, keeps it so).

use std::collections::{BTreeSet, HashSet};

use claudine::composition::ResolvedCompositionSource;
use claudine::composition::initializer_writes::DocumentWrites;

/// The root's `initialize`, as every check after it reads it: what it
/// leaves known only at launch.
#[derive(Debug, Clone, Default)]
pub(super) struct RootInitialize {
    /// Every key a `set` in the stack writes, in any branch.
    assigned: HashSet<String>,
    /// The fields its frontmatter verbs rewrite in the root itself, and the
    /// `assigned` keys a looping standalone root composes with.
    rewrites: DocumentWrites,
    /// The keys whose assigned value the root composes over a caller's own.
    over_caller: HashSet<String>,
}

impl RootInitialize {
    /// The stack of `root` before it runs: the keys its parsed `set`
    /// actions write, mapping and call alike. A stack that does not parse
    /// assigns nothing here; its failure is the check's own row. Its rewrites
    /// of the root are added by [`Self::with_rewrites`] once their
    /// destinations resolve.
    pub(super) fn pending(root: &ResolvedCompositionSource) -> Self {
        let mut assigned = HashSet::new();
        let frontmatter = root.markdown.frontmatter().as_map();
        if frontmatter.contains_key("initialize")
            && let Ok(config) = claudine::composition::parse_lifecycle_config(
                &serde_json::Value::Object(frontmatter.iter().map(|(key, value)| (key.clone(), value.clone())).collect()),
                &root.resolved_path,
            )
        {
            claudine::composition::collect_written_keys(config.stack(claudine::composition::LifecycleSignal::Initialize), &mut assigned);
        }
        Self { assigned, ..Self::default() }
    }

    /// The stack after it ran: its values are the check's own and its files
    /// exist, so nothing waits for launch on its account.
    pub(super) fn ran() -> Self {
        Self::default()
    }

    /// The same stack in a `compose` or `inline-compose` of a looping `root`,
    /// whose every pass composes the run's state over the document and the
    /// caller's values: each assigned key is a field of the root known only
    /// at launch, a caller's value for it included. A root with no `loop`
    /// is unchanged.
    #[must_use]
    pub(super) fn composed_with_run_state(mut self, root: &ResolvedCompositionSource) -> Self {
        if root.markdown.frontmatter().as_map().contains_key("loop") {
            self.rewrites.keys.extend(self.assigned.iter().cloned());
            self.over_caller.clone_from(&self.assigned);
        }
        self
    }

    /// The assigned keys whose value a composition reads: every one in a
    /// `sequence`, and a looping standalone root's
    /// ([`Self::composed_with_run_state`]); none for a standalone root with
    /// no loop.
    pub(super) fn composed_assignments(&self, sequence: bool) -> impl Iterator<Item = &String> {
        if sequence { &self.assigned } else { &self.over_caller }.iter()
    }

    /// Whether the root composes the value assigned to `key` even when the
    /// caller supplied one.
    pub(super) fn replaces_caller_value(&self, key: &str) -> bool {
        self.over_caller.contains(key)
    }

    /// The same stack, rewriting `rewrites` in the root.
    #[must_use]
    pub(super) fn with_rewrites(self, rewrites: DocumentWrites) -> Self {
        Self { rewrites, ..self }
    }

    /// Whether the stack assigns `key` at launch.
    pub(super) fn assigns(&self, key: &str) -> bool {
        self.assigned.contains(key)
    }

    /// The keys the stack assigns at launch.
    pub(super) fn assigned(&self) -> impl Iterator<Item = &String> {
        self.assigned.iter()
    }

    /// The root's fields the stack rewrites at launch.
    pub(super) fn rewrites(&self) -> &DocumentWrites {
        &self.rewrites
    }

    /// What Phase 1c's probe of a root step reads as known only at launch:
    /// the keys the stack assigns, and the run token. The step's position
    /// and its empty outputs are the probe's own.
    pub(super) fn probe_written(&self) -> Vec<String> {
        let mut written: BTreeSet<String> = self.assigned.iter().cloned().collect();
        written.insert("seq.run_id".to_string());
        written.into_iter().collect()
    }
}

/// What a called prompt's own `initialize` rewrites in the prompt's file
/// (`set_frontmatter: [./needs.md, summary, ready]` in `needs.md` →
/// `summary`). A sequence task fires that event at its turn and then judges,
/// composes, and admits the reread, so each such key is known only at
/// launch. A stack with a file effect whose destinations cannot be resolved
/// (no observed launch) writes nothing: that run fails first.
pub(super) fn own_rewrites(document: &ResolvedCompositionSource, invocation: &claudine::invocation_context::InvocationContext) -> DocumentWrites {
    let frontmatter = document.markdown.frontmatter().as_map();
    if !frontmatter.contains_key("initialize") {
        return DocumentWrites::default();
    }
    let Ok(config) = claudine::composition::parse_lifecycle_config(
        &serde_json::Value::Object(frontmatter.iter().map(|(key, value)| (key.clone(), value.clone())).collect()),
        &document.resolved_path,
    ) else {
        return DocumentWrites::default();
    };
    let Ok(source) = invocation.derive_composition_source(document) else { return DocumentWrites::default() };
    let context = source.file_resolution_context();
    let Ok(mutation_root) = claudine::invocation_context::lifecycle_mutation_root(Some(invocation), context) else {
        return DocumentWrites::default();
    };
    let created = darkmatter::lifecycle::created_files(config.stack(claudine::composition::LifecycleSignal::Initialize));
    claudine::composition::initializer_writes::writes_to_document(&created, &document.resolved_path, context, mutation_root)
}
