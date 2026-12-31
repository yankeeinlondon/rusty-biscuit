//! Version-4 note collections: a version-3 observation collection plus the
//! command records (lint and check evidence) published with it.
//!
//! Only a Git note is ever a version-4 collection. R2, the inbox, and hosted
//! runs keep command observations in their own documents and collections at
//! version 3. `schema.validate_command_collection` judges the shape of
//! `commands` in the same words; what a record's documents mean is judged
//! only here.

use std::collections::BTreeMap;

use crate::canonical::python::{head, repr};
use crate::canonical::{Json, Object, Problem, child_pointer, index_pointer, load_strict};

use super::attempt_proof::AttemptProof;
use super::cell_record::{ProofSubject, subject_disagreement};
use super::command::CommandObservation;
use super::document::{nested, problem};
use super::original::{COLLECTION_SCHEMA_VERSION, is_version, keys};
use super::parse::ParsedCollection;

/// `schema.COMMAND_COLLECTION_SCHEMA_VERSION`.
pub const COMMAND_COLLECTION_SCHEMA_VERSION: u64 = 4;
/// `schema.COMMAND_COLLECTION_SIZE_LIMIT`: a version-4 note's canonical bytes
/// never exceed this. The version-3 collection inside it keeps its own bound.
pub const COMMAND_COLLECTION_SIZE_LIMIT: usize = 1024 * 1024;

/// `schema.COMMAND_COLLECTION_FIELDS`.
const COMMAND_COLLECTION_FIELDS: &[(&str, bool)] = &[
    ("schema_version", true),
    ("environment", true),
    ("head", true),
    ("tree", true),
    ("observations", true),
    ("commands", true),
];

/// One lint or check run: its observation, the proof of the attempt, and the
/// bytes the two cite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRecord {
    pub observation: CommandObservation,
    /// Bound to `observation`'s cell, run, head, and tree.
    pub proof: AttemptProof,
    /// Member name to text; never empty. Whether each cited digest has its
    /// member is qualification's question.
    pub members: BTreeMap<String, String>,
}

impl CommandRecord {
    /// Reads the record at `pointer`.
    ///
    /// # Errors
    ///
    /// Every located problem, including a proof of another cell, run, head,
    /// or tree than the observation's.
    pub fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        let record = nested(value, pointer, "command record", |fields| {
            let observation = fields.required("observation", CommandObservation::read);
            let proof = fields.required("proof", AttemptProof::read);
            let members = fields.required("members", read_members);
            Some(Self { observation: observation?, proof: proof?, members: members? })
        })?;
        let subject = ProofSubject::Command(&record.observation);
        match subject_disagreement(&child_pointer(pointer, "proof"), &record.proof, &subject) {
            Some(found) => Err(vec![found]),
            None => Ok(record),
        }
    }

    pub fn to_json(&self) -> Json {
        let mut members = Object::new();
        for (name, text) in &self.members {
            members.insert(name, Json::string(text));
        }
        let mut object = Object::new();
        object
            .insert("observation", self.observation.to_json())
            .insert("proof", self.proof.to_json())
            .insert("members", members);
        Json::Object(object)
    }
}

fn read_members(value: &Json, pointer: &str) -> Result<BTreeMap<String, String>, Vec<Problem>> {
    let Some(object) = value.as_object().filter(|object| !object.is_empty()) else {
        return Err(vec![problem(
            "invalid-field",
            pointer,
            format_args!("must be a non-empty object, not {}", repr(Some(value))),
        )]);
    };
    let mut members = BTreeMap::new();
    let mut problems = Vec::new();
    for (name, text) in object.iter() {
        let at = child_pointer(pointer, &name.to_string_lossy());
        match (name.as_str().filter(|name| !name.is_empty()), text.as_str()) {
            (Some(name), Some(text)) => {
                members.insert(name.to_owned(), text.to_owned());
            }
            (None, _) => problems.push(problem("invalid-field", &at, "needs a non-empty UTF-8 member name")),
            (_, None) => problems.push(problem(
                "invalid-field",
                &at,
                format_args!("must be UTF-8 text, not {}", repr(Some(text))),
            )),
        }
    }
    if problems.is_empty() { Ok(members) } else { Err(problems) }
}

/// A version-4 note of at most `max_bytes` bytes, as (its version-3
/// collection, its command records).
///
/// The first is what a version-3 note of the same observations would hold,
/// so its canonical bytes and collection ID are that note's.
///
/// # Errors
///
/// The loader problem, or every problem of the collection and of each
/// record: a malformed one, one out of `observation_id` order or repeated, or
/// one of another environment, head, or tree than the collection's.
pub fn parse_note_collection(
    bytes: &[u8],
    max_bytes: usize,
) -> Result<(ParsedCollection, Vec<CommandRecord>), Vec<Problem>> {
    let loaded = load_strict(bytes, max_bytes).map_err(|problem| vec![problem])?;
    let shape = || keys("observation collection", Some(&loaded), COMMAND_COLLECTION_FIELDS, "", "malformed-receipt");
    let Some(document) = loaded.as_object().filter(|object| object.contains("schema_version")) else {
        return Err(shape());
    };
    let version = document.get("schema_version");
    if !is_version(version, COMMAND_COLLECTION_SCHEMA_VERSION) {
        return Err(vec![Problem::coded(
            "/schema_version",
            format!(
                "unknown-schema-version: collection is version {}, this tool reads {COMMAND_COLLECTION_SCHEMA_VERSION}",
                repr(version)
            ),
        )]);
    }
    let problems = shape();
    if !problems.is_empty() {
        return Err(problems);
    }
    let mut projection = document.without("commands");
    projection.insert("schema_version", Json::uint(COLLECTION_SCHEMA_VERSION));
    let collection = ParsedCollection::from_value(Json::Object(projection));
    let commands = read_commands(document.get("commands"), collection.as_ref().ok());
    match (collection, commands) {
        (Ok(collection), Ok(commands)) => Ok((collection, commands)),
        (Err(problems), Ok(_)) | (Ok(_), Err(problems)) => Err(problems),
        (Err(mut problems), Err(found)) => {
            problems.extend(found);
            Err(problems)
        }
    }
}

/// `collection` is `None` when it is invalid itself, so there is no context
/// to hold the records to.
fn read_commands(value: Option<&Json>, collection: Option<&ParsedCollection>) -> Result<Vec<CommandRecord>, Vec<Problem>> {
    let Some(items) = value.and_then(Json::as_array) else {
        return Err(vec![Problem::coded(
            "/commands",
            "malformed-receipt: collection commands must be a list".to_owned(),
        )]);
    };
    let mut commands: Vec<CommandRecord> = Vec::with_capacity(items.len());
    let mut problems = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let pointer = index_pointer("/commands", index);
        let record = match CommandRecord::read(item, &pointer) {
            Ok(record) => record,
            Err(found) => {
                problems.extend(found);
                continue;
            }
        };
        let observation = child_pointer(&pointer, "observation");
        let body = record.observation.body();
        if let Some(collection) = collection {
            for (name, found, expected) in [
                ("environment", &body.environment, collection.environment()),
                ("head", &body.head, collection.head()),
                ("tree", &body.tree, collection.tree()),
            ] {
                if found != expected {
                    problems.push(problem(
                        "invalid-field",
                        &child_pointer(&observation, name),
                        format_args!("is '{found}', and the collection's is '{expected}'"),
                    ));
                }
            }
        }
        let id = record.observation.id();
        let detail = match commands.last().map(|previous| previous.observation.id().cmp(id)) {
            Some(std::cmp::Ordering::Equal) => Some(format!("repeats observation {}", head(id, 12))),
            Some(std::cmp::Ordering::Greater) => Some("is not in observation_id order".to_owned()),
            _ => None,
        };
        if let Some(detail) = detail {
            problems.push(Problem::coded(
                &child_pointer(&observation, "observation_id"),
                format!("malformed-receipt: collection commands[{index}] {detail}"),
            ));
        }
        commands.push(record);
    }
    if problems.is_empty() { Ok(commands) } else { Err(problems) }
}
