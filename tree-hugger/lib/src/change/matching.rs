//! Pairing one file's base declarations with its current ones, the change
//! classes of each pair, rename hints and the file-level hunks.
//!
//! Matching ignores location: declarations are grouped by kind, in-file
//! qualified name and the written trait of their enclosing implementation,
//! so an ordinal shifted by an inserted `impl` still pairs. Within a group,
//! equal declaration fingerprints pair first (ties broken by documentation,
//! then by owned source text, then by source order), then equal headers,
//! then the leftovers in source order.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use gix_imara_diff::{Algorithm, Diff, InternedInput};

use super::facts::{Atom, DeclarationFacts, FileFacts};
use crate::shared::{SymbolKindV2, SymbolScope};

/// What changed in a matched declaration, in report order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeClass {
    /// The header differs (name aside): parameters, return type, generics,
    /// modifiers, visibility, declared relations, a field's type or a
    /// variant's payload.
    Signature,
    /// The declaration's own implementation differs.
    Body,
    /// The attached documentation differs.
    Docs,
    /// Only whitespace or ordinary comments differ.
    Formatting,
}

/// The pairing of one file's declarations.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Matches {
    /// `(base, current)` indexes of paired declarations, in current order.
    pub(crate) pairs: Vec<(usize, usize)>,
    /// Unpaired base indexes, in base order.
    pub(crate) removed: Vec<usize>,
    /// Unpaired current indexes, in current order.
    pub(crate) added: Vec<usize>,
}

/// Which declarations a comparison pairs: the items and members, or
/// separately the locals. A local comparison never subtracts anything from
/// the item or member that contains it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tier {
    Primary,
    Local,
}

impl Tier {
    fn admits(self, scope: SymbolScope) -> bool {
        match self {
            Self::Primary => scope != SymbolScope::Local,
            Self::Local => scope == SymbolScope::Local,
        }
    }
}

type GroupKey<'a> = (SymbolKindV2, &'a str, Option<&'a str>);

fn group_key(facts: &DeclarationFacts) -> GroupKey<'_> {
    (facts.kind, facts.qualified_name.as_str(), facts.impl_trait.as_deref())
}

/// Pairs `base` with `current`, both in source order, among the
/// declarations of `tier`.
pub(crate) fn match_declarations(base: &[DeclarationFacts], current: &[DeclarationFacts], tier: Tier) -> Matches {
    let mut groups: BTreeMap<GroupKey<'_>, (Vec<usize>, Vec<usize>)> = BTreeMap::new();
    for (index, facts) in base.iter().enumerate().filter(|(_, facts)| tier.admits(facts.scope)) {
        groups.entry(group_key(facts)).or_default().0.push(index);
    }
    for (index, facts) in current.iter().enumerate().filter(|(_, facts)| tier.admits(facts.scope)) {
        groups.entry(group_key(facts)).or_default().1.push(index);
    }

    let mut matches = Matches::default();
    for (old, new) in groups.into_values() {
        let mut old_taken = vec![false; old.len()];
        let mut new_taken = vec![false; new.len()];
        let pair = |matches: &mut Matches, o: usize, n: usize, old_taken: &mut [bool], new_taken: &mut [bool]| {
            old_taken[o] = true;
            new_taken[n] = true;
            matches.pairs.push((old[o], new[n]));
        };

        // Equal declaration fingerprints, preferring the candidate whose
        // documentation and owned text also agree, so inserting a duplicate
        // never moves another declaration's docs.
        for o in 0..old.len() {
            let left = &base[old[o]];
            let candidates = (0..new.len()).filter(|&n| {
                !new_taken[n] && current[new[n]].header == left.header && current[new[n]].body == left.body
            });
            let best = candidates.min_by_key(|&n| {
                let right = &current[new[n]];
                let docs = right.docs == left.docs;
                let text = right.text == left.text;
                (!(docs && text), !docs, !text, n)
            });
            if let Some(n) = best {
                pair(&mut matches, o, n, &mut old_taken, &mut new_taken);
            }
        }
        // Equal headers.
        for o in 0..old.len() {
            if old_taken[o] {
                continue;
            }
            let header = base[old[o]].header;
            if let Some(n) = (0..new.len()).find(|&n| !new_taken[n] && current[new[n]].header == header) {
                pair(&mut matches, o, n, &mut old_taken, &mut new_taken);
            }
        }
        // The leftovers, in source order.
        let left: Vec<usize> = (0..old.len()).filter(|&o| !old_taken[o]).collect();
        let right: Vec<usize> = (0..new.len()).filter(|&n| !new_taken[n]).collect();
        for (&o, &n) in left.iter().zip(&right) {
            pair(&mut matches, o, n, &mut old_taken, &mut new_taken);
        }
        matches.removed.extend((0..old.len()).filter(|&o| !old_taken[o]).map(|o| old[o]));
        matches.added.extend((0..new.len()).filter(|&n| !new_taken[n]).map(|n| new[n]));
    }
    matches.pairs.sort_by_key(|&(_, current)| current);
    matches.removed.sort_unstable();
    matches.added.sort_unstable();
    matches
}

/// The classes of a matched pair, ordered `signature`, `body`, `docs`;
/// `[formatting]` when only the owned text differs; empty when nothing
/// does.
pub(crate) fn classes(base: &DeclarationFacts, current: &DeclarationFacts) -> Vec<ChangeClass> {
    let mut classes = Vec::new();
    if base.header != current.header {
        classes.push(ChangeClass::Signature);
    }
    if base.body != current.body {
        classes.push(ChangeClass::Body);
    }
    if base.docs != current.docs {
        classes.push(ChangeClass::Docs);
    }
    if classes.is_empty() && base.text != current.text {
        classes.push(ChangeClass::Formatting);
    }
    classes
}

/// Rename hints: `(removed, added)` index pairs where exactly one removed
/// and one added declaration share their kind, enclosing context (matched
/// parent and written implementation) and a nonempty body fingerprint.
pub(crate) fn rename_hints(
    base: &[DeclarationFacts],
    current: &[DeclarationFacts],
    matches: &Matches,
) -> Vec<(usize, usize)> {
    let parent_pairs: HashMap<usize, usize> = matches.pairs.iter().copied().collect();
    // The base parent stands for its pair; a parent added on the current
    // side matches no removed declaration's parent.
    type Context<'a> = (SymbolKindV2, Option<usize>, Option<&'a str>, Option<super::facts::Fingerprint>, super::facts::Fingerprint);
    let mut buckets: HashMap<Context<'_>, (Vec<usize>, Vec<usize>)> = HashMap::new();
    for &old in &matches.removed {
        let facts = &base[old];
        if !facts.body_significant {
            continue;
        }
        let parent = match facts.parent {
            None => None,
            Some(parent) => match parent_pairs.get(&(parent as usize)) {
                Some(&current_parent) => Some(current_parent),
                None => continue,
            },
        };
        buckets
            .entry((facts.kind, parent, facts.impl_trait.as_deref(), facts.context, facts.body))
            .or_default()
            .0
            .push(old);
    }
    let current_parents: std::collections::HashSet<usize> = parent_pairs.values().copied().collect();
    for &new in &matches.added {
        let facts = &current[new];
        if !facts.body_significant {
            continue;
        }
        let parent = match facts.parent {
            None => None,
            Some(parent) if current_parents.contains(&(parent as usize)) => Some(parent as usize),
            Some(_) => continue,
        };
        if let Some(bucket) =
            buckets.get_mut(&(facts.kind, parent, facts.impl_trait.as_deref(), facts.context, facts.body))
        {
            bucket.1.push(new);
        }
    }
    let mut hints: Vec<(usize, usize)> = buckets
        .into_values()
        .filter(|(old, new)| old.len() == 1 && new.len() == 1)
        .map(|(old, new)| (old[0], new[0]))
        .collect();
    hints.sort_unstable();
    hints
}

/// The changed source outside every item and member: the byte ranges of
/// each side's differing atoms, merged per hunk. `None` when the atom
/// sequences agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileHunks {
    pub(crate) base: Vec<Range<u32>>,
    pub(crate) current: Vec<Range<u32>>,
}

/// Diffs the uncovered syntax atoms of the two sides (an absent side has
/// none) with Histogram hunks.
pub(crate) fn file_hunks(base: Option<&FileFacts>, current: Option<&FileFacts>) -> Option<FileHunks> {
    let empty: &[Atom] = &[];
    let before = base.map_or(empty, |facts| facts.file_atoms.as_slice());
    let after = current.map_or(empty, |facts| facts.file_atoms.as_slice());
    if before.len() == after.len() && before.iter().zip(after).all(|(left, right)| left.hash == right.hash) {
        return None;
    }
    let mut input = InternedInput::default();
    input.update_before(before.iter().map(|atom| atom.hash));
    input.update_after(after.iter().map(|atom| atom.hash));
    let diff = Diff::compute(Algorithm::Histogram, &input);
    let mut hunks = FileHunks { base: Vec::new(), current: Vec::new() };
    for hunk in diff.hunks() {
        if let Some(range) = span_of(before, hunk.before) {
            hunks.base.push(range);
        }
        if let Some(range) = span_of(after, hunk.after) {
            hunks.current.push(range);
        }
    }
    (!hunks.base.is_empty() || !hunks.current.is_empty()).then_some(hunks)
}

fn span_of(atoms: &[Atom], tokens: Range<u32>) -> Option<Range<u32>> {
    if tokens.is_empty() {
        return None;
    }
    let first = atoms.get(tokens.start as usize)?;
    let last = atoms.get(tokens.end as usize - 1)?;
    Some(first.range.start..last.range.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fp(byte: u8) -> [u8; 32] {
        [byte; 32]
    }

    fn decl(name: &str, header: u8, body: u8, docs: u8) -> DeclarationFacts {
        DeclarationFacts {
            kind: SymbolKindV2::Function,
            scope: SymbolScope::Item,
            name: name.to_string(),
            qualified_name: name.to_string(),
            ordinal: 0,
            impl_trait: None,
            context: None,
            parent: None,
            declaration: 0..1,
            name_span: 0..1,
            doc_span: None,
            header: fp(header),
            body: fp(body),
            docs: fp(docs),
            text: fp(header ^ body ^ docs),
            body_significant: true,
        }
    }

    #[test]
    fn an_inserted_twin_pairs_the_unchanged_declaration_and_adds_one() {
        let base = vec![decl("f", 1, 1, 0)];
        let current = vec![decl("f", 2, 2, 0), decl("f", 1, 1, 0)];
        let matches = match_declarations(&base, &current, Tier::Primary);
        assert_eq!(matches.pairs, [(0, 1)]);
        assert_eq!(matches.added, [0]);
        assert!(matches.removed.is_empty());
    }

    #[test]
    fn equal_fingerprints_prefer_the_twin_with_the_same_docs() {
        let base = vec![decl("f", 1, 1, 7)];
        let current = vec![decl("f", 1, 1, 8), decl("f", 1, 1, 7)];
        let matches = match_declarations(&base, &current, Tier::Primary);
        assert_eq!(matches.pairs, [(0, 1)]);
        assert_eq!(matches.added, [0]);
    }

    #[test]
    fn headers_pair_before_source_order_leftovers() {
        let base = vec![decl("f", 1, 1, 0), decl("f", 2, 2, 0)];
        let current = vec![decl("f", 2, 3, 0), decl("f", 9, 9, 0)];
        let matches = match_declarations(&base, &current, Tier::Primary);
        assert_eq!(matches.pairs, [(1, 0), (0, 1)]);
        assert_eq!(classes(&base[1], &current[0]), [ChangeClass::Body]);
        assert_eq!(classes(&base[0], &current[1]), [ChangeClass::Signature, ChangeClass::Body]);
    }

    #[test]
    fn classes_are_ordered_and_formatting_stands_alone() {
        let base = decl("f", 1, 1, 1);
        let mut current = decl("f", 2, 1, 2);
        assert_eq!(classes(&base, &current), [ChangeClass::Signature, ChangeClass::Docs]);
        current = decl("f", 1, 1, 1);
        assert!(classes(&base, &current).is_empty());
        current.text = fp(99);
        assert_eq!(classes(&base, &current), [ChangeClass::Formatting]);
    }

    #[test]
    fn a_unique_body_twin_is_a_rename_hint_and_a_shared_one_is_not() {
        let base = vec![decl("old", 1, 5, 0)];
        let current = vec![decl("new", 1, 5, 0)];
        let matches = match_declarations(&base, &current, Tier::Primary);
        assert_eq!(rename_hints(&base, &current, &matches), [(0, 0)]);

        let current = vec![decl("new", 1, 5, 0), decl("other", 1, 5, 0)];
        let matches = match_declarations(&base, &current, Tier::Primary);
        assert!(rename_hints(&base, &current, &matches).is_empty());

        let mut trivial = decl("old", 1, 5, 0);
        trivial.body_significant = false;
        let matches = match_declarations(&[trivial.clone()], &[decl("new", 1, 5, 0)], Tier::Primary);
        assert!(rename_hints(&[trivial], &[decl("new", 1, 5, 0)], &matches).is_empty());
    }

    #[test]
    fn locals_pair_only_in_the_local_tier() {
        let mut local = decl("f::x", 1, 1, 0);
        local.scope = SymbolScope::Local;
        let base = vec![decl("f", 1, 1, 0), local.clone()];
        let current = vec![decl("f", 1, 1, 0)];
        let primary = match_declarations(&base, &current, Tier::Primary);
        assert_eq!(primary.pairs, [(0, 0)]);
        assert!(primary.removed.is_empty());
        let locals = match_declarations(&base, &current, Tier::Local);
        assert_eq!(locals.removed, [1]);
    }

    #[test]
    fn file_hunks_report_only_differing_atoms() {
        let atom = |hash: u64, start: u32| Atom { hash, range: start..start + 2 };
        let base = FileFacts { declarations: Vec::new(), file_atoms: vec![atom(1, 0), atom(2, 3)], file_text: fp(0) };
        let mut current = FileFacts { declarations: Vec::new(), file_atoms: vec![atom(1, 0), atom(2, 3)], file_text: fp(1) };
        assert_eq!(file_hunks(Some(&base), Some(&current)), None);
        current.file_atoms.push(atom(3, 9));
        assert_eq!(
            file_hunks(Some(&base), Some(&current)),
            Some(FileHunks { base: Vec::new(), current: std::iter::once(9..11).collect() })
        );
        assert_eq!(file_hunks(None, None), None);
        assert_eq!(
            file_hunks(Some(&base), None),
            Some(FileHunks { base: std::iter::once(0..5).collect(), current: Vec::new() })
        );
    }
}
