# Document contracts

This page covers how the evidence client reads, checks, and writes the JSON
documents CI evidence is made of. Two modules are involved:

- `evidence_client::canonical` loads JSON strictly and losslessly, renders the
  canonical bytes, and computes SHA-256 identities.
- `evidence_client::contracts` validates the documents. These are the
  **original generations** that `scripts/ci/schema.py` writes into Git notes
  (receipts, observation collections, expected-test manifests, completion
  records), and the **R2 documents** this client writes to the object store
  (cell records, command observations, attachments, cell indexes, main
  pointers, attachment manifests).

Every rule here is pinned by a frozen corpus, the parity fixtures under
`evidence-client/tests/fixtures/parity/` (see [fixtures.md](fixtures.md)).
The Python code produced those fixtures. When this page and the corpus
disagree, the corpus is right.

```mermaid
flowchart LR
    bytes[note or object bytes] --> load[load_strict]
    load --> json[Json value]
    json --> orig[original validators]
    json --> doc[Document::from_value]
    orig --> parsed[ParsedCollection]
    parsed --> group[CollectionGroup]
    group --> record[CellRecord]
    doc --> record
    record --> canon[to_canonical]
    canon --> store[(object store)]
```

## Loading JSON

Use `canonical::load_strict(bytes, max_bytes)` for any document, whatever
generation it is. It returns a `Json` value, or one `Problem` with a stable
`code` and an RFC 6901 `pointer` to where loading stopped:

```rust
use evidence_client::canonical::load_strict;

let refused = load_strict(br#"{"a":1,"a":2}"#, 1024).unwrap_err();
assert_eq!((refused.code.as_str(), refused.pointer.as_str()), ("duplicate-key", "/a"));
```

| Code | Input |
|---|---|
| `document-too-large` | more than `max_bytes`, checked before parsing |
| `invalid-utf8` | bytes that are not UTF-8 |
| `byte-order-mark` | a leading UTF-8 byte-order mark |
| `empty-document` | nothing but whitespace |
| `syntax` | anything JSON forbids: comments, trailing commas, raw control characters in strings, bad escapes, an integer of more than 4,300 digits, or nesting deeper than 1,000 |
| `duplicate-key` | an object that repeats a key, at any depth |
| `nonfinite-number` | `NaN`, `Infinity`, or a float too large for a double, such as `1e400` |
| `trailing-content` | anything after the first value, including a second document |

Loading is lossless. A canonical identity depends on things a
`serde_json::Value` would lose, so `Json` keeps them:

- **number lexemes**: `1` and `1.0` stay different, and a 30-digit integer is
  not rounded;
- **lone surrogates**: `"\ud800"` loads and renders again as `"\ud800"`, while
  an escaped pair such as `"😀"` is joined into one code point, as
  Python does.

The parser is iterative, so a deeply nested document is refused with
`syntax`. It never overflows the stack.

## Canonical bytes and identities

`canonical::canonical(&value)` renders what Python's `json.dumps(value,
sort_keys=True, separators=(",", ":"), ensure_ascii=True)` would. Keys are
sorted by code point, there is no whitespace, every non-ASCII character is an
escape, and a float is spelled as Python's `repr` spells it (`1e+16`, `0.1`).
`canonical::identity(text)` is the SHA-256 hex digest of that text:

```rust
use evidence_client::canonical::{canonical, identity, load_strict};

let value = load_strict(br#"{"b":1.50,"a":"é"}"#, 1024)?;
assert_eq!(canonical(&value), r#"{"a":"é","b":1.5}"#);
let id = identity(&canonical(&value));
```

An observation's ID is the identity of its canonical form without
`observation_id` (`canonical::observation_identity`). A collection's ID is the
identity of the whole canonical collection.

## Original generations

The original validators port `schema.py::{validate_receipt,
receipt_cell_problems, validate_observation, validate_collection}`. Each
returns a list of problems. An empty list means the document is valid. Each
problem's `message` is exactly the Python problem string, and its `code` is
the text before the first `:`:

```rust
use evidence_client::{canonical::load_strict, contracts::validate_collection};

let value = load_strict(note_bytes, evidence_client::contracts::COLLECTION_SIZE_LIMIT)?;
for problem in validate_collection(&value) {
    eprintln!("{} at {}: {}", problem.code, problem.pointer, problem.message);
}
```

To work with a valid collection, use `contracts::parse_collection(bytes,
max_bytes)`. It loads, validates, and returns a `ParsedCollection` whose
`observations()` carry their IDs, canonical bytes, and typed accessors:
`package`, `gate`, `outcome`, `completion`, `retry_of`, `producer_kind`,
`proof`, `test_filter`, and `reports()`. `test_filter` returns a
`TestFilter`: the filter's text and its `FilterKind`, `TestInput` or
`TestCode`. The two always travel together, so no reader can compare a
filter and forget why it was applied. An observation without a `filter_kind`
reads as `TestInput`:

```json
{"package": "sniff", "gate": "L1", "test_filter": "test(=docs::examples)", "...": "..."}
{"package": "sniff", "gate": "L2", "test_filter": "test(=level2_help)", "filter_kind": "test-code", "...": "..."}
```

A Git note may also be a **version-4** collection: a version-3 one plus the
lint and check runs recorded at the same commit. The pre-push hook publishes
one when it recorded a lint. `contracts::parse_note_collection(bytes, max_bytes)` returns both
halves, and refuses the whole note when either is bad:

```rust
use evidence_client::contracts::{COMMAND_COLLECTION_SIZE_LIMIT, parse_note_collection};

let (collection, commands) = parse_note_collection(note_bytes, COMMAND_COLLECTION_SIZE_LIMIT)?;
for record in &commands {
    println!("{} cites {} files", record.observation.id(), record.members.len());
}
```

`collection` is byte for byte what a version-3 note of the same observations
holds. A `CommandRecord` is a command observation, the attempt proof bound to
it, and the `members` text they cite; whether every cited digest has its member
is not checked here. `parse_collection` still reads only version 3.

The port keeps the Python's accidents, because the corpus records them:

- **Identity coercion.** An identity is checked as `str(value)`, so the
  integer `12345678` passes where the string `"12345678"` would.
- **Count sums.** `counts.total` must equal the sum of the parts, computed as
  Python's `sum` would, so an integer total and a float sum compare by value.
- **Early returns.** Every early return of the Python is kept, so a document
  never yields more problems here than there.

The port departs from the Python on purpose in three cases. Each is a named
departure in the parity test:

| Case | Python | This client |
|---|---|---|
| a count part that is a string, such as `"passed": "3"` | `sum` raises `TypeError` | one `malformed-receipt` problem, `counts.passed must be a number` |
| a count part that is `null` | `sum` raises `TypeError` | the same problem for that part |
| a float that overflows, such as `1e400` | loads as `inf` and renders the non-JSON token `Infinity` | refused while loading as `nonfinite-number` |

Where Python would raise on a list or object used as a dictionary key, the
value has already been reported as a problem, so the check that would raise
is skipped.

## The receipt adapter

A version-2 receipt becomes the version-3 collection that
`observation_notes.receipt_observations` would build. Report bytes come from a
`ReportReader`, so the adapter itself never opens a path. `HostReportReader`
reads them from the host's report directory, with `~` expanded against the
home directory it is given:

```rust
use evidence_client::contracts::{HostReportReader, adapt_receipt};

let adapted = adapt_receipt(&receipt, &HostReportReader::new(home))?;
println!("{} -> {}", adapted.collection_id, adapted.observation_ids.join(","));
```

A rejection lists every problem. These are the receipt's own problems, or
else every report that could not be read (`report-unavailable` at
`/cells/{i}/report`). `adapt_receipt_with` takes the producer kind, proof,
features, and run ID of the non-hook paths.

## Proof documents

A hosted, rig, or seed observation that passes cites two proof documents by
digest: an expected-test manifest and a completion record.
`contracts::proof_problems(kind, bytes, &cell)` loads either one strictly and
checks it against the observation it proves. `ProofCell::of(observation,
environment, head)` says what it must match:

```rust
use evidence_client::contracts::{ProofCell, ProofKind, proof_problems};

let cell = ProofCell::of(observation.value(), collection.environment(), collection.head());
let problems = proof_problems(ProofKind::CompletionRecord, &record_bytes, &cell);
```

A completion record must name the same package, environment, and gate. A
hosted record must also name the same head, run, and attempt, and a test tier
the same nextest version. A mismatch is `completion-cell-unknown`. The message
texts are `schema.py`'s.

## R2 documents

The documents this client writes share one set of rules, through the
`Document` trait:

- the document is a JSON object whose `kind` is checked first and
  `schema_version` second. A different version is
  `DocumentError::Incompatible` before any field is read, so version skew
  never looks like a corrupt document;
- an unknown field is refused (`unknown-field`), and `null` is not the same
  as absent (`null-field` against `missing-field`);
- every problem in the document is reported, not just the first;
- `to_canonical()` re-checks the invariants and the size bound, so nothing
  invalid or oversized is ever written. `digest()` gives the SHA-256 and byte
  length of those bytes.

```rust
use evidence_client::contracts::{CellIndex, Document, DocumentError};

match CellIndex::load(&bytes) {
    Ok(index) => index.verify(&revision_bytes)?,
    Err(DocumentError::Incompatible { found, .. }) => eprintln!("version {found}"),
    Err(DocumentError::Invalid(problems)) => eprintln!("{} problems", problems.len()),
}
```

`DocumentError::into_input_error` and `into_stored_error` turn the error into
an `EvidenceError` (exit code 6 for a version, 2 or a malformed-object error
otherwise).

| Kind | Bound | Holds |
|---|---|---|
| `cell_record` | 262,144 bytes | everything stored for one cell under one scope and input key (versions 1 and 2) |
| `attempt_proof` | inside its record | what one attempt established beyond its original observation |
| `command_observation` | inside its record | one `lint` or `check` command run, hosted or on a developer's machine |
| `cell_index` | 1 MiB | the current revision of a cell record |
| `main_pointer` | 1 MiB | the revision that proves a cell for one `main` commit |
| `attachment_manifest` | 1 MiB | a standalone list of attachments |
| `anchor_envelope` | 1 MiB | one environment's coverage certification, its plan digest, and its cited evidence ([anchors](anchors.md)) |

The field-by-field shapes are in
[`schemas/ci-evidence.yaml`](../../schemas/ci-evidence.yaml).

### Cell records

A cell record never turns the observations it keeps into a new collection.
Each original collection becomes a `CollectionGroup`, built with
`CollectionGroup::from_original(original_bytes, &retained_ids)`. The group
records the whole original's ID, digest, and size, along with the digest of
the subset it retains. It keeps those observations byte for byte, so their IDs
still verify. A retried observation stays in the group that holds its retry,
which keeps two collections from joining into one retry graph.

```rust
use evidence_client::contracts::{CellRecord, CellRecordHeader, CollectionGroup};

let group = CollectionGroup::from_original(&note_bytes, &[observation_id])?;
let record = CellRecord::new(header, vec![group], vec![], attachments)?;
let bytes = record.to_canonical()?;
```

`CellRecord::new` sorts, deduplicates, and merges its inputs, and
`record.merge(&other)` unions two records with the same header. Identical
entries collapse, while two different entries under one ID are a `conflict`.
A record also checks that its contents are bound to its header:

- every group's environment is the cell's;
- an identity `inputs` value needs a matching `gate_input_identity` and no
  test filter;
- `tree-<sha>` needs the group's tree to be that tree;
- `narrowed/<digest>/tree-<sha>` needs, in addition, an observation filter of
  kind `test-input` whose SHA-256 is the digest;
- `narrowed-test-code/<digest>/tree-<sha>` needs the same with a filter of
  kind `test-code`;
- either form ending in an identity instead of `tree-<sha>` needs the filter,
  and a matching `gate_input_identity`.

A record that would pass 262,144 bytes is an error (`document-too-large`). It
is never split.

### Cell record generations

A cell record is version 1 or version 2. The only difference is that version 2
has a required `attempt_proofs` member, described in
[Attempt proofs](#attempt-proofs). The client reads both and keeps each value
at the generation it was read or built with:

| Built or changed by | Generation of the result |
|---|---|
| `CellRecord::new` | 1, byte for byte the same as before version 2 existed |
| `CellRecord::with_attempt_proofs` | 2, even with no proofs |
| `a.merge(&b)` | the higher of the two |
| `record.retain(..)`, `record.with_header(..)` | unchanged, even when no proof is left |

```rust
use evidence_client::contracts::CellRecord;

let v1 = CellRecord::new(header.clone(), groups.clone(), vec![], attachments.clone())?;
assert_eq!(v1.generation(), 1);
let v2 = CellRecord::with_attempt_proofs(header, groups, vec![], attachments, proofs)?;
assert_eq!(v1.merge(&v2)?.generation(), 2);
```

A version-1 record carrying `attempt_proofs` is refused (`unknown-field`), even
when the member is `{}` or `null`. A version-2 record without it is refused
(`missing-field`). A version is an integer: `"2"`, `2.0`, and `3` are all
`DocumentError::Incompatible`.

A generation is never lowered, not even by compaction that leaves the map empty.
A client that reads only version 1 refuses a version-2 record instead of
reading it, so it can never replace one with a record it understands. The
append path enforces this for every writer; see
[storage.md](storage.md#cell-record-generations).

### Attempt proofs

An attempt proof records what one attempt established beyond its original
observation: the checkout it ran in, the platform, tools, and build settings it
ran with, and what it covered. The observation itself is never rewritten.
Instead, the proof is stored in its record's `attempt_proofs`, keyed by the
observation's ID:

```json
{
  "attempt_proofs": {
    "c56631dd…": {
      "kind": "attempt_proof",
      "schema_version": 1,
      "binding": {"cell": {…}, "head": "…", "tree": "…", "original": {"collection_id": "…"}},
      "checkout": {"isolation": "private-snapshot", "before": {…}, "after": {…}},
      "execution": {"mode": "native", "platform": {…}, "tools": {…}, "build": {…}},
      "coverage": {"selection": {"kind": "tests", "listing": "expected-listing.txt"},
                   "backends": [], "companions": [], "references": [{"name": "expected-listing.txt", "sha256": "…", "bytes": 36}]}
    }
  }
}
```

An empty map, or an observation with no entry, means that attempt has no
supplemental proof. Failures and imported originals are stored this way.
`record.attempt_proof(id)` returns the proof, if there is one.

These rules apply to every key and proof:

- **Keys.** A key is a 64-digit lowercase hex ID of a test or command
  observation the record retains. A malformed key or one for an observation the
  record does not hold is `invalid-field` at `/attempt_proofs/<key>`.
- **Binding.** The binding repeats the observation's cell, head, tree, and
  original context: `original.collection_id` for a test observation, or
  `original.run` (workflow, run ID, attempt) for a command observation. Exactly
  one of the two is present. A binding that disagrees with the observation it
  is keyed by is `invalid-field` at `…/binding`. The binding never names a
  storage scope, so promotion moves a proof unchanged.
- **Checkout.** `isolation` is `private-snapshot`, `disposable-checkout`, or
  `shared`. `before` and `after` each give `pass`, `fail`, or `unchecked` for
  `head`, `tree`, `index`, `tracked`, `untracked`, and `ignored`. A failed or
  unchecked result, or a shared checkout, is valid and kept as metadata, but
  `proof.checkout.admits_pass()` is false: such an attempt cannot prove a pass.
- **Execution.** `mode` is `native` or `archive`. `platform` is `{os, wsl2,
  architecture, target}`, `tools` is `{rust, nextest, others}` (each other
  tool a `{name, version}`), and `build` is `{profile, features, flags,
  config_sha256, linker}`. `archive`, holding the `verdict` (`verified` or
  `rejected`), `build_key`, and `archive_sha256`, is required in archive
  mode and refused in native mode. `platform.wsl2` can be true only when `platform.os` is
  `linux`. A test observation's proof must name `tools.nextest`.
  `tools.others` is sorted by name and never names `rust` or `nextest`.
- **Toolchain-free proofs.** `platform.target`, `tools.rust`, and `build`
  are present together or absent together; one without the others is
  `invalid-field` at `…/execution`. A proof that omits all three is
  *toolchain-free*: it records an attempt that ran no Rust toolchain, such
  as a Bash-only maintenance cell's cases. It must be `native` and name no
  `tools.nextest`, and that includes a test observation's proof.
  Qualification accepts a toolchain-free proof only for a cell whose plan
  says its work is companions alone; see
  [Maintenance cells](qualification.md#maintenance-cells).

  ```json
  "execution": {
    "mode": "native",
    "platform": {"os": "linux", "wsl2": true, "architecture": "x86_64"},
    "tools": {"others": [{"name": "jq", "version": "1.7.1"}]}
  }
  ```
- **Coverage.** A test observation's `selection` is `kind: tests`, with the
  name of the reference holding the expected test listing and, for a run of
  only some tests, their `filter`. A `filter_kind` of `test-code` beside it
  says they were selected because they use changed test code; without one the kind is
  `test-input`, the tests that read a changed file. A command observation's is `kind: command`, with the exact `argv`
  and the invocation's `target_kinds`; it never carries a test listing.
  `backends` and `companions` are required lists, and an empty list asserts
  that none was exercised. Each companion is `{name, outcome, references}`,
  with `outcome` `pass` or `fail`.
- **Strings.** No identity string may be empty: argv members, platform and tool
  names, digests, and reference names. Every unordered list is sorted and
  unique.

`references` lists the bytes a proof cites by name, digest, and length. Each is
bound like any other reference: the record must hold exactly one attachment
with `reference_kind: "attempt-proof-member"`, the observation's ID,
`original_reference` equal to the name, and `original_digest` equal to the
digest. A standalone `attachment_manifest` refuses that kind. Because the
bytes are ordinary attachments, `proof_blobs(id)` includes them. Retention
keeps them, a release pins them, and a pass whose proof bytes are unavailable
cannot be proved. `supplemental_blobs(id)` returns only the proof's blobs.

Two records holding the same proof for one ID merge into one. Two different
proofs for one ID are an `integrity` failure.

A proof also travels before it is stored. A public inbox submission at
version 2 carries its records' proofs in the manifest's `attempt_proofs`
map ([inbox.md](inbox.md#attempt-proofs-in-a-submission)), and a hosted
observation envelope at version 2 carries its cell's proof
([hosted.md](hosted.md#envelope-versions)). A hosted lint or check cell has
no envelope, so its proof travels in its own `attempt-proof-` artifact
([hosted.md](hosted.md#a-lint-or-check-cells-proof-hosted-command-proof)).
The readers still accept version 1, which carries no proof, and all of
them apply the rules above before anything is stored.

How a proof is compared with the plan when a pass is qualified is in
[Execution qualification](qualification.md#execution-qualification). Two
encodings matter there: `build.features` is the sorted feature list of the
plan's argument (`[]` for none, `["--all-features"]` for all), and
`build.config_sha256` is the SHA-256 identity of the canonical JSON of the
environment's `cargo_config` list (for an empty list, the identity of `[]`).

### Attachments

An observation's references are never rewritten, because rewriting them would
change its ID. These references are report paths, proof digests, a
command's status and completion artifacts, and the bytes an attempt proof
cites. Instead, each reference gets an
`Attachment`. The attachment either names a content-addressed blob
(`blobs/sha256/<sha256>`) or records that the bytes are **unavailable**, with
a reason, for example a host report directory that no longer exists. An
unavailable attachment keeps its audit metadata and proves nothing.

To ask whether an attachment can help prove a pass, call `proof()`. It returns
the blob only when the bytes are available and the blob's digest is the
digest the observation recorded:

```rust
match record.proof_blobs(observation.id()) {
    // Every reference of this observation is available; fetch and check each.
    Some(blobs) => blobs.iter().all(|blob| blob.matches(&fetch(&blob.key))),
    // At least one reference is unavailable, or the observation has none.
    None => false,
};
```

A record must carry exactly one attachment for each reference its
observations cite, and no others. A report's byte length must match the
observation's. A reference no attachment can name, such as a report path that
is not valid Unicode, makes the record invalid rather than leaving that
reference unproven. When two attachments for the same reference merge, an
available one replaces an unavailable one, because the bytes were recovered
later.

### Command observations

A `command_observation` records one run of a `lint` or `check` command in a
hosted workflow. Its `observation_id` is the SHA-256 of its canonical form
without that field, so `CommandObservation::new(body)` computes it, and
loading refuses a mismatch (`observation-id-mismatch`). A pass requires a
completion artifact, and only `check` may list dependents.
`command_artifact_problems(&observation, status_bytes, completion_bytes)`
checks the downloaded artifacts:

- their size and digest;
- that `status.json` names the same package, job, and environment, with
  `result` `success` exactly when the outcome is `pass`, and, for `check`, a
  `dependents` list of strings equal to the planned dependents (a missing or
  malformed list is never read as empty);
- that the completion record validates and binds to the same hosted run.

Command observations live in a record's `command_groups`, one
`CommandGroup` per hosted run. A retry must name an observation in the same
environment, commit, and run.

### Cell indexes and main pointers

A `cell_index` names a cell record revision by key, SHA-256, and size. A
`main_pointer` does the same for one `main` commit and input key, whose
`inputs` must be an input-key descriptor. Version 2 uses a lowercase UUIDv4
attempt ID in the revision key. Historical version 1 used the content
digest in the key. Both require a size between 1 and 262,144 bytes.
A reader checks the key's scope, cell, and inputs and uses
`verify(bytes)` to check the downloaded revision's digest and length.


### Inbox ingestion receipts

An `inbox_ingestion` receipt binds verified cells to the immutable submission
ID and one branch lifetime's creation activity. It records the verified
repository, actor and rule facts alongside the exact ref and commit. The writer
checks each cell's durable proof before recording the receipt and reads the
receipt back before acknowledgment. A selection-only submission's receipt
binds no cells and records the durably published selection instead. See
[Public evidence inbox](inbox.md).

## ci-evidence-advisory

The advisory document (`kind: "ci-evidence-advisory"`, `schema_version: 1`)
says what one evaluation found for every requirement of a reporting plan (version 11, 13, or 15, or historical version 9).
`evidence-client verify --advisory FILE` writes it, and
`qualification::Advisory::from_bytes` reads it back. It is built only from
the validated result, and every reason is a code, so no error text, path,
or credential can reach it.

```json
{"kind":"ci-evidence-advisory","schema_version":1,
 "plan_sha256":"<sha256 of the plan bytes>","head":"<sha>","scope":"main","rounds":1,
 "sources":{"durable":{"state":"available","reason":null},
            "inbox":{"state":"unavailable","reason":"read-failed"}},
 "consulted":{"indexes":[{"key":"rb/main/…","etag":"\"v1\""},{"key":"rb/main/…","etag":null}],
              "inbox":[{"ref":"refs/…","commit":"<sha>"}]},
 "outcomes":[{"package":"alpha","environment":"ubuntu-latest","gate":"L1","dispatch":true,
              "outcome":"failed","reason":"failed-cell"},
             {"package":"alpha","environment":"macos-latest","gate":"L1","dispatch":true,
              "outcome":"unavailable","reason":"inbox-unavailable"},
             {"package":"alpha","environment":"windows-latest","gate":"L1","dispatch":false,
              "outcome":"unavailable","reason":"inbox-unavailable"}]}
```

This one was written while the inbox could not be listed: the durable
failure on `ubuntu-latest` is still reported, and every other requirement,
dispatched or not, is `unavailable` rather than reused, because the outage
could hide a failure for it. See
[Outcomes](qualification.md#outcomes) for which cells an outage affects.

The reader is strict: the document is loaded as strict JSON, every field
shown is required, and no other field is admitted, at any level. Each
problem is reported at its JSON pointer with the code `invalid-advisory`.

| Field | Rule |
| --- | --- |
| `plan_sha256`, `head` | 64 and 40 lowercase hex digits, equal to the plan bytes and head the reader is bound to |
| `scope` | `main`, `prs/<number>`, or `branches/<64 hex digits>` |
| `rounds` | an integer from 0 to 3 |
| `sources.durable`, `sources.inbox` | `state` `available` with `reason: null`, or `unavailable` with `not-configured`, `read-failed`, or `changed-every-round` |
| `consulted.indexes` | a list, possibly empty, sorted and unique by `key`; `etag` is a string, or `null` for an index that was absent (never omitted) |
| `consulted.inbox` | a list, possibly empty, sorted and unique by `ref`, each `{ref, commit}` |
| `outcomes` | exactly one entry per requirement: the plan's dispatch cells in plan order, then its other reporting requirements in requirement order; none missing, unexpected, or repeated |
| `outcomes[].dispatch` | whether the plan dispatches the cell |
| `outcomes[].outcome` | `passed`, `failed`, `conflict`, `unproved`, `unavailable`, or `accepted-gap` |
| `outcomes[].reason` | `null` for `passed`; otherwise a code of lowercase letters, digits, and hyphens |

Refs, keys, and ETags are refused unless they are plain spellings, so the
writer refuses a result that would carry anything else. A version 10, 12, or
14 plan, or a historical version 7 or 8 one, states no requirements, so it has no advisory.
