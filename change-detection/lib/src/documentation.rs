//! `blast_radius` documentation candidates (Rule 13).
//!
//! Every regular Markdown blob on each side may declare, in its frontmatter
//! `blast_radius` list, the repository files whose change may require
//! reviewing it. A declaration is matched against the changed paths on the
//! document's own side, so a declaration removed by the change (old side) or
//! naming a deleted file still produces a candidate. The list grammar and
//! its normalization are Sniff's (`parse_blast_radius_detailed`); this module
//! adds the advisory checks: a usable target is a non-empty, root-relative
//! path to a file, and a well-formed target absent from both sides is
//! unresolved. See `docs/report.md` for the wire contract.

mod frontmatter;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Component, Path};
use std::sync::Arc;

use sniff::filesystem::docs::BlastRadiusIssue;

use crate::report::{
    Analysis, Diagnostic, DiagnosticCode, Digest, Endpoint, EndpointType, Entry, Evidence, FileChange,
    FileKind, GitPath, Limit, LimitCode, Origin, Relationship, Side, SideOrBoth, Span,
};
use crate::side::{Findings, MAX_ANALYZED_FILE_BYTES, MAX_RELATIONSHIPS_PER_ORIGIN, ReadOutcome, Snapshot};

use frontmatter::{BLAST_RADIUS, DocFacts, Declarations, KIND, KindFact};

/// Documentation candidates for the changed paths, matched on each side
/// separately.
///
/// `repo_root` is the worktree root, used only for Sniff's
/// absolute-in-root normalization; `None` for a bare repository, where an
/// absolute entry cannot be normalized and is diagnosed. Findings for a
/// document identical at the same path on both sides are reported once with
/// side `both`.
///
/// Also returns every host- or root-sensitive declaration read and how it was
/// interpreted (see [`PathInterpretations`]).
pub(crate) fn match_documents(
    old: &dyn Snapshot,
    new: &dyn Snapshot,
    files: &[FileChange],
    changed_paths: &[BTreeSet<GitPath>; 2],
    repo_root: Option<&Path>,
    findings: &mut Findings,
) -> (Vec<Relationship>, PathInterpretations) {
    let matcher = Matcher::new(old, new, files, changed_paths, repo_root.unwrap_or(Path::new("")));
    let mut local = Findings::default();
    let mut relationships = Vec::new();
    let mut cache: HashMap<Digest, Arc<DocFacts>> = HashMap::new();
    let mut interpreted = PathInterpretations::new();
    for snapshot in [old, new] {
        for (path, entry) in snapshot.entries() {
            let Entry::Blob { digest, .. } = entry else {
                continue;
            };
            if !is_markdown(path) {
                continue;
            }
            let facts = match cache.get(digest) {
                Some(facts) => facts.clone(),
                None => match matcher.read(snapshot, path, &mut local) {
                    Some(facts) => {
                        let facts = Arc::new(facts);
                        cache.insert(digest.clone(), facts.clone());
                        facts
                    }
                    None => continue,
                },
            };
            if let DocFacts::Read(declarations) = facts.as_ref() {
                interpreted.extend(declarations.interpreted.iter().map(|(raw, target)| {
                    (snapshot.side(), raw.clone(), target.clone())
                }));
            }
            let document = Document {
                side: snapshot.side(),
                path,
            };
            matcher.apply(&document, &facts, &mut relationships, &mut local);
        }
    }
    findings.extend(merge_sides(local));
    (cap_per_origin(relationships, findings), interpreted)
}

/// `(side, raw, interpreted_target)` for every `blast_radius` string read on
/// a side whose interpretation depends on the repository root or native path
/// rules (rooted paths, backslash-bearing paths, and Windows drive prefixes).
/// `interpreted_target` is the slash-separated repository target accepted by
/// documentation matching, or `None` when rejected as invalid. Portable
/// slash-separated relative entries are omitted so their comparison identity
/// stays identical across locations and hosts.
pub(crate) type PathInterpretations = BTreeSet<(Side, String, Option<String>)>;

fn is_markdown(path: &[u8]) -> bool {
    path.len() > 3 && path[path.len() - 3..].eq_ignore_ascii_case(b".md")
}

/// One Markdown blob at one path on one side.
struct Document<'a> {
    side: Side,
    path: &'a [u8],
}

impl Document<'_> {
    fn git_path(&self) -> GitPath {
        GitPath::from(self.path)
    }

    fn diagnostic(&self, code: DiagnosticCode, location: Option<Span>) -> Diagnostic {
        let diagnostic = Diagnostic::warning(code, Analysis::Documentation)
            .side(self.side)
            .path(self.git_path());
        match location {
            Some(location) => diagnostic.location(location),
            None => diagnostic,
        }
    }

    fn limit(&self, code: LimitCode, location: Option<Span>) -> Limit {
        let limit = Limit::new(code, Analysis::Documentation)
            .side(self.side)
            .path(self.git_path());
        match location {
            Some(location) => limit.location(location),
            None => limit,
        }
    }
}

struct Matcher<'a> {
    old: &'a dyn Snapshot,
    new: &'a dyn Snapshot,
    repo_root: &'a Path,
    /// Actual changed paths by side (excluding `unchanged_on_disk` rows).
    changed: [BTreeSet<&'a [u8]>; 2],
    /// Old paths of documents proven renamed.
    renamed_from: BTreeSet<&'a [u8]>,
}

fn slot(side: Side) -> usize {
    match side {
        Side::Old => 0,
        Side::New => 1,
    }
}

impl<'a> Matcher<'a> {
    fn new(
        old: &'a dyn Snapshot,
        new: &'a dyn Snapshot,
        files: &'a [FileChange],
        changed_paths: &'a [BTreeSet<GitPath>; 2],
        repo_root: &'a Path,
    ) -> Self {
        let changed_on = |index: usize| changed_paths[index].iter().map(GitPath::as_bytes).collect();
        Self {
            old,
            new,
            repo_root,
            changed: [changed_on(0), changed_on(1)],
            renamed_from: files
                .iter()
                .filter(|file| file.kind == FileKind::Renamed && file.new_path.is_some())
                .filter_map(|file| file.old_path.as_ref().map(GitPath::as_bytes))
                .collect(),
        }
    }

    fn snapshot(&self, side: Side) -> &'a dyn Snapshot {
        match side {
            Side::Old => self.old,
            Side::New => self.new,
        }
    }

    /// Read and interpret one document, or record why it could not be read.
    /// Read failures are not cached: they may be specific to the side.
    fn read(&self, snapshot: &dyn Snapshot, path: &[u8], findings: &mut Findings) -> Option<DocFacts> {
        match snapshot.read(path, MAX_ANALYZED_FILE_BYTES) {
            Ok(ReadOutcome::Bytes(bytes)) => Some(frontmatter::read_document(&bytes, self.repo_root)),
            Ok(ReadOutcome::TooLarge) => {
                findings.limit(
                    Limit::new(LimitCode::AnalysisLimitReached, Analysis::Documentation)
                        .side(snapshot.side())
                        .path(GitPath::from(path)),
                );
                None
            }
            Ok(ReadOutcome::Absent) => None,
            Err(error) => {
                findings.read_failed(error, snapshot.side(), path);
                None
            }
        }
    }

    fn apply(
        &self,
        document: &Document<'_>,
        facts: &DocFacts,
        relationships: &mut Vec<Relationship>,
        findings: &mut Findings,
    ) {
        let declarations = match facts {
            DocFacts::FrontmatterTooLarge { location } => {
                findings.limit(document.limit(LimitCode::AnalysisLimitReached, Some(*location)));
                return;
            }
            DocFacts::Malformed(problems) => {
                for problem in problems {
                    findings.diagnostic(document.diagnostic(problem.code, problem.location));
                }
                return;
            }
            DocFacts::Read(declarations) => declarations,
        };

        let document_kind = match &declarations.kind {
            KindFact::Absent => None,
            KindFact::Written(kind) => Some(kind.clone()),
            KindFact::Invalid { location } => {
                findings.diagnostic(
                    document
                        .diagnostic(DiagnosticCode::KindInvalid, *location)
                        .field(vec![KIND.to_owned()]),
                );
                None
            }
        };

        for issue in &declarations.blast_radius.issues {
            let (index, location) = match issue {
                BlastRadiusIssue::ExplicitNull | BlastRadiusIssue::WrongFieldType => {
                    (None, declarations.field_location)
                }
                BlastRadiusIssue::NonStringElement { index } | BlastRadiusIssue::EmptyString { index } => {
                    (Some(*index), declarations.element_location(*index))
                }
            };
            findings.diagnostic(invalid_entry(document, index, location));
        }

        let exists_on_new_side = self.document_exists_on_new_side(document);
        for entry in &declarations.blast_radius.entries {
            let Some(target) = self.target(document, &entry.path, declarations, entry.index, findings) else {
                continue;
            };
            if self.changed[slot(document.side)].contains(target.as_slice()) {
                relationships.push(Relationship {
                    origin: Origin::DocumentationDeclared,
                    side: document.side,
                    from: Endpoint::path(GitPath::new(target)),
                    to: Endpoint {
                        path: Some(document.git_path()),
                        ..Endpoint::new(EndpointType::Document)
                    },
                    via: Vec::new(),
                    conditional: None,
                    evidence: Some(Evidence {
                        field: Some(BLAST_RADIUS.to_owned()),
                        index: Some(index_u32(entry.index)),
                        document_exists_on_new_side: Some(exists_on_new_side),
                        document_kind: document_kind.clone(),
                        ..Evidence::default()
                    }),
                });
            } else if !self.exists(Side::Old, &target) && !self.exists(Side::New, &target) {
                findings.limit(document.limit(
                    LimitCode::BlastRadiusUnresolved,
                    declarations.element_location(entry.index),
                ));
            }
        }
    }

    /// The repository path a normalized entry names, or `None` (diagnosed)
    /// when it is not a usable file target on the document's side.
    fn target(
        &self,
        document: &Document<'_>,
        path: &Path,
        declarations: &Declarations,
        index: usize,
        findings: &mut Findings,
    ) -> Option<Vec<u8>> {
        let target = relative_target(path)
            .map(String::into_bytes)
            .filter(|target| !self.is_non_file(document.side, target));
        if target.is_none() {
            findings.diagnostic(invalid_entry(document, Some(index), declarations.element_location(index)));
        }
        target
    }

    /// A gitlink, or a directory (a prefix of some entry), on `side`.
    fn is_non_file(&self, side: Side, target: &[u8]) -> bool {
        let entries = self.snapshot(side).entries();
        if matches!(entries.get(target), Some(Entry::Gitlink { .. })) {
            return true;
        }
        let mut directory = target.to_vec();
        directory.push(b'/');
        entries
            .range(directory.clone()..)
            .next()
            .is_some_and(|(path, _)| path.starts_with(&directory))
    }

    /// Whether `target` names anything (a leaf or a directory) on `side`.
    fn exists(&self, side: Side, target: &[u8]) -> bool {
        self.snapshot(side).entries().contains_key(target) || self.is_non_file(side, target)
    }

    /// A new-side document exists there; an old-side one does when the same
    /// path is a Markdown blob on the new side or the document was renamed.
    fn document_exists_on_new_side(&self, document: &Document<'_>) -> bool {
        match document.side {
            Side::New => true,
            Side::Old => {
                self.renamed_from.contains(document.path)
                    || matches!(self.new.entries().get(document.path), Some(Entry::Blob { .. }))
            }
        }
    }
}

/// The slash-separated repository path of a normalized entry, or `None`
/// when it is empty, absolute (outside the root, or not normalizable), has a
/// Windows prefix, or contains `..`.
pub(super) fn relative_target(path: &Path) -> Option<String> {
    let mut target = String::new();
    for component in path.components() {
        let Component::Normal(segment) = component else {
            return None;
        };
        if !target.is_empty() {
            target.push('/');
        }
        target.push_str(segment.to_str()?);
    }
    (!target.is_empty()).then_some(target)
}

fn invalid_entry(document: &Document<'_>, index: Option<usize>, location: Option<Span>) -> Diagnostic {
    let diagnostic = document
        .diagnostic(DiagnosticCode::BlastRadiusInvalidEntry, location)
        .field(vec![BLAST_RADIUS.to_owned()]);
    match index {
        Some(index) => diagnostic.index(index_u32(index)),
        None => diagnostic,
    }
}

fn index_u32(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

/// Report a finding present identically on both sides once, as `both`.
fn merge_sides(findings: Findings) -> Findings {
    fn merge<T: Ord + Clone>(items: Vec<T>, side_of: fn(&mut T) -> &mut Option<SideOrBoth>) -> Vec<T> {
        let mut sides: BTreeMap<T, BTreeSet<Option<SideOrBoth>>> = BTreeMap::new();
        for mut item in items {
            let side = side_of(&mut item).take();
            sides.entry(item).or_default().insert(side);
        }
        let mut merged = Vec::new();
        for (item, mut item_sides) in sides {
            if item_sides.contains(&Some(SideOrBoth::Old)) && item_sides.contains(&Some(SideOrBoth::New)) {
                item_sides.remove(&Some(SideOrBoth::Old));
                item_sides.remove(&Some(SideOrBoth::New));
                item_sides.insert(Some(SideOrBoth::Both));
            }
            for side in item_sides {
                let mut item = item.clone();
                *side_of(&mut item) = side;
                merged.push(item);
            }
        }
        merged
    }
    Findings {
        limits: merge(findings.limits, |limit| &mut limit.side),
        diagnostics: merge(findings.diagnostics, |diagnostic| &mut diagnostic.side),
    }
}

/// Keep at most [`MAX_RELATIONSHIPS_PER_ORIGIN`] relationships per origin
/// (`from`) endpoint after sorting, recording a limit where any were cut.
fn cap_per_origin(mut relationships: Vec<Relationship>, findings: &mut Findings) -> Vec<Relationship> {
    relationships.sort();
    relationships.dedup();
    let mut kept: BTreeMap<Endpoint, usize> = BTreeMap::new();
    let mut cut: BTreeSet<Endpoint> = BTreeSet::new();
    relationships.retain(|relationship| {
        let count = kept.entry(relationship.from.clone()).or_default();
        *count += 1;
        if *count > MAX_RELATIONSHIPS_PER_ORIGIN {
            cut.insert(relationship.from.clone());
            false
        } else {
            true
        }
    });
    for origin in cut {
        findings.limit(Limit::new(LimitCode::AnalysisLimitReached, Analysis::Documentation).origin(origin));
    }
    relationships
}
