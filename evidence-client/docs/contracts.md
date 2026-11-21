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
`proof`, `test_filter`, and `reports()`.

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
| `cell_record` | 262,144 bytes | everything stored for one cell under one scope and input key |
| `command_observation` | inside its record | one hosted `lint` or `check` command run |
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
- `narrowed/<digest>/tree-<sha>` needs, in addition, an observation filter
  whose SHA-256 is the digest.

A record that would pass 262,144 bytes is an error (`document-too-large`). It
is never split.

### Attachments

An observation's references are never rewritten, because rewriting them would
change its ID. These references are report paths, proof digests, and a
command's status and completion artifacts. Instead, each reference gets an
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
receipt back before acknowledgment. See [Public evidence inbox](inbox.md).
