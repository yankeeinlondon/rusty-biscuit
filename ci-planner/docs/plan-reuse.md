# Reusing a selection

Calculating a selection means running `cargo metadata` and reading the whole
workspace. When another planner already calculated the selection for exactly
the same situation, a caller can reuse it instead. This page explains what
"exactly the same situation" means, how a reused selection is checked, and
why a reuse attempt can fail (a *miss*), in which case the planner simply
calculates the selection itself.

The pre-push hook publishes the selections CI looks up: after a successful
review it submits the selection it calculated as a selection-only inbox
submission, unless the context is unpublishable, the selection was withheld
([`analysis-unavailable`](#requests-that-never-share)), the evidence authority is
not `r2`, or the activation does not write. A push to `main` hands its
selection to protected ingestion as well. On a pull request with the `r2`
authority, the `ci.yml` scope job runs `context`, collects candidates with
`evidence-client plan candidates`, then `resolve`, `evidence-client verify`,
and the bound `apply --verification`. Under the `notes` authority it
calculates and applies without a lookup.

This page is the reference for the library calls and commands. What each
caller does with selections, what a miss costs an operator, how to repair a
conflict, and how the hosted planner is pinned are in
[Operating the CI planner](operations.md).

## What a planning context is

A *planning context* is a small JSON document (`kind: ci_planning_context`,
`schema_version: 1`) that records everything a selection depends on. The
SHA-256 of its canonical text is the *lookup key*: two requests with the same
key must get the same selection, so one may reuse the other's.

You build one with `ci_planner::prepare_context`. It reads only a fixed list
of policy files through the `Workspace` trait. It never runs Cargo, Git, or
any other tool, so it is cheap enough to run before every lookup.

```rust
use ci_planner::context::{ContextRequest, RepositoryIdentity, prepare_context};

let prepared = prepare_context(&ContextRequest {
    repository: Some(RepositoryIdentity { repository_id: 1131837348, integration_ref: "refs/heads/main".into() }),
    base: Some(base), head, tree,
    diff_kind: DiffKind::Computed,
    changed: vec!["darkmatter/lib/src/lib.rs".into()], deleted: vec![], renamed_from: vec![],
    event: "pull_request".into(),
    // ... overrides, proofs, plan generation, policy date, preview flags
}, &workspace)?;
let key = prepared.sha256(); // Some("…64 hex digits…"), or None when the request may not share
```

## What changes the key

Every field below is part of the context, so changing any of them gives a new
key, and a selection recorded under the old key is never found:

| Field | Example of a change |
| --- | --- |
| repository ID and integration ref | the same commit planned for another repository |
| `base`, `head`, `tree` | a rebased pull request (new base) |
| diff kind | a verified empty diff versus an explicit full run versus an unreadable base |
| change inventory | one more changed, deleted, or renamed path |
| event and request mode | `pull_request` versus `workflow_dispatch` |
| full workspace, `ci:all-os`, environment subset | adding the `ci:all-os` label |
| whole-run proof, post-merge proof | a different verified proof of earlier work |
| planner policy | a new planner build, or an edit to any fixed policy file |
| approval state | a gap or skip approval added, removed, or given a new expiry |
| resolved-plan and build-key versions | writing generation 15 instead of 14 |

For example, a pull request that changes only `darkmatter/lib/src/lib.rs` and
the same pull request with the `ci:all-os` label have different keys, even on
the same commit, because the labeled one plans every operating system.

The **policy date is not part of the key**. If the approvals in effect are
the same on Tuesday as on Monday, Monday's selection is still reusable on
Tuesday. Approvals carry their own expiry dates, and those dates are part of
the approval state, so the state changes only when an approval is edited.

### The planner policy digest

`planner_policy_sha256` covers the planner itself and the fixed-path files a
selection reads:

1. The implementation digest, `ci_planner::context::IMPLEMENTATION_SHA256`.
   A build script computes it from every file under `ci-planner/lib/src/`,
   `ci-planner/lib/Cargo.toml`, `ci-planner/lib/build.rs`, the shared plan
   contract (`evidence-client/lib/src/plan_contract.rs` and
   `plan_contract/`), the canonical JSON code
   (`evidence-client/lib/src/canonical.rs` and `canonical/`), and
   `biscuit-hash/lib/src/xx.rs`. It also covers the search for affected tests:
   `evidence-client`'s `git_inputs`, all of `tree-hugger/lib/src/` and its
   grammar queries, and the locked versions of `tree-sitter` and its Rust
   grammar. Line endings are normalized to LF, so a
   Windows checkout and a Linux checkout of the same source embed the same
   digest. `ci-planner compatibility --json` prints it.
2. Each fixed policy input, by its exact bytes (`ci_planner::context::POLICY_INPUTS`):
   - `.github/ci/ci-baseline.toml`
   - `.github/ci/evidence-client-pin.json`
   - `.github/ci/environments.json`
   - `.github/ci/sidecars.json`
   - `Cargo.lock`
   - `Cargo.toml`
   - `justfile`
   - `release-plz.toml`
   - `rust-toolchain.toml`
   - `scripts/ci/gate-input-policy.json`

   The implementation digest covers the planner's own sources and the
   `git_inputs` module of `evidence-client`, which decides the
   `input_exclusions` and `input_additions` a plan states. A change to either
   gives every context a new key.

A missing file is recorded as missing, so deleting a file and emptying it
give different keys. Every other input (member manifests, sources, `just/`
modules, test inputs) is covered by `tree`, the head commit's tree. That
holds only while the files selection reads on disk *are* that tree, which
is why a checkout with uncommitted changes never shares (see
[A checkout that is not its commit](#a-checkout-that-is-not-its-commit)).

### The approval state

`approval_state_sha256` is the digest of the approvals in effect on the
policy date: every governed capability gap in `.github/ci/environments.json`
and every skip entry in `.github/ci/ci-baseline.toml`. They are loaded with
the same loaders `select` uses, so an expired approval fails
`prepare_context` with the same located error `select` reports.

`PreparedContext::next_policy_boundary` is the day after the earliest
approval expiry. On that day the approvals change, so a recorded selection
stops being reusable even though the key would not have changed yet.

## Requests that never share

Some requests calculate on their own and never look anything up or publish:
`PreparedContext::context()` returns `None`, and `unpublishable()` says why.

| Reason | When |
| --- | --- |
| `anonymous` | no verified repository identity (a local run) |
| `worktree-preview` | the checkout is not the clean committed tree of `head` (below) |
| `partial-paths` | the change list is a caller-supplied partial list |
| `release` | release readiness or a release comparison |
| `manual-full` | an explicit manual `full` run |
| `unbound-paths` | change paths given with a diff kind whose key does not include them |

One more reason is known only once the selection is calculated:

| Reason | When |
| --- | --- |
| `analysis-unavailable` | the search for affected tests ran out of time, so [ordinary scope](../../docs/cicd/test-inputs.md#when-a-package-never-narrows) was planned where another host might narrow it; or a commit's files could not be read, so [a package that compiles a changed file](docs/cicd/test-inputs.md#a-file-that-a-package-compiles) may be missing where another host would find it |

Such a request keeps its key and may still reuse a recorded selection, but its
own result is not published: `Outcome::withheld` is set, `selection_claim`
returns `None`, and `resolve` ends its stderr line with
`it is not shared (analysis-unavailable)`. The plan itself does not mention the
cause, so no plan depends on how fast a host is.

Such a request still gets a local digest for evidence verification
(`PreparedContext::verification_context`), different from any shared key.

## A checkout that is not its commit

A planning context names a commit (`head`) and its `tree`, but selection
reads files from the checkout on disk: `cargo metadata`, member manifests
and their `[package.metadata.ci]` feature policy, area recipes, test
sources. If you edit `biscuit-hash/lib/Cargo.toml` and run `context` before
committing, the context still names the committed tree, while the selection
would use your edit. Publishing that selection under the commit's key would
hand everyone else a selection the commit does not produce, and reusing the
commit's published selection would hide your edit from you.

So `ci-planner context` and `ci-planner resolve` first check that the
checkout at `--repo` is the clean committed tree of `--head`
(`ci_planner::adapter::checkout_departure`). When it is not, the request is
a **worktree preview**: it is planned from the files on disk exactly as
before, but it has no lookup key, reuses no published selection, and writes
no claim. The command still succeeds and says why on stderr:

```text
ci-planner: the checkout is not the committed tree of 41df3cce… (it has an uncommitted change to biscuit-hash/lib/Cargo.toml); planned as a worktree preview, which shares and publishes nothing
{"publishable":false,"context_sha256":null,"unpublishable":"worktree-preview"}
```

The checkout departs from `--head` when any of these holds:

| Departure | Example |
| --- | --- |
| `HEAD` is another commit | `--head` names the pull request's tip while the branch is checked out one commit earlier |
| a tracked file is modified, deleted, or staged | an edited member manifest, test source, or `justfile` |
| a path is unmerged | a merge in progress |
| the index hides a file on disk from status | a file marked `git update-index --assume-unchanged` to keep a local edit out of `git status`, or a `--skip-worktree` path whose file is present |
| an untracked, nonignored file lies inside the committed tree's layout | a new `alpha/lib/tests/new.rs`, which becomes a test target |
| an untracked `.cargo/` directory, or an untracked fixed policy input | `.cargo/config.toml`, which changes what Cargo reports |
| the status cannot be read | a locked or corrupt index |

An untracked file or directory whose top-level name the committed tree does
not contain at all (for example `context.json` written at the repository
root, or a second repository checked out beside the sources) is not a
planning input and does not count. Ignored files never count, and a file
that Git checked out with converted line endings (`core.autocrlf`) is not a
change. A sparse checkout is not a departure either: the paths it leaves
out are skip-worktree entries with no file on disk, so the planner reads
nothing there. Status is read in-process through `sniff` and `gix`, never by
running `git status`.

A caller that already asks status whether its checkout is clean can add
just the hidden-file test with `ci_planner::adapter::hidden_departure`. The
pre-push hook does this: a clean status with a hidden file still makes the
hook plan the committed tree in a temporary worktree, and withholds its
validation result for the checkout.

The check runs again just before `resolve` writes a claim
(`ci_planner::adapter::recheck_checkout`). An edit made after `context` ran,
or while the selection was being calculated, fails the command with exit
code 1 and writes nothing:

```mermaid
flowchart TD
    C["context: is the checkout the committed tree of --head?"] -->|yes| K["publishable: key printed"]
    C -->|no| P["worktree-preview: no key"]
    R["resolve: check again before planning"] -->|no| PP["preview: calculate, reuse nothing, no claim"]
    R -->|yes| S["calculate or reuse"]
    S -->|calculated| RC["check again before the claim"]
    RC -->|still clean| W["write plan and claim"]
    RC -->|changed| F["fail: nothing written"]
```

To get a shareable selection, commit (or stash) your changes and run the
commands on the committed checkout. The pre-push hook does not need this:
it plans a checkout with uncommitted changes in a temporary worktree of the
pushed commit, and withholds its selection submission when a checkout it
planned in place changed while it was being planned.

## How a recorded selection is admitted

A reader collects every candidate for the key: the published lookup record
and any eligible open inbox submissions, plus the conflict marker and a list
of sources it could not read. `ci_planner::admit` judges that snapshot. It
validates **every** candidate before using any, so one bad candidate costs a
recalculation, never a wrong reuse.

```mermaid
flowchart TD
    Request[Context request] --> Prepare[prepare_context]
    Prepare -->|no shared key| Select
    Prepare --> Lookup[Read candidates, marker, unavailable sources]
    Lookup --> Admit{admit}
    Admit -->|hit| Selection[Admitted selection]
    Admit -->|named miss| Select[select: cargo metadata and full calculation]
    Selection --> Verify[verify_selection with current evidence]
    Select --> Verify
    Verify --> Apply[apply_evidence]
```

`ci_planner::resolve_selection` runs this whole decision. On a hit it returns
the selection without calling any `Tools` method: no Cargo, Git, or
toolchain. On a miss it calls `select` and returns the outcome together with
the miss. It also refuses (exit 2) a selection request that does not ask for
what its context describes, so a calculated selection can be published under
that context.

A hit is not a reuse of evidence. The caller still runs `verify_selection`
and `apply_evidence` with current evidence, so a cell that was reusable
yesterday and has a failing result today executes again, without
recalculating the selection.

### Miss reasons

Every miss has the same cost: the selection is calculated, which runs
`cargo metadata` and the full selection (and, in the scope job, installs
the pinned toolchain first). A miss never removes work, because the
calculated selection is what a hit would have supplied, and current evidence
is applied to it either way.

| Code | Meaning |
| --- | --- |
| `unpublishable` | the request never shares (see the table above) |
| `post-merge-fresh` | a `push` request, or one in `recheck` mode, always recalculates, because its inherited coverage depends on current evidence; a push run's calculated selection is still handed to ingestion, a re-check's is not |
| `unavailable` | a source could not be read completely, including an invalid lookup record or conflict marker, or selection bytes that could not be fetched |
| `conflict` | the context's conflict marker exists: producers disagreed once, so reuse stays off |
| `absent` | nothing is recorded under the key |
| `disagreement` | candidates name different selections |
| `stale-policy` | the policy boundary has passed, or a member exclusion in the snapshot has expired |
| `invalid` | a candidate failed a check below; a stored selection over 8 MiB arrives as empty bytes and fails here |

The first six are checked in that order before any candidate is examined.
Then each candidate in turn must have, checked in this order:

- a context identical to the prepared one;
- its selection bytes, with exactly the claimed length and SHA-256;
- a policy snapshot that still holds today (`stale-policy` otherwise);
- a plan that passes `validate_selection` today;
- plan fields that agree with the context (below).

### Plan fields checked against the context

`ci_planner::admission::check_plan_against_context` compares the plan's own
fields with the context. `ci-planner apply --context FILE` uses the same
check, and refuses (exit 1) a carried selection that contradicts the
`ci_planning_context` document in `FILE`.

| Plan field | Must equal |
| --- | --- |
| `schema_version` | the context's `resolved_plan_version` |
| `head` | `head` |
| `base` | `base`; the all-zero ID when the base is unavailable; either for a full-workspace context |
| `event` | `event`; a plan without an event never matches |
| `full_scope` | `true` for a full-workspace context |
| `change_inventory.diff_available` | `false` for a full-workspace context |
| `release_scope`, `release_comparison` | absent |

## Publishing a selection

`ci_planner::selection_claim` builds the claim a producer publishes for a
calculated selection: the canonical bytes' SHA-256 and length, the policy
date, the next policy boundary, and every workspace member's time-bounded
exclusion, including members the change did not select. `select` collects
that exclusion list (`Outcome::exclusion_expiries`); it never appears in the
plan or on stdout. The boundary is the earlier of the approvals' boundary and
the day after the earliest exclusion expiry.

`ci-planner resolve --claim-out FILE` writes this claim for a calculated,
publishable selection (see below).

## Running reuse across separate commands

A workflow runs lookup in steps, and each step is its own process: one step
may hold a store credential and another may not. `ci-planner` splits the
flow into three commands that pass files to each other. No command trusts a
value it can work out itself: `resolve` rebuilds the planning context from
its own flags and refuses a context file that differs, and `apply` recomputes
the selection and context digests from the bytes it is given.

```mermaid
sequenceDiagram
    participant W as Workflow
    participant P as ci-planner
    participant E as evidence-client
    W->>P: context [select flags] --context-out context.json
    P-->>W: {"publishable", "context_sha256", "unpublishable"}
    W->>E: collect candidates for context_sha256
    E-->>W: candidates.json (ci_planner_lookup_snapshot)
    W->>P: resolve [same flags] --context context.json --candidates candidates.json --plan-out selection.json --claim-out claim.json
    P-->>W: stdout as select prints it; one stderr line: reused or calculated (why)
    W->>E: verify --plan selection.json --output json
    E-->>W: decision.json
    W->>P: apply --selection selection.json --context context.json --verification decision.json --scope prs/7 --plan-out plan.json
    P-->>W: applied plan, and stdout as apply prints it
```

Every command prints one JSON line on stdout and its diagnostics on stderr.
A usage error exits 2 and any other refusal exits 1, and a refused command
writes no file: each file is written after every input has been read and
checked, by replacing the target atomically.

### `ci-planner context`

```sh
ci-planner context --repo . --base "$BASE" --head "$HEAD" --event pull_request \
  --repository-id 1131837348 --integration-ref refs/heads/main \
  --context-out context.json -- darkmatter/lib/src/lib.rs
```

It takes every `select` option except `--plan-out`, plus:

| Option | Meaning |
| --- | --- |
| `--repository-id N`, `--integration-ref REF` | the forge's verified repository identity (required) |
| `--request-mode recheck\|full` | an admitted manual request's mode |
| `--whole-run-proof SHA256` | the verified whole-run proof's digest; given exactly when `--proven-event` is. `--proven-event` combines with `--full-recovery-anchors`, which then plans no fallback for the proven environments, but not with `--anchors` |
| `--reduced-packages-file FILE`, `--lint-packages-file FILE` | the packages whose Linux work, or only whose Linux lint, is planned although Linux is proven ([restoring](overview.md#restoring-what-a-pull-request-left-out)). Only with the proof, whose digest covers both lists |
| `--partial-paths` | the change list is a partial list, so the request never shares |
| `--context-out FILE` | where to write the `ci_planning_context` document (required) |

The head's tree and the committed diff come from `--repo`'s object database,
read in-process (no `git` process). A change list that is not the committed
diff makes the request `partial-paths`, and a checkout that is not the
clean committed tree of `--head` makes it `worktree-preview`
([above](#a-checkout-that-is-not-its-commit)). With `--anchors`, the post-merge
proof is the SHA-256 of the anchors file. Stdout says whether the request can
share:

```json
{"publishable":true,"context_sha256":"7acb…","unpublishable":null}
```

An unpublishable request still gets its context file, with
`"publishable":false`, `"context_sha256":null`, and the reason code.

### `ci-planner resolve`

`resolve` takes the same options as `context` (without `--context-out`),
which must describe the context in `--context FILE` exactly, plus:

| Option | Meaning |
| --- | --- |
| `--context FILE` | the request's context file (required) |
| `--candidates FILE` | the lookup snapshot collected for its key; without it the selection is calculated, with the miss `absent` |
| `--plan-out FILE` | the pristine selection: the canonical plan, before any evidence (required) |
| `--claim-out FILE` | the `plan_selection_claim` of a calculated, publishable selection; no file otherwise, so none for a worktree preview |
| `--status-out FILE` | the status document below |

Stdout is the document `select` prints for the same request. On a hit it is
the same JSON, except that members of nested objects (such as `flags`) are in
code-point order, because the selection was read back from its canonical
bytes. One stderr line says what happened:

```text
ci-planner: selection reused from the workflow_run 123/1
ci-planner: selection calculated: absent: no selection is recorded for this context
```

The status document (`ci_planner_resolution`, version 1) says the same for a
script:

```json
{"claim":true,"context_sha256":"7acb…","kind":"ci_planner_resolution",
 "miss":{"code":"absent","detail":"absent: no selection is recorded for this context"},
 "resolution":"calculated","schema_version":1,"selection_sha256":"81b2…","source":null}
```

`source` is the reused candidate's source on a hit. A malformed context or
candidates file, a snapshot collected for another key, or a context file
that is not this request's fails before any plan is written, as does a
checkout that changed while a publishable selection was calculated. A
checkout that was already edited when `resolve` started is planned as a
worktree preview: the context file still matches (it holds the same
fields), but the candidates are ignored and no claim is written. A missing or
corrupt selection inside a well-formed snapshot is an ordinary `invalid`
miss: the selection is calculated.

#### The lookup snapshot file

The snapshot (`ci_planner_lookup_snapshot`, version 1) holds what a reader
collected for one key (the `LookupSnapshot` that `admit` judges):

```json
{"kind":"ci_planner_lookup_snapshot","schema_version":1,
 "context_sha256":"7acb…",
 "candidates":[{"source":{"kind":"published","producer":{"kind":"workflow_run","id":"123/1","started_at":1763510400}},
                "claim":{"kind":"plan_selection_claim","schema_version":1,"context":{…},…},
                "selection":"<the selection's canonical text>"}],
 "conflict":null,
 "unavailable":[]}
```

An open submission's `source` is `{"kind":"open_submission","submission_id":"<sha256>"}`.
`selection` is `null` when the bytes are absent from their source, and
`conflict` is the context's `plan_conflict` marker or `null`. The file is
read strictly: unknown members, duplicate keys, and anything after the
document are refused, and `kind` and `schema_version` are checked first.
`evidence-client plan candidates --context FILE --snapshot-out FILE` writes it
for a context file; the format and its strict reader belong to the
evidence client (`LookupSnapshot::to_canonical` and `LookupSnapshot::load`,
described in [`plan-transport.md`](../../evidence-client/docs/plan-transport.md#the-lookup-snapshot-file)).
`ci_planner::adapter::lookup_snapshot_text` and `read_lookup_snapshot` are
the planner's wrappers; the reader checks this planner's version first.

### `ci-planner apply --verification`

```sh
ci-planner apply --selection selection.json --context context.json \
  --verification decision.json --scope prs/7 --plan-out plan.json
```

`--verification FILE` is the `decision` document `evidence-client verify
--output json` prints, and `--scope` is the scope it was read at (`main`,
`prs/<N>`, or `branches/<digest>`). Before reusing any cell the planner
checks that:

- the selection is valid canonical bytes and agrees with the context (the
  table above);
- the context is for this repository, and the decision names this
  repository, the selection's SHA-256, the context's head and tree, and the
  requested scope;
- the decision has one entry per selection cell, in the selection's order,
  under the current gate-input policy.

Only then does it apply the decisions: a cell whose own decision is
`accepted` is reused, every other cell keeps executing, and the decision's
rejections are recorded. A decision document on its own authorizes nothing.

By default the decision's known failures and blocking dispositions are not
applied, so those cells execute (as a pull request does today).
`--overlay-failures` applies them, and is refused except for a `main`-scope
`push` or `workflow_dispatch` selection.

`--verification` needs `--context` and `--scope`, and cannot be combined with
`--accepted-cells`, `--accepted-environment`, `--evidence-rejections`,
`--failure-decision`, or `--blocking-evidence`: the decision supplies them.
Without `--verification`, `apply` is unchanged.
