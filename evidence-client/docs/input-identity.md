# Input identity and object keys

This page explains how the evidence client decides that two commits tested
the same thing, and how it turns a cell and its inputs into an object key in
the R2 bucket. Read it before you change what a gate counts as an input,
touch `scripts/ci/gate-input-policy.json`, or add a new kind of key.

The code is in `evidence_client::git_inputs` (the identity) and
`evidence_client::keys` (the keys).

## Why an identity exists

CI work is split into *cells*, one `{package, environment, gate}` each, such
as `{sniff, macos-latest, L1}`. A pass recorded at one commit may be reused at
a later commit, but only if nothing the cell reads has changed in between. A
documentation-only merge, for example, should not re-run `sniff`'s tests.

The **gate-input identity** is a SHA-256 digest of everything a cell reads,
taken from *committed* Git objects (never from a checkout's files). Two commits
with the same identity for a cell are interchangeable for that cell.

```mermaid
flowchart LR
    plan[Plan: the package's input paths] --> refine[Leave out files only<br/>other packages' tests compile]
    routes[Which targets compile<br/>each file at the commit] --> refine
    refine --> lstree[Tree entries at the commit]
    policy[gate-input-policy.json] --> lstree
    policy --> recipes[What the gate's Just recipes run]
    lstree --> digest{{SHA-256}}
    recipes --> digest
    digest --> identity[Identity, or Unproved]
```

The Rust code is the only implementation.

## What the identity covers

A cell reads three kinds of input: its package's code, a few files the whole
repository shares, and the recipes that run it.

### The package's code

The resolved plan lists a package's **input paths**: its own directory and
the directory of every workspace package it is built from, dev-dependencies
included. Whole directories are too much, though. When `biscuit-file` is
built for `sniff`, Cargo never compiles `biscuit-file`'s own tests, so
editing one of them cannot change a `sniff` result.

The identity therefore *refines* the input paths, using the index of
[which targets compile a file](input-routes.md):

| Change | Counts for a cell of `sniff`? | Counts for a cell of `biscuit-file`? |
| --- | --- | --- |
| `biscuit-file/lib/src/lib.rs` | yes, it is compiled in | yes |
| `biscuit-file/lib/tests/l1/main.rs` | no | yes |
| a test file `biscuit-file` starts to include from shipped code | yes, from that commit on | yes |
| an image `biscuit-file` embeds with `include_bytes!` | yes | yes |
| a manifest, a build script, a data file next to the code | yes | yes |

A file is left out only when all of this holds:

- it is a `.rs` file in another package's directory;
- every route to it is a test route, and its owner does compile it;
- nothing embeds it, and this package neither compiles it nor lists it in
  `source-inputs` of its `[package.metadata.ci.tests]`;
- the index knows every way the owner's shipped code is compiled, and every
  way this package's own code is.

In any doubt the file stays in. `darkmatter`, for example, has tests that
include files by a computed path, so its cells keep every file of its
dependencies; packages built on `darkmatter` still ignore `darkmatter`'s own
tests. `just route-index` lists the packages this applies to. Keeping a file
can repeat a run; leaving out a file that matters could skip one. A package's own directory is never reduced.

The refinement also works the other way: a file *outside* every input path
that the package compiles, for example through `#[path = "…"]`, is added.

### Files every package shares

The gate's **global inputs** come from [the shared policy
file](#the-shared-policy-file): the lockfile, the toolchain, `clippy.toml` for
lint, and so on.

### The recipes

What CI runs is defined by Just recipes, so the identity includes what the
gate's recipes execute; see [Just recipes](#just-recipes).

### The hashed text

```text
gate-input/v2
100644 blob 3b18e512dba79e4c8300dd08aeb37f8e728b8dad	Cargo.toml
100644 blob 564b12f45becba5fb2f70e270af067c1f13b3aab	pkg/alpha/src/lib.rs
just refined
…one line per thing the recipes run
```

- The first line names the algorithm, so a digest made by an older algorithm
  can never equal one made by this one.
- Then come the lines `git ls-tree -r --full-tree <commit> -- <paths>` prints
  for the refined paths, sorted and without duplicates. A line holds the mode,
  type, object ID, and path, so making a script executable changes the
  identity. Paths Git would quote appear quoted: `"dir/\303\251.txt"`.
- Last come the recipe lines, under `just refined` or `just whole`.

```rust,ignore
use evidence_client::git_inputs::{gate_input_identity, GixObjects, InputIdentity};

let git = GixObjects::open(repository_root)?;
let inputs = plan.cell_inputs("alpha", "L1").expect("the plan declares input paths");
match gate_input_identity(&git, &commit, &inputs).await? {
    InputIdentity::Proved(identity) => { /* 64 hex digits */ }
    InputIdentity::Unproved(why) => { /* equivalence unproved: run the cell */ }
}
```

Input paths are plain paths, never Git pathspecs. `./a`, `a//b`, and `a/../b`
normalize, `dir/` matches only a directory or submodule, and a path that
leaves the repository contributes nothing.

### The plan's copy of the refinement

A plan of version 14 or 15 also states the refinement it found at its head,
as `input_exclusions` and `input_additions` on each package. The identity
never relies on it: it is recomputed at every commit from committed objects.
At the plan's own head the two are compared, and a difference means the plan
does not describe that commit, so the cell is unproved.

The refinement affects identities only. Build keys, dependency discovery, and
the native libraries a cell needs still use the full `input_paths`.

## The shared policy file

`scripts/ci/gate-input-policy.json` holds the tables that differ by gate:

| Key | Meaning |
| --- | --- |
| `schema_version` | the shape of this file; readers accept only 2 |
| `identity_algorithm` | the rules a digest is computed by; readers accept only 2 |
| `global_paths_all_gates` | files every gate reads |
| `global_prefixes_all_gates` | directories every gate reads (trailing `/`) |
| `global_paths_by_gate` | files one planner gate reads (`lint`, `check`, `test`) |
| `ci_recipes_all_gates` | Just recipes every gate's CI run starts from |
| `ci_recipes_by_gate` | Just recipes one planner gate's CI run starts from |
| `orchestration_paths`, `orchestration_prefixes` | files that decide what CI runs but not what a gate produces |
| `lockfile_path` | `Cargo.lock` |

The Rust client embeds the file at compile time. Edit the JSON, never a copy in code. The cell gates
`L1`, `L2`, and `browser` all read the planner's `test` tables.

A gate's global inputs are the all-gate paths, its own gate's paths, the
all-gate prefixes without their `/`, and the lockfile, minus every
orchestration path. The lockfile is an input even though selection ignores
it: a changed dependency resolution means an older result describes a
different build. Workflows are not inputs: editing one changes what CI runs,
not what a local gate produces. `.config/nextest.toml` is not an input either:
it decides how tests are scheduled and timed, not what they check, so editing
it leaves every stored pass valid.

Because a decision is only reproducible against the policy it used,
`git_inputs::policy_digest()` returns the SHA-256 of the exact file bytes, for
the verifier to record.

### Changing the rules

Any change to how the digest is computed needs a new `identity_algorithm`.
All earlier evidence then stops matching by identity and is reusable only on
the exact tree it was recorded on, so the first run after such a change
executes everything it selects. Importing old Git notes follows the same
rule: a digest recorded under an older algorithm is never a lookup key.

Adding a file to one of the policy's lists, or removing one, needs no new
algorithm. The file's line enters or leaves the hashed text of the gates that
list it, so their older digests stop matching without help, and every other
gate keeps its evidence.

Algorithm 1 hashed whole dependency directories and compared recipes as text.
It survives only behind the `test-fixtures` feature, where the tests replay
the identities frozen under it (`evidence-client/tests/fixtures/`).

## Just recipes

The root `justfile` and the files it imports hold thousands of lines, most of
which CI never runs. Hashing whole files would make an edit to a planning
recipe invalidate every published cell. Instead, the identity starts from the
recipes the policy names for the gate and collects everything that decides
what they run: the recipes they reach, the variables those lines read, every
exported variable, and every setting.

| Edit | Changes a test cell? |
| --- | --- |
| the body of `_test`, or an attribute that changes how it runs | yes |
| a variable `_test` reads | yes |
| a recipe CI never starts, such as `pre-push` | no |
| a variable nothing reached reads | no |
| a comment between recipes, a `group` or `doc` attribute | no |

When a recipe calls `just` in a way that cannot be read from the text, the
identity covers every Just file whole. [What a recipe
runs](input-routes.md#what-a-recipe-runs) has the full rules.

## When there is no identity

Two situations produce no comparable identity, and the reader falls back to
the exact tree:

- **No declared closure.** `Plan::cell_inputs` returns `None` when the plan
  does not list the package or declares no (or an empty) `input_paths`. Such a
  cell's records are keyed `tree-<tree>` and reuse only on the same tree.
- **Selected tests whose reads are not stated**, and any selected tests of a
  plan before version 14. See [Selected tests](#selected-tests).

A third situation leaves a cell **unproved**: an object the identity must read
(the commit, a tree or source file, or a Just file) is missing, for example in
a shallow clone, or the plan states another refinement than its head has. The
result is `InputIdentity::Unproved`, never an identity computed from what
happened to be available and never an error that reads like a mismatch. The
cell simply runs.

## Selected tests

A cell that runs only some tests is keyed by its filter as well as its inputs:
`narrowed/<filter-digest>/…` when the tests read a changed file (`test-input`),
and `narrowed-test-code/<filter-digest>/…` when they use changed test code
(`test-code`). Each is satisfied only in the cell's own environment, except a
`test-input` cell of a plan of version 10 to 13.

The package's closure is not enough here. Suppose a test of `alpha` checks the
wording of `docs/guide.md`, which belongs to no package. The test passes on one
commit, and the next commit changes the wording: nothing in `alpha`'s closure
moved, yet the old pass proves nothing.

So the planner states `selected_test_reads` on the package: every repository
path its selected L1 tests name, and every document those pull in with
`::file`. A path that does not exist is listed too, because a test may require
that. `Plan::inputs_of` adds those paths to the identity, in full. The pass
then counts on another commit only while all of them are unchanged. Without
the list, only the exact tree counts.

The list is found the way the planner finds which tests a changed file
selects. A path a test builds at run time is seen by neither.

## Reading Git objects

`GitObjects` is the trait the identity reads through: `commit_tree`, `tree`
(raw entries in stored order), `blob`, `is_ancestor`, and a provided
`tree_entry`. `Ok(None)` means "not available here".

`GixObjects::open(path)` is the production implementation. The caller names
the repository (its work tree or `.git` directory); nothing is discovered
from the current directory, the environment, or system and global Git
configuration, and a repository owned by another user is refused.
`is_ancestor` walks history breadth-first and answers `None` when a commit it
must read is missing, as at a shallow boundary.

## Object keys

Every key starts with the repository segment, `rb`. Fixed words are written
as is; every variable part (package, environment, gate, release tag) is a
**percent-encoded segment**:

- Each UTF-8 byte except ASCII letters, digits, `-`, `_`, and `~` becomes
  `%XX`, with uppercase hex. Periods are encoded too, so no segment can be `.`
  or `..`, and `/` inside a value can never add a level.
- An empty value is refused (it would make `a//b`).
- Decoding happens exactly once, and only accepts what the encoder produces:
  `%2541` decodes to `%41`, and `%2e`, `%41`, or a bare `.` are refused.

| Value | Segment |
| --- | --- |
| `biscuit-hash` | `biscuit-hash` |
| `v0.2.0` | `v0%2E2%2E0` |
| `../main` | `%2E%2E%2Fmain` |
| `é` | `%C3%A9` |

The `{inputs}` part takes one of these forms (`keys::InputDescriptor`):

| Descriptor | Segments | When |
| --- | --- | --- |
| `Identity` | `<gate-input identity>` | the cell has a declared closure |
| `Tree` | `tree-<tree>` | no declared closure: exact tree only |
| `Narrowed`, kind `TestInput` | `narrowed/<filter-digest>/tree-<tree>` | a cell narrowed to the tests that read a changed file |
| `Narrowed`, kind `TestCode` | `narrowed-test-code/<filter-digest>/tree-<tree>` | a cell narrowed to the tests that use changed test code |
| `NarrowedIdentity` | `narrowed/<filter-digest>/<identity>` or `narrowed-test-code/<filter-digest>/<identity>` | either, when its inputs are known |

The filter digest (`keys::filter_digest`) is the SHA-256 of the exact filter
text, with no normalization. Identities, digests, and object IDs must be
lowercase hex, which keeps the forms from ever colliding.

`keys::Keys` builds every key. The scope part is `main`, `prs/<number>`, or
`branches/<branch-digest>`:

| Builder | Key |
| --- | --- |
| `cell_index` | `rb/<scope>/<package>/<environment>/<gate>/<inputs>.json` |
| `revision` | `rb/revisions/<scope>/<package>/<environment>/<gate>/<inputs>/<attempt>.json` |
| `latest` | `rb/main/<package>/<environment>/<gate>/latest.json` |
| `blob` | `rb/blobs/sha256/<digest>` |
| `legacy` | `rb/legacy/<environment>/<tree>.json` |
| `promotion` | `rb/promotions/<head>.json` |
| `anchor` | `rb/anchors/<environment>.json` |
| `anchor_certification` | `rb/runs/anchor-certifications/<environment>/<certification_sha256>/<plan_sha256>.json` |
| `migration_journal` | `rb/control/migration.json` |
| `release` | `rb/releases/<tag>.json` |
| `release_result` | `rb/release-results/<tag>.json` |
| `release_record` | `rb/releases/<tag>/<package>/<environment>/<gate>/<inputs>/<sha256>.json` |
| Sealed revision | `rb/superseded/<yyyy-mm-dd>/revisions/…/<attempt>/<sha256>.json` |
| `sweep` | `rb/maintenance/sweeps/<sha256>.json` |
| `sweep_pointer` | `rb/maintenance/sweeps/latest.json` |
| `inventory_page` | `rb/maintenance/pages/<sha256>.json` |
| `retention_certificate` | `rb/maintenance/certificates/<sha256>.json` |
| `plan` | `rb/plans/sha256/<sha256>` |
| `plan_context` | `rb/plans/context/sha256/<context sha256>.json` |
| `plan_conflict` | `rb/plans/conflicts/sha256/<context sha256>.json` |
| `commit_plan` | `rb/plans/commits/<commit>.json` |
| `complete` | `rb/complete/<environment>.json` |
| `run_member` | `rb/runs/<run>/<attempt>/{admission,post-merge-record,manifest}.json` |
| `run_index` | `rb/runs/by-head/<admitted head>/<run>/<attempt>/{started,ref}.json` |
| `anchor_certification` | `rb/runs/anchor-certifications/<environment>/<certification sha256>/<plan sha256>.json` |

A new revision key ends with the lowercase UUIDv4 of its write attempt.
Its index separately records the SHA-256 of the canonical bytes.
For example, the cell `{biscuit-hash,
macos-latest, L1}` with identity `aaaa…` on `main` is indexed at
`rb/main/biscuit-hash/macos-latest/L1/aaaa….json`.

A branch's digest (`keys::branch_digest`) is the SHA-256 of the canonical
JSON `["github.com", <source repository id>, "refs/heads/<full branch name>"]`.
`evaluate` computes it for a pull request from the forge's facts; a
`Scope::Branch` reader supplies its digest itself.
