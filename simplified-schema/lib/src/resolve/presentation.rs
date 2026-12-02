//! The editor's compatibility projection of shared named types.
//!
//! Ordinary preparation stores every value-reachable, acyclic, structured
//! named type as a definition, even one used once (see `graph`). An editor
//! presents an inline object as `object` and a stored one by its name and
//! body, so storing single-use types would change what a hover shows. Inside
//! [`with_legacy_sharing`], expansion keeps only the definitions that have
//! two or more distinct authored use sites — each identified by the
//! namespace it is written in, its source path, and its target — written at
//! the root or in a body a value reaches. Every other selected definition is
//! inlined, exactly as ordinary expansion inlines a use it cannot represent.
//!
//! The projection never changes successful ordinary preparation or a shipped
//! artifact: the graph records authored sites only while it is requested,
//! and an explicit `Sharing::Off` takes precedence over it.
//!
//! It also decides which error a failed preparation reports
//! ([`in_authored_order`]): a stored body is expanded and lowered after the
//! root, so its error could otherwise be reported after an error in a later
//! root property.

use std::{cell::Cell, collections::HashSet, sync::Arc};

use super::buffers;
use crate::simplified::{DefKey, SchemaSourceId, SchemaSourcePath};

thread_local! {
    static LEGACY_SHARING: Cell<bool> = const { Cell::new(false) };
    /// Whether an expansion on this thread selected an acyclic definition
    /// for storage since the innermost running [`in_authored_order`] began.
    static ACYCLIC_SELECTED: Cell<bool> = const { Cell::new(false) };
}

/// Records that automatic discovery selected an acyclic definition for
/// storage.
pub(super) fn note_acyclic_selection() {
    ACYCLIC_SELECTED.set(true);
}

/// Runs `attempt`, one whole preparation, and returns its outcome, unless
/// `failed` judges it a failure and an expansion in it selected an acyclic
/// definition for storage. `attempt` then runs once more under the
/// compatibility selection, which inlines a single-use body where it is
/// written, and that run's outcome is returned when it fails too: its first
/// error is the one the author meets first. A replay that succeeds means
/// storage itself broke preparation, so the original failure stays visible.
///
/// The replay reads the source texts `attempt` read, from the files it
/// selected (later edits on disk do not change which error is reported),
/// under the read guards and bundle in force, and records no observation
/// (`observed`): the attempt already recorded what the preparation reads. A replay, or a slot-value scope
/// resolving a pending template, runs `attempt` alone.
pub(crate) fn in_authored_order<T>(attempt: impl Fn() -> T, failed: impl Fn(&T) -> bool) -> T {
    if legacy_sharing() || crate::slots::active_values().is_some() {
        return attempt();
    }
    // WHY a thread-local flag: the selection is made inside `expand_imports`,
    // any number of nested resolutions below this boundary, and no error
    // carries it; a flag adds one store to a successful preparation.
    let selection = Selection::enter();
    let open = buffers::current();
    let (outcome, sources, selections) = buffers::recording_with_selections(&attempt);
    if !selection.selected() || !failed(&outcome) {
        return outcome;
    }
    crate::note_work!(ErrorOrderReplay);
    let mut retained = open;
    for (path, text) in &sources {
        retained.insert(path, Arc::clone(text));
    }
    retained.insert_selections(&selections);
    let replay = buffers::with(&retained, || super::observed::isolated(|| with_legacy_sharing(&attempt)));
    if failed(&replay) { replay } else { outcome }
}

/// One [`in_authored_order`] scope of [`ACYCLIC_SELECTED`]: it starts clear
/// and, when the scope ends (even by unwinding), an enclosing scope learns of
/// a selection made inside it.
struct Selection {
    outer: bool,
}

impl Selection {
    fn enter() -> Self {
        Self { outer: ACYCLIC_SELECTED.replace(false) }
    }

    fn selected(&self) -> bool {
        ACYCLIC_SELECTED.get()
    }
}

impl Drop for Selection {
    fn drop(&mut self) {
        ACYCLIC_SELECTED.set(self.outer || ACYCLIC_SELECTED.get());
    }
}

/// Runs `run` with the compatibility selection in force on this thread.
///
/// The previous mode is restored when `run` returns or unwinds, so scopes
/// nest.
pub fn with_legacy_sharing<T>(run: impl FnOnce() -> T) -> T {
    let _scope = Scope::enter(true);
    run()
}

/// Whether the compatibility selection is in force on this thread: for a
/// host whose own memo of a preparation must keep the two shapes apart.
#[must_use]
pub fn legacy_sharing() -> bool {
    LEGACY_SHARING.with(Cell::get)
}

struct Scope {
    previous: bool,
}

impl Scope {
    fn enter(on: bool) -> Self {
        Self {
            previous: LEGACY_SHARING.with(|mode| mode.replace(on)),
        }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        LEGACY_SHARING.with(|mode| mode.set(self.previous));
    }
}

/// One authored value reference: the body it is written in (`None` for the
/// root), its target node, and the namespace and path that wrote it.
pub(super) struct AuthoredSite {
    pub(super) from: Option<usize>,
    pub(super) to: usize,
    pub(super) source: SchemaSourceId,
    pub(super) path: SchemaSourcePath,
}

/// The members of `selected` with two or more distinct authored use sites
/// written at the root or in a `reachable` body.
///
/// `keys` maps each graph node to its definition key.
pub(super) fn retain_repeated<'k>(
    selected: &mut HashSet<DefKey>,
    sites: &[AuthoredSite],
    reachable: &[bool],
    keys: impl Fn(usize) -> &'k DefKey,
) {
    let mut seen = HashSet::new();
    let mut counts = vec![0usize; reachable.len()];
    for site in sites {
        if site.from.is_some_and(|from| !reachable[from]) {
            continue;
        }
        if seen.insert((site.to, &site.source, &site.path)) {
            counts[site.to] += 1;
        }
    }
    let repeated: HashSet<&DefKey> = (0..counts.len()).filter(|&node| counts[node] >= 2).map(keys).collect();
    selected.retain(|key| repeated.contains(key));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scopes_restore_the_previous_mode_and_nest() {
        assert!(!legacy_sharing());
        with_legacy_sharing(|| {
            assert!(legacy_sharing());
            with_legacy_sharing(|| assert!(legacy_sharing()));
            assert!(legacy_sharing(), "an inner scope restores the outer mode");
        });
        assert!(!legacy_sharing());
    }

    #[test]
    fn a_panicking_scope_restores_the_previous_mode() {
        let caught = std::panic::catch_unwind(|| with_legacy_sharing(|| panic!("inside")));
        assert!(caught.is_err());
        assert!(!legacy_sharing());
    }
}
