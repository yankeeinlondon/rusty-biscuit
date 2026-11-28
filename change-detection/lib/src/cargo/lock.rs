//! `Cargo.lock` package rows (Rule 9): exact tuples first, then a version
//! change only for a unique remaining old/new pair with one name and source.
//!
//! An unreadable package record makes its side partial: a row's absence
//! from that side is no longer proven for the record's name (or for every
//! name, when the record's name is unreadable). Additions, removals and
//! pairings that rely on such an absence are withheld behind a located
//! `lock_resolution_unestablished` limit; every other row still compares.

use std::collections::{BTreeMap, BTreeSet};

use super::locator::sanitize;
use super::shape::{Doc, Got, lock_version, table_list};
use crate::config::{Mapping, ParseCache, Parsed};
use crate::report::{
    Analysis, ConfigFormat, DependencyChange, DiagnosticCode, GitPath, Limit, LimitCode, LockChangeKind,
    LockDependencyChange, LockSourceClass, Side,
};
use crate::side::Findings;

/// One package row. `source` is the full spelling (internal identity);
/// `None` is a local (path) package.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Row {
    name: String,
    source: Option<String>,
    version: String,
}

/// A row's public description, computed once per row.
#[derive(Debug, Clone)]
struct Described {
    class: LockSourceClass,
    locator: Option<String>,
}

type Rows = BTreeMap<Row, Described>;

/// The package names one side cannot rule out, because a record was
/// unreadable.
#[derive(Debug, Default)]
struct Unreadable {
    /// A record's name itself was unreadable: no name is ruled out.
    any: bool,
    names: BTreeSet<String>,
}

impl Unreadable {
    fn covers(&self, name: &str) -> bool {
        self.any || self.names.contains(name)
    }
}

/// The unmatched rows of one name and source: `(old, new)`.
type Group<'a> = (Vec<(&'a Row, &'a Described)>, Vec<(&'a Row, &'a Described)>);

/// A package record to validate: its index (`None` for legacy `[root]`),
/// table and span.
type Record<'a> = (Option<u32>, &'a Mapping, Option<&'a std::ops::Range<usize>>);

pub(super) fn compare_lockfile(
    old: Option<(&GitPath, &[u8])>,
    new: Option<(&GitPath, &[u8])>,
    cache: &ParseCache,
    findings: &mut Findings,
) -> Vec<DependencyChange> {
    if let (Some((_, a)), Some((_, b))) = (old, new)
        && a == b
    {
        return Vec::new();
    }
    let read = |side: Side, input: Option<(&GitPath, &[u8])>, findings: &mut Findings| -> Option<(Rows, Unreadable)> {
        match input {
            None => Some((Rows::new(), Unreadable::default())),
            Some((path, bytes)) => read_rows(side, path, bytes, cache, findings),
        }
    };
    let old_rows = read(Side::Old, old, findings);
    let new_rows = read(Side::New, new, findings);
    let (Some((mut old_rows, old_unreadable)), Some((mut new_rows, new_unreadable))) = (old_rows, new_rows) else {
        return Vec::new();
    };
    let shared: Vec<Row> = old_rows.keys().filter(|row| new_rows.contains_key(*row)).cloned().collect();
    for row in shared {
        old_rows.remove(&row);
        new_rows.remove(&row);
    }

    let record = |row: &Row, described: &Described, change: LockChangeKind| LockDependencyChange {
        old_path: old.map(|(path, _)| path.clone()),
        new_path: new.map(|(path, _)| path.clone()),
        name: row.name.clone(),
        source_class: described.class,
        locator: described.locator.clone(),
        change,
        old_version: None,
        new_version: None,
    };
    let mut groups: BTreeMap<(&str, Option<&str>), Group<'_>> = BTreeMap::new();
    for (row, described) in &old_rows {
        groups.entry((&row.name, row.source.as_deref())).or_default().0.push((row, described));
    }
    for (row, described) in &new_rows {
        groups.entry((&row.name, row.source.as_deref())).or_default().1.push((row, described));
    }
    let mut out = Vec::new();
    for ((name, _), (removed, added)) in groups {
        // An addition is proven only if the old side rules the row out, a
        // removal only if the new side does, and a pairing needs both.
        let (old_known, new_known) = (!old_unreadable.covers(name), !new_unreadable.covers(name));
        if let ([(old_row, _)], [(new_row, described)]) = (removed.as_slice(), added.as_slice())
            && old_known
            && new_known
        {
            out.push(DependencyChange::Lock(LockDependencyChange {
                old_version: Some(old_row.version.clone()),
                new_version: Some(new_row.version.clone()),
                ..record(new_row, described, LockChangeKind::VersionChanged)
            }));
            continue;
        }
        for (row, described) in removed.into_iter().filter(|_| new_known) {
            out.push(DependencyChange::Lock(LockDependencyChange {
                old_version: Some(row.version.clone()),
                ..record(row, described, LockChangeKind::Removed)
            }));
        }
        for (row, described) in added.into_iter().filter(|_| old_known) {
            out.push(DependencyChange::Lock(LockDependencyChange {
                new_version: Some(row.version.clone()),
                ..record(row, described, LockChangeKind::Added)
            }));
        }
    }
    out
}

/// The readable rows of one side and the names its unreadable records
/// leave open, or `None` when the lockfile's resolutions cannot be read at
/// all. Either way, every unreadable part adds a
/// `lock_resolution_unestablished` limit.
fn read_rows(
    side: Side,
    path: &GitPath,
    bytes: &[u8],
    cache: &ParseCache,
    findings: &mut Findings,
) -> Option<(Rows, Unreadable)> {
    let unestablished = |findings: &mut Findings| {
        findings.limit(
            Limit::new(LimitCode::LockResolutionUnestablished, Analysis::Cargo)
                .side(side)
                .path(path.clone()),
        );
    };
    let parsed = cache.parse(ConfigFormat::Toml, bytes);
    let document = match parsed.as_ref() {
        Parsed::Valid(document) => document,
        Parsed::Malformed(malformed) => {
            malformed.report(Analysis::Cargo, side, path, findings);
            unestablished(findings);
            return None;
        }
    };
    let doc = Doc {
        side,
        path,
        text: &document.text,
    };
    let Some(root) = document.root.as_mapping() else {
        unestablished(findings);
        return None;
    };
    if matches!(lock_version(doc, findings, root.get("version")), Got::Invalid) {
        unestablished(findings);
        return None;
    }

    let partial = |findings: &mut Findings, at: Option<&std::ops::Range<usize>>| {
        findings.limit(doc.limit(LimitCode::LockResolutionUnestablished, at));
    };
    let mut unreadable = Unreadable::default();
    let mut records: Vec<Record<'_>> = Vec::new();
    // Only a readable legacy `[root]` table stands in for a package list.
    let mut legacy_root = false;
    if let Some(member) = root.get("root") {
        match member.value.as_mapping() {
            Some(mapping) => {
                legacy_root = true;
                records.push((None, mapping, member.value.span.as_ref()));
            }
            None => {
                let field = vec!["root".to_owned()];
                findings.diagnostic(doc.diagnostic(DiagnosticCode::InvalidField, &field, member.value.span.as_ref()));
                unreadable.any = true;
                partial(findings, member.value.span.as_ref());
            }
        }
    }
    let field = vec!["package".to_owned()];
    match table_list(doc, findings, &field, root.get("package")) {
        Got::Valid(list) => {
            if list.had_invalid {
                unreadable.any = true;
                partial(findings, root.get("package").and_then(|member| member.value.span.as_ref()));
            }
            for (index, (mapping, _)) in &list.items {
                let at = root.get("package").and_then(|member| member.value.as_array()).and_then(|items| items[*index as usize].span.as_ref());
                records.push((Some(*index), mapping, at));
            }
        }
        Got::Absent if legacy_root => {}
        Got::Absent | Got::Invalid => {
            unestablished(findings);
            return None;
        }
    }

    let mut rows = Rows::new();
    let mut seen = BTreeSet::new();
    for (index, record, at) in records {
        let element_field = match index {
            Some(_) => field.clone(),
            None => vec!["root".to_owned()],
        };
        let invalid = |findings: &mut Findings, name: &str| {
            let mut field = element_field.clone();
            field.push(name.to_owned());
            let mut diagnostic = doc.diagnostic(DiagnosticCode::InvalidElement, &field, at);
            if let Some(index) = index {
                diagnostic = diagnostic.index(index);
            }
            findings.diagnostic(diagnostic);
        };
        let text = |name: &str| record.get(name).map(|member| member.value.as_str().filter(|text| !text.is_empty()));
        let mut unreadable_record = |findings: &mut Findings, bad: &str| {
            invalid(findings, bad);
            match text("name") {
                Some(Some(name)) => {
                    unreadable.names.insert(name.to_owned());
                }
                _ => unreadable.any = true,
            }
            partial(findings, at);
        };
        let (Some(Some(name)), Some(Some(version))) = (text("name"), text("version")) else {
            let bad = if matches!(text("name"), Some(Some(_))) { "version" } else { "name" };
            unreadable_record(findings, bad);
            continue;
        };
        // An absent source is a local package; a present one must be a
        // nonempty string.
        let source = match text("source") {
            None => None,
            Some(Some(source)) => Some(source.to_owned()),
            Some(None) => {
                unreadable_record(findings, "source");
                continue;
            }
        };
        let row = Row {
            name: name.to_owned(),
            source,
            version: version.to_owned(),
        };
        if !seen.insert(row.clone()) {
            let mut diagnostic = doc.diagnostic(DiagnosticCode::DuplicatePackage, &element_field, at);
            if let Some(index) = index {
                diagnostic = diagnostic.index(index);
            }
            findings.diagnostic(diagnostic);
            continue;
        }
        let described = describe(&row, |findings: &mut Findings| {
            let mut field = element_field.clone();
            field.push("source".to_owned());
            let mut diagnostic = doc.diagnostic(DiagnosticCode::LocatorOmitted, &field, at);
            if let Some(index) = index {
                diagnostic = diagnostic.index(index);
            }
            findings.diagnostic(diagnostic);
        }, findings);
        rows.insert(row, described);
    }
    Some((rows, unreadable))
}

fn describe(row: &Row, omitted: impl Fn(&mut Findings), findings: &mut Findings) -> Described {
    let Some(source) = &row.source else {
        return Described {
            class: LockSourceClass::Local,
            locator: None,
        };
    };
    let class = if source.starts_with("registry+") || source.starts_with("sparse+") {
        LockSourceClass::Registry
    } else if source.starts_with("git+") {
        LockSourceClass::Git
    } else {
        LockSourceClass::Unresolved
    };
    // An unrecognized source kind may name a local path; it is never shown.
    let locator = match class {
        LockSourceClass::Unresolved => None,
        _ => sanitize(source),
    };
    if locator.is_none() {
        omitted(findings);
    }
    Described { class, locator }
}
