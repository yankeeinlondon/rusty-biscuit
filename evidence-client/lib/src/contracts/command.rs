//! Command observations (`command_observation` version 1): durable proof of
//! a `lint` or `check` gate, which produces a `status.json` and a completion
//! record instead of JUnit reports.
//!
//! A command observation never carries test counts. Its ID is the SHA-256 of
//! its canonical content without `observation_id`, so it covers the
//! repository, the run context, the cell and its gate-input identity, the
//! planned invocation, the result, the original status and completion
//! artifacts by digest, and the retry link captured before execution.

use crate::canonical::python::repr;
use crate::canonical::{Json, Object, Problem, canonical, child_pointer, identity, load_strict};

use super::DocumentError;
use super::document::{
    Fields, array, count, git_object, header, hex_identity, nested, one_of, positive, problem,
    sha256, sorted_strings, string, string_array,
};
use super::original::{ENVIRONMENTS, OUTCOMES};
use super::proofs::{
    MEMBER_LIMIT, ProofCell, completion_binding_problems, validate_completion_record,
};

/// The gates a command observation proves.
pub const COMMAND_GATES: &[&str] = &["lint", "check"];

/// The producing run.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CommandRun {
    pub workflow: String,
    pub run_id: String,
    pub attempt: u64,
}

/// A companion suite the planned cell owed, by its identity.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Companion {
    pub name: String,
    pub identity: String,
}

/// What the plan asked the cell to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    /// The planned command, as the plan names it.
    pub command: String,
    /// The plan cell's `target_kinds`; sorted, unique.
    pub target_kinds: Vec<String>,
    /// A `check` cell's unchanged dependents; sorted, unique, often empty.
    pub dependents: Vec<String>,
    /// Sorted by name, unique.
    pub companions: Vec<Companion>,
}

/// An original artifact (`status.json` or a completion record) by digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactRef {
    /// The artifact member or file it was read from.
    pub reference: String,
    pub sha256: String,
    pub bytes: u64,
}

/// The fields a command observation's ID covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandObservationBody {
    pub repository_id: u64,
    pub environment: String,
    pub head: String,
    pub tree: String,
    pub run: CommandRun,
    pub package: String,
    /// `lint` or `check`.
    pub gate: String,
    pub gate_input_identity: String,
    pub invocation: Invocation,
    /// `pass` or `fail`.
    pub outcome: String,
    pub status: ArtifactRef,
    /// Absent for a failure that produced no completion record; required for
    /// a pass.
    pub completion: Option<ArtifactRef>,
    /// The predecessor this rerun named before it executed.
    pub retry_of: Option<String>,
}

/// A validated command observation. Its ID always equals the identity of its
/// content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandObservation {
    id: String,
    body: CommandObservationBody,
}

impl CommandObservation {
    /// Validates `body` and computes its ID.
    ///
    /// # Errors
    ///
    /// Every invariant problem.
    pub fn new(body: CommandObservationBody) -> Result<Self, DocumentError> {
        let problems = body_problems(&body, "");
        if !problems.is_empty() {
            return Err(DocumentError::Invalid(problems));
        }
        let id = identity(&canonical(&Json::Object(body_json(&body))));
        Ok(Self { id, body })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn body(&self) -> &CommandObservationBody {
        &self.body
    }

    /// Canonical text, from which the ID is computed (with `observation_id`
    /// removed).
    pub fn canonical(&self) -> String {
        canonical(&self.to_json())
    }

    /// The grouping key: original environment, head, tree, and run.
    pub fn context(&self) -> (&str, &str, &str, &CommandRun) {
        (
            &self.body.environment,
            &self.body.head,
            &self.body.tree,
            &self.body.run,
        )
    }

    pub(crate) fn to_json(&self) -> Json {
        let mut object = body_json(&self.body);
        object.insert("observation_id", Json::string(&self.id));
        Json::Object(object)
    }

    /// Reads the observation at `pointer`.
    ///
    /// # Errors
    ///
    /// Every located problem, a wrong `observation_id` included.
    pub fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        let mut fields =
            header(value, "command_observation", pointer).map_err(|error| match error {
                DocumentError::Incompatible {
                    found, supported, ..
                } => vec![problem(
                    "incompatible-version",
                    &child_pointer(pointer, "schema_version"),
                    format_args!(
                        "is {found}; this client reads command_observation version {supported}"
                    ),
                )],
                DocumentError::Invalid(problems) => problems,
            })?;
        let read = read_body(&mut fields);
        let id = fields.required("observation_id", sha256);
        fields.finish_nested()?;
        let (body, id) = (read.ok_or_else(Vec::new)?, id.ok_or_else(Vec::new)?);
        let mut problems = body_problems(&body, pointer);
        let expected = identity(&canonical(&Json::Object(body_json(&body))));
        if problems.is_empty() && id != expected {
            problems.push(problem(
                "observation-id-mismatch",
                &child_pointer(pointer, "observation_id"),
                "is not the identity of the observation's own content",
            ));
        }
        if problems.is_empty() {
            Ok(Self { id, body })
        } else {
            Err(problems)
        }
    }
}

fn read_body(fields: &mut Fields<'_>) -> Option<CommandObservationBody> {
    let repository_id = fields.required("repository_id", positive);
    let environment = fields.required("environment", one_of(ENVIRONMENTS));
    let head = fields.required("head", git_object);
    let tree = fields.required("tree", git_object);
    let run = fields.required("run", |value, pointer| {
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
    });
    let package = fields.required("package", string);
    let gate = fields.required("gate", one_of(COMMAND_GATES));
    let gate_input_identity = fields.required("gate_input_identity", hex_identity);
    let invocation = fields.required("invocation", |value, pointer| {
        nested(value, pointer, "invocation", |fields| {
            let command = fields.required("command", string);
            let target_kinds = fields.required("target_kinds", sorted_strings);
            let dependents = fields.required("dependents", |value, pointer| {
                if value.as_array().is_some_and(<[Json]>::is_empty) {
                    Ok(Vec::new())
                } else {
                    sorted_strings(value, pointer)
                }
            });
            let companions = fields.required("companions", |value, pointer| {
                let companions = array(value, pointer, |value, pointer| {
                    nested(value, pointer, "companion", |fields| {
                        let name = fields.required("name", string);
                        let identity = fields.required("identity", hex_identity);
                        Some(Companion {
                            name: name?,
                            identity: identity?,
                        })
                    })
                })?;
                if companions
                    .windows(2)
                    .any(|pair| pair[0].name >= pair[1].name)
                {
                    return Err(vec![problem(
                        "invalid-field",
                        pointer,
                        "must be sorted by name without duplicates",
                    )]);
                }
                Ok(companions)
            });
            Some(Invocation {
                command: command?,
                target_kinds: target_kinds?,
                dependents: dependents?,
                companions: companions?,
            })
        })
    });
    let outcome = fields.required("outcome", one_of(OUTCOMES));
    let status = fields.required("status", read_artifact);
    let completion = fields.optional("completion", read_artifact);
    let retry_of = fields.optional("retry_of", sha256);
    Some(CommandObservationBody {
        repository_id: repository_id?,
        environment: environment?,
        head: head?,
        tree: tree?,
        run: run?,
        package: package?,
        gate: gate?,
        gate_input_identity: gate_input_identity?,
        invocation: invocation?,
        outcome: outcome?,
        status: status?,
        completion: completion?,
        retry_of: retry_of?,
    })
}

fn read_artifact(value: &Json, pointer: &str) -> Result<ArtifactRef, Vec<Problem>> {
    nested(value, pointer, "artifact", |fields| {
        let reference = fields.required("reference", string);
        let sha256 = fields.required("sha256", sha256);
        let bytes = fields.required("bytes", count);
        Some(ArtifactRef {
            reference: reference?,
            sha256: sha256?,
            bytes: bytes?,
        })
    })
}

/// Invariants a body must hold however it was built.
fn body_problems(body: &CommandObservationBody, pointer: &str) -> Vec<Problem> {
    let at = |name: &str| child_pointer(pointer, name);
    let mut problems = Vec::new();
    let checks: [(bool, &str, &str); 8] = [
        (
            ENVIRONMENTS.contains(&body.environment.as_str()),
            "environment",
            "is not a known environment",
        ),
        (
            super::original::is_git_sha(&body.head),
            "head",
            "must be a full Git object ID",
        ),
        (
            super::original::is_git_sha(&body.tree),
            "tree",
            "must be a full Git object ID",
        ),
        (
            COMMAND_GATES.contains(&body.gate.as_str()),
            "gate",
            "must be lint or check: a test gate proves through its reports",
        ),
        (
            super::original::is_identity(&body.gate_input_identity),
            "gate_input_identity",
            "must be a hex identity",
        ),
        (
            OUTCOMES.contains(&body.outcome.as_str()),
            "outcome",
            "must be pass or fail",
        ),
        (
            body.repository_id > 0 && body.run.attempt > 0,
            "run",
            "needs a repository ID and an attempt of at least 1",
        ),
        (
            body.gate == "check" || body.invocation.dependents.is_empty(),
            "invocation",
            "names dependents, which only a check cell compiles",
        ),
    ];
    for (holds, name, detail) in checks {
        if !holds {
            problems.push(problem("invalid-field", &at(name), detail));
        }
    }
    if body.outcome == "pass" && body.completion.is_none() {
        problems.push(problem(
            "observation-proof-missing",
            &at("completion"),
            "is required on a pass: a successful command without its completion record is unproven",
        ));
    }
    let digests = std::iter::once(&body.status).chain(&body.completion);
    if digests.into_iter().any(|artifact| {
        !super::original::is_sha256(&artifact.sha256) || artifact.reference.is_empty()
    }) {
        problems.push(problem(
            "invalid-field",
            &at("status"),
            "artifacts need a reference and a SHA-256 digest",
        ));
    }
    if body
        .retry_of
        .as_deref()
        .is_some_and(|retry| !super::original::is_sha256(retry))
    {
        problems.push(problem(
            "invalid-field",
            &at("retry_of"),
            "must be a command observation ID",
        ));
    }
    problems
}

fn artifact_json(artifact: &ArtifactRef) -> Json {
    let mut object = Object::new();
    object
        .insert("reference", Json::string(&artifact.reference))
        .insert("sha256", Json::string(&artifact.sha256))
        .insert("bytes", Json::uint(artifact.bytes));
    Json::Object(object)
}

fn body_json(body: &CommandObservationBody) -> Object {
    let mut run = Object::new();
    run.insert("workflow", Json::string(&body.run.workflow))
        .insert("run_id", Json::string(&body.run.run_id))
        .insert("attempt", Json::uint(body.run.attempt));
    let companions = body
        .invocation
        .companions
        .iter()
        .map(|companion| {
            let mut object = Object::new();
            object
                .insert("name", Json::string(&companion.name))
                .insert("identity", Json::string(&companion.identity));
            Json::Object(object)
        })
        .collect();
    let mut invocation = Object::new();
    invocation
        .insert("command", Json::string(&body.invocation.command))
        .insert("target_kinds", string_array(&body.invocation.target_kinds))
        .insert("dependents", string_array(&body.invocation.dependents))
        .insert("companions", Json::Array(companions));
    let mut object = Object::new();
    object
        .insert("kind", "command_observation")
        .insert("schema_version", Json::uint(1))
        .insert("repository_id", Json::uint(body.repository_id))
        .insert("environment", Json::string(&body.environment))
        .insert("head", Json::string(&body.head))
        .insert("tree", Json::string(&body.tree))
        .insert("run", run)
        .insert("package", Json::string(&body.package))
        .insert("gate", Json::string(&body.gate))
        .insert(
            "gate_input_identity",
            Json::string(&body.gate_input_identity),
        )
        .insert("invocation", invocation)
        .insert("outcome", Json::string(&body.outcome))
        .insert("status", artifact_json(&body.status));
    if let Some(completion) = &body.completion {
        object.insert("completion", artifact_json(completion));
    }
    if let Some(retry) = &body.retry_of {
        object.insert("retry_of", Json::string(retry));
    }
    object
}

/// Every reason `status` and `completion` are not the original artifacts
/// `observation` cites, or do not bind to its cell and run.
///
/// Checks each artifact's length and SHA-256 against the observation, then
/// the `status.json` package, job, environment, result, and a check cell's
/// dependents, then the completion record's structure and its binding to
/// package, environment, gate, head, run, and attempt. Whether the cell is
/// the plan's owning cell is qualification's question.
pub fn command_artifact_problems(
    observation: &CommandObservation,
    status: &[u8],
    completion: Option<&[u8]>,
) -> Vec<Problem> {
    let body = observation.body();
    let mut problems = Vec::new();
    let mut digest = |name: &str, expected: &ArtifactRef, content: &[u8]| {
        if content.len() as u64 != expected.bytes
            || biscuit_hash::sha256_hash_bytes(content) != expected.sha256
        {
            problems.push(problem(
                "integrity",
                &format!("/{name}"),
                format_args!(
                    "bytes are not the original {} the observation cites",
                    expected.reference
                ),
            ));
            false
        } else {
            true
        }
    };
    let status_intact = digest("status", &body.status, status);
    let completion_intact = match (&body.completion, completion) {
        (Some(expected), Some(content)) => digest("completion", expected, content),
        (None, None) => false,
        (Some(_), None) | (None, Some(_)) => {
            problems.push(problem("integrity", "/completion", "bytes were supplied for a completion the observation does not cite, or are missing"));
            false
        }
    };
    if status_intact {
        problems.extend(status_problems(body, status));
    }
    if completion_intact && let Some(content) = completion {
        problems.extend(completion_problems(body, content));
    }
    problems
}

fn status_problems(body: &CommandObservationBody, status: &[u8]) -> Vec<Problem> {
    let document = match load_strict(status, MEMBER_LIMIT) {
        Ok(document) => document,
        Err(found) => {
            return vec![problem(
                "status-unreadable",
                "/status",
                format_args!("is not a strict JSON document ({})", found.code),
            )];
        }
    };
    let Some(status) = document.as_object() else {
        return vec![problem(
            "status-unreadable",
            "/status",
            "must be a JSON object",
        )];
    };
    let mut problems = Vec::new();
    for (name, expected) in [
        ("package", &body.package),
        ("job", &body.gate),
        ("environment", &body.environment),
    ] {
        if status.get(name).and_then(Json::as_str) != Some(expected.as_str()) {
            problems.push(problem(
                "status-binding",
                &format!("/status/{name}"),
                format_args!(
                    "is {}, this observation's is '{expected}'",
                    repr(status.get(name))
                ),
            ));
        }
    }
    let succeeded = status.get("result").and_then(Json::as_str) == Some("success");
    if succeeded != (body.outcome == "pass") {
        problems.push(problem(
            "status-binding",
            "/status/result",
            format_args!(
                "is {}, which does not record the observation's {}",
                repr(status.get("result")),
                body.outcome
            ),
        ));
    }
    if body.gate == "check" {
        // `None` unless the status lists strings only: a missing, null, or
        // malformed list is not an empty one, and no member is dropped.
        let recorded = status
            .get("dependents")
            .and_then(Json::as_array)
            .and_then(|dependents| {
                let mut names = dependents
                    .iter()
                    .map(Json::as_str)
                    .collect::<Option<Vec<&str>>>()?;
                names.sort_unstable();
                Some(names)
            });
        let planned: Vec<&str> = body
            .invocation
            .dependents
            .iter()
            .map(String::as_str)
            .collect();
        if recorded.as_ref() != Some(&planned) {
            problems.push(problem(
                "status-binding",
                "/status/dependents",
                "does not name exactly the planned dependents; a dependent check proves only the list it compiled",
            ));
        }
    }
    problems
}

fn completion_problems(body: &CommandObservationBody, completion: &[u8]) -> Vec<Problem> {
    let document = match load_strict(completion, MEMBER_LIMIT) {
        Ok(document) => document,
        Err(found) => {
            return vec![problem(
                "completion-plan-unreadable",
                "/completion",
                format_args!("is not a strict JSON document ({})", found.code),
            )];
        }
    };
    let relocate = |found: Problem| Problem {
        pointer: format!("/completion{}", found.pointer),
        ..found
    };
    let structural = validate_completion_record(&document);
    if !structural.is_empty() {
        return structural.into_iter().map(relocate).collect();
    }
    let Some(record) = document.as_object() else {
        return Vec::new();
    };
    let cell = ProofCell {
        package: body.package.clone(),
        gate: body.gate.clone(),
        environment: body.environment.clone(),
        head: body.head.clone(),
        target: String::new(),
        // Every command observation binds its run, as a hosted one does.
        producer_kind: "hosted".to_owned(),
        run_id: Some(body.run.run_id.clone()),
        attempt: Some(body.run.attempt),
    };
    completion_binding_problems(record, &cell)
        .into_iter()
        .map(relocate)
        .collect()
}

/// Command observations of one original run: environment, head, tree, and
/// run. Members are sorted by ID and unique.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandGroup {
    environment: String,
    head: String,
    tree: String,
    run: CommandRun,
    observations: Vec<CommandObservation>,
}

impl CommandGroup {
    /// Groups `observations`, which must share one context. Identical
    /// duplicates collapse.
    ///
    /// # Errors
    ///
    /// An empty list, or members from different runs.
    pub fn new(mut observations: Vec<CommandObservation>) -> Result<Self, DocumentError> {
        observations.sort_by(|left, right| left.id.cmp(&right.id));
        observations.dedup();
        let Some(first) = observations.first() else {
            return Err(DocumentError::one(
                "invalid-field",
                "/observations",
                "must name at least one command observation",
            ));
        };
        let (environment, head, tree, run) = first.context();
        let group = Self {
            environment: environment.to_owned(),
            head: head.to_owned(),
            tree: tree.to_owned(),
            run: run.clone(),
            observations: Vec::new(),
        };
        if observations
            .iter()
            .any(|observation| observation.context() != group.context())
        {
            return Err(DocumentError::one(
                "invalid-field",
                "/observations",
                "mixes command observations of different runs; each run is its own group",
            ));
        }
        Ok(Self {
            observations,
            ..group
        })
    }

    pub fn context(&self) -> (&str, &str, &str, &CommandRun) {
        (&self.environment, &self.head, &self.tree, &self.run)
    }

    pub fn observations(&self) -> &[CommandObservation] {
        &self.observations
    }

    pub(crate) fn sort_key(&self) -> (&str, &str, &str, &CommandRun) {
        self.context()
    }

    pub(crate) fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "command group", |fields| {
            let environment = fields.required("environment", one_of(ENVIRONMENTS));
            let head = fields.required("head", git_object);
            let tree = fields.required("tree", git_object);
            let run = fields.required("run", |value, pointer| {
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
            });
            let observations = fields.required("observations", |value, pointer| {
                array(value, pointer, CommandObservation::read)
            });
            let group = Self {
                environment: environment?,
                head: head?,
                tree: tree?,
                run: run?,
                observations: observations?,
            };
            if group.observations.is_empty() {
                fields.problem(
                    "observations",
                    "invalid-field",
                    "must name at least one command observation",
                );
                return None;
            }
            if group
                .observations
                .windows(2)
                .any(|pair| pair[0].id >= pair[1].id)
            {
                fields.problem(
                    "observations",
                    "invalid-field",
                    "must be sorted by observation_id without duplicates",
                );
                return None;
            }
            if group
                .observations
                .iter()
                .any(|observation| observation.context() != group.context())
            {
                fields.problem(
                    "observations",
                    "invalid-field",
                    "must all come from this group's environment, head, tree, and run",
                );
                return None;
            }
            Some(group)
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        let mut run = Object::new();
        run.insert("workflow", Json::string(&self.run.workflow))
            .insert("run_id", Json::string(&self.run.run_id))
            .insert("attempt", Json::uint(self.run.attempt));
        let mut object = Object::new();
        object
            .insert("environment", Json::string(&self.environment))
            .insert("head", Json::string(&self.head))
            .insert("tree", Json::string(&self.tree))
            .insert("run", run)
            .insert(
                "observations",
                Json::Array(
                    self.observations
                        .iter()
                        .map(CommandObservation::to_json)
                        .collect(),
                ),
            );
        Json::Object(object)
    }

    /// The union with `other` (same context): identical IDs collapse, and the
    /// same ID with different bytes is a conflict.
    pub(crate) fn merge(&self, other: &Self) -> Result<Self, Vec<Problem>> {
        let mut observations = self.observations.clone();
        for candidate in &other.observations {
            match observations
                .iter()
                .find(|existing| existing.id == candidate.id)
            {
                Some(existing) if existing.canonical() != candidate.canonical() => {
                    return Err(vec![problem(
                        "conflict",
                        "/command_groups",
                        format_args!(
                            "holds command observation {} twice with different bytes",
                            candidate.id
                        ),
                    )]);
                }
                Some(_) => {}
                None => observations.push(candidate.clone()),
            }
        }
        observations.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(Self {
            observations,
            ..self.clone()
        })
    }
}
