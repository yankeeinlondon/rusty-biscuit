//! Side-local workspace membership, decided the way Cargo decides it from
//! the captured manifests alone.
//!
//! A package's workspace is the one its `package.workspace` names, or else
//! the nearest enclosing workspace root that does not exclude it. That root
//! must claim it: as its root package, through a `members` entry, or as an
//! in-root path dependency of another member. `exclude` entries are path
//! prefixes, and a literal `members` prefix overrides them, as in Cargo.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::ops::Range;

use glob::{MatchOptions, Pattern};

use super::manifest::{DepDecl, WorkspaceDecl};
use super::paths::{ancestors, is_within, join, manifest_in, utf8};
use super::shape::{Doc, Got};
use super::{ManifestRecord, Shape};
use crate::report::{DiagnosticCode, LimitCode, Membership, Side};
use crate::side::Findings;

/// The membership of one package manifest and the root manifest it is
/// classified against (absent for standalone and unestablished-without-root).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Assigned {
    pub membership: Membership,
    pub root: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Designation {
    Root(Vec<u8>),
    Excluded(Vec<u8>),
    Standalone,
    Unknown,
}

/// What one workspace root claims.
struct Root<'a> {
    record: &'a ManifestRecord,
    decl: Option<&'a WorkspaceDecl>,
    /// Some `members` entry could not be read, so an unclaimed package may
    /// still be a member.
    members_unknown: bool,
    /// Literal member prefixes (normalized), which override `exclude`.
    literal_members: Vec<Vec<u8>>,
    /// `None` when `exclude` could not be read.
    exclude: Option<Vec<Vec<u8>>>,
    /// Package manifests claimed by `members`, with the claiming element.
    claims: BTreeMap<Vec<u8>, Option<Range<usize>>>,
    /// Claims made through a glob while `exclude` is unknown.
    uncertain: BTreeSet<Vec<u8>>,
}

impl Root<'_> {
    /// Whether this root's `exclude` keeps out the package in `dir`.
    fn excludes(&self, dir: &[u8]) -> Option<bool> {
        if dir == self.record.dir.as_slice() {
            return Some(false);
        }
        let literal = self.literal_members.iter().any(|member| is_within(member, dir));
        match &self.exclude {
            None if literal => Some(false),
            None => None,
            Some(exclude) => Some(!literal && exclude.iter().any(|prefix| is_within(prefix, dir))),
        }
    }
}

pub(super) fn assign(
    side: Side,
    manifests: &BTreeMap<Vec<u8>, ManifestRecord>,
    findings: &mut Findings,
) -> BTreeMap<Vec<u8>, Assigned> {
    let mut roots: BTreeMap<Vec<u8>, Root<'_>> = BTreeMap::new();
    for (path, record) in manifests {
        let Some(loaded) = record.loaded() else { continue };
        let decl = match &loaded.decl.workspace {
            Got::Absent => continue,
            Got::Valid(decl) => Some(decl),
            Got::Invalid => None,
        };
        roots.insert(path.clone(), read_root(side, record, decl, manifests, findings));
    }

    let mut designations = BTreeMap::new();
    for (path, record) in manifests {
        if record.shape() == Shape::Package {
            designations.insert(path.clone(), designate(side, record, manifests, &roots, findings));
        }
    }

    // Root packages and in-root path dependencies join their root.
    let mut members: BTreeMap<&[u8], BTreeSet<Vec<u8>>> = BTreeMap::new();
    for (root_path, root) in &roots {
        let designated = |path: &Vec<u8>| designations.get(path) == Some(&Designation::Root(root_path.clone()));
        let mut joined: BTreeSet<Vec<u8>> = root.claims.keys().filter(|path| designated(path)).cloned().collect();
        if designated(root_path) {
            joined.insert(root_path.clone());
        }
        let mut queue: VecDeque<Vec<u8>> = joined.iter().cloned().collect();
        while let Some(member) = queue.pop_front() {
            let Some(record) = manifests.get(&member) else { continue };
            for decl in record.loaded().map_or(&[][..], |loaded| loaded.decl.deps.as_slice()) {
                let Some(dir) = declared_path(&record.dir, decl, root.record.dir.as_slice(), root.decl) else {
                    continue;
                };
                let target = manifest_in(&dir);
                if is_within(&root.record.dir, &dir) && designated(&target) && joined.insert(target.clone()) {
                    queue.push_back(target);
                }
            }
        }
        members.insert(root_path.as_slice(), joined);
    }

    let mut assigned = BTreeMap::new();
    for (path, designation) in &designations {
        let record = &manifests[path];
        let doc = record.doc(side);
        let unestablished = |root: Option<&Vec<u8>>, code: LimitCode, findings: &mut Findings| {
            findings.limit(doc.limit(code, None));
            Assigned {
                membership: Membership::Unestablished,
                root: root.cloned(),
            }
        };
        let outcome = match designation {
            Designation::Unknown => unestablished(None, LimitCode::MembershipUnestablished, findings),
            Designation::Standalone => Assigned {
                membership: Membership::Standalone,
                root: None,
            },
            Designation::Excluded(root) => Assigned {
                membership: Membership::Excluded,
                root: Some(root.clone()),
            },
            Designation::Root(root_path) => {
                let mut conflicting = false;
                for (other_path, other) in &roots {
                    if other_path != root_path
                        && let Some(at) = other.claims.get(path)
                    {
                        let other_doc = other.record.doc(side);
                        let field = vec!["workspace".to_owned(), "members".to_owned()];
                        findings.diagnostic(other_doc.diagnostic(
                            DiagnosticCode::ConflictingWorkspaceClaims,
                            &field,
                            at.as_ref(),
                        ));
                        conflicting = true;
                    }
                }
                let root = &roots[root_path];
                if conflicting {
                    unestablished(None, LimitCode::OwnershipAmbiguous, findings)
                } else if members[root_path.as_slice()].contains(path) && !root.uncertain.contains(path) {
                    Assigned {
                        membership: Membership::Member,
                        root: Some(root_path.clone()),
                    }
                } else {
                    unestablished(Some(root_path), LimitCode::MembershipUnestablished, findings)
                }
            }
        };
        assigned.insert(path.clone(), outcome);
    }

    flag_duplicate_names(side, manifests, &mut assigned, findings);
    assigned
}

fn read_root<'a>(
    side: Side,
    record: &'a ManifestRecord,
    decl: Option<&'a WorkspaceDecl>,
    manifests: &BTreeMap<Vec<u8>, ManifestRecord>,
    findings: &mut Findings,
) -> Root<'a> {
    let mut root = Root {
        record,
        decl,
        members_unknown: decl.is_none(),
        literal_members: Vec::new(),
        exclude: None,
        claims: BTreeMap::new(),
        uncertain: BTreeSet::new(),
    };
    let Some(decl) = decl else { return root };
    let doc = record.doc(side);
    let field = vec!["workspace".to_owned(), "members".to_owned()];

    root.exclude = match &decl.exclude {
        Got::Absent => Some(Vec::new()),
        Got::Invalid => None,
        Got::Valid(list) if list.had_invalid => None,
        // An entry that resolves outside the repository excludes nothing
        // captured, so it contributes no prefix.
        Got::Valid(list) => Some(
            list.items
                .iter()
                .filter_map(|(_, text)| join(&record.dir, &text.value))
                .collect(),
        ),
    };

    let list = match &decl.members {
        Got::Absent => return root,
        Got::Invalid => {
            root.members_unknown = true;
            return root;
        }
        Got::Valid(list) => {
            root.members_unknown = list.had_invalid;
            list
        }
    };
    let manifest_dirs: Vec<(&[u8], &ManifestRecord)> =
        manifests.values().map(|candidate| (candidate.dir.as_slice(), candidate)).collect();
    for (index, text) in &list.items {
        let at = text.at.as_ref();
        let has_glob = text.value.contains(['*', '?', '[']);
        let mut claimed = Vec::new();
        if has_glob {
            let Some(pattern) = member_pattern(&record.dir, &text.value) else {
                findings.diagnostic(doc.diagnostic(DiagnosticCode::MembershipInvalid, &field, at).index(*index));
                root.members_unknown = true;
                continue;
            };
            let options = MatchOptions {
                case_sensitive: true,
                require_literal_separator: true,
                require_literal_leading_dot: false,
            };
            for (dir, candidate) in &manifest_dirs {
                if let Some(dir_text) = utf8(dir)
                    && pattern.matches_with(dir_text, options)
                {
                    claimed.push(*candidate);
                }
            }
            if claimed.is_empty() {
                findings.diagnostic(
                    doc.diagnostic(DiagnosticCode::MemberGlobUnmatched, &field, at)
                        .index(*index),
                );
            }
        } else {
            let Some(dir) = join(&record.dir, &text.value) else {
                findings.diagnostic(doc.diagnostic(DiagnosticCode::MemberMissing, &field, at).index(*index));
                continue;
            };
            root.literal_members.push(dir.clone());
            match manifests.get(&manifest_in(&dir)) {
                Some(candidate) => claimed.push(candidate),
                None => {
                    findings.diagnostic(doc.diagnostic(DiagnosticCode::MemberMissing, &field, at).index(*index));
                }
            }
        }
        for candidate in claimed {
            match candidate.shape() {
                Shape::Package => {}
                Shape::Unknown => continue,
                Shape::WorkspaceOnly => {
                    findings.diagnostic(
                        doc.diagnostic(DiagnosticCode::ConflictingWorkspaceClaims, &field, at)
                            .index(*index),
                    );
                    continue;
                }
                Shape::Neither => {
                    findings.diagnostic(doc.diagnostic(DiagnosticCode::MembershipInvalid, &field, at).index(*index));
                    continue;
                }
            }
            if candidate.path == record.path {
                continue;
            }
            match root.excludes(&candidate.dir) {
                Some(true) => continue,
                Some(false) => {}
                None => {
                    root.uncertain.insert(candidate.path.clone());
                }
            }
            root.claims.entry(candidate.path.clone()).or_insert_with(|| text.at.clone());
        }
    }
    root
}

/// A glob over repository directories for `member` written in `dir`, with
/// `dir` itself matched literally.
fn member_pattern(dir: &[u8], member: &str) -> Option<Pattern> {
    let mut parts: Vec<String> = if dir.is_empty() {
        Vec::new()
    } else {
        utf8(dir)?.split('/').map(Pattern::escape).collect()
    };
    for part in member.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part.to_owned()),
        }
    }
    Pattern::new(&parts.join("/")).ok()
}

fn designate(
    side: Side,
    record: &ManifestRecord,
    manifests: &BTreeMap<Vec<u8>, ManifestRecord>,
    roots: &BTreeMap<Vec<u8>, Root<'_>>,
    findings: &mut Findings,
) -> Designation {
    let Some(package) = record.loaded().and_then(|loaded| loaded.decl.package.valid()) else {
        return Designation::Unknown;
    };
    match &package.workspace {
        Got::Invalid => return Designation::Unknown,
        Got::Valid(text) => {
            let target = join(&record.dir, &text.value).map(|dir| manifest_in(&dir));
            return match target.as_ref().and_then(|target| manifests.get(target).map(|found| (target, found))) {
                Some((_, found)) if found.shape() == Shape::Unknown => Designation::Unknown,
                Some((target, _)) if roots.contains_key(target) => Designation::Root(target.clone()),
                _ => {
                    let field = vec!["package".to_owned(), "workspace".to_owned()];
                    let doc = record.doc(side);
                    findings.diagnostic(doc.diagnostic(DiagnosticCode::MembershipInvalid, &field, text.at.as_ref()));
                    Designation::Unknown
                }
            };
        }
        Got::Absent => {}
    }
    let dirs = std::iter::once(record.dir.as_slice())
        .chain(ancestors(&record.dir).filter(|_| !record.dir.is_empty()));
    let mut excluded_by = None;
    for dir in dirs {
        let manifest = manifest_in(dir);
        let Some(found) = manifests.get(&manifest) else { continue };
        if found.shape() == Shape::Unknown {
            return Designation::Unknown;
        }
        let Some(root) = roots.get(&manifest) else { continue };
        match root.excludes(&record.dir) {
            Some(false) => return Designation::Root(manifest),
            Some(true) => {
                excluded_by.get_or_insert(manifest);
            }
            None => return Designation::Unknown,
        }
    }
    excluded_by.map_or(Designation::Standalone, Designation::Excluded)
}

/// The directory a dependency declaration's `path` names: relative to the
/// declaring manifest, or to the workspace root for an inherited one.
pub(super) fn declared_path(
    declaring_dir: &[u8],
    decl: &DepDecl,
    root_dir: &[u8],
    workspace: Option<&WorkspaceDecl>,
) -> Option<Vec<u8>> {
    let spec = decl.spec.as_ref()?;
    if spec.workspace == Got::Valid(true) {
        let inherited = workspace?.deps.iter().find(|candidate| candidate.alias == decl.alias)?;
        let path = inherited.spec.as_ref()?.path.valid()?;
        return join(root_dir, &path.value);
    }
    join(declaring_dir, &spec.path.valid()?.value)
}

/// Two members of one workspace with the same package name cannot both be
/// that name; neither assignment is kept.
fn flag_duplicate_names(
    side: Side,
    manifests: &BTreeMap<Vec<u8>, ManifestRecord>,
    assigned: &mut BTreeMap<Vec<u8>, Assigned>,
    findings: &mut Findings,
) {
    let mut by_name: BTreeMap<(Vec<u8>, String), Vec<Vec<u8>>> = BTreeMap::new();
    for (path, outcome) in assigned.iter() {
        if let (Membership::Member, Some(root)) = (outcome.membership, &outcome.root)
            && let Some(name) = manifests[path].package_name()
        {
            by_name.entry((root.clone(), name.value.clone())).or_default().push(path.clone());
        }
    }
    for paths in by_name.into_values().filter(|paths| paths.len() > 1) {
        for path in paths {
            let record = &manifests[&path];
            let doc: Doc<'_> = record.doc(side);
            let at = record.package_name().and_then(|name| name.at.clone());
            let field = vec!["package".to_owned(), "name".to_owned()];
            findings.diagnostic(doc.diagnostic(DiagnosticCode::DuplicatePackage, &field, at.as_ref()));
            findings.limit(doc.limit(LimitCode::OwnershipAmbiguous, None));
            assigned.insert(
                path,
                Assigned {
                    membership: Membership::Unestablished,
                    root: None,
                },
            );
        }
    }
}
