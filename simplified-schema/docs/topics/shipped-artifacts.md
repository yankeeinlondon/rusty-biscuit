# Shipped Artifacts

Some schema text is compiled into a binary with `include_str!`: Simplified
Schema's own shipped definitions (`schemas/schema.yaml`,
`schemas/yaml-schema.yaml`, and `schemas/schema-trigger.yaml`), and the
shipped schemas of the crates built on it. Every process used to parse, admit, and lower that text again on first
use, even though the result can only change when the text or the code that
prepares it changes.

A **shipped artifact** is a checked-in JSON file holding that prepared form.
At run time the owning crate loads the artifact instead of preparing the
text, after proving that the artifact describes exactly the text compiled
into this binary. A stale or damaged artifact is never trusted: the crate
prepares the text as it always did, so results never depend on whether the
artifact is current. Only the startup cost does.

This page covers what an artifact holds, how to regenerate one, the
freshness test that tells you when to, and what happens at run time when an
artifact is refused. The module is `simplified_schema::shipped`.

## What you need to do

When you edit a shipped YAML file, or change code that parses, admits, or
lowers it, regenerate the artifacts from the repository root and commit them
with your change:

```sh
just shipped-schemas
```

It lists each artifact whose bytes changed. For example, after an edit to
`darkmatter/registration/partials/fm.yaml`:

```text
regenerated darkmatter/lib/generated/shipped.json
regenerated claudine/lib/generated/shipped.json
```

Claudine's artifact changes too because it is built over Darkmatter's (see
[What the root command does](#what-the-root-command-does)). When nothing
changed, the command prints `every shipped artifact is current`.

### When the freshness test fails

Each crate's L1 suite has a `shipped_artifact_is_fresh` test. It prepares
the compiled text from scratch, encodes the result, and compares it byte for
byte with the checked-in file. When they differ it fails with the command to
run:

```text
`simplified-schema/lib/generated/shipped.json` is stale (first difference at line 9); regenerate it with `just shipped-schemas`
```

The fix is always the same: run `just shipped-schemas` from the repository
root and commit the files it regenerated. Never edit an artifact by hand. A
hand edit cannot match fresh generation byte for byte, so the freshness test
keeps failing until you regenerate. Do not rely on the run-time checks to
catch it: they refuse an edit that breaks the layout, the header, or a
record, but an edit that keeps every check passing (a space added before a
JSON array, for example) is still loaded and served. The freshness test is
the check that tells you to regenerate.

Within this area, `just shipped-schemas` regenerates only Simplified Schema's
artifact, and `just shipped-schemas --check` reports whether it is current
without writing anything.

### What the root command does

Three crates ship an artifact, each prepared over the ones below it:
Simplified Schema's, Darkmatter's, and Claudine's. A change to a lower
crate's sources therefore changes every artifact above it too. The root
`just shipped-schemas` runs `scripts/shipped_schemas.py`, which regenerates
all three as one step, together with Claudine's separate lifecycle artifact
(`claudine/lib/generated/globals.lifecycle.json`):

```mermaid
flowchart LR
    G1[simplified-schema<br/>generator] -->|its candidate| G2[darkmatter<br/>generator]
    G1 -->|its candidate| G3[claudine<br/>generator]
    G2 -->|its candidate| G3
    G3 --> V{every generator<br/>accepted its<br/>candidate?}
    V -->|yes| W[replace the changed files<br/>three artifacts and<br/>the lifecycle file]
    V -->|no| K[change nothing, exit 1]
```

1. It runs each crate's `shipped_schemas` example with no mode flag, in
   dependency order. Each example prepares its schema chain from the current
   text, and that schema preparation never reads the crate's own
   checked-in artifact, so it works even when that artifact is stale or
   damaged. Claudine still prepares its own
   records from text, but all three of its preparation paths (trigger
   payloads, the namespace catalog, and the YAML kinds) also read the
   ordinary Simplified Schema and Darkmatter registries: trigger preparation
   reads Darkmatter's catalog to learn which names that host owns, and its
   bundle resolver uses Darkmatter's shipped sources. Each registry serves
   its compiled-in lower artifact only when that artifact's recorded sources
   match the compiled text, and otherwise prepares from that text.
   Claudine's example also generates its lifecycle artifact
   (`globals.lifecycle.json`), and that step does read Claudine's own
   artifact as compiled into the build: the lifecycle event registry is
   built with Claudine's host catalog, which comes from the compiled-in
   artifact when that artifact is accepted, and is prepared from the
   namespace text when it is refused. A stale or damaged artifact is
   refused, so the lifecycle step still works.
2. Before printing anything, each example accepts its candidate exactly as
   `--check` would accept a checked-in file (header, source digests, lower
   dependencies, preparation revision, and every payload section), but over
   the fresh lower artifacts of the same generation instead of the ones
   compiled into the build. The script passes each example the candidates
   already printed below it (`--lower simplified-schema=<path>`,
   `--lower darkmatter=<path>`), and the example refuses unless each one is
   byte-for-byte the lower artifact it built over. A refusal exits 1 and
   prints nothing.
3. The script also checks every output in memory: JSON, one final line
   feed, the right owner, and the lower owners listed as dependencies.
4. Only then does it write each output beside its file and rename it into
   place. If any generator fails or refuses, or any output is wrong, no
   file changes and no temporary file is left behind. After validation the
   files are replaced one at a time, so a filesystem failure partway through
   (a directory occupying a destination, say) can leave earlier files
   replaced; rerun the command once the cause is fixed.

Nothing is checked after the files are replaced; each crate's
`shipped_artifact_is_fresh` test is the standing proof that the checked-in
files equal fresh generation.

A crate area's own `just shipped-schemas` (`--write` by default) refuses to
write when a lower artifact is stale and names the root command instead. For
example, `just shipped-schemas` in `darkmatter/` after an edit to a Simplified
Schema envelope definition stops with:

```text
error: the compiled-in `simplified-schema/lib/generated/shipped.json` is stale, so `darkmatter/lib/generated/shipped.json` cannot be checked or written over it; regenerate every artifact with `just shipped-schemas` from the repository root
```

### When CI runs the freshness tests

CI runs a package's tests when its own source changes. An artifact also
depends on other packages' files, so each higher owner's
`shipped_artifact_is_fresh` names those files in its body (with
`include_str!`/`include_bytes!`), and its manifest lists the other
packages' preparation code under `[package.metadata.ci.tests]
source-inputs`. Preparation code is any code whose behavior changes the
artifact's bytes: parsing, lowering, and encoding, and also the digest code
whose results an artifact stores, such as the canonical validator digests in
`simplified-schema/lib/src/validate.rs` and biscuit-hash's xxHash. Code that
only checks or rejects a source is not listed. A change to any listed file
then adds one Linux L1 run of just that test (see `docs/cicd/test-inputs.md`
at the repository root). For example, editing
`darkmatter/lib/src/markdown/schemas/catalog.rs` runs Darkmatter's whole
suite and Claudine's `shipped_artifact_is_fresh` alone, and editing
`simplified-schema/lib/src/validate.rs` runs Simplified Schema's whole suite
and both higher owners' freshness tests: the digests it computes are stored
in Darkmatter's baseline and Claudine's trigger payloads, while Simplified
Schema's own artifact does not change.

| Changed file | Also runs |
| --- | --- |
| a Simplified Schema envelope YAML, preparation file, or its artifact | Darkmatter's and Claudine's freshness tests |
| biscuit-hash's xxHash (`biscuit-hash/lib/src/xx.rs`) | all three owners' freshness tests |
| biscuit-hash's canonical JSON (`biscuit-hash/lib/src/json.rs`) | Darkmatter's and Claudine's freshness tests |
| Content Policy's editor schema | Darkmatter's and Claudine's freshness tests |
| a Darkmatter shipped YAML, preparation file, or its artifact | Claudine's freshness test |

### When to bump the preparation revision

Each owning crate has a preparation revision (Simplified Schema's is
`shipped::registry::PREPARATION_REVISION`). Increment it whenever you change
what preparation produces without changing any shipped text: a lowering
rule, an admission check, a record's shape. The revision is in the header,
so an artifact generated before the change is refused rather than trusted,
and the freshness test fails until you regenerate. The root
`just shipped-schemas` regenerates the artifacts built over this one too.

Why the revision matters: the header proves an artifact matches the
compiled **text**, but it cannot see the **code** that prepared it. Suppose
you change how `number(integer)` lowers to JSON Schema, and Darkmatter's
baseline uses it. No YAML file changed, so every source digest in
Darkmatter's old artifact still matches, and without a new revision a build
that has not been regenerated yet would accept that artifact and serve the
old lowering. Increment Darkmatter's revision and that build refuses the
artifact and prepares from text instead, with the new code. The rule is to
increment the revision of each owner whose payload the change alters;
`just shipped-schemas` lists which artifacts changed.

| You changed | Increment | Then |
| --- | --- | --- |
| only shipped YAML text | nothing; the source digests already differ | `just shipped-schemas` |
| how shipped text is prepared (lowering, admission, resolution, a check) | the `PREPARATION_REVISION` of each owner whose payload changes | `just shipped-schemas` |
| the shape of a record an owner stores, including a record type it borrows from a lower crate | that owner's `PREPARATION_REVISION` | `just shipped-schemas` |
| what `merge_baseline` produces | `resolve::MERGE_ALGORITHM_REVISION` | update the pinned values in `lib/tests/l1/schema_identities.rs` |
| what a phase projection produces | `phase::PROJECTION_REVISION` | update the pinned values in `lib/tests/l1/schema_identities.rs` |
| the canonical JSON hashed for a validator key, or the `judges_files` rule | `validate::CANONICAL_IDENTITY_REVISION` | `just shipped-schemas` (stored digests of the old revision are refused) |

The owners' preparation revisions are `shipped::registry::PREPARATION_REVISION`
here, `darkmatter::markdown::schemas::shipped::PREPARATION_REVISION`, and
`claudine::composition::schema::shipped::PREPARATION_REVISION`. The merge and
projection revisions are not stored in any artifact: they are folded into the
validator-cache keys of merged schemas (see
[Stored validator-cache digests](#stored-validator-cache-digests)), so that a
merge or projection that changed is never served a validator compiled for
the old result.

## What an artifact holds

An artifact is one JSON object with a `header` and a `payload`. The header
is pretty-printed; each member of the payload is compact JSON on its own
line; the file ends with one line feed:

```json
{
"header": {
  "wire_version": 2,
  "owner": "simplified-schema",
  "preparation_revision": 1,
  "sources": [
    {
      "identity": "simplified-schema/schemas/schema.yaml",
      "digest": "24ea8b08f42922ce"
    },
    …
  ],
  "dependencies": [],
  "configuration": []
},
"payload": {
"definitions":[{"identity":"simplified-schema/schemas/schema.yaml","json_schema":{…}}, …]
}
}
```

The layout keeps two things cheap. A diff of a regenerated artifact shows
which header field or which payload member changed, line by line, and a
loader can find each payload member without scanning the JSON of the others
(see [Deferred sections](#deferred-sections)). Payloads are large: Darkmatter's
is about 1.2 MB, and indenting it would quadruple both its size and the time
to scan it.

| Header member | Meaning |
| --- | --- |
| `wire_version` | The artifact format; this library reads version `2` only. It is the first header value compared, and an artifact of any other version is refused before its other header values or payload records are checked; its owner prepares from the compiled text. What is checked before it depends on the reader: Simplified Schema's own artifact is read whole, so the JSON of the entire document (payload included) is checked first, while Darkmatter's and Claudine's [deferred](#deferred-sections) readers check only the layout and the header JSON first and leave the payload's sections unread. |
| `owner` | The crate the artifact belongs to. |
| `preparation_revision` | The owner's revision when the artifact was generated (at least 1). |
| `sources` | Every compiled-in text the preparation read: its repository-relative path and the xxHash-64 digest of its exact bytes, as sixteen lowercase hex digits. Sorted by path. |
| `dependencies` | Every lower artifact the preparation was built over: its owner, revision, and the digest of its bytes. Sorted by owner. |
| `configuration` | Any `[key, value]` setting that changes preparation. Sorted by key. |

The payload is the owner's own record type. Simplified Schema's holds one
lowered JSON Schema per envelope definition (`schema.yaml` and
`yaml-schema.yaml`); its header still fingerprints `schema-trigger.yaml`.
The prepared kind definitions a YAML kind registry starts from, the trigger
definition included, are prepared with a host's shipped sources, so the host
records them: Darkmatter's artifact holds them as `kind_definitions`. Payloads keep authored order
(properties, named types, definitions) because consumers observe it; only
the header's lists are sorted. Artifacts hold no host path, timestamp, or
machine-sized integer, so the same bytes are produced on every OS.

A typed property definition in a payload writes only what differs from the
default. A property `count: number` is stored as `{"ty":{"Primitive":"Number"}}`,
and `tags: string(min(1))[] -> labels` as its type plus `"is_array":true`,
its `constraints`, and `"description":"labels"`. A reader restores an omitted
`is_array` as `false`, an omitted `constraints` or `array_constraints` as
empty, and an omitted or `null` `description` as none. A description stored
as an explicit empty string is written as `"description":""` and kept, so it
stays distinct from no description. The type-string grammar cannot author
one (`'number -> '` is refused because `->` must be followed by a
description), but a definition built another way can carry it. `ty` is
always written, and an unknown member is refused.

These four omissions (`is_array`, `constraints`, `array_constraints`, and
`description`) are what wire version 2 changed for every owner. A version 1
artifact wrote all four on every property. A version 1 artifact is refused
with `UnsupportedWireVersion` at `/header/wire_version`, the first header
value compared, before any other header value or any payload record is
checked, and its owner prepares from the compiled text. A version 1
artifact that is also malformed may be refused as `MalformedArtifact`
instead, depending on what its reader checks first. Suppose a version 1
artifact also has a stray comma inside its first payload member:

| Reader | What it checks before the version | Refusal |
| --- | --- | --- |
| Simplified Schema's (eager) | the JSON of the whole document | `MalformedArtifact` at `/payload/definitions/0` |
| Darkmatter's and Claudine's (deferred) | the layout and the header JSON; payload sections stay unread | `UnsupportedWireVersion` at `/header/wire_version` |

The owners and their artifacts, in dependency order, with their sizes at
wire version 2 (version 1 sizes for comparison):

| Owner | Artifact | Built over | Version 2 | Version 1 |
| --- | --- | --- | --- | --- |
| `simplified-schema` | `simplified-schema/lib/generated/shipped.json` | nothing | 7,003 B | 7,003 B |
| `darkmatter` | `darkmatter/lib/generated/shipped.json` | `simplified-schema` | 1,221,372 B | 1,657,540 B |
| `claudine` | `claudine/lib/generated/shipped.json` | `simplified-schema`, `darkmatter` | 1,366,853 B | 12,201,717 B |

The version 2 sizes are measured with every structured named type
[stored once](./language/objects-and-named-types.md#shared-named-types),
even when one place uses it. Before that rule, a type used at one place was
copied into it, and the artifacts measured 7,003 B, 1,212,723 B, and
2,418,904 B. Claudine's shrank by about 53%, to 1,132,181 B, mostly because its lifecycle
`loop` and action `bundle` bodies are now pooled definitions rather than
copies inside each record. Darkmatter's grew by 8,649 B because each global
catalog declaration now carries a definition table for the types it
reaches. Darkmatter's `inline_baseline` section is prepared with no stored
types at all, and its compact JSON value is unchanged at 439,721 B.
Claudine's later grew when
each kind record became complete, so that no process prepares a kind from
text; it is held under 1,400,000 B by a test in its L1 suite.

### Pooled definitions

Claudine's six registered trigger payloads and four YAML kind definitions
are prepared over largely the same shared types, so at wire version 1 each
record carried its own copy of every named-type definition it used: a
registered payload or a kind in both its typed table and its lowered
`$defs`. At wire version 2
Claudine keeps one copy of each distinct definition in two **pools** shared
across records, and every record selects the entries it needs by listing
their digests, in its own order:

```json
"registered":[{"path":"schemas/composition.yaml","payload":{"json_schema":{…,"$defs":["9c40a444079810b4",…]},"definitions":["2cd44edf0182840c",…],…}}, …]
"globals":{"identity":"claudine/registration",…}
"kind_definitions":[{"path":"schemas/formal-sequence-file.yaml","kinds":["sequence"],"json_schema":{…,"$defs":[…]},"definitions":[…],…}, …]
"typed_definitions":{"2cd44edf0182840c":[{"namespace":{"BundleFile":"<claudine>/schemas/lifecycle-events.yaml"},"name":"loop-action"},{"body":…}], …}
"json_schema_definitions":{"9c40a444079810b4":["loop-action",{"type":"object",…}], …}
```

- `typed_definitions` maps a digest to a `[key, definition]` pair, the
  parsed named type. A payload's or kind's `definitions` is the ordered list
  of its digests.
- `json_schema_definitions` maps a digest to a `[name, schema]` pair: the
  `$defs` member name and its complete lowered body (a JSON object or
  boolean). A root `json_schema`'s `$defs` is the ordered list of its
  digests.
- Each digest is the xxHash-64 of the pair's compact JSON bytes, so the
  reader proves an entry against its key without reserializing it. Entries
  are written in first-use order.

A reader rebuilds each record exactly as it was prepared: same member order,
same keys, same bodies. Absent and empty `$defs` stay distinct:

| Written | Restored |
| --- | --- |
| no `$defs` member | no `$defs` member; no pool is read |
| `"$defs":[]` | `"$defs":{}`; no pool is read |
| `"$defs":["9c40…"]` | `"$defs":{"loop-action":{…}}` |

An empty `definitions` list is likewise an empty table that needs no pool.
Which sections each Claudine view reads:

```mermaid
flowchart LR
    R[registered] --> T[typed_definitions]
    R --> J[json_schema_definitions]
    K[kind_definitions] --> T
    K --> J
    G[globals]
```

Globals read no pool, and a pool reads no other section.

## How an artifact is loaded

```mermaid
flowchart TD
    B[artifact bytes<br/>compiled in] --> D{one JSON document,<br/>no repeated keys?}
    D -->|no| R[refused]
    D -->|yes| H{header matches<br/>compiled text, revision,<br/>lower artifacts, configuration?}
    H -->|no| R
    H -->|yes| P{payload records<br/>decode and check?}
    P -->|no| R
    P -->|yes| A[accepted: entries used,<br/>preparation skipped]
    R --> O[ordinary preparation<br/>from the compiled text]
```

`shipped::accept` runs these checks in order and either returns an
`AcceptedArtifact` or a `Refusal`. `shipped::load_or_prepare` wraps it with
the owner's ordinary preparation as the fallback. Acceptance is all or
nothing: one bad record refuses the whole artifact, and no entry of a refused
artifact is ever used.

### Deferred sections

An owner whose payload is large reads it with `shipped::accept_deferred`
instead. Loading then checks the layout, the header, and the payload's
member list (every member the owner expects, no other, none twice) and
nothing else: each member stays text, a `Section`, until a consumer first
reads it. `Section::get` then checks that member's JSON (repeated keys
included), decodes it, and validates its records, once per process.

```mermaid
flowchart TD
    L[load: layout, header,<br/>member list] -->|refused| W[whole artifact refused:<br/>every item prepared from text]
    L -->|accepted| S[sections kept as text]
    S --> G{first read of a section:<br/>its JSON, its records, and<br/>each section it reads check?}
    G -->|yes| U[section's entries used]
    G -->|no| F[that section refused:<br/>its item prepared from text]
```

A section refused on first read stays refused, and the owner prepares its
item from text. A section that reads the refused one is refused too, and its
item is prepared from text when it is first read. A section that does not
read it keeps serving. For example, a damaged pool in Claudine's artifact
makes its registered payloads prepare from text, while its globals, which
read no pool, still serve (the
[pool walkthrough](#field-reference-and-pool-refusals) gives each case).

A section whose records point into another section (for example, records
that name shared entries kept once in a pool section) reads it with
`Section::get_with_dependencies`. Its validator returns
`SectionError::Record` for a record of its own, located under its own
pointer, or `SectionError::Dependency` with the other section's refusal.
That refusal becomes this section's refusal unchanged: same reason, pointer,
line, column, and detail. Either way the refusal is cached with the section,
so a later read neither decodes nor validates it again, and it is counted
once. This keeps a
process's cost proportional to what it reads: `md compose` on a plain
document decodes Darkmatter's catalog and baseline sections, never its
function catalog. The refusal names the section's JSON pointer
(`/payload/functions/descriptors/0/order`) and its line and column in the
artifact. A deferred artifact must be in the exact layout above, which the
generator writes; one re-indented by hand is `MalformedArtifact`.

A refusal carries a `FallbackReason`, the JSON pointer of the offending
member when known, and the parser's line and column:

| Reason | Example |
| --- | --- |
| `MissingArtifact` | no bytes were supplied |
| `MalformedArtifact` | not UTF-8, not JSON, a repeated key, content after the document, a JSON5 comment, a member of the wrong type, a zero revision, a typed digest field (in the header, a pool key, or a payload's `definitions` list) that is not sixteen lowercase hex digits |
| `UnsupportedWireVersion` | `"wire_version": 1` in an artifact whose reader found nothing malformed first (see [the version 1 example](#what-an-artifact-holds)) |
| `PreparationRevisionMismatch` | the owner's revision changed since generation |
| `SourceMismatch` | a compiled-in text changed, or a source was added or removed |
| `DependencyMismatch` | a lower artifact changed, changed revision, or was itself refused |
| `ConfigurationMismatch` | a preparation setting differs |
| `UnusableRecord` | the artifact belongs to another owner, or a record breaks an invariant (a duplicate or misplaced entry) |

A refusal is not an error for users: nothing is printed or returned to them,
and validation behaves exactly as it does with an accepted artifact. With the
test-only `work-counters` feature, each acceptance, refusal reason, and
runtime preparation of shipped text is counted, which is how tests prove that
an accepted artifact really replaced the preparation.

A lower artifact that is refused refuses every artifact built over it, even
when the higher artifact's header still matches the lower artifact's bytes:
an artifact is only as trustworthy as what it was prepared from.

### Field, reference, and pool refusals

Each refusal names the place that failed, so a damaged record, a bad
reference, and a bad pool entry can be told apart. Examples from Claudine's
artifact:

| What is wrong | Reason | Pointer |
| --- | --- | --- |
| an unknown field on a trigger record | `MalformedArtifact` (with line and column) | `/payload/registered/0/extra` |
| a payload's `definitions` names a digest no pool entry has | `UnusableRecord` | `/payload/registered/0/payload/definitions/3` |
| a root `$defs` is `null` instead of a list | `UnusableRecord` | `/payload/registered/0/payload/json_schema/$defs` |
| a root `$defs` list holds a string that is not sixteen lowercase hex digits | `UnusableRecord` (the lowered JSON Schema is decoded as plain JSON, so the reference is checked as a record) | `/payload/registered/0/payload/json_schema/$defs/2` |
| broken JSON inside a pool | `MalformedArtifact` (with line and column) | `/payload/typed_definitions` |
| a pool entry whose bytes do not hash to its key | `UnusableRecord` | `/payload/typed_definitions/<digest>` |
| a lowered pool body that is neither object nor boolean | `UnusableRecord` | `/payload/json_schema_definitions/<digest>/1` |

A missing pool **section** and a refused pool **member** are different
failures:

- **The `typed_definitions` or `json_schema_definitions` member is absent.**
  The payload's member list is wrong, so loading refuses the whole artifact
  (`UnusableRecord` at `/payload/<missing-pool>`, for example
  `/payload/json_schema_definitions`), and every Claudine item
  is prepared from text.
- **A pool is present but one of its entries is refused.** The artifact is
  accepted, and only the views that read that pool fall back. A bad typed
  pool refuses the registered payloads, while kinds and globals still serve.
  A bad lowered pool refuses the registered payloads and the kinds, while
  globals still serve. The registered or kind section reports the pool's
  refusal unchanged, so the pointer names the pool entry, not the record
  that referred to it.

### Across the three owners

A `claudine` process uses all three artifacts. Each owner loads its own the
first time something reads it, and its header check includes the state of
the artifacts below it:

```mermaid
flowchart TD
    S{"Simplified Schema artifact<br/>accepted?"} -- no --> R1["all three refused"]
    S -- yes --> D{"Darkmatter artifact: header matches<br/>its text, its revision, and the<br/>Simplified Schema artifact?"}
    D -- no --> R2["Darkmatter's and Claudine's refused"]
    D -- yes --> C{"Claudine artifact: header matches<br/>its text, its revision, and<br/>both lower artifacts?"}
    C -- no --> R3["Claudine's refused"]
    C -- yes --> A["all three accepted"]
    A --> L["each section decoded on its first read;<br/>its records' references then read<br/>the pools they name"]
    L --> P{"section and the pools<br/>it reads decode and check?"}
    P -- yes --> U["section served"]
    P -- no --> F
    R1 --> F["each refused item is prepared<br/>from its compiled text when first read"]
    R2 --> F
    R3 --> F
```

A section's own JSON is decoded first. Claudine then validates its records,
and the first record that names a pool entry reads that pool, which is
decoded and checked once for the process. A section whose records name no
entry never reads a pool. A damaged section, or a damaged pool, refuses
only the sections that read it; the others keep serving.

`md` and DMLS stop at Darkmatter's artifact; they never read Claudine's.

### What a fallback costs

A fallback never changes a result, only the time it takes to get it. The
refused item is prepared exactly as it was before artifacts existed, with
every check. How much that costs depends on the item. Measured on an Apple
M4 Max in a debug build with a wire version 1 artifact, reading Claudine's
prepared trigger bundle from its section takes about 180 ms, and preparing
the same bundle from text takes about 630 ms (25 ms and 100 ms in a release
build). On a 16-core Linux host in a release build, the first read of all
six registered payloads took 67.5 ms from the version 1 artifact and 44.9 ms
from the pooled version 2 artifact, both pools included. A stale artifact
therefore shows up as a slower `claudine` start and slower tests, never as
a different verdict. When a suite slows down after you edited shipped YAML,
check that you ran `just shipped-schemas`.

The library's own artifact is loaded the first time any envelope is admitted.
Its definitions' validators are still compiled on first use; the artifact
holds lowered schemas, never compiled validators.

### Stored validator-cache digests

Finding a compiled validator in the cache normally means serializing the
schema to canonical JSON and hashing it, which costs as much as a large
schema is long. An artifact can store that digest beside a lowered schema as
a `CanonicalDigestRecord`, computed once at generation:

```json
"digest": { "revision": 1, "digest": "9ad01b57acd8b1fb", "judges_files": false }
```

`revision` is the canonical identity revision it was computed under; a
record from another revision is refused (`UnusableRecord`) and that member is
prepared from text, where the digest is computed again. `judges_files` says
whether the schema reads a file context (see the validator cache in
Darkmatter's schema definition topic). Darkmatter stores one for its
baseline, and every prepared trigger payload carries one (Claudine's bundle
records do); a host then builds the
validator key of a merged schema from those digests without serializing it
(`validate::LayeredIdentity`).

## Fresh generation

Generation must not trust yesterday's artifact, so it prepares everything
from the current text along the whole dependency chain. `FreshLower::prepare`
parses and lowers the envelope definitions without consulting the artifact
or the process registry, checks that each definition is admitted by its own
definitions, and encodes the result. A host passes
`PreparationMode::Uncached(&fresh)` to the `*_with_mode` entry points
(`prepare_embedded_schema_with_mode`, `parse_standalone_schema_document_with_mode`,
`admit_envelope_text_with_mode`, and the others) so its own preparation
admits against those fresh definitions and parses every shipped partial
instead of reading a memo or a prepared table.

Claudine prepares its own records from text, but it resolves them inside its
bundle scope, which has no uncached mode, so all three of its preparation
paths read the Simplified Schema and Darkmatter registries. Trigger
preparation reads Darkmatter's global catalog to learn which top-level names
the `md` host owns, and resolves each payload with Darkmatter's shipped
sources; namespace catalog and YAML kind preparation resolve through the
same registries. Each registry serves its compiled-in artifact only when
that artifact's recorded sources match the compiled text. Schema preparation
never reads Claudine's own checked-in artifact, and its candidate is checked
against the fingerprints of the freshly generated lower artifacts. Claudine's
lifecycle artifact is generated in the same run but is not schema
preparation: its event registry uses Claudine's host catalog from the
compiled-in artifact when that artifact is accepted, and the catalog
prepared from the namespace text when it is refused.

The generator for this library's artifact is an example program:

```sh
cargo run -p simplified-schema --example shipped_schemas            # accept and print fresh bytes
cargo run -p simplified-schema --example shipped_schemas -- --check  # fail if stale or refused
cargo run -p simplified-schema --example shipped_schemas -- --write  # replace the file
```

`--check --artifact <path>` checks another file and reports where it is
refused. Printing and `--write` both accept the fresh bytes first: a refused
generation prints nothing, and `--write` replaces the file only through a
temporary sibling after acceptance, so a failed generation leaves the old
artifact in place. Darkmatter's and Claudine's examples also take
`--lower <owner>=<path>` when printing, as described above. Errors go to
stderr; stdout carries only artifact bytes.

## Prepared named types for a host namespace

A host that reserves a namespace for its shipped partials
(`ShippedSources`, for example Darkmatter's `Name@darkmatter:<stem>`) can
attach its artifact's parsed named-type tables with
`ShippedSources::with_prepared`. The resolver asks for a partial's table
before parsing its text, and uses it only when the `ShippedSources` carries
exactly the documents the tables were prepared from. A caller that builds its
own `ShippedSources` with different text under the same paths gets ordinary
parsing, and `ShippedSources::new` alone never consults a table.

```rust
use simplified_schema::embedded::ShippedSources;
use simplified_schema::shipped::{PreparedNamedTypes, PreparedSourcesDescriptor};

static TABLES: std::sync::OnceLock<PreparedNamedTypes> = std::sync::OnceLock::new();
static DESCRIPTOR: PreparedSourcesDescriptor = PreparedSourcesDescriptor { owner: "host", provider: || TABLES.get() };
// `DOCUMENTS` is the host's `&'static [EmbeddedDocument<'static>]` table.
const SHIPPED: ShippedSources = ShippedSources::new("host:", "host/partials", DOCUMENTS).with_prepared(&DESCRIPTOR);
```

`PreparedNamedTypes` can only be built inside an artifact's acceptance, so a
table served this way always comes from an accepted artifact.
