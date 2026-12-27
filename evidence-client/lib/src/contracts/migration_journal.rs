//! `migration_journal` (version 1): the durable account of importing the
//! Git-note evidence, stored at `rb/control/migration.json` beside the
//! cutover state.
//!
//! It records the note refs the import read, every source record's
//! disposition with its context and justification, every write the import
//! made with the index, revision, and entity tag it acknowledged, and the
//! host's own pending bundles, which are reconciled separately because the
//! import never publishes them. An import replaces it only by entity tag,
//! so two imports can never interleave. See
//! `evidence-client/docs/cutover.md`.

use crate::canonical::{Json, Object, Problem, child_pointer, index_pointer};

use super::document::{
    Document, Fields, array, count, git_object, hex_identity, nested, one_of, problem, sha256,
    sorted_strings, string, string_array,
};
use super::original::{ENVIRONMENTS, FILTER_KINDS};
use super::test_filter::{FilterKind, TestFilter};

/// How one source record was reconciled.
pub const DISPOSITIONS: &[&str] = &[
    "imported",
    "duplicate",
    "rejected",
    "unavailable",
    "superseded-not-imported",
];

/// What a note held.
pub const SOURCE_GENERATIONS: &[&str] = &["collection", "receipt", "legacy-receipt", "unreadable"];

/// The journal's own state: `reconciled` once every write is complete.
pub const JOURNAL_STATES: &[&str] = &["in-progress", "reconciled"];

/// A write's kind: a staged bundle appended through the append protocol, or
/// a version-1 receipt written create-only under `legacy/`.
pub const WRITE_KINDS: &[&str] = &["bundle", "legacy"];

pub const WRITE_STATES: &[&str] = &["pending", "complete"];

/// The note refs an import reads: per-environment evidence only.
pub const NOTE_REF_PREFIXES: &[&str] = &["refs/notes/ci-local/", "refs/notes/ci-remote/"];

/// A large import journals several thousand observations; this bound sits
/// well above that and below anything a single object write should carry.
pub const MIGRATION_JOURNAL_LIMIT: usize = 8 * 1024 * 1024;

/// One note ref as the import read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteRef {
    pub name: String,
    pub oid: String,
}

/// One reconciled source record: an observation of a note's collection (or
/// of the collection a version-2 receipt adapts to), or a whole note that
/// holds no observation the import can name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalRecord {
    /// The observation ID, or the note's blob ID for a whole note.
    pub id: String,
    /// The note ref the record was read from.
    pub reference: String,
    /// The commit the note is attached to.
    pub commit: String,
    /// The note's blob ID.
    pub note: String,
    pub environment: String,
    /// One of [`SOURCE_GENERATIONS`].
    pub generation: String,
    /// One of [`DISPOSITIONS`].
    pub disposition: String,
    pub justification: String,
    /// The observed cell's package and gate, for an observation.
    pub package: Option<String>,
    pub gate: Option<String>,
    pub test_filter: Option<TestFilter>,
    /// The observation's outcome (`pass`, `fail`, ...), which later imports
    /// order new notes against.
    pub outcome: Option<String>,
    /// The [`JournalWrite`] that carries the record into the bucket.
    pub write: Option<String>,
}

/// One target a write acknowledged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteAcknowledgment {
    /// The full index (or legacy) key.
    pub index: String,
    /// The revision key the index named, or for a legacy receipt the
    /// SHA-256 of its bytes.
    pub revision: String,
    pub etag: String,
}

/// One effect of the import on the bucket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalWrite {
    /// A bundle ID, or the legacy key.
    pub id: String,
    /// One of [`WRITE_KINDS`].
    pub kind: String,
    /// One of [`WRITE_STATES`].
    pub state: String,
    /// Every key the write publishes, sorted.
    pub targets: Vec<String>,
    /// Sorted by index; `complete` exactly when every target is here.
    pub acknowledged: Vec<WriteAcknowledgment>,
}

/// One of the host's own pending bundles, which activation replays.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingEntry {
    pub bundle: String,
    pub scope: String,
    pub head: String,
    pub targets: u64,
    pub acknowledged: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationJournal {
    /// One of [`JOURNAL_STATES`].
    pub state: String,
    /// The main tip the latest run imported against.
    pub main_tip: String,
    /// SHA-256 of the pinned plan that run used.
    pub plan_sha256: String,
    /// Sorted by name.
    pub refs: Vec<NoteRef>,
    /// Sorted by `(ref, commit, id)`.
    pub records: Vec<JournalRecord>,
    /// Sorted by ID.
    pub writes: Vec<JournalWrite>,
    /// Sorted by bundle ID.
    pub pending: Vec<PendingEntry>,
}

impl MigrationJournal {
    pub fn write(&self, id: &str) -> Option<&JournalWrite> {
        self.writes.iter().find(|write| write.id == id)
    }

    /// How many records have `disposition`.
    pub fn count(&self, disposition: &str) -> usize {
        self.records.iter().filter(|record| record.disposition == disposition).count()
    }
}

fn note_ref(value: &Json, pointer: &str) -> Result<NoteRef, Vec<Problem>> {
    nested(value, pointer, "note ref", |fields| {
        let name = fields.required("ref", string);
        let oid = fields.required("oid", git_object);
        Some(NoteRef { name: name?, oid: oid? })
    })
}

fn record(value: &Json, pointer: &str) -> Result<JournalRecord, Vec<Problem>> {
    nested(value, pointer, "journal record", |fields| {
        let id = fields.required("id", hex_identity);
        let reference = fields.required("ref", string);
        let commit = fields.required("commit", git_object);
        let note = fields.required("note", git_object);
        let environment = fields.required("environment", one_of(ENVIRONMENTS));
        let generation = fields.required("generation", one_of(SOURCE_GENERATIONS));
        let disposition = fields.required("disposition", one_of(DISPOSITIONS));
        let justification = fields.required("justification", string);
        let package = fields.optional("package", string);
        let gate = fields.optional("gate", string);
        let expression = fields.optional("test_filter", string);
        let kind = fields.optional("filter_kind", one_of(FILTER_KINDS));
        let outcome = fields.optional("outcome", string);
        let write = fields.optional("write", string);
        let test_filter = match (expression?, kind?) {
            (Some(expression), kind) => {
                let kind = kind.and_then(|kind| FilterKind::parse(&kind)).unwrap_or(FilterKind::TestInput);
                Some(TestFilter::new(kind, expression))
            }
            (None, None) => None,
            (None, Some(_)) => {
                fields.problem("filter_kind", "invalid-field", "is present only beside a test_filter");
                return None;
            }
        };
        Some(JournalRecord {
            id: id?,
            reference: reference?,
            commit: commit?,
            note: note?,
            environment: environment?,
            generation: generation?,
            disposition: disposition?,
            justification: justification?,
            package: package?,
            gate: gate?,
            test_filter,
            outcome: outcome?,
            write: write?,
        })
    })
}

fn acknowledgment(value: &Json, pointer: &str) -> Result<WriteAcknowledgment, Vec<Problem>> {
    nested(value, pointer, "acknowledgment", |fields| {
        let index = fields.required("index", string);
        let revision = fields.required("revision", string);
        let etag = fields.required("etag", string);
        Some(WriteAcknowledgment { index: index?, revision: revision?, etag: etag? })
    })
}

fn write(value: &Json, pointer: &str) -> Result<JournalWrite, Vec<Problem>> {
    nested(value, pointer, "journal write", |fields| {
        let id = fields.required("id", string);
        let kind = fields.required("kind", one_of(WRITE_KINDS));
        let state = fields.required("state", one_of(WRITE_STATES));
        let targets = fields.required("targets", sorted_strings);
        let acknowledged = fields.required("acknowledged", |value, at| array(value, at, acknowledgment));
        Some(JournalWrite { id: id?, kind: kind?, state: state?, targets: targets?, acknowledged: acknowledged? })
    })
}

fn pending(value: &Json, pointer: &str) -> Result<PendingEntry, Vec<Problem>> {
    nested(value, pointer, "pending bundle", |fields| {
        let bundle = fields.required("bundle", sha256);
        let scope = fields.required("scope", string);
        let head = fields.required("head", git_object);
        let targets = fields.required("targets", count);
        let acknowledged = fields.required("acknowledged", count);
        Some(PendingEntry {
            bundle: bundle?,
            scope: scope?,
            head: head?,
            targets: targets?,
            acknowledged: acknowledged?,
        })
    })
}

fn optional_text(object: &mut Object, name: &str, value: Option<&String>) {
    if let Some(value) = value {
        object.insert(name, Json::string(value));
    }
}

/// `problem` at `/{list}/{index}/{field}`.
fn at(list: &str, index: usize, field: &str) -> String {
    child_pointer(&index_pointer(&format!("/{list}"), index), field)
}

fn unsorted<T, K: Ord>(items: &[T], key: impl Fn(&T) -> K, list: &str, what: &str) -> Option<Problem> {
    items
        .windows(2)
        .any(|pair| key(&pair[0]) >= key(&pair[1]))
        .then(|| problem("invalid-field", &format!("/{list}"), format_args!("must be sorted by {what} without duplicates")))
}

impl Document for MigrationJournal {
    const KIND: &'static str = "migration_journal";
    const MAX_BYTES: usize = MIGRATION_JOURNAL_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let state = fields.required("state", one_of(JOURNAL_STATES));
        let main_tip = fields.required("main_tip", git_object);
        let plan_sha256 = fields.required("plan_sha256", sha256);
        let refs = fields.required("refs", |value, at| array(value, at, note_ref));
        let records = fields.required("records", |value, at| array(value, at, record));
        let writes = fields.required("writes", |value, at| array(value, at, write));
        let pending = fields.required("pending", |value, at| array(value, at, pending));
        Some(Self {
            state: state?,
            main_tip: main_tip?,
            plan_sha256: plan_sha256?,
            refs: refs?,
            records: records?,
            writes: writes?,
            pending: pending?,
        })
    }

    fn body(&self) -> Object {
        let refs = self.refs.iter().map(|found| {
            let mut object = Object::new();
            object.insert("ref", Json::string(&found.name)).insert("oid", Json::string(&found.oid));
            Json::Object(object)
        });
        let records = self.records.iter().map(|record| {
            let mut object = Object::new();
            object
                .insert("id", Json::string(&record.id))
                .insert("ref", Json::string(&record.reference))
                .insert("commit", Json::string(&record.commit))
                .insert("note", Json::string(&record.note))
                .insert("environment", Json::string(&record.environment))
                .insert("generation", Json::string(&record.generation))
                .insert("disposition", Json::string(&record.disposition))
                .insert("justification", Json::string(&record.justification));
            optional_text(&mut object, "package", record.package.as_ref());
            optional_text(&mut object, "gate", record.gate.as_ref());
            if let Some(filter) = &record.test_filter {
                filter.write(&mut object);
            }
            optional_text(&mut object, "outcome", record.outcome.as_ref());
            optional_text(&mut object, "write", record.write.as_ref());
            Json::Object(object)
        });
        let writes = self.writes.iter().map(|write| {
            let acknowledged = write.acknowledged.iter().map(|known| {
                let mut object = Object::new();
                object
                    .insert("index", Json::string(&known.index))
                    .insert("revision", Json::string(&known.revision))
                    .insert("etag", Json::string(&known.etag));
                Json::Object(object)
            });
            let mut object = Object::new();
            object
                .insert("id", Json::string(&write.id))
                .insert("kind", Json::string(&write.kind))
                .insert("state", Json::string(&write.state))
                .insert("targets", string_array(&write.targets))
                .insert("acknowledged", Json::Array(acknowledged.collect()));
            Json::Object(object)
        });
        let pending = self.pending.iter().map(|entry| {
            let mut object = Object::new();
            object
                .insert("bundle", Json::string(&entry.bundle))
                .insert("scope", Json::string(&entry.scope))
                .insert("head", Json::string(&entry.head))
                .insert("targets", Json::uint(entry.targets))
                .insert("acknowledged", Json::uint(entry.acknowledged));
            Json::Object(object)
        });
        let mut object = Object::new();
        object
            .insert("state", Json::string(&self.state))
            .insert("main_tip", Json::string(&self.main_tip))
            .insert("plan_sha256", Json::string(&self.plan_sha256))
            .insert("refs", Json::Array(refs.collect()))
            .insert("records", Json::Array(records.collect()))
            .insert("writes", Json::Array(writes.collect()))
            .insert("pending", Json::Array(pending.collect()));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        problems.extend(unsorted(&self.refs, |found| found.name.clone(), "refs", "ref"));
        for (index, found) in self.refs.iter().enumerate() {
            let environment = NOTE_REF_PREFIXES.iter().find_map(|prefix| found.name.strip_prefix(prefix));
            if !environment.is_some_and(|environment| ENVIRONMENTS.contains(&environment)) {
                problems.push(problem(
                    "invalid-field",
                    &at("refs", index, "ref"),
                    "must be refs/notes/ci-local/<environment> or refs/notes/ci-remote/<environment>",
                ));
            }
        }
        problems.extend(unsorted(
            &self.records,
            |record| (record.reference.clone(), record.commit.clone(), record.id.clone()),
            "records",
            "ref, commit, and id",
        ));
        for (index, record) in self.records.iter().enumerate() {
            if record.package.is_some() != record.gate.is_some()
                || (record.test_filter.is_some() && record.package.is_none())
                || record.outcome.is_some() != record.package.is_some()
            {
                problems.push(problem(
                    "invalid-field",
                    &at("records", index, "package"),
                    "gate, and outcome must be given together, and a test_filter only with them",
                ));
            }
            match (record.disposition.as_str(), &record.write) {
                // An unavailable record without a write would be history the
                // import lost, which a reconciled journal must never hold.
                ("imported" | "unavailable", None) => problems.push(problem(
                    "missing-field",
                    &at("records", index, "write"),
                    "is required: an imported or unavailable record names the write that carries it",
                )),
                ("duplicate" | "rejected" | "superseded-not-imported", Some(_)) => problems.push(problem(
                    "invalid-field",
                    &at("records", index, "write"),
                    "is only for a record the import wrote",
                )),
                (_, Some(id)) if self.write(id).is_none() => problems.push(problem(
                    "invalid-field",
                    &at("records", index, "write"),
                    "names no write of this journal",
                )),
                _ => {}
            }
        }
        problems.extend(unsorted(&self.writes, |write| write.id.clone(), "writes", "id"));
        for (index, write) in self.writes.iter().enumerate() {
            if write.kind == "bundle" && sha256(&Json::string(&write.id), "").is_err() {
                problems.push(problem("invalid-field", &at("writes", index, "id"), "must be a bundle ID"));
            }
            if write.kind == "legacy" && write.targets != [write.id.clone()] {
                problems.push(problem(
                    "invalid-field",
                    &at("writes", index, "targets"),
                    "must be exactly the legacy key a legacy write publishes",
                ));
            }
            if write.targets.is_empty() {
                problems.push(problem("invalid-field", &at("writes", index, "targets"), "must not be empty"));
            }
            problems.extend(unsorted(
                &write.acknowledged,
                |known| known.index.clone(),
                &format!("writes/{index}/acknowledged"),
                "index",
            ));
            if write.acknowledged.iter().any(|known| !write.targets.contains(&known.index)) {
                problems.push(problem(
                    "invalid-field",
                    &at("writes", index, "acknowledged"),
                    "acknowledges a key that is not a target of the write",
                ));
            }
            let covered = write.acknowledged.len() == write.targets.len();
            if covered != (write.state == "complete") {
                problems.push(problem(
                    "invalid-field",
                    &at("writes", index, "state"),
                    "is complete exactly when every target is acknowledged",
                ));
            }
        }
        if self.state == "reconciled" && self.writes.iter().any(|write| write.state != "complete") {
            problems.push(problem("invalid-field", "/state", "is reconciled only once every write is complete"));
        }
        problems.extend(unsorted(&self.pending, |entry| entry.bundle.clone(), "pending", "bundle"));
        for (index, entry) in self.pending.iter().enumerate() {
            if entry.acknowledged > entry.targets {
                problems.push(problem(
                    "invalid-field",
                    &at("pending", index, "acknowledged"),
                    "cannot exceed the bundle's targets",
                ));
            }
        }
        problems
    }
}
