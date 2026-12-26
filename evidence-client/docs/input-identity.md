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
    plan[Plan: the package's input paths] --> paths
    policy[gate-input-policy.json] --> paths[All input paths]
    paths --> lstree[Tree entries at the commit]
    policy --> recipes[Just recipes the gate runs]
    lstree --> digest{{SHA-256}}
    recipes --> digest
    digest --> identity[Identity, or Unproved]
```

The Rust code is a port of `scripts/ci/local_evidence.py`, and it must produce
the identical string for the identical commit; the `l1` suite replays every
identity the Python computed in the frozen qualification corpus
(`evidence-client/tests/fixtures/qualification/`) and fails on any difference.

## What the identity covers

A cell's input paths are its package's declared build closure (from the
resolved plan's `input_paths`: the package, its dependencies, and their
dev-dependencies) followed by the gate's **global inputs**:

```rust,ignore
use evidence_client::git_inputs::{cell_input_paths, PackageClosure};

let packages = [PackageClosure {
    package: "alpha".into(),
    input_paths: Some(vec!["pkg/alpha".into()]),
}];
let paths = cell_input_paths(&packages, "alpha", "L1").expect("declared closure");
// ["pkg/alpha", ".cargo", ".config/nextest.toml", "Cargo.lock", "Cargo.toml", "rust-toolchain.toml"]
```

The identity hashes, for those paths:

1. **Tree entries.** Exactly the lines `git ls-tree -r --full-tree <commit> --
   <paths>` prints: `<mode> <type> <object id>\t<path>`. A directory path
   lists everything under it; a file path lists itself; a path that does not
   exist contributes nothing. Modes, symlinks (`120000 blob`), and submodules
   (`160000 commit`) are part of the line, so making a script executable
   changes the identity. Paths Git would quote (non-ASCII, tabs, quotes,
   backslashes) appear quoted, as Git prints them: `"dir/\303\251.txt"`.
2. **Just recipes**, when a gate is named (see below).

The text hashed is the sorted, de-duplicated tree lines, then the Just
entries in their own order, joined with newlines:

```text
100644 blob 3b18e512dba79e4c8300dd08aeb37f8e728b8dad	Cargo.toml
100644 blob 564b12f45becba5fb2f70e270af067c1f13b3aab	pkg/alpha/src/lib.rs
justfile: set shell := ["bash", "-c"]
_test: _test package:
_test: just _helper {{package}}
```

```rust,ignore
use evidence_client::git_inputs::{gate_input_identity, GixObjects, InputIdentity};

let git = GixObjects::open(repository_root)?;
match gate_input_identity(&git, &commit, &paths, Some("L1")).await? {
    InputIdentity::Proved(identity) => { /* 64 hex digits */ }
    InputIdentity::Unproved(why) => { /* equivalence unproved: run the cell */ }
}
```

The Rust reads Git objects itself instead of running `git`, so it follows
Git's pathspec rules for plain paths: `./a`, `a//b`, and `a/../b` normalize,
`dir/` matches only a directory or submodule, and a path that leaves the
repository is refused. It does not interpret pathspec magic: a path starting
with `:` is refused and contributes nothing. One output quirk of the Python is
kept on purpose: it strips whitespace around each `git ls-tree` output, so
the last line of every batch of 64 paths loses a trailing space in its path.

## The shared policy file

`scripts/ci/gate-input-policy.json` holds the tables both sides read:

| Key | Python name | Meaning |
| --- | --- | --- |
| `global_paths_all_gates` | `GLOBAL_PATHS_ALL_GATES` | files every gate reads |
| `global_prefixes_all_gates` | `GLOBAL_PREFIXES_ALL_GATES` | directories every gate reads (trailing `/`) |
| `global_paths_by_gate` | `GLOBAL_PATHS_BY_GATE` | files one planner gate reads (`lint`, `check`, `test`) |
| `ci_recipes_all_gates` | `CI_RECIPES_ALL_GATES` | Just recipes every gate's CI run starts from |
| `ci_recipes_by_gate` | `CI_RECIPES_BY_GATE` | Just recipes one planner gate's CI run starts from |
| `orchestration_paths`, `orchestration_prefixes` | `ORCHESTRATION_PATHS`, `ORCHESTRATION_PREFIXES` | files that decide what CI runs but not what a gate produces |
| `lockfile_path` | `LOCKFILE_PATH` | `Cargo.lock` |

The Python names are the constants the retired Python planner loaded the
tables into. `scripts/ci/local_evidence.py` still loads the file, and the
Rust client embeds it at compile time. Edit the JSON, never a copy in code. The cell gates `L1`, `L2`, and `browser` all
read the planner's `test` tables.

A gate's global inputs are the all-gate paths, its own gate's paths, the
all-gate prefixes without their `/`, and the lockfile, minus every
orchestration path. The lockfile is an input even though selection ignores
it: a changed dependency resolution means an older result describes a
different build. Workflows are not inputs: editing one changes what CI runs,
not what a local gate produces.

Because a decision is only reproducible against the policy it used,
`git_inputs::policy_digest()` returns the SHA-256 of the exact file bytes, for
the verifier to record.

## Just recipes

The root `justfile` and the `just/` modules hold thousands of lines, most of
which CI never runs. Hashing whole files would make an edit to a planning
recipe invalidate every published cell, so Just files enter by recipe:

- The files read are `justfile` and every `just/<name>.just` directly in
  `just/` (not deeper), at the commit, in path order. Recipes from all of them
  form one table; a name defined twice keeps its last definition, so the root
  `justfile` wins.
- Every line outside a recipe (settings, `import`, variables) is an input for
  every gate, written as `<file>: <line>`.
- The recipes reachable from the gate's entry recipes, through header
  dependencies (`_helper name: _dep`) and `just <name>` calls at command
  position, are inputs, written as `<recipe>: <line>` in recipe-name order.
  Comments and blank lines are dropped; the order of a recipe's own lines is
  kept.

So editing `pre-push` changes no identity, while editing `_dep` above changes
every test-gate identity but not the lint one.

## When there is no identity

Two situations produce no comparable identity, and the reader falls back to
the exact tree:

- **No declared closure.** `cell_input_paths` returns `None` when the plan
  does not list the package or declares no (or an empty) `input_paths`. Such a
  cell's records are keyed `tree-<tree>` and reuse only on the same tree.
- **Narrowed test-input cells** (an L1 run with a test filter) are keyed
  `narrowed/<filter-digest>/tree-<tree>`: same filter, same tree, any host.

A third situation leaves a cell **unproved**: an object the identity must read
(the commit, a tree on the way to an input, or a Just-file blob) is missing,
for example in a shallow clone, or a Just file is not UTF-8. The result is
`InputIdentity::Unproved`, never an identity computed from what happened to
be available and never an error that reads like a mismatch. The cell simply
runs.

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

The `{inputs}` part is one of three descriptors (`keys::InputDescriptor`):

| Descriptor | Segments | When |
| --- | --- | --- |
| `Identity` | `<gate-input identity>` | the cell has a declared closure |
| `Tree` | `tree-<tree>` | no declared closure: exact tree only |
| `Narrowed` | `narrowed/<filter-digest>/tree-<tree>` | a narrowed test-input cell |

The filter digest (`keys::filter_digest`) is the SHA-256 of the exact filter
text, with no normalization. Identities, digests, and object IDs must be
lowercase hex, which keeps the three forms from ever colliding.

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
