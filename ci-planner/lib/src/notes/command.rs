//! The `command` request: which lint cells of a plan the command records in
//! some Git notes prove.
//!
//! Python finds the notes and names them; everything about what a record
//! means is decided by [`evidence_client::qualification::decide_lint`], the
//! decision the evidence bucket's reader makes too.

use evidence_client::canonical::{Problem, child_pointer, index_pointer, load_strict};
use evidence_client::contracts::{COMMAND_COLLECTION_SIZE_LIMIT, CommandRecord, parse_note_collection};
use evidence_client::git_inputs::{GitObjects, ObjectId, read_now};
use evidence_client::qualification::{BlockingEvidence, CellDecision, PLAN_SIZE_LIMIT, Plan, decide_lint};

use super::{invalid, is_hex, text};
use crate::doc::{Json, Object};
use crate::obj;
use crate::selection::portability::SUPPLIERS;

const MEMBERS: &[&str] = &["command", "head", "notes", "plan"];
const NOTE_MEMBERS: &[&str] = &["blob", "commit", "environment"];
/// The environment whose lint cells a plan schedules.
const LINUX: &str = "ubuntu-latest";

/// One question: how the lint cells of the plan in a file are decided by the
/// command records of some version-4 notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRequest {
    plan: String,
    head: ObjectId,
    notes: Vec<Note>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Note {
    /// Whose notes ref holds it.
    environment: String,
    /// The commit it annotates.
    commit: ObjectId,
    blob: ObjectId,
}

impl CommandRequest {
    /// Reads a request object that has a `command` member.
    ///
    /// # Errors
    ///
    /// One located [`Problem`], as [`super::Request::parse`].
    pub(super) fn read(request: &Object) -> Result<Self, Problem> {
        members(request, "", MEMBERS, "a command request")?;
        if text(request, "command")? != "lint" {
            return Err(invalid("/command", "must be lint, the only command a note records"));
        }
        let plan = text(request, "plan")?;
        let head = object_id(request, "", "head")?;
        let items = request.get("notes").and_then(Json::as_array).ok_or_else(|| invalid("/notes", "must be a list of notes"))?;
        let notes = items.iter().enumerate().map(|(index, item)| Note::read(item, &index_pointer("/notes", index)));
        Ok(Self { plan, head, notes: notes.collect::<Result<_, _>>()? })
    }

    /// `{cells, rejections}`: one decision for each lint cell some record
    /// concerns, and every note or record that could not be used, each with
    /// its code. A plan that cannot be read, or states no lint credit, has no
    /// cells, so nothing is credited.
    pub(super) fn answer(&self, git: &dyn GitObjects) -> Object {
        let mut rejections = Vec::new();
        let cells = match self.read_plan() {
            Ok(plan) => self.decide(&plan, git, &mut rejections),
            Err(problem) => {
                rejections.push(format!("malformed-receipt: the resolved plan is unreadable: {problem}"));
                Vec::new()
            }
        };
        obj! {
            "cells" => Json::Array(cells),
            "rejections" => Json::Array(rejections.iter().map(|text| Json::string(text)).collect()),
        }
    }

    fn read_plan(&self) -> Result<Plan, String> {
        let bytes = std::fs::read(&self.plan).map_err(|error| format!("{}: {error}", self.plan))?;
        let value = load_strict(&bytes, PLAN_SIZE_LIMIT).map_err(|problem| problem.to_string())?;
        Plan::from_value(&value, &self.plan).map_err(|error| error.to_string())
    }

    fn decide(&self, plan: &Plan, git: &dyn GitObjects, rejections: &mut Vec<String>) -> Vec<Json> {
        if !plan.generation().credits_lint() {
            return Vec::new();
        }
        let mut records: Vec<(CommandRecord, String)> = Vec::new();
        for note in &self.notes {
            match note.records(git) {
                Ok(found) => {
                    let source = format!("refs/notes/ci-local/{}", note.environment);
                    records.extend(found.into_iter().map(|record| (record, source.clone())));
                }
                Err(why) => rejections.push(why),
            }
        }
        let mut decided = Vec::new();
        for planned in plan.cells().iter().filter(|cell| cell.cell.gate == "lint" && cell.cell.environment == LINUX) {
            let concerning: Vec<_> = records
                .iter()
                .filter(|(record, _)| {
                    let body = record.observation.body();
                    body.package == planned.cell.package && body.gate == planned.cell.gate
                })
                .cloned()
                .collect();
            if concerning.is_empty() {
                continue;
            }
            match read_now(decide_lint(plan, &self.head, &planned.cell, &concerning, git)) {
                Ok((decision, blocking)) => decided.push(Json::Object(decision_object(&decision, blocking.as_ref()))),
                Err(error) => rejections.push(format!(
                    "malformed-receipt: {}/{LINUX}/lint could not be decided from its command records: {error}",
                    planned.cell.package
                )),
            }
        }
        decided
    }
}

impl Note {
    fn read(value: &Json, at: &str) -> Result<Self, Problem> {
        let note = value.as_object().ok_or_else(|| invalid(at, "must be an object"))?;
        members(note, at, NOTE_MEMBERS, "a note")?;
        let environment = note.get("environment").and_then(Json::as_str).unwrap_or_default();
        if environment != LINUX && !SUPPLIERS.iter().any(|(name, _)| *name == environment) {
            let names: Vec<&str> = std::iter::once(LINUX).chain(SUPPLIERS.iter().map(|(name, _)| *name)).collect();
            return Err(invalid(&child_pointer(at, "environment"), &format!("must be one of {}", names.join(", "))));
        }
        Ok(Self {
            environment: environment.to_owned(),
            commit: object_id(note, at, "commit")?,
            blob: object_id(note, at, "blob")?,
        })
    }

    /// The note's command records, held to the ref and commit it was found
    /// at: a record under another environment's ref, or on another commit,
    /// claims a run it does not describe.
    fn records(&self, git: &dyn GitObjects) -> Result<Vec<CommandRecord>, String> {
        let on = format!("the {} note on {}", self.environment, &self.commit.0[..9]);
        let bytes = read_now(git.blob(&self.blob))
            .map_err(|error| format!("malformed-receipt: {on} could not be read: {error}"))?
            .ok_or_else(|| format!("malformed-receipt: {on} is not in this repository"))?;
        // `git notes` may end a note with a newline its writer did not send.
        let bytes = bytes.strip_suffix(b"\n").unwrap_or(&bytes);
        let (collection, records) = parse_note_collection(bytes, COMMAND_COLLECTION_SIZE_LIMIT)
            .map_err(|problems| format!("malformed-receipt: {on} holds no readable command records: {}", problems[0]))?;
        if collection.environment() != self.environment {
            return Err(format!("environment-mismatch: {on} is a collection for {}", collection.environment()));
        }
        let tree = read_now(git.commit_tree(&self.commit)).map_err(|error| format!("malformed-receipt: {on}: {error}"))?;
        if collection.head() != self.commit.0 || tree.is_none_or(|tree| tree.0 != collection.tree()) {
            return Err(format!("revision-mismatch: {on} describes another commit or tree"));
        }
        Ok(records)
    }
}

fn decision_object(decision: &CellDecision, blocking: Option<&BlockingEvidence>) -> Object {
    let blocking = blocking.map(|blocking| {
        let references = blocking.references.iter().map(|reference| {
            Json::Object(obj! { "identifier" => reference.identifier.as_str(), "source" => reference.source.as_str() })
        });
        obj! {
            "kind" => blocking.kind.as_str(),
            "reason" => blocking.reason.as_str(),
            "references" => Json::Array(references.collect()),
        }
    });
    obj! {
        "package" => decision.cell.package.as_str(),
        "environment" => decision.cell.environment.as_str(),
        "gate" => decision.cell.gate.as_str(),
        "state" => decision.state.as_str(),
        "evidence" => decision.evidence.clone().map_or(Json::Null, Json::Object),
        "blocking" => blocking.map_or(Json::Null, Json::Object),
        "reasons" => Json::Array(decision.reasons.iter().map(|reason| Json::string(reason)).collect()),
    }
}

/// Every member of `names`, and nothing else.
fn members(object: &Object, at: &str, names: &[&str], what: &str) -> Result<(), Problem> {
    for key in object.keys() {
        let name = key.to_string_lossy();
        if !names.contains(&name.as_str()) {
            return Err(invalid(&child_pointer(at, &name), &format!("is not a member of {what}")));
        }
    }
    match names.iter().find(|name| !object.contains(name)) {
        Some(missing) => Err(invalid(&child_pointer(at, missing), "is required")),
        None => Ok(()),
    }
}

fn object_id(object: &Object, at: &str, name: &str) -> Result<ObjectId, Problem> {
    let id = object.get(name).and_then(Json::as_str).unwrap_or_default();
    if !is_hex(id, 40) {
        return Err(invalid(&child_pointer(at, name), "must be a full object ID, 40 lowercase hex digits"));
    }
    Ok(ObjectId(id.to_owned()))
}
