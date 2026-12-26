# Shipped artifacts and validator identities

Loaded from the `simplified-schema` skill. Read before editing shipped
schema YAML, preparation code, or anything that changes a validator's or
phase projection's identity.

## Shipped artifacts

`schemas/*.yaml` are served from the checked-in `lib/generated/shipped.json`
(`shipped::registry`; a refused artifact silently falls back to the text).
`simplified_schema::shipped` is the mechanism Darkmatter and Claudine share
(`accept`, `generate`, `check_fresh`, `PreparationMode::Uncached`, the
`*_with_mode` entry points, `ShippedSources::with_prepared`). `ShippedSources::with_aliases(&[(stem, path)])`
lets a stem name a shipped document outside the partials folder
(Darkmatter's `config` → `darkmatter-config.yaml`); aliases are part of
equality, memo keys, and the owner's artifact `configuration`. After editing
shipped YAML or its preparation code, run the root `just shipped-schemas`
(it regenerates all three artifacts plus Claudine's `globals.lifecycle.json`, validating every candidate before replacing any file; `tests/l1/shipped_corpus.rs`
parses every shipped schema artifact). A code-only change
bumps `PREPARATION_REVISION` of every owner whose payload it changes (a
lowering change can alter Darkmatter's and Claudine's payloads without
touching this crate's); see
[shipped-artifacts.md](../../../simplified-schema/docs/topics/shipped-artifacts.md).
The encoder writes the header pretty and each payload member compact on its
own line; a large payload loads with `accept_deferred` (`Sections::take` →
`Section::get`), which checks only layout, header, and member list at load
and decodes each member on first read, refusing that member and, when each
is first read, every member that reads it (members that do not read it keep
serving). A member
whose records reference another member uses `Section::get_with_dependencies`
(validator returns `SectionError::{Record, Dependency(Refusal)}`; a
dependency's refusal is cached verbatim as the referrer's, counted once;
`get` delegates with `Record`). Tests that
hand-edit an artifact must re-encode it in that layout (or edit the text).
`WIRE_VERSION` is 2: `PropertyAtom` omits `is_array: false`, empty
`constraints`/`array_constraints`, and `description: None` (absent or `null`
reads back as the default; `""` is kept), so the atom's Serde attributes are
a wire contract — changing them needs a wire-version bump and regeneration
(tests: `tests/l1/shipped_artifacts.rs::compact_atom_*`). A decoded
`DefinitionTable` is built by `DefinitionTable::try_from_ordered_entries`
(keeps order and generated `$defs` keys; `DefinitionTableError` with the
offending `index()`, `$defs` key checked before identity); hosts rebuilding
a table from their own records call it too.

Claudine is the one pooling owner (revision 13; records and views in
`claudine/lib/src/composition/schema/shipped.rs`, pool writing and reading
in its child `shipped/pool.rs`, the kind records in `shipped/kinds.rs`): payload members
`registered`, `globals`, `kind_definitions`, then the pools
`typed_definitions` (`[DefKey, Definition]`) and `json_schema_definitions`
(`[$defs key, body]`), each keyed by `Digest::of` the pair's compact bytes in
first-use order. Records hold ordered digest lists (a payload's
`definitions`; a root `$defs`, absent stays absent, `[]` restores `{}`); the
reader fingerprints each entry from its raw bytes once and rebuilds tables
with `try_from_ordered_entries`. Registered and kinds read both pools,
globals none; a refused pool is the referrer's refusal
verbatim, a missing pool member refuses the whole artifact. Darkmatter
(revision 7) and this crate keep inline layouts. Sizes at version 2, with
every value-reachable structured named type stored once: 7,003 B,
1,221,372 B, 1,366,853 B (Darkmatter's `inline_baseline` value 439,721 B,
prepared with `Sharing::Off`). Claudine's 1,400,000 B cap is
`claudine/lib/tests/l1/shipped_artifacts.rs::the_artifact_is_within_its_size_cap`,
read from the checked-in bytes beside its pooled `loop`/`bundle` assertions.
A storage-rule change moves pool entries, so Claudine's fixture helpers pick
a pooled entry by shape (`with_another_body`, `shared_digest`,
`repeated_key_in_a_lowered_body`) rather than assuming the first entry is a
`Single` object or shared by two records. Byte-level reference and refusal examples:
[shipped-artifacts.md](../../../simplified-schema/docs/topics/shipped-artifacts.md#pooled-definitions).

## Validator identities

`ValidatorCache` keys a validator by `(SchemaIdentity, anchor hash)`.
`SchemaIdentity::Canonical` is the canonical-JSON hash
(`SchemaDigest::canonical`, the only path that serializes; counted as
`Work::CanonicalSchemaSerialization`); `SchemaIdentity::Layered` comes from a
`LayeredIdentity` a host builds over ordered `(LayerRole, SchemaDigest)`
layers and phase projections, with fixed little-endian encoding (pinned in
`tests/l1/schema_identities.rs`). The variants never share a slot. Callers
with a known digest use `validator_for_shared_with_digest`,
`CompiledValidators::build_with_digest`, `structural_validator_identified`,
and `ConversionPlan::for_identity`; the canonical APIs are unchanged and
`shared_schema_hash` stays canonical. A shipped record stores a canonical
digest as `shipped::CanonicalDigestRecord` (refused under another
`CANONICAL_IDENTITY_REVISION`). `judges_files` is the one classification
rule; a layered digest ORs it. Changing what `merge_baseline` or a phase
projection produces bumps `resolve::MERGE_ALGORITHM_REVISION` or
`phase::PROJECTION_REVISION`, which changes the pinned identities in
`schema_identities.rs`.
