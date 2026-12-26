//! Cell records (`cell_record` versions 1 and 2): everything stored for one
//! cell at one input key, as immutable revisions.
//!
//! A record never becomes a version-3 collection. It keeps each original
//! collection as a [`CollectionGroup`] with that collection's ID, digest,
//! and context, retaining a subset of its observations byte for byte; retry
//! predecessors stay in the group they came from, so equal inputs never join
//! two collections into one retry graph. Command observations of `lint` and
//! `check` gates are kept in [`CommandGroup`]s by original run. Every
//! reference any retained observation cites has exactly one [`Attachment`].
//!
//! Version 2 adds the required `attempt_proofs` map: an [`AttemptProof`] per
//! original observation ID that has one. An empty map, or an ID without an
//! entry, carries no supplemental proof. Version 1 never holds the map and
//! stays the generation written by [`CellRecord::new`]; a value keeps the
//! generation it was read or built with.

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::{Json, Object, Problem, child_pointer, index_pointer};
use crate::keys::CellKey;

use super::attachment::{Attachment, BlobRef, ReferenceKind, merge_attachments, order_problems};
use super::attempt_proof::{AttemptProof, OriginalContext, Selection};
use super::command::{COMMAND_GATES, CommandGroup, CommandObservation};
use super::document::{
    Document, DocumentError, Fields, RECORD_SIZE_LIMIT, array, count, git_object, nested, one_of,
    positive, problem, sha256, string,
};
use super::original::{
    COLLECTION_SCHEMA_VERSION, COLLECTION_SIZE_LIMIT, ENVIRONMENTS, GATES, is_git_sha, is_identity,
    is_sha256,
};
use super::parse::{Observation, ParsedCollection};

/// What a record is about: whose evidence, where it was recorded, which
/// cell, and which input key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellRecordHeader {
    pub repository_id: u64,
    /// `main`, `prs/{number}`, or `branches/{branch-digest}`, as the key
    /// prefix spells it.
    pub scope: String,
    pub cell: CellKey,
    /// The input-key descriptor: a `gate_input_identity`, `tree-{tree}`, or
    /// `narrowed/{filter-digest}/tree-{tree}`.
    pub inputs: String,
}

/// The retained part of one original version-3 collection.
#[derive(Debug, Clone, PartialEq)]
pub struct CollectionGroup {
    /// The original collection's ID: the identity of its canonical text.
    collection_id: String,
    /// SHA-256 of the original bytes as received, canonical or not.
    collection_sha256: String,
    collection_bytes: u64,
    /// The identity of the retained subset as a collection of its own.
    retained_sha256: String,
    environment: String,
    head: String,
    tree: String,
    observations: Vec<Observation>,
}

impl CollectionGroup {
    /// The group retaining `retained` (observation IDs) of the original
    /// collection `original`. An empty `retained` is a compacted group.
    ///
    /// # Errors
    ///
    /// An original over [`COLLECTION_SIZE_LIMIT`], an invalid collection, an
    /// ID it does not hold, or a subset whose retry graph is incomplete.
    pub fn from_original(original: &[u8], retained: &[&str]) -> Result<Self, DocumentError> {
        let parsed = super::parse::parse_collection(original, COLLECTION_SIZE_LIMIT)
            .map_err(DocumentError::Invalid)?;
        Self::from_parsed(&parsed, biscuit_hash::sha256_hash_bytes(original), original.len() as u64, retained)
    }

    /// [`Self::from_original`] over a collection the caller has already
    /// parsed: `parsed` must be the parse of the original bytes whose SHA-256
    /// and length are given. A record of every cell of one collection then
    /// parses and hashes the original once, not once per record.
    pub(crate) fn from_parsed(
        parsed: &ParsedCollection,
        original_sha256: String,
        original_bytes: u64,
        retained: &[&str],
    ) -> Result<Self, DocumentError> {
        if let Some(missing) = retained
            .iter()
            .find(|id| !parsed.observation_ids().any(|found| found == **id))
        {
            return Err(DocumentError::one(
                "invalid-field",
                "/observations",
                format_args!("does not hold observation {missing}"),
            ));
        }
        let observations: Vec<Observation> = parsed
            .observations()
            .iter()
            .filter(|observation| retained.contains(&observation.id()))
            .cloned()
            .collect();
        Self::assemble(
            parsed.collection_id().to_owned(),
            original_sha256,
            original_bytes,
            [parsed.environment(), parsed.head(), parsed.tree()],
            observations
                .iter()
                .map(|observation| Json::Object(observation.value().clone()))
                .collect(),
            "",
        )
        .map_err(DocumentError::Invalid)
    }

    /// The group retaining only those of its observations whose IDs are in
    /// `retained`, without the original bytes: the original collection's ID,
    /// digest, length, and context are kept as they are. An empty result is
    /// a compacted group.
    ///
    /// # Errors
    ///
    /// A subset whose retry graph is incomplete: a retained retry must keep
    /// its predecessor.
    pub fn retain(&self, retained: &BTreeSet<&str>) -> Result<Self, DocumentError> {
        Self::assemble(
            self.collection_id.clone(),
            self.collection_sha256.clone(),
            self.collection_bytes,
            [&self.environment, &self.head, &self.tree],
            self.observations
                .iter()
                .filter(|observation| retained.contains(observation.id()))
                .map(|observation| Json::Object(observation.value().clone()))
                .collect(),
            "",
        )
        .map_err(DocumentError::Invalid)
    }

    /// Validates the retained subset as a collection of its own and records
    /// its identity.
    fn assemble(
        collection_id: String,
        collection_sha256: String,
        collection_bytes: u64,
        [environment, head, tree]: [&str; 3],
        observations: Vec<Json>,
        pointer: &str,
    ) -> Result<Self, Vec<Problem>> {
        let mut subset = Object::new();
        subset
            .insert("schema_version", Json::uint(COLLECTION_SCHEMA_VERSION))
            .insert("environment", environment)
            .insert("head", head)
            .insert("tree", tree)
            .insert("observations", Json::Array(observations));
        let parsed = ParsedCollection::from_value(Json::Object(subset)).map_err(|problems| {
            problems
                .into_iter()
                .map(|found| Problem {
                    pointer: format!("{pointer}{}", found.pointer),
                    ..found
                })
                .collect::<Vec<_>>()
        })?;
        Ok(Self {
            collection_id,
            collection_sha256,
            collection_bytes,
            retained_sha256: parsed.collection_id().to_owned(),
            environment: environment.to_owned(),
            head: head.to_owned(),
            tree: tree.to_owned(),
            observations: parsed.observations().to_vec(),
        })
    }

    pub fn collection_id(&self) -> &str {
        &self.collection_id
    }

    pub fn collection_sha256(&self) -> &str {
        &self.collection_sha256
    }

    pub fn collection_bytes(&self) -> u64 {
        self.collection_bytes
    }

    pub fn retained_sha256(&self) -> &str {
        &self.retained_sha256
    }

    pub fn environment(&self) -> &str {
        &self.environment
    }

    pub fn head(&self) -> &str {
        &self.head
    }

    pub fn tree(&self) -> &str {
        &self.tree
    }

    /// Retained observations in ID order, each with its original bytes.
    pub fn observations(&self) -> &[Observation] {
        &self.observations
    }

    fn provenance(&self) -> (&str, &str, u64, &str, &str, &str) {
        (
            &self.collection_id,
            &self.collection_sha256,
            self.collection_bytes,
            &self.environment,
            &self.head,
            &self.tree,
        )
    }

    /// The union with another retention of the same original collection.
    fn merge(&self, other: &Self) -> Result<Self, Vec<Problem>> {
        if self.provenance() != other.provenance() {
            return Err(vec![problem(
                "conflict",
                "/groups",
                format_args!(
                    "holds collection {} twice with different provenance",
                    self.collection_id
                ),
            )]);
        }
        let mut members: BTreeMap<&str, &Observation> = BTreeMap::new();
        for observation in self.observations.iter().chain(&other.observations) {
            match members.get(observation.id()) {
                Some(existing) if existing.canonical_bytes() != observation.canonical_bytes() => {
                    return Err(vec![problem(
                        "conflict",
                        "/groups",
                        format_args!(
                            "holds observation {} twice with different bytes",
                            observation.id()
                        ),
                    )]);
                }
                Some(_) => {}
                None => {
                    members.insert(observation.id(), observation);
                }
            }
        }
        Self::assemble(
            self.collection_id.clone(),
            self.collection_sha256.clone(),
            self.collection_bytes,
            [&self.environment, &self.head, &self.tree],
            members
                .values()
                .map(|observation| Json::Object(observation.value().clone()))
                .collect(),
            "/groups",
        )
    }

    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        let read = nested(value, pointer, "collection group", |fields| {
            let collection_id = fields.required("collection_id", sha256);
            let collection_sha256 = fields.required("collection_sha256", sha256);
            let collection_bytes = fields.required("collection_bytes", count);
            let retained_sha256 = fields.required("retained_sha256", sha256);
            let environment = fields.required("environment", one_of(ENVIRONMENTS));
            let head = fields.required("head", git_object);
            let tree = fields.required("tree", git_object);
            let observations = fields.required("observations", |value: &Json, pointer: &str| {
                match value.as_array() {
                    Some(items) => Ok(items.to_vec()),
                    None => Err(vec![problem(
                        "invalid-field",
                        pointer,
                        "must be a list of observations",
                    )]),
                }
            });
            if collection_bytes.is_some_and(|bytes| bytes > COLLECTION_SIZE_LIMIT as u64) {
                fields.problem(
                    "collection_bytes",
                    "document-too-large",
                    format_args!(
                        "exceeds the {COLLECTION_SIZE_LIMIT}-byte bound on an original collection"
                    ),
                );
                return None;
            }
            Some((
                collection_id?,
                collection_sha256?,
                collection_bytes?,
                retained_sha256?,
                [environment?, head?, tree?],
                observations?,
            ))
        })?;
        let (
            collection_id,
            collection_sha256,
            collection_bytes,
            retained_sha256,
            [environment, head, tree],
            observations,
        ) = read;
        let group = Self::assemble(
            collection_id,
            collection_sha256,
            collection_bytes,
            [&environment, &head, &tree],
            observations,
            pointer,
        )?;
        if group.retained_sha256 != retained_sha256 {
            return Err(vec![problem(
                "integrity",
                &child_pointer(pointer, "retained_sha256"),
                "is not the identity of the retained observations",
            )]);
        }
        Ok(group)
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("collection_id", Json::string(&self.collection_id))
            .insert("collection_sha256", Json::string(&self.collection_sha256))
            .insert("collection_bytes", Json::uint(self.collection_bytes))
            .insert("retained_sha256", Json::string(&self.retained_sha256))
            .insert("environment", Json::string(&self.environment))
            .insert("head", Json::string(&self.head))
            .insert("tree", Json::string(&self.tree))
            .insert(
                "observations",
                Json::Array(
                    self.observations
                        .iter()
                        .map(|observation| Json::Object(observation.value().clone()))
                        .collect(),
                ),
            );
        Json::Object(object)
    }
}

/// A reference a retained observation cites. `reference` is `None` for a
/// proof digest, which the observation records without a path.
struct Reference<'a> {
    id: &'a str,
    kind: ReferenceKind,
    reference: Option<&'a str>,
    digest: &'a str,
    bytes: Length,
}

/// The byte length a reference records.
#[derive(Clone, Copy)]
enum Length {
    /// A proof digest records none.
    Unrecorded,
    Exact(u64),
    /// A report count past `u64`, which the original validator accepts and
    /// no blob can match.
    Unrepresentable,
}

/// One immutable revision of a cell's evidence at one input key.
#[derive(Debug, Clone, PartialEq)]
pub struct CellRecord {
    /// The wire `schema_version`: [`FIRST_GENERATION`] or [`PROOF_GENERATION`].
    generation: u32,
    header: CellRecordHeader,
    groups: Vec<CollectionGroup>,
    command_groups: Vec<CommandGroup>,
    attachments: Vec<Attachment>,
    /// Empty in version 1.
    attempt_proofs: BTreeMap<String, AttemptProof>,
}

/// The cell-record generation without attempt proofs.
pub const FIRST_GENERATION: u32 = 1;
/// The cell-record generation that carries `attempt_proofs`.
pub const PROOF_GENERATION: u32 = 2;

impl CellRecord {
    /// A version-1 record from parts in any order. Groups of one original
    /// collection merge; identical observations and attachments collapse; an
    /// available attachment supersedes an unavailable one for the same
    /// reference.
    ///
    /// # Errors
    ///
    /// A `conflict` (one ID or reference with different bytes), any record
    /// invariant, or a canonical form over [`RECORD_SIZE_LIMIT`]. An
    /// oversized record is an error; it is never split.
    pub fn new(
        header: CellRecordHeader,
        groups: Vec<CollectionGroup>,
        command_groups: Vec<CommandGroup>,
        attachments: Vec<Attachment>,
    ) -> Result<Self, DocumentError> {
        Self::assemble(
            FIRST_GENERATION,
            header,
            groups,
            command_groups,
            attachments,
            BTreeMap::new(),
        )
    }

    /// A version-2 record: as [`Self::new`], with `proofs` keyed by the
    /// original observation ID each supplements. `attachments` must bind
    /// every proof reference. An empty `proofs` is a valid version-2 record
    /// with no supplemental proof.
    ///
    /// # Errors
    ///
    /// As [`Self::new`]; an `integrity` problem for two different proofs of
    /// one ID; any proof or binding problem.
    pub fn with_attempt_proofs(
        header: CellRecordHeader,
        groups: Vec<CollectionGroup>,
        command_groups: Vec<CommandGroup>,
        attachments: Vec<Attachment>,
        proofs: Vec<(String, AttemptProof)>,
    ) -> Result<Self, DocumentError> {
        let mut merged = BTreeMap::new();
        for (id, proof) in proofs {
            merge_proof(&mut merged, id, proof).map_err(DocumentError::Invalid)?;
        }
        Self::assemble(
            PROOF_GENERATION,
            header,
            groups,
            command_groups,
            attachments,
            merged,
        )
    }

    fn assemble(
        generation: u32,
        header: CellRecordHeader,
        groups: Vec<CollectionGroup>,
        command_groups: Vec<CommandGroup>,
        attachments: Vec<Attachment>,
        attempt_proofs: BTreeMap<String, AttemptProof>,
    ) -> Result<Self, DocumentError> {
        let mut merged_groups: Vec<CollectionGroup> = Vec::with_capacity(groups.len());
        let mut sorted = groups;
        sorted.sort_by(|left, right| left.collection_id.cmp(&right.collection_id));
        for group in sorted {
            match merged_groups.last_mut() {
                Some(last) if last.collection_id == group.collection_id => {
                    *last = last.merge(&group).map_err(DocumentError::Invalid)?;
                }
                _ => merged_groups.push(group),
            }
        }
        let mut merged_commands: Vec<CommandGroup> = Vec::with_capacity(command_groups.len());
        let mut sorted = command_groups;
        sorted.sort_by(|left, right| left.sort_key().cmp(&right.sort_key()));
        for group in sorted {
            match merged_commands.last_mut() {
                Some(last) if last.sort_key() == group.sort_key() => {
                    *last = last.merge(&group).map_err(DocumentError::Invalid)?;
                }
                _ => merged_commands.push(group),
            }
        }
        let attachments =
            merge_attachments(attachments, "/attachments").map_err(DocumentError::Invalid)?;
        let record = Self {
            generation,
            header,
            groups: merged_groups,
            command_groups: merged_commands,
            attachments,
            attempt_proofs,
        };
        record.to_canonical()?;
        Ok(record)
    }

    /// The union of two revisions of the same cell and inputs, as an append
    /// produces it, at the higher of their generations. Equal proofs of one
    /// ID collapse.
    ///
    /// # Errors
    ///
    /// Different headers, an `integrity` problem for different proofs of one
    /// ID, or as [`Self::new`].
    pub fn merge(&self, other: &Self) -> Result<Self, DocumentError> {
        if self.header != other.header {
            return Err(DocumentError::one(
                "conflict",
                "",
                "merges records of different repositories, scopes, cells, or inputs",
            ));
        }
        let mut proofs = self.attempt_proofs.clone();
        for (id, proof) in &other.attempt_proofs {
            merge_proof(&mut proofs, id.clone(), proof.clone()).map_err(DocumentError::Invalid)?;
        }
        Self::assemble(
            self.generation.max(other.generation),
            self.header.clone(),
            self.groups.iter().chain(&other.groups).cloned().collect(),
            self.command_groups
                .iter()
                .chain(&other.command_groups)
                .cloned()
                .collect(),
            self.attachments
                .iter()
                .chain(&other.attachments)
                .cloned()
                .collect(),
            proofs,
        )
    }

    /// The record holding only the observations (original and command) whose
    /// IDs are in `retained`, with their attachments and attempt proofs. A
    /// group or run left without observations is dropped, so a record
    /// compacted to nothing has no groups and stays a valid, empty record.
    ///
    /// # Errors
    ///
    /// A subset whose retry graph is incomplete, or as [`Self::new`].
    pub fn retain(&self, retained: &BTreeSet<&str>) -> Result<Self, DocumentError> {
        let mut groups = Vec::new();
        for group in &self.groups {
            let kept = group.retain(retained)?;
            if !kept.observations.is_empty() {
                groups.push(kept);
            }
        }
        let mut command_groups = Vec::new();
        for group in &self.command_groups {
            let kept: Vec<CommandObservation> = group
                .observations()
                .iter()
                .filter(|observation| retained.contains(observation.id()))
                .cloned()
                .collect();
            if !kept.is_empty() {
                command_groups.push(CommandGroup::new(kept)?);
            }
        }
        let attachments = self
            .attachments
            .iter()
            .filter(|attachment| retained.contains(attachment.observation_id.as_str()))
            .cloned()
            .collect();
        let proofs = self
            .attempt_proofs
            .iter()
            .filter(|(id, _)| retained.contains(id.as_str()))
            .map(|(id, proof)| (id.clone(), proof.clone()))
            .collect();
        // Never downgraded, even when no proof survives: a version-1 writer
        // must keep refusing this record rather than replace it with one it
        // can read.
        Self::assemble(
            self.generation,
            self.header.clone(),
            groups,
            command_groups,
            attachments,
            proofs,
        )
    }

    /// The same record under another header (promotion's move to `main`).
    /// Attempt proofs carry no scope, so they move unchanged.
    ///
    /// # Errors
    ///
    /// As [`Self::new`], for a header the record's observations do not fit.
    pub fn with_header(&self, header: CellRecordHeader) -> Result<Self, DocumentError> {
        Self::assemble(
            self.generation,
            header,
            self.groups.clone(),
            self.command_groups.clone(),
            self.attachments.clone(),
            self.attempt_proofs.clone(),
        )
    }

    /// The wire generation: [`FIRST_GENERATION`] or [`PROOF_GENERATION`].
    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// The supplemental proof of one observation, when the record holds one.
    pub fn attempt_proof(&self, observation_id: &str) -> Option<&AttemptProof> {
        self.attempt_proofs.get(observation_id)
    }

    /// Every attempt proof, by observation ID.
    pub fn attempt_proofs(&self) -> &BTreeMap<String, AttemptProof> {
        &self.attempt_proofs
    }

    /// Every observation ID the record holds, original and command.
    pub fn observation_ids(&self) -> BTreeSet<&str> {
        self.groups
            .iter()
            .flat_map(|group| group.observations.iter().map(Observation::id))
            .chain(
                self.command_groups
                    .iter()
                    .flat_map(|group| group.observations().iter().map(CommandObservation::id)),
            )
            .collect()
    }

    pub fn header(&self) -> &CellRecordHeader {
        &self.header
    }

    /// Original collection groups, sorted by collection ID.
    pub fn groups(&self) -> &[CollectionGroup] {
        &self.groups
    }

    /// Command observation groups, sorted by environment, head, tree, run.
    pub fn command_groups(&self) -> &[CommandGroup] {
        &self.command_groups
    }

    /// Sorted by observation, reference kind, reference, and digest.
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// The attachments of one observation (original or command).
    pub fn attachments_of<'a>(
        &'a self,
        observation_id: &'a str,
    ) -> impl Iterator<Item = &'a Attachment> {
        self.attachments
            .iter()
            .filter(move |attachment| attachment.observation_id == observation_id)
    }

    /// The blobs a pass by `observation_id` rests on, attempt-proof members
    /// included, when every one of its references is available and bound to
    /// its original digest; `None` otherwise. A failure's metadata stays
    /// readable either way; only a pass needs this.
    pub fn proof_blobs(&self, observation_id: &str) -> Option<Vec<&BlobRef>> {
        let attachments: Vec<&Attachment> = self
            .attachments
            .iter()
            .filter(|attachment| attachment.observation_id == observation_id)
            .collect();
        if attachments.is_empty() {
            return None;
        }
        attachments.into_iter().map(Attachment::proof).collect()
    }

    /// The blobs `observation_id`'s attempt proof cites: `Some` (empty
    /// without a proof) when every one is available and bound, `None`
    /// otherwise.
    pub fn supplemental_blobs(&self, observation_id: &str) -> Option<Vec<&BlobRef>> {
        self.attachments
            .iter()
            .filter(|attachment| {
                attachment.observation_id == observation_id
                    && attachment.reference_kind == ReferenceKind::AttemptProofMember
            })
            .map(Attachment::proof)
            .collect()
    }

    fn input_problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let inputs = self.header.inputs.as_str();
        let exact_tree = inputs.strip_prefix("tree-").filter(|tree| is_git_sha(tree));
        let narrowed = inputs
            .strip_prefix("narrowed/")
            .and_then(|rest| rest.split_once("/tree-"))
            .filter(|(digest, tree)| is_sha256(digest) && is_git_sha(tree));
        let identity = is_identity(inputs).then_some(inputs);
        if exact_tree.is_none() && narrowed.is_none() && identity.is_none() {
            problems.push(problem(
                "invalid-field",
                "/inputs",
                "must be a gate-input identity, tree-{tree}, or narrowed/{filter-digest}/tree-{tree}",
            ));
            return problems;
        }
        let tree = exact_tree.or(narrowed.map(|(_, tree)| tree));
        let cell = &self.header.cell;
        for (index, group) in self.groups.iter().enumerate() {
            let at = index_pointer("/groups", index);
            if group.environment != cell.environment {
                problems.push(problem(
                    "invalid-field",
                    &child_pointer(&at, "environment"),
                    "is not the record's environment",
                ));
            }
            if tree.is_some_and(|tree| tree != group.tree) {
                problems.push(problem(
                    "invalid-field",
                    &child_pointer(&at, "tree"),
                    "is not the tree the record's inputs name",
                ));
            }
            for (position, observation) in group.observations.iter().enumerate() {
                let at = index_pointer(&child_pointer(&at, "observations"), position);
                if observation.package() != cell.package || observation.gate() != cell.gate {
                    problems.push(problem(
                        "invalid-field",
                        &child_pointer(&at, "cell"),
                        "is not the record's cell",
                    ));
                }
                // Presence, not `test_filter()`: a filter that is not valid
                // Unicode still narrows the cell, and keys nothing here.
                let filtered = observation.cell().contains("test_filter");
                let filter = observation.test_filter();
                let bound = match (identity, narrowed) {
                    (Some(identity), _) => {
                        !filtered && observation.gate_input_identity() == Some(identity)
                    }
                    (_, Some((digest, _))) => filter.is_some_and(|filter| {
                        biscuit_hash::sha256_hash_bytes(filter.as_bytes()) == digest
                    }),
                    _ => !filtered,
                };
                if !bound {
                    problems.push(problem(
                        "invalid-field",
                        &child_pointer(&at, "cell"),
                        "is not keyed by the record's inputs",
                    ));
                }
            }
        }
        for (index, group) in self.command_groups.iter().enumerate() {
            let at = index_pointer("/command_groups", index);
            for observation in group.observations() {
                let body = observation.body();
                let keyed = match (identity, narrowed, exact_tree) {
                    (Some(identity), _, _) => body.gate_input_identity == identity,
                    (_, None, Some(tree)) => body.tree == tree,
                    _ => false,
                };
                if body.package != cell.package
                    || body.gate != cell.gate
                    || body.environment != cell.environment
                    || !keyed
                {
                    problems.push(problem(
                        "invalid-field",
                        &at,
                        format_args!("holds command observation {}, which is not the record's cell and inputs", observation.id()),
                    ));
                }
            }
        }
        problems
    }

    fn command_problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if !self.command_groups.is_empty()
            && !COMMAND_GATES.contains(&self.header.cell.gate.as_str())
        {
            problems.push(problem(
                "invalid-field",
                "/command_groups",
                "is only for lint and check cells",
            ));
        }
        if self
            .command_groups
            .windows(2)
            .any(|pair| pair[0].sort_key() >= pair[1].sort_key())
        {
            problems.push(problem(
                "invalid-field",
                "/command_groups",
                "must be sorted by environment, head, tree, and run without duplicates",
            ));
        }
        let all: BTreeMap<&str, &CommandObservation> = self
            .command_groups
            .iter()
            .flat_map(CommandGroup::observations)
            .map(|observation| (observation.id(), observation))
            .collect();
        let total: usize = self
            .command_groups
            .iter()
            .map(|group| group.observations().len())
            .sum();
        if all.len() != total {
            problems.push(problem(
                "conflict",
                "/command_groups",
                "holds one command observation in two runs",
            ));
        }
        for observation in all.values() {
            let mut visited = BTreeSet::from([observation.id()]);
            let mut cursor = observation.body().retry_of.as_deref();
            while let Some(target) = cursor {
                let Some(previous) = all.get(target) else {
                    problems.push(problem(
                        "observation-link-invalid",
                        "/command_groups",
                        format_args!("command observation {} retries {target}, which the record does not retain", observation.id()),
                    ));
                    break;
                };
                let (left, right) = (observation.body(), previous.body());
                if (&left.environment, &left.head, &left.tree, &left.run.run_id)
                    != (
                        &right.environment,
                        &right.head,
                        &right.tree,
                        &right.run.run_id,
                    )
                {
                    problems.push(problem(
                        "observation-link-invalid",
                        "/command_groups",
                        format_args!(
                            "command observation {} retries an observation of another run",
                            observation.id()
                        ),
                    ));
                    break;
                }
                if !visited.insert(target) {
                    problems.push(problem(
                        "observation-link-invalid",
                        "/command_groups",
                        format_args!(
                            "command observation {} is on a retry cycle",
                            observation.id()
                        ),
                    ));
                    break;
                }
                cursor = previous.body().retry_of.as_deref();
            }
        }
        problems
    }

    /// Every reference a retained observation cites, and a problem for each
    /// one no attachment can name: a report path or proof digest that is
    /// not valid Unicode, which the original validator accepts.
    fn references(&self) -> (Vec<Reference<'_>>, Vec<Problem>) {
        let mut references = Vec::new();
        let mut unnamed = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, group) in self.groups.iter().enumerate() {
            for (position, observation) in group.observations.iter().enumerate() {
                if !seen.insert(observation.id()) {
                    continue;
                }
                let at = index_pointer(
                    &child_pointer(&index_pointer("/groups", index), "observations"),
                    position,
                );
                let mut unattachable = |pointer: String| {
                    unnamed.push(problem(
                        "invalid-field",
                        &pointer,
                        "is not valid Unicode, so no attachment can name it; the observation cannot be retained",
                    ));
                };
                let value = observation.value();
                // A retained observation passed the original validator: its
                // reports are objects with a string path and a hex digest.
                let reports = value.get("reports").and_then(Json::as_array);
                for (number, report) in reports.unwrap_or_default().iter().enumerate() {
                    let Some(report) = report.as_object() else {
                        continue;
                    };
                    let digest = report.get("sha256").and_then(Json::as_str);
                    let Some(path) = report.get("path").and_then(Json::as_str) else {
                        unattachable(child_pointer(
                            &index_pointer(&child_pointer(&at, "reports"), number),
                            "path",
                        ));
                        continue;
                    };
                    let bytes = match report.get("bytes").and_then(Json::as_u64) {
                        Some(bytes) => Length::Exact(bytes),
                        None => Length::Unrepresentable,
                    };
                    if let Some(digest) = digest {
                        references.push(Reference {
                            id: observation.id(),
                            kind: ReferenceKind::Report,
                            reference: Some(path),
                            digest,
                            bytes,
                        });
                    }
                }
                let Some(proof) = observation.proof() else {
                    continue;
                };
                for (name, kind) in [
                    ("expected_listing_digest", ReferenceKind::ExpectedListing),
                    ("completion_record_digest", ReferenceKind::CompletionRecord),
                ] {
                    match proof.get(name).map(Json::as_str) {
                        None => {}
                        Some(Some(digest)) => references.push(Reference {
                            id: observation.id(),
                            kind,
                            reference: None,
                            digest,
                            bytes: Length::Unrecorded,
                        }),
                        Some(None) => {
                            unattachable(child_pointer(&child_pointer(&at, "proof"), name));
                        }
                    }
                }
            }
        }
        for observation in self
            .command_groups
            .iter()
            .flat_map(CommandGroup::observations)
        {
            let body = observation.body();
            let artifacts = [
                (ReferenceKind::CommandStatus, Some(&body.status)),
                (ReferenceKind::CommandCompletion, body.completion.as_ref()),
            ];
            for (kind, artifact) in artifacts {
                if let Some(artifact) = artifact {
                    references.push(Reference {
                        id: observation.id(),
                        kind,
                        reference: Some(&artifact.reference),
                        digest: &artifact.sha256,
                        bytes: Length::Exact(artifact.bytes),
                    });
                }
            }
        }
        for (id, proof) in &self.attempt_proofs {
            for reference in &proof.coverage.references {
                references.push(Reference {
                    id,
                    kind: ReferenceKind::AttemptProofMember,
                    reference: Some(&reference.name),
                    digest: &reference.sha256,
                    bytes: Length::Exact(reference.bytes),
                });
            }
        }
        (references, unnamed)
    }

    fn attachment_problems(&self) -> Vec<Problem> {
        let mut problems = order_problems(&self.attachments, "/attachments");
        let (references, unnamed) = self.references();
        problems.extend(unnamed);
        let mut matched = vec![0_usize; references.len()];
        for (index, attachment) in self.attachments.iter().enumerate() {
            let at = index_pointer("/attachments", index);
            let found = references.iter().position(|cited| {
                cited.id == attachment.observation_id
                    && cited.kind == attachment.reference_kind
                    && cited
                        .reference
                        .is_none_or(|reference| reference == attachment.original_reference)
                    && cited.digest == attachment.original_digest
            });
            let Some(found) = found else {
                problems.push(problem(
                    "invalid-field",
                    &at,
                    "names a reference no retained observation cites",
                ));
                continue;
            };
            matched[found] += 1;
            let length_differs = |blob: &BlobRef| match references[found].bytes {
                Length::Unrecorded => false,
                Length::Exact(bytes) => blob.bytes != bytes,
                Length::Unrepresentable => true,
            };
            if attachment.proof().is_some_and(length_differs) {
                problems.push(problem(
                    "integrity",
                    &child_pointer(&at, "blob"),
                    "has a length other than the original reference's",
                ));
            }
        }
        for (
            Reference {
                id,
                kind,
                reference,
                ..
            },
            count,
        ) in references.iter().zip(matched)
        {
            if count != 1 {
                problems.push(problem(
                    if count == 0 { "missing-field" } else { "conflict" },
                    "/attachments",
                    format_args!(
                        "must hold exactly one {} attachment {}of observation {id}, found {count}; missing bytes are recorded as unavailable",
                        kind.as_str(),
                        reference.map(|reference| format!("for {reference} ")).unwrap_or_default()
                    ),
                ));
            }
        }
        problems
    }

    /// Each proof's own rules, and its binding to the observation it is
    /// keyed by: that observation is retained, and the proof repeats its
    /// original context, cell, head, and tree and is of its kind.
    fn proof_problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.generation == FIRST_GENERATION && !self.attempt_proofs.is_empty() {
            problems.push(problem(
                "invalid-field",
                "/attempt_proofs",
                "is only part of a version-2 cell record",
            ));
        }
        for (id, proof) in &self.attempt_proofs {
            let collections: Vec<(&str, &str, &str)> = self
                .groups
                .iter()
                .filter(|group| group.observations.iter().any(|observation| observation.id() == id))
                .map(|group| (group.collection_id.as_str(), group.head.as_str(), group.tree.as_str()))
                .collect();
            let commanded = self
                .command_groups
                .iter()
                .flat_map(CommandGroup::observations)
                .find(|observation| observation.id() == id);
            let subject = match commanded {
                _ if !collections.is_empty() => ProofSubject::Test { cell: &self.header.cell, collections },
                Some(observation) => ProofSubject::Command(observation),
                None => ProofSubject::Orphan,
            };
            problems.extend(subject_problems("/attempt_proofs", id, proof, &subject));
        }
        problems
    }
}

/// The observation an attempt proof is keyed by, as the document holding
/// both sees it. Every holder of `attempt_proofs` (cell record v2, inbox
/// submission v2, hosted envelope v2) checks its map through
/// [`subject_problems`].
pub(crate) enum ProofSubject<'a> {
    /// A test observation of `cell`, held by original collections with these
    /// `(collection ID, head, tree)`.
    Test {
        cell: &'a CellKey,
        collections: Vec<(&'a str, &'a str, &'a str)>,
    },
    Command(&'a CommandObservation),
    /// The holder has no observation with the key.
    Orphan,
}

/// The problems of `proof`, keyed by `id` in the map at `map_pointer`: a
/// malformed ID, the proof's own rules, and any disagreement with the
/// observation it supplements.
pub(crate) fn subject_problems(
    map_pointer: &str,
    id: &str,
    proof: &AttemptProof,
    subject: &ProofSubject<'_>,
) -> Vec<Problem> {
    let at = child_pointer(map_pointer, id);
    if !is_sha256(id) {
        return vec![problem(
            "invalid-field",
            &at,
            "is not an observation ID (64 lowercase hex digits)",
        )];
    }
    let mut problems = proof.problems(&at);
    let binding = &proof.binding;
    let disagreement: Option<(&[&str], &str)> = match subject {
        ProofSubject::Test { cell, collections } => {
            let bound = collections.iter().any(|(collection_id, head, tree)| {
                binding.original == OriginalContext::Collection((*collection_id).to_owned())
                    && binding.head == *head
                    && binding.tree == *tree
            });
            if binding.cell != **cell || !bound {
                Some((&["binding"], "does not name the cell, original collection, head, and tree of the observation it is keyed by"))
            } else if !matches!(proof.coverage.selection, Selection::Tests { .. }) {
                Some((&["coverage", "selection"], "must select tests: the observation is a test observation"))
            } else if proof.execution.tools.nextest.is_none() && !proof.execution.toolchain_free() {
                Some((&["execution", "tools", "nextest"], "is required on the Rust-bearing proof of a test observation"))
            } else {
                None
            }
        }
        ProofSubject::Command(observation) => {
            let body = observation.body();
            let bound = binding.original == OriginalContext::Run(body.run.clone())
                && binding.head == body.head
                && binding.tree == body.tree
                && (&binding.cell.package, &binding.cell.environment, &binding.cell.gate)
                    == (&body.package, &body.environment, &body.gate);
            match &proof.coverage.selection {
                _ if !bound => Some((&["binding"][..], "does not name the cell, original run, head, and tree of the observation it is keyed by")),
                Selection::Command { target_kinds, .. } if *target_kinds != body.invocation.target_kinds => Some((
                    &["coverage", "selection", "target_kinds"],
                    "are not the target kinds of the command observation's invocation",
                )),
                Selection::Command { .. } => None,
                Selection::Tests { .. } => Some((
                    &["coverage", "selection"],
                    "must select a command: a command observation carries no test listing",
                )),
            }
        }
        ProofSubject::Orphan => {
            problems.push(problem(
                "invalid-field",
                &at,
                "supplements an observation the record does not retain",
            ));
            None
        }
    };
    if let Some((path, detail)) = disagreement {
        let pointer = path.iter().fold(at, |pointer, name| child_pointer(&pointer, name));
        problems.push(problem("invalid-field", &pointer, detail));
    }
    problems
}

/// Adds `proof` under `id`: an equal proof collapses, a different one is an
/// `integrity` problem.
pub(crate) fn merge_proof(
    proofs: &mut BTreeMap<String, AttemptProof>,
    id: String,
    proof: AttemptProof,
) -> Result<(), Vec<Problem>> {
    match proofs.get(&id) {
        Some(existing) if *existing != proof => Err(vec![problem(
            "integrity",
            &child_pointer("/attempt_proofs", &id),
            "holds two different attempt proofs for one observation",
        )]),
        Some(_) => Ok(()),
        None => {
            proofs.insert(id, proof);
            Ok(())
        }
    }
}

/// The `attempt_proofs` member: an object keyed by observation ID.
pub(crate) fn read_proofs(value: &Json, pointer: &str) -> Result<BTreeMap<String, AttemptProof>, Vec<Problem>> {
    let Some(object) = value.as_object() else {
        return Err(vec![problem(
            "invalid-field",
            pointer,
            "must be an object of attempt proofs keyed by observation ID",
        )]);
    };
    let mut proofs = BTreeMap::new();
    let mut problems = Vec::new();
    for (key, entry) in object.sorted() {
        let name = key.to_string_lossy();
        let at = child_pointer(pointer, &name);
        let id = key.as_str().filter(|id| is_sha256(id));
        let read = AttemptProof::read(entry, &at);
        match (id, read) {
            (Some(id), Ok(proof)) => {
                proofs.insert(id.to_owned(), proof);
            }
            (id, read) => {
                if id.is_none() {
                    problems.push(problem(
                        "invalid-field",
                        &at,
                        "is not an observation ID (64 lowercase hex digits)",
                    ));
                }
                if let Err(found) = read {
                    problems.extend(found);
                }
            }
        }
    }
    if problems.is_empty() {
        Ok(proofs)
    } else {
        Err(problems)
    }
}

impl Document for CellRecord {
    const KIND: &'static str = "cell_record";
    const MAX_BYTES: usize = RECORD_SIZE_LIMIT;
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        self.generation
    }

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        // The header admitted only a known generation. Version 1 never reads
        // `attempt_proofs`, so the member there is an unknown field.
        let generation = if fields.schema_version() == Some(u64::from(FIRST_GENERATION)) {
            FIRST_GENERATION
        } else {
            PROOF_GENERATION
        };
        let repository_id = fields.required("repository_id", positive);
        let scope = fields.required("scope", string);
        let cell = fields.required("cell", |value, pointer| {
            nested(value, pointer, "cell", |fields| {
                let package = fields.required("package", string);
                let environment = fields.required("environment", one_of(ENVIRONMENTS));
                let gate = fields.required("gate", one_of(GATES));
                Some(CellKey {
                    package: package?,
                    environment: environment?,
                    gate: gate?,
                })
            })
        });
        let inputs = fields.required("inputs", string);
        let groups = fields.required("groups", |value, pointer| {
            array(value, pointer, CollectionGroup::read)
        });
        let command_groups = fields.required("command_groups", |value, pointer| {
            array(value, pointer, CommandGroup::read)
        });
        let attachments = fields.required("attachments", |value, pointer| {
            array(value, pointer, Attachment::read)
        });
        let attempt_proofs = if generation == PROOF_GENERATION {
            fields.required("attempt_proofs", read_proofs)
        } else {
            Some(BTreeMap::new())
        };
        Some(Self {
            generation,
            header: CellRecordHeader {
                repository_id: repository_id?,
                scope: scope?,
                cell: cell?,
                inputs: inputs?,
            },
            groups: groups?,
            command_groups: command_groups?,
            attachments: attachments?,
            attempt_proofs: attempt_proofs?,
        })
    }

    fn body(&self) -> Object {
        let cell = &self.header.cell;
        let mut key = Object::new();
        key.insert("package", Json::string(&cell.package))
            .insert("environment", Json::string(&cell.environment))
            .insert("gate", Json::string(&cell.gate));
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.header.repository_id))
            .insert("scope", Json::string(&self.header.scope))
            .insert("cell", key)
            .insert("inputs", Json::string(&self.header.inputs))
            .insert(
                "groups",
                Json::Array(self.groups.iter().map(CollectionGroup::to_json).collect()),
            )
            .insert(
                "command_groups",
                Json::Array(
                    self.command_groups
                        .iter()
                        .map(CommandGroup::to_json)
                        .collect(),
                ),
            )
            .insert(
                "attachments",
                Json::Array(self.attachments.iter().map(Attachment::to_json).collect()),
            );
        if self.generation >= PROOF_GENERATION {
            let proofs: Object = self
                .attempt_proofs
                .iter()
                .map(|(id, proof)| (id.clone(), proof.to_json()))
                .collect();
            object.insert("attempt_proofs", proofs);
        }
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let header = &self.header;
        if !scope_is_valid(&header.scope) {
            problems.push(problem(
                "invalid-field",
                "/scope",
                "must be main, prs/{number}, or branches/{branch-digest}",
            ));
        }
        if header.repository_id == 0
            || header.cell.package.is_empty()
            || !ENVIRONMENTS.contains(&header.cell.environment.as_str())
            || !GATES.contains(&header.cell.gate.as_str())
        {
            problems.push(problem(
                "invalid-field",
                "/cell",
                "needs a repository ID, a package, a known environment, and a known gate",
            ));
        }
        if self
            .groups
            .windows(2)
            .any(|pair| pair[0].collection_id >= pair[1].collection_id)
        {
            problems.push(problem(
                "invalid-field",
                "/groups",
                "must be sorted by collection_id without duplicates",
            ));
        }
        problems.extend(self.input_problems());
        problems.extend(self.command_problems());
        problems.extend(self.proof_problems());
        problems.extend(self.attachment_problems());
        problems
    }
}

/// Whether `inputs` is an input-key descriptor: a gate-input identity,
/// `tree-{tree}`, or `narrowed/{filter-digest}/tree-{tree}`.
pub(crate) fn is_input_descriptor(inputs: &str) -> bool {
    let tree = |rest: &str| rest.strip_prefix("tree-").is_some_and(is_git_sha);
    let narrowed = inputs
        .strip_prefix("narrowed/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(digest, rest)| is_sha256(digest) && tree(rest));
    is_identity(inputs) || tree(inputs) || narrowed
}

fn scope_is_valid(scope: &str) -> bool {
    if scope == "main" {
        return true;
    }
    if let Some(number) = scope.strip_prefix("prs/") {
        return !number.starts_with('0') && number.parse::<u64>().is_ok_and(|number| number > 0);
    }
    scope.strip_prefix("branches/").is_some_and(is_sha256)
}
