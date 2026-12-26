//! Completed promotion boundaries (`promotion_boundary` version 1), stored
//! create-only at `promotions/<head>.json`.
//!
//! A boundary exists only once every merged pull request it covers was
//! processed: each lookup either found a record (whose source versions and
//! original producer contexts it lists, with whether each context's committed
//! inputs matched the head) or found nothing (the cell is `missing`). It
//! names the previous completed boundary, so the next promotion starts where
//! this one ended. See `evidence-client/docs/promotion.md`.

use crate::canonical::{Json, Object, Problem, index_pointer};
use crate::keys::{CellKey, branch_digest};

use super::command::CommandRun;
use super::document::{
    CONTROL_DOCUMENT_LIMIT, Document, Fields, array, git_object, nested, one_of, positive,
    problem, sha256, string,
};
use super::cell_record::is_input_descriptor;
use super::original::{ENVIRONMENTS, GATES};
use super::pointers::valid_revision_binding;

/// A merged pull request as the forge reported it when the boundary was
/// computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedPullRequest {
    pub number: u64,
    pub head_repository_id: u64,
    /// The head branch as the forge names it (`feature` or
    /// `refs/heads/feature`).
    pub head_ref: String,
    pub head_sha: String,
    pub merge_commit: String,
}

impl MergedPullRequest {
    /// The `branches/<digest>` scope this pull request's source branch
    /// writes to, keyed on its head repository.
    pub fn branch_scope(&self) -> String {
        let branch = self.head_ref.strip_prefix("refs/heads/").unwrap_or(&self.head_ref);
        format!("branches/{}", branch_digest(self.head_repository_id, branch))
    }
}

/// Whether a context's committed inputs at its original head matched the
/// boundary head's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextOutcome {
    /// Matched; the context's observations were merged into `main/`.
    Promoted,
    /// Proved different; nothing of it was promoted.
    InputsDiffer,
    /// A Git object needed to compare is unavailable; nothing was promoted.
    InputsUnproved,
}

const CONTEXT_OUTCOMES: &[&str] = &["promoted", "inputs-differ", "inputs-unproved"];

impl ContextOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Promoted => "promoted",
            Self::InputsDiffer => "inputs-differ",
            Self::InputsUnproved => "inputs-unproved",
        }
    }

    fn parse(text: &str) -> Self {
        match text {
            "promoted" => Self::Promoted,
            "inputs-differ" => Self::InputsDiffer,
            _ => Self::InputsUnproved,
        }
    }
}

/// Which original group of the source record a context is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContextOrigin {
    /// An original version-3 collection, by ID.
    Collection(String),
    /// A command-observation run.
    Command(CommandRun),
}

/// One original producer context of a source record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceContext {
    pub origin: ContextOrigin,
    pub environment: String,
    pub head: String,
    pub tree: String,
    pub outcome: ContextOutcome,
}

impl SourceContext {
    fn sort_key(&self) -> (&ContextOrigin, &str, &str, &str) {
        (&self.origin, &self.environment, &self.head, &self.tree)
    }

    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "source context", |fields| {
            let collection = fields.optional("collection_id", sha256);
            let run = fields.optional("run", read_run);
            let environment = fields.required("environment", one_of(ENVIRONMENTS));
            let head = fields.required("head", git_object);
            let tree = fields.required("tree", git_object);
            let outcome = fields.required("outcome", one_of(CONTEXT_OUTCOMES));
            let origin = match (collection?, run?) {
                (Some(collection), None) => ContextOrigin::Collection(collection),
                (None, Some(run)) => ContextOrigin::Command(run),
                _ => {
                    fields.problem(
                        "collection_id",
                        "invalid-field",
                        "and run: exactly one names the context's original group",
                    );
                    return None;
                }
            };
            Some(Self {
                origin,
                environment: environment?,
                head: head?,
                tree: tree?,
                outcome: ContextOutcome::parse(&outcome?),
            })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        match &self.origin {
            ContextOrigin::Collection(id) => {
                object.insert("collection_id", Json::string(id));
            }
            ContextOrigin::Command(run) => {
                let mut nested = Object::new();
                nested
                    .insert("workflow", Json::string(&run.workflow))
                    .insert("run_id", Json::string(&run.run_id))
                    .insert("attempt", Json::uint(run.attempt));
                object.insert("run", nested);
            }
        }
        object
            .insert("environment", Json::string(&self.environment))
            .insert("head", Json::string(&self.head))
            .insert("tree", Json::string(&self.tree))
            .insert("outcome", self.outcome.as_str());
        Json::Object(object)
    }
}

fn read_run(value: &Json, pointer: &str) -> Result<CommandRun, Vec<Problem>> {
    nested(value, pointer, "run", |fields| {
        let workflow = fields.required("workflow", string);
        let run_id = fields.required("run_id", string);
        let attempt = fields.required("attempt", positive);
        Some(CommandRun {
            workflow: workflow?,
            run_id: run_id?,
            attempt: attempt?,
        })
    })
}

/// One record found in a merged pull request's prefix or its source
/// branch's, at an input key computed at the boundary head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionSource {
    pub pull_request: u64,
    /// `prs/<number>` or `branches/<digest>`.
    pub scope: String,
    /// The key's cell (a narrowed key's environment is the producer's).
    pub cell: CellKey,
    pub inputs: String,
    /// The index key read, relative to the repository segment.
    pub index: String,
    /// The index's ETag when it was read, quotes included.
    pub etag: String,
    /// The revision the index named, relative to the repository segment.
    pub revision: String,
    pub sha256: String,
    /// Every original group of the revision, sorted, never empty.
    pub contexts: Vec<SourceContext>,
}

impl PromotionSource {
    fn sort_key(&self) -> (&CellKey, &str, &str) {
        (&self.cell, &self.inputs, &self.scope)
    }

    /// Whether any of its contexts was promoted.
    pub fn promoted(&self) -> bool {
        self.contexts.iter().any(|context| context.outcome == ContextOutcome::Promoted)
    }

    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "promotion source", |fields| {
            let pull_request = fields.required("pull_request", positive);
            let scope = fields.required("scope", string);
            let cell = read_cell(fields);
            let inputs = fields.required("inputs", string);
            let index = fields.required("index", string);
            let etag = fields.required("etag", string);
            let revision = fields.required("revision", string);
            let digest = fields.required("sha256", sha256);
            let contexts = fields.required("contexts", |value, pointer| {
                array(value, pointer, SourceContext::read)
            });
            Some(Self {
                pull_request: pull_request?,
                scope: scope?,
                cell: cell?,
                inputs: inputs?,
                index: index?,
                etag: etag?,
                revision: revision?,
                sha256: digest?,
                contexts: contexts?,
            })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = cell_json(&self.cell);
        object
            .insert("pull_request", Json::uint(self.pull_request))
            .insert("scope", Json::string(&self.scope))
            .insert("inputs", Json::string(&self.inputs))
            .insert("index", Json::string(&self.index))
            .insert("etag", Json::string(&self.etag))
            .insert("revision", Json::string(&self.revision))
            .insert("sha256", Json::string(&self.sha256))
            .insert(
                "contexts",
                Json::Array(self.contexts.iter().map(SourceContext::to_json).collect()),
            );
        Json::Object(object)
    }
}

/// A requested cell's result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellOutcome {
    /// At least one context of some source was promoted for this cell.
    Promoted,
    /// Nothing was promoted: no record existed at the head's input keys, or
    /// none matched. The cell stays unproved and scheduled.
    Missing,
}

const CELL_OUTCOMES: &[&str] = &["promoted", "missing"];

impl CellOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Promoted => "promoted",
            Self::Missing => "missing",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotedCell {
    pub cell: CellKey,
    pub outcome: CellOutcome,
}

fn read_cell(fields: &mut Fields<'_>) -> Option<CellKey> {
    let package = fields.required("package", string);
    let environment = fields.required("environment", one_of(ENVIRONMENTS));
    let gate = fields.required("gate", one_of(GATES));
    Some(CellKey {
        package: package?,
        environment: environment?,
        gate: gate?,
    })
}

fn cell_json(cell: &CellKey) -> Object {
    let mut object = Object::new();
    object
        .insert("package", Json::string(&cell.package))
        .insert("environment", Json::string(&cell.environment))
        .insert("gate", Json::string(&cell.gate));
    object
}

/// `promotions/<head>.json`: one completed promotion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromotionBoundary {
    pub repository_id: u64,
    /// The admitted `main` head promotion ran up to.
    pub head: String,
    /// The latest completed boundary that is an ancestor of `head`; `None`
    /// for the first boundary.
    pub previous: Option<String>,
    /// SHA-256 of the exact plan bytes the cells and input keys came from,
    /// stored at `plans/sha256/<sha256>`.
    pub plan_sha256: String,
    /// The merged pull requests this boundary covers, by number. Empty for a
    /// direct push.
    pub pull_requests: Vec<MergedPullRequest>,
    /// The requested cells, sorted.
    pub cells: Vec<PromotedCell>,
    /// Every record found, sorted by cell, inputs, and scope.
    pub sources: Vec<PromotionSource>,
}

impl PromotionBoundary {
    /// The cells nothing was promoted for.
    pub fn missed(&self) -> impl Iterator<Item = &CellKey> {
        self.cells
            .iter()
            .filter(|cell| cell.outcome == CellOutcome::Missing)
            .map(|cell| &cell.cell)
    }

    /// The pull-request numbers this boundary covers.
    pub fn covered(&self) -> impl Iterator<Item = u64> + '_ {
        self.pull_requests.iter().map(|pull| pull.number)
    }

    fn source_problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (index, source) in self.sources.iter().enumerate() {
            let at = index_pointer("/sources", index);
            let pull = self.pull_requests.iter().find(|pull| pull.number == source.pull_request);
            match pull {
                None => problems.push(problem(
                    "invalid-field",
                    &format!("{at}/pull_request"),
                    "names a pull request the boundary does not cover",
                )),
                Some(pull) if pull.head_repository_id != self.repository_id => problems.push(problem(
                    "invalid-field",
                    &format!("{at}/pull_request"),
                    "names a fork pull request, whose evidence is never read",
                )),
                Some(pull) => {
                    if source.scope != format!("prs/{}", pull.number) && source.scope != pull.branch_scope() {
                        problems.push(problem(
                            "invalid-field",
                            &format!("{at}/scope"),
                            "must be the pull request's prs/{number} or its source branch's branches/{digest}",
                        ));
                    }
                }
            }
            if !is_input_descriptor(&source.inputs) {
                problems.push(problem(
                    "invalid-field",
                    &format!("{at}/inputs"),
                    "must be a gate-input identity, tree-{tree}, or narrowed/{filter-digest}/tree-{tree}",
                ));
            }
            if !valid_revision_binding(&source.revision, &source.sha256) {
                problems.push(problem(
                    "integrity",
                    &format!("{at}/revision"),
                    "must name a revision using a UUIDv4 attempt ID or its historical SHA-256",
                ));
            }
            if source.contexts.is_empty() {
                problems.push(problem("invalid-field", &format!("{at}/contexts"), "must name at least one context"));
            }
            if source.contexts.windows(2).any(|pair| pair[0].sort_key() >= pair[1].sort_key()) {
                problems.push(problem(
                    "invalid-field",
                    &format!("{at}/contexts"),
                    "must be sorted by origin, environment, head, and tree without duplicates",
                ));
            }
        }
        problems
    }
}

impl Document for PromotionBoundary {
    const KIND: &'static str = "promotion_boundary";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let head = fields.required("head", git_object);
        let previous = fields.optional("previous", git_object);
        let plan_sha256 = fields.required("plan_sha256", sha256);
        let pull_requests = fields.required("pull_requests", |value, pointer| {
            array(value, pointer, |value, pointer| {
                nested(value, pointer, "merged pull request", |fields| {
                    let number = fields.required("number", positive);
                    let head_repository_id = fields.required("head_repository_id", positive);
                    let head_ref = fields.required("head_ref", string);
                    let head_sha = fields.required("head_sha", git_object);
                    let merge_commit = fields.required("merge_commit", git_object);
                    Some(MergedPullRequest {
                        number: number?,
                        head_repository_id: head_repository_id?,
                        head_ref: head_ref?,
                        head_sha: head_sha?,
                        merge_commit: merge_commit?,
                    })
                })
            })
        });
        let cells = fields.required("cells", |value, pointer| {
            array(value, pointer, |value, pointer| {
                nested(value, pointer, "promoted cell", |fields| {
                    let cell = read_cell(fields);
                    let outcome = fields.required("outcome", one_of(CELL_OUTCOMES));
                    let outcome = match outcome?.as_str() {
                        "promoted" => CellOutcome::Promoted,
                        _ => CellOutcome::Missing,
                    };
                    Some(PromotedCell { cell: cell?, outcome })
                })
            })
        });
        let sources = fields.required("sources", |value, pointer| {
            array(value, pointer, PromotionSource::read)
        });
        Some(Self {
            repository_id: repository_id?,
            head: head?,
            previous: previous?,
            plan_sha256: plan_sha256?,
            pull_requests: pull_requests?,
            cells: cells?,
            sources: sources?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("head", Json::string(&self.head));
        if let Some(previous) = &self.previous {
            object.insert("previous", Json::string(previous));
        }
        object
            .insert("plan_sha256", Json::string(&self.plan_sha256))
            .insert(
                "pull_requests",
                Json::Array(
                    self.pull_requests
                        .iter()
                        .map(|pull| {
                            let mut object = Object::new();
                            object
                                .insert("number", Json::uint(pull.number))
                                .insert("head_repository_id", Json::uint(pull.head_repository_id))
                                .insert("head_ref", Json::string(&pull.head_ref))
                                .insert("head_sha", Json::string(&pull.head_sha))
                                .insert("merge_commit", Json::string(&pull.merge_commit));
                            Json::Object(object)
                        })
                        .collect(),
                ),
            )
            .insert(
                "cells",
                Json::Array(
                    self.cells
                        .iter()
                        .map(|cell| {
                            let mut object = cell_json(&cell.cell);
                            object.insert("outcome", cell.outcome.as_str());
                            Json::Object(object)
                        })
                        .collect(),
                ),
            )
            .insert(
                "sources",
                Json::Array(self.sources.iter().map(PromotionSource::to_json).collect()),
            );
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.previous.as_deref() == Some(self.head.as_str()) {
            problems.push(problem("invalid-field", "/previous", "must differ from head"));
        }
        if self.pull_requests.windows(2).any(|pair| pair[0].number >= pair[1].number) {
            problems.push(problem(
                "invalid-field",
                "/pull_requests",
                "must be sorted by number without duplicates",
            ));
        }
        if self.cells.windows(2).any(|pair| pair[0].cell >= pair[1].cell) {
            problems.push(problem(
                "invalid-field",
                "/cells",
                "must be sorted by package, environment, and gate without duplicates",
            ));
        }
        if self.sources.windows(2).any(|pair| pair[0].sort_key() >= pair[1].sort_key()) {
            problems.push(problem(
                "invalid-field",
                "/sources",
                "must be sorted by cell, inputs, and scope without duplicates",
            ));
        }
        problems.extend(self.source_problems());
        problems
    }
}
