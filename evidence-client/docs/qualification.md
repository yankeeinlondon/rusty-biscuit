# Qualification

Qualification decides, for each requested cell, whether existing evidence
lets CI skip running it. This page covers how to ask (`VerificationRequest`),
what `EvidenceClient::evaluate` reads, how one cell is decided, what each
reason code means, and the separate readiness check for lint and check
commands.

A *cell* is one `{package, environment, gate}` unit of planned work, for
example `{sniff, macos-latest, L1}`. An *observation* is one recorded run of
a cell. A *collection* is the document a run publishes, holding one or more
observations of the same commit and environment.

## Asking for a decision

Build a `VerificationRequest` from the resolved plan the planner wrote, the
commit being admitted, the scope you read as, and the cells you want
decided. The request validates everything before any storage is touched.

```rust,ignore
use evidence_client::{CellKey, RepositoryContext, Scope, VerificationRequest};

let request = VerificationRequest::from_plan_bytes(
    RepositoryContext::rusty_biscuit(),
    Scope::PullRequest(152),
    head,                          // ObjectId of the commit being admitted
    &std::fs::read(plan_path)?,    // the resolved plan JSON
    "plan.json",                   // names the plan in errors
    vec![CellKey { package: "sniff".into(), environment: "macos-latest".into(), gate: "L1".into() }],
)?;
let result = client.evaluate(&request).await?;
for decision in result.accepted() {
    // skip decision.cell
}
```

`VerificationRequest::every_cell` asks for every cell of the plan, in plan
order.

The result holds exactly one `CellDecision` per requested cell, in request
order. Each decision carries:

| Member | Meaning |
| --- | --- |
| `state` | `Accepted`, `Missing`, or `Rejected` (see below) |
| `reasons` | every problem concerning the cell, each starting with its code |
| `evidence` | for an accepted cell, the entry that proves it |
| `blocker` | why evidence requires the cell to execute, when it does |
| `candidates` | the identifiers of the evidence the cell considered, newest first |

The result also carries the whole-run projections callers already consume:
`accepted_evidence` (every accepted entry the resolver found),
`rejections` (every problem string, in order), `blocked` (cells that
must run because of evidence, such as a newer failure), and
`blocking_evidence`, the typed form of the blocked cells that qualifying
evidence decided. It also carries
`policy_digest`, the digest of the gate-input policy used; `consulted`,
every index and legacy key read with the version seen; and `rounds`, how
many evaluation rounds ran.

Only `Accepted` lets a cell be skipped. `Missing` means nothing qualifying
was found; `Rejected` means evidence exists and was refused. A reader with
no inbox never produces a per-cell `Unavailable`: a read it cannot complete
fails the whole evaluation instead (see [Outcomes](#outcomes)). A reader
with an inbox (the hook and `verify`) instead returns a result in which
nothing is accepted and every affected cell is `Unavailable`, so the
failures it did read stay reportable. The exception is evidence that kept
changing in every round: no reading was stable, so every cell, failing or
not, is `Unavailable` (`freshness-exhausted`). Either way no cell is skipped
on a partial read.

### Blocking evidence

Of everything that can block a cell, only two outcomes are conclusions
drawn from qualifying evidence, and only those get a `blocking_evidence`
entry:

| `kind` | When |
| --- | --- |
| `failure` | every surviving qualifying attempt for the cell failed |
| `conflict` | passing and failing attempts survive and nothing orders them |

A cell that is blocked for any other reason (no evidence, inputs that
changed, a narrowed run of other tests, an unreadable record, evidence that
could not be read or kept changing) has no entry, even though `blocked`
names it. Each entry repeats the cell's `blocked` reason and lists
`references`: one `{identifier, source}` per surviving attempt, unique, in
the order the resolver sorted them (newest first, then by identifier).
`identifier` is the full observation ID; `source` is the locator an
accepted entry's `evidence.ref` would carry for the same attempt
(`r2:<index key>#<id>`, `inbox:<ref>@<commit>#<id>`, or `r2:<legacy key>`).

```json
{"kind": "failure",
 "reason": "a later qualifying failure on 8fa24cff2 (34e00b6a70ec) that no passing retry supersedes",
 "references": [{"identifier": "34e00b6a70ec…", "source": "r2:rb/main/beta/…#34e00b6a70ec…"}]}
```

Entries are keyed by the cell the evidence itself names, after the input
and narrowing checks, so a failed L1 never produces an entry for its
package's `check`. A lint or check cell of a reporting plan gets an entry
from its own command failure or conflict, citing each surviving command
observation by the locator it was read from; a survivor without a locator
is not cited, and a cell with nothing to cite has no entry.

The result also states what the evaluation rested on, for reports:

| Member | Meaning |
| --- | --- |
| `head`, `scope` | what was evaluated |
| `availability` | per source (`durable`, `inbox`): available, or unavailable as `not-configured`, `read-failed`, or `changed-every-round` |
| `consulted_inbox` | every inbox ref and the commit it named in the last round |
| `outcomes` | one typed outcome per evaluated cell (see [Typed outcomes](#typed-outcomes)) |

### What the request validates

The plan is the planner's document, and qualification reads only some of
it. Each field it reads is checked, and every problem is reported with its
JSON pointer in one `EvidenceError::InvalidInput` (exit 2), for example:

```text
plan.json: /cells/0/environment: invalid-plan: must be one of ubuntu-latest, windows-latest, macos-latest, wsl2-ubuntu
```

Fields qualification does not read are ignored, so a plan that grows new
fields stays readable.

The reader accepts resolved-plan versions 7 through 15. The planner writes
14, or 15 when the [activation](cutover.md#activate-the-attempt-proof-generations)
is `active`, and 10 to 13 only when asked; 11 is 10 plus the reporting arrays,
12 and 13 are 10 and 11 plus the maintenance shapes (companion-only L1
cells, `maintenance` attachments, `cargo_gap`, and component coverage), which
every earlier generation refuses, and 14 and 15 are 12 and 13 plus filter
selectors, each package's refined inputs, and scope reductions. Versions 7, 8, and 9 are
historical: they appear only in stored plans and still carry the retired
`archive_guard` member, which nothing here interprets. Historical 9 carries
the reporting arrays, so it reads like 11, and 7 and 8 read like 10. Below,
"a version-11 plan" includes 13, 15, and historical 9, and "a version-10 plan"
includes 12, 14, 7, and 8. See [schema versions](../../docs/cicd/schema-versions.md) for the
full history.

| Field | Rule |
| --- | --- |
| the plan | a JSON object of at most 8 MiB, loaded strictly (no duplicate keys, no trailing data) |
| `packages` | absent, or a list of objects |
| `packages[].package` | a string |
| `packages[].input_paths` | absent or `[]` means the package has no closure, so only exact-tree evidence counts; otherwise a list of strings; `null` or any other type is invalid |
| `packages[].input_exclusions`, `input_additions` | both absent, or both a list of strings: the package's [refined inputs](input-identity.md#the-plans-copy-of-the-refinement) at the plan's head |
| `cells` | a list of objects; required |
| `cells[].package` | a string |
| `cells[].environment` | one of the four environments |
| `cells[].gate` | one of the five gates |
| `cells[].reusable` | a boolean; required |
| `cells[].test_filter` | absent or a string; `""` means not narrowed |
| `cells[].filter_kind` | absent (read as `test-input`), `test-input`, or `test-code`; only beside a `test_filter` |
| `cells[].build` | absent or a string |
| `cells[].backends`, `target_kinds`, `dependents` | absent or a list of strings |
| `cells[].companions` | absent or a list of objects with a string `name` |
| `builds` | absent, or a list of `{key: string, identity: {features?: string}}` |
| `environments`, `reporting_environments` | read only for [execution qualification](#execution-qualification); a record without a usable contract credits no proof-bearing pass on its environment |
| `rust_toolchain` | absent, or a non-empty string: the committed toolchain an attempt's compiler is compared with (written only in version 11) |
| duplicate cells | a `{package, environment, gate}` key appears once |

The request itself checks that the head is 40 lowercase hex digits, that a
`Scope::Branch` digest is 64 lowercase hex digits, that every requested cell
is a plan cell, and that no cell is requested twice. An empty list of cells
is valid: `evaluate` returns an empty result and makes no store call.

## How evaluation finds evidence

For each cell, `evaluate` computes the cell's input keys. Each key names a
*cell index*: a small pointer to the current *cell record* revision. Most
computed keys hold nothing, so instead of asking for each one, `evaluate`
lists each scope's indexes once, matches the keys against the listing
itself, and fetches only the indexes that exist, then their records, then the
blobs a pass rests on. At most 16 requests run at once; their answers are
used in the order the plan gives, so the result (or the error) never depends
on which one finished first. Nothing is read from version history.
[Release readiness](release.md) finds its evidence the same way.

For example, 176 cells looked up on `main/` and a branch are 352 keys. With
12 of them recorded, evaluation makes 48 requests: 4 listings (two scopes,
before and after), 36 `get`s for the 12 records, and 8 requests for the four
environments' legacy receipts. Asking for every key and checking it again
would take 736.

A listing starts from the longest prefix a scope's keys share, so a request
for one package does not page through the others. A page holds 1000 indexes
and pages are read one after another, so a request for many packages costs
one more request per listing for each 1000 indexes the scope has.

```mermaid
flowchart TD
    request[VerificationRequest] --> scopes[Scopes to read]
    scopes --> keys[Input keys per cell]
    keys --> list[list each scope's indexes once]
    list -->|key not listed| absence[record the absence]
    list -->|key listed| revision[get the index and the revision it names]
    revision --> verify[verify digest, header, and schema]
    verify -->|invalid| integrity[malformed-record: the cell is refused]
    verify -->|valid| blobs[get the report and proof blobs of complete passes]
    blobs --> decide[decide every cell]
    absence --> decide
    decide --> legacy{an environment still without a pass?}
    legacy -->|yes| probe[get legacy/env/tree.json, decide again]
    legacy -->|no| fresh
    probe --> fresh{list again: every consulted version unchanged?}
    fresh -->|yes| result[VerificationResult]
    fresh -->|no, rounds left| keys
    fresh -->|no, 3 rounds used| unavailable[Unavailable]
```

**Scopes.** A `Scope::Main` reader reads `main/`. A `Scope::PullRequest`
reader first asks the forge for the pull request's facts; an unknown pull
request or one from another repository is invalid input. It then reads
`main/`, its own `prs/{number}/`, and its source branch's
`branches/{digest}/`, and collects every candidate before deciding, so a
failure recorded for the pull request is never hidden by a pass on main. A
`Scope::Branch` reader reads `main/` and the branch digest its caller gave.

**Input keys.** A full-tier cell is always looked up by the head's exact
tree (`tree-{tree}`). When the plan declares a closure for the package and
the head's gate-input identity can be computed, it is also looked up by that
identity, which finds evidence from older commits whose inputs did not
change. A narrowed cell (one with a `test_filter`) is looked up only under
its filter, its kind, and the head's tree, because a narrowed run proves only
its exact tree:

| `filter_kind` | Selected because | Looked up in |
| --- | --- | --- |
| `test-input` | these tests read a changed file | the cell's own environment; in a plan of version 10 to 13, all four |
| `test-code` | these tests use changed test code | the cell's own environment |

[Changed files that tests read](../../docs/cicd/test-inputs.md) explains the
two kinds.

**One observation, one candidate.** A writer records a cell under each of
its input keys, and a pull-request reader reads several prefixes, so the same
group can be found more than once: for example, a head whose tree and
identity both match the recorded commit's finds it under both keys. Before
deciding, candidates that are the same document on the same commit in the
same environment are merged into one, which serves every cell any of them
was found for. Each rejection is then reported once, as the Python reported
each note once.

**Blobs.** Only complete passes have their report, expected-listing, and
completion-record blobs fetched; a failure is decided from its record alone,
so it stays visible even when its bytes were never retained. What a blob
must match is the digest the *observation* cites for that report or proof
file, never a digest the record's attachment merely claims:

- a record whose attachment names a blob of another digest, or binds the
  reference to a digest the observation does not cite, does not validate, so
  the cell is `Rejected` with `malformed-record` and that blob is never
  fetched;
- fetched bytes that do not hash to their name, or not to the observation's
  digest, count as not retained (`observation-report-unavailable`).

A blob is read and verified at most once per evaluation, however many cells
or rounds rest on it, and nothing is cached beyond the evaluation: the next
`evaluate` call reads and verifies every blob again.

**Legacy receipts.** Evidence imported from the version-1 receipt era lives
at `legacy/<environment>/<tree>.json`. It is pass-only and exact-tree, and
it is probed only for environments where modern evidence left a full-tier
cell without a pass. As in the Git-note era, a receipt stands for the whole
environment: once probed, it is a pass candidate for every requested cell
of that environment, alongside that cell's modern evidence. So it never
hides a modern failure (the two are `conflicting-evidence`), and it never
credits a narrowed cell (`narrowed-mismatch`).

### Outcomes

| Situation | Outcome |
| --- | --- |
| no index under any key | the cell is `Missing` |
| an index or revision that exists and does not validate | the cell is `Rejected` with `malformed-record`, because a broken record may hide a newer failure |
| a document of a generation this client does not read | `EvidenceError::IncompatibleVersion` (exit 6) |
| the store refuses the credentials | `EvidenceError::Unauthorized` (exit 7) |
| the store cannot be reached | `EvidenceError::Unavailable` (exit 7) |
| a consulted version or inbox ref changes after it was read | the evaluation runs again, at most 3 rounds; then `EvidenceError::Unavailable`, or, with an inbox, an unavailable result (`freshness-exhausted`) |
| the inbox cannot be listed in full | nothing is accepted, the durable failures read stay visible, and `availability.inbox` is `read-failed` (`inbox-unavailable`) |
| with an inbox, the bucket cannot be read, or no bucket reader is configured | inbox candidates are decided without durable ordering: no inbox pass is credited, inbox failures still block, and every other cell is `Unavailable` (`durable-evidence-unavailable`); `availability.durable` is `read-failed`, or `not-configured` without a reader |
| the reader has no inbox configured | durable evidence alone is decided; `availability.inbox` is `not-configured`, and reuse is not blocked |
| a request for another repository, or a head this repository does not hold | `EvidenceError::InvalidInput` (exit 2) before any store call |

For example, a pull-request run whose inbox listing fails while the bucket
answers keeps the durable failure of `sniff/ubuntu-latest/L1`, and no cell
is skipped. The decision's `rejections` end with

```text
inbox-unavailable: the inbox could not be read in full, so a failure in it may be hidden
```

and its [typed outcomes](#typed-outcomes) say `failed` (`failed-cell`) for
the failing cell and `unavailable` (`inbox-unavailable`) for the rest, so
the run report can still show the failure. A host with an inbox and no
bucket reader (the inbox-only case) is the mirror image: a failure it finds
in the inbox is reported, and no cell is skipped, because without the
bucket nothing shows that a newer durable failure does not supersede the
inbox pass.

**Freshness.** Every index and legacy key read is recorded with its entity
tag, or its absence. Before returning, `evaluate` lists the scopes again
and compares the version (or absence) of each key it probed with the first
listing; a legacy receipt is checked with `head`. An index is rewritten only
with a new version, so two equal listings mean that nothing changed between
them, while the records were read. A key the plan does not probe may change
freely. If any probed key changed, a writer published while the evaluation read, so the
whole evaluation runs again. An absence counts too: when a failure is
published at a pull request's key that was absent when it was read, the
recheck sees the key appear, and the next round decides with that failure.
The result's `consulted` lists the versions the returned decisions rest on.
This is a final version check, not a snapshot of the bucket or a lock: it
cannot stop a write that lands after `evaluate` returns.

With an inbox, each round is one transaction over both sources:

1. list the inbox refs and the commits they name, and verify them;
2. read the durable indexes and records;
3. decide with the candidates of both sources together;
4. list the inbox refs again, before the last index check: a ref added,
   removed, or moved since step 1 means the round is not stable;
5. check every consulted index version.

```mermaid
flowchart LR
    list[list inbox refs] --> read[read indexes and records] --> decide[decide both sources]
    decide --> relist{inbox refs unchanged?}
    relist -->|yes| check{index versions unchanged?}
    relist -->|no| again[next round]
    check -->|yes| done[result]
    check -->|no| again
    again -->|3 rounds used| exhausted[unavailable: freshness-exhausted]
```

For example, a failure pushed to the inbox while the bucket is read makes
the relisting differ, so the next round reads the failure before any pass
is credited. A ref removed after its submission was ingested is decided
from the durable copy in the next round. One attempt found in both sources
is one candidate.

## How evaluation decides a cell

Deciding has two steps. First the *resolver* applies the frozen rules the
Git-note era used, unchanged, to every candidate document. Then the plan's
policy for each cell is applied to the resolver's answer.

### The resolver

For each candidate observation of a cell:

1. It must be a valid observation of a valid collection whose head and tree
   are the commit it was found for (`revision-mismatch`,
   `malformed-receipt`, `environment-mismatch` otherwise).
2. Its inputs must match the head's. An observation of the head's exact tree
   always matches. An observation of another commit matches only when the
   plan declares a closure for the package and both commits' gate-input
   identities are computed and equal (`gate-inputs-changed`, or
   `equivalence-unproved` when an identity cannot be computed here). For an
   observation of selected tests that identity also covers the paths the plan
   says those tests read ([input identity](input-identity.md#selected-tests));
   a plan that does not say, or one before version 14, needs the exact tree.
3. It must describe the work the plan asks for: every planned backend
   proved, and the planned build's feature arguments.
4. A pass must be complete (`incomplete-run`) and must rest on retained
   bytes: its reports and proof files are fetched and their digests checked
   (`observation-report-unavailable`, `observation-proof-missing`).

5. A pass with an attempt proof must have run the way the plan requires
   (see [Execution qualification](#execution-qualification)).

Among the observations that qualify, a newer one *supersedes* an older one
only when:

- the older commit is a Git ancestor of the newer;
- on the same commit and environment, the older observation is in the
  newer's `retry_of` chain: *within the same collection* for a test, anywhere
  in the cell's record for a lint or check; or
- on the same commit and environment, both stored records were produced by
  the same hosted workflow run (producer kind `hosted`, the same `workflow` and `run_id`),
  for the same cell and test filter, and the newer's `attempt` is strictly
  greater. A re-run attempt executes the same run again, so its result
  replaces the earlier attempt's, pass or fail.

Timestamps and lookup order never decide which is newer. If the survivors
are all passes, the cell is accepted. A surviving failure rejects it
(`failed-cell`), and a pass and a failure that nothing orders reject it as
`conflicting-evidence`.

For example, a pass that retries a failure in the same collection
supersedes it. A failure in another collection on the same commit is not in
that retry chain, so it is not superseded, and the cell is rejected as
`conflicting-evidence`.

Hosted ingestion stores each attempt of a CI run as its own collection, so
hosted attempts in stored records are ordered by their attempt number
instead. (Git-note candidates keep the order the note-era merge wrote: it
linked a re-run attempt to its predecessor with `retry_of`, and an attempt
published before its predecessor stayed unordered.)

| Windows `alpha` L1 at commit `c1` | Result |
| --- | --- |
| run 900 attempt 1 fails, run 900 attempt 2 passes | accepted: attempt 2 supersedes attempt 1 |
| run 900 attempt 1 passes, run 900 attempt 2 fails | `failed-cell`: attempt 2 supersedes attempt 1 |
| run 900 attempt 1 fails, run 901 attempt 2 passes | `conflicting-evidence`: different runs are unordered |
| run 900 attempt 2 fails, run 900 attempt 2 passes | `conflicting-evidence`: equal attempts are unordered |

Ingestion keeps both observations; the earlier attempt is outranked, and
retention may later release it as it releases any superseded observation. The
attempt number can be trusted because hosted ingestion checks the
producer's `workflow`, `run_id`, and `attempt` against the GitHub run it
read the evidence from, and a public inbox submission may not carry a
`hosted` producer at all (see [Public inbox](inbox.md)). Lint and check
command observations follow the same rule when their `run.workflow` is
`.github/workflows/ci.yml`, which only hosted ingestion writes.

A deliberate retry in a later run is ordered by the retry chain: its producer
records a new collection that carries the recorded predecessor unchanged
beside the retry (see
[Recording a retry of an earlier run](recording.md#recording-a-retry-of-an-earlier-run)).
The record then holds the predecessor in its original group and in the
retry's. Both copies have the same ID, so the retry supersedes each of them.
A second pass at the same commit that names no predecessor orders nothing,
however equal its cell key.

### Execution qualification

A recorded pass may carry an *attempt proof*: the checkout isolation, the
execution mode, platform, tools, and build settings, and the coverage the
attempt ran. The proof is compared with the plan, never with the producer's
name. The environment's contract comes from the plan's `environments` and
`reporting_environments` records
(`environments.json` version 3; the first record of a name wins): whether
it runs only archives (`capabilities.archive_only`), and the build target,
profile, `rustflags`, `cargo_config`, linker, nextest version, and
architecture of the record named by its `native_key`. A proof records the
Cargo configuration as the SHA-256 identity of the canonical JSON of that
`cargo_config` list. A version-11 plan also states `rust_toolchain`, the
channel of the committed `rust-toolchain.toml`, which every attempt's
compiler must match.

The same contract applies to a lint or check command, with the settings its
command builds with: the `dev` profile (what `cargo clippy` and `cargo check`
select), the environment's flags, plus `-D warnings` for a lint (the hosted
lint job's `RUSTFLAGS`), and the environment's Cargo configuration and
linker. For example, on `ubuntu-latest` a lint proof must record
`"profile":"dev"`, `"flags":["-D","warnings"]`, the identity of `[]`, and
`"linker":"cc"`; a check proof the same with no flags.

A cell's *required tools* are what its planned recipe uses besides Rust and
nextest, and a proof records each in `execution.tools.others`:

| Tool | Recorded as | Required by |
| --- | --- | --- |
| `ai-provider-stubs` | `provided` | L1, L2, and browser cells of a package that declares it |
| `l2-serial` | `provided` | L2 cells of a package that declares it |
| `neovim` | `nvim --version`'s first line | L2 cells of a package that declares it |
| `node-22`, `pnpm-10` | the program's `--version`, whose major must be 22 or 10 | L1, L2, browser, and lint cells of a declaring package, on an environment that provisions Node and pnpm (`capabilities.node_pnpm`) |
| `zed-extension` | the pinned commit the provisioning step installed | `ubuntu-latest` lint cells of a package that declares it |
| `browser` | the browser's `--version` (`Google Chrome …` or `Chromium …`) | every browser cell |

The package's declarations reach the verifier through the version-11
requirement rows (`coverage.runner_tools`); an older plan states none, so
only a browser cell's `browser` is required there. A capability's version is
always `provided`: it is there or not, and has nothing to compare.

| Environment | A test cell admits |
| --- | --- |
| native-capable (`archive_only: false`) | a compatible native run, or a verified archive of the planned build |
| archive-only (WSL2) | only a verified, relocated archive of the planned build |

A build's key includes the commit it was built from, so it is compared only when
the attempt ran at the plan's own commit. At any other commit, such as the merge
of a pull request, the matching gate inputs and the settings below stand for it.

A narrowed cell is proved only in its own environment. A plan of version 10 to
13 also accepts a `test-input` run from another environment, and the attempt
must then satisfy the contract of the environment it ran on.

A pass without a proof (an observation no proof supplements, a receipt, or a
version-1 receipt) proves nothing under a version-11 plan: no field it
carries establishes checkout isolation or execution compatibility, so the
cell is unproved with `execution-unproved`, or with `execution-companions`
when the cell owes companion suites. Under a version-10 plan the
same pass keeps the standing it had before proofs existed. For example, a
passing `alpha/ubuntu-latest/L1` observation whose record holds no attempt
proof is accepted for a version-10 plan and refused for a version-11 one,
whether it is read from the bucket or from an open inbox submission.
A failure is never checked: it stays visible whatever its proof says, and
whether or not it has one.

Each mismatch has its own code:

| Code | The attempt |
| --- | --- |
| `execution-checkout` | ran in a checkout whose isolation or before/after checks do not prove a pass |
| `execution-contract-unknown` | ran on an environment the plan has no usable record for |
| `execution-mode` | ran natively where only an archive is admitted, or a test where native compilation is required |
| `execution-archive` | consumed an archive whose verification failed, or, at the plan's own commit, another build than the plan's |
| `execution-platform` | ran on another OS, WSL classification, architecture, or target |
| `execution-toolchain` | was built by another compiler than the plan's `rust_toolchain`, or (version 11) under a plan that states none |
| `execution-tools` | records no nextest version, another pinned one, or a required runner tool missing or in the wrong form or major version |
| `execution-browser` | (a browser cell) records no browser, or one the headless recipe does not drive |
| `execution-build` | used another profile, flags, Cargo configuration, or linker |
| `execution-features` | built other features than the plan's cell |
| `execution-filter` | selected another filter, or a command where tests were planned |
| `execution-backends`, `execution-companions` | did not exercise a planned backend or prove a planned companion suite |
| `execution-target-kinds` | (a command) checked other target kinds |
| `execution-proof-unavailable` | cites a proof member whose bytes cannot be retrieved |
| `execution-unproved` | carries no attempt proof: a test pass under a version-11 plan, or a scheduled command |

Some facts are deliberately not compared:

- **A nextest setting of `latest`.** Every current environment record says
  `latest`, which any recorded nextest version satisfies.
- **The toolchain of a version-10 plan.** Such a plan states no
  `rust_toolchain`, and its attempts keep the standing they had before the
  toolchain was compared.
- **The version of a tool with no required major** (`neovim`,
  `zed-extension`): it is recorded for the reader, and any value satisfies
  the cell.

Every producer records what it observed, never the plan's value (see
[recording.md](recording.md#observing-the-execution)). A setting it cannot
observe is withheld, so the attempt carries no proof-bearing pass for the
cell, rather than a declared value that might match by accident.

#### Examples

The proofs below are excerpts of a proof's `execution` member (see
[contracts.md](contracts.md#attempt-proofs)); the reasons are the ones this
client writes, with `sniff` as the package and `1a2b3c4d5e6f` as the
observation's 12-digit prefix.

**A native Windows pass qualifies.** `windows-latest` is native-capable, and
its record builds `x86_64-pc-windows-msvc` with the `test` profile, no
`rustflags`, an empty `cargo_config`, and `link.exe`. A clean, isolated run
on a Windows host whose proof says the same is accepted for
`sniff/windows-latest/L1`, whichever host or producer ran it:

```json
{"mode":"native",
 "platform":{"os":"windows","wsl2":false,"architecture":"x86_64","target":"x86_64-pc-windows-msvc"},
 "tools":{"rust":"…","nextest":"…","others":[]},
 "build":{"profile":"test","features":[],"flags":[],"config_sha256":"<identity of []>","linker":"link.exe"}}
```

**An archive WSL2 pass qualifies.** `wsl2-ubuntu` is archive-only and is
built by the `ubuntu-latest` record. A pass qualifies only when it ran inside
the WSL2 guest from a verified archive of the cell's planned build:

```json
{"mode":"archive",
 "platform":{"os":"linux","wsl2":true,"architecture":"x86_64","target":"x86_64-unknown-linux-gnu"},
 "archive":{"verdict":"verified","build_key":"<the cell's planned build>","archive_sha256":"…"},
 "build":{"profile":"test","features":[],"flags":[],"config_sha256":"<identity of []>","linker":"cc"}}
```

**A native WSL2 run is refused for an archive-only cell.** The same tests
compiled and run natively inside the guest prove nothing for
`wsl2-ubuntu`. `capture begin` already says so before launch, with the smoke
reason

```text
capture: smoke: native-on-archive-only: sniff/wsl2-ubuntu/L1 runs only a verified archive, and this run is native
```

and the verifier refuses a pass whose proof records `"mode":"native"`:

```text
execution-mode: sniff/wsl2-ubuntu/L1 observation 1a2b3c4d5e6f ran natively, and wsl2-ubuntu admits only a verified, relocated archive
```

**The wrong host is refused.** An Intel Mac's pass for `macos-latest`,
whose record runs `aarch64`, is smoke at capture time
(`host-mismatch: this host is macos x86_64, and macos-latest is macos aarch64`)
and refused by the verifier:

```text
execution-platform: sniff/macos-latest/L1 observation 1a2b3c4d5e6f ran on x86_64, and macos-latest runs aarch64
```

**Another compiler is refused.** Under a plan resolved with
`"rust_toolchain":"1.98.1"`, a pass whose proof records
`"rust":"rustc 1.97.0 (…)"` is refused:

```text
execution-toolchain: sniff/ubuntu-latest/L1 observation 1a2b3c4d5e6f was built by Rust "1.97.0", and the committed toolchain is "1.98.1"
```

**A browser cell needs the browser it drove.** A browser pass whose proof
records no `browser` tool is unproved:

```text
execution-browser: sniff/ubuntu-latest/browser observation 1a2b3c4d5e6f records no browser runtime, so the browser it drove is unknown
```

**A filtered run proves only its own selection.** A run with a hand-written
filter never stands in for a whole tier:

```text
execution-filter: sniff/ubuntu-latest/L1 observation 1a2b3c4d5e6f selected "test(=one)", and the plan's cell selects the whole tier
```

A filter the planner narrowed the cell to (the cell's `test_filter`) is the
one exception: a run of exactly that filter, for the same reason
(`filter_kind`), proves the narrowed cell. The run must come from
the cell's own environment, except for a `test-input` cell of a plan of version
10 to 13.

The exception works in one direction only. A run of selected tests never
satisfies a whole tier, a `check` cell, a release's readiness, or a coverage
certification. A whole-tier run does not satisfy a narrowed cell here either:
the planner prefers a reusable whole-tier result before it narrows a cell.

### The plan's policy

| Cell | Decision |
| --- | --- |
| a `check` that also compiles unchanged dependents, outside a reporting plan of version 15 | `Missing` with `not-reusable`: no recorded run builds the dependents, so it executes |
| any cell the plan marks `reusable: false` (in a version-10 plan: lint, a cell running companion suites) | never accepted; `Missing` with `not-reusable` (or `Rejected` when evidence blocks it) |
| any other `check` | accepted only through the package's passing, full-tier, modern L1 on the same environment; the entry says `covered_by: L1`. Otherwise `Missing` with `check-not-covered` |
| a narrowed cell | accepted only through evidence of the same filter and kind, on the exact tree or, from version 14, with equal inputs; a full-tier cell never accepts narrowed evidence (`Rejected` with `narrowed-mismatch` either way) |
| anything else | `Accepted` when the resolver accepted it; `Rejected` when it found evidence and refused it; `Missing` otherwise |

A reporting plan's lint and check cells (version 11, 13, or 15), and a
version-14 plan's lint cells, are decided here in full, whatever their
`reusable` flag says:

| Cell | Decision |
| --- | --- |
| a lint that runs only companion suites, such as a lone `archive-path-guard` scan | accepted when every one of them is proved; otherwise `Missing` with `not-reusable` |
| a check that compiles dependents | version 15: accepted through its own passing command, never through an L1; versions 11 and 13: `Missing` with `not-reusable` |
| a lint or check with a qualifying command failure, or a pass and failure nothing orders | `Rejected`; no L1 substitutes for it |
| a lint or check with a passing command observation that qualifies for scheduling | `Accepted`; the entry says `covered_by: command` and carries no test counts |
| a lint whose Clippy is proved and one of whose companion suites is not | `Missing`, with an entry whose `outcome` is `command-pass` and whose `remaining_companions` names those suites; the planner keeps the cell for them alone. Maintenance checks are always among them. `archive-path-guard` scans the whole checkout, so its pass counts only on the exact tree, and never in a plan before version 14 |
| any other check | accepted through the package's passing, full-tier L1 on the same environment only when that L1's attempt proof says it compiled natively; an L1 that ran from an archive compiled nothing, and one without a proof proves no compilation (`check-not-covered`) |
| any other lint | `Missing` with `missing-receipt` |

### Typed outcomes

Every evaluated cell gets exactly one outcome in `outcomes`. For a
version-11 plan that is every dispatch cell and every other reporting
requirement (`dispatch: false`), evaluated in the same window; a
reporting-only requirement never becomes a decision or an acceptance.

| Outcome | When | Reason |
| --- | --- | --- |
| `passed` | the cell is accepted | none |
| `failed` | a qualifying failure survives | `failed-cell` |
| `conflict` | a pass and a failure nothing orders | `conflicting-evidence` |
| `unavailable` | a source could not be read in full, or kept changing | the blocking code, such as `inbox-unavailable` or `freshness-exhausted` |
| `accepted-gap` | the plan governs the cell as a capability gap | `accepted-gap` |
| `unproved` | anything else | the last reason's code, or `no-evidence` |

`qualification::advisory_document` writes these outcomes as the
[`ci-evidence-advisory`](contracts.md#ci-evidence-advisory) document.

### The observations behind a decision

A decision says *whether* a cell passed, failed, or conflicts. A
[failure report](failure-reports.md) also needs *which* attempts say so: the observation IDs, the commits
they tested, the reports they cite. `EvidenceClient::observe_cells` returns
that, from the same reads and the same resolver as `evaluate`, so the two
can never disagree.

```rust,ignore
let request = VerificationRequest::every_cell(context, Scope::Main, head, plan)?;
let observed = client.observe_cells(&request, &[]).await?;
for (cell, cell_observations) in &observed.resolution.observations {
    for survivor in cell_observations.survivors() {
        // survivor.outcome, survivor.commit, survivor.identifier, ...
        let reports = observed.reports.get(&survivor.identifier);
    }
}
```

Rules for the call:

- **`main` only, no inbox.** A request for any other scope is refused
  (`InvalidInput`) before anything is read. `observed.result` is exactly what
  `evaluate` returns for the same request, so reuse and reporting agree.
- **Qualifying candidates only.** For every cell with at least one
  qualifying candidate, `resolution.observations` lists them all, pass or
  fail, before any is superseded (`qualified`), and the positions of those
  nothing supersedes (`frontier`). A candidate the resolver refused (another
  tree for a narrowed run, unequal inputs, a pass whose report is gone) is
  not listed; its reason is in `rejections` as before.
- **The same ordering.** The frontier comes from the supersede rule above
  (retry chain, a later attempt of the same hosted run, Git ancestry). When
  Git cannot answer an ancestry question, nothing is ordered, so both
  attempts stay in the frontier. To order two observations you already
  hold, call `qualification::observation_supersedes(newer, older, git)`.
- **Verified bytes.** `reports` and `listings` hold, by observation ID, the
  report and expected-listing bytes each observation cites, failures
  included, and only when the bytes match the observation's own digest
  (and length, for a report). Once retention has removed them, the
  observation is still listed, with its recorded counts and failure fields
  in `cell_entry`, but has no bytes.
- **Read versions.** Every index the call read, with its version, is in
  `result.consulted` and is rechecked before returning; a change reruns the
  read, at most `FRESHNESS_ROUNDS` times, and then fails with
  `Unavailable`.

| Situation | `qualified` | `frontier` |
| --- | --- | --- |
| a failure, then a pass whose `retry_of` names it, in one collection | both | the pass |
| a failure and a pass in two collections of one commit, no link | both | both (the cell is a conflict) |
| a failure on an ancestor, a pass on the head, ancestry known | both | the pass |
| the same, but Git cannot answer the ancestry question | both | both |

**Retained keys.** A finding records the `main/` index key of the record it
came from, but the cell's inputs, and so its key, may have changed since.
Pass those keys as the second argument. Each must be a `main/` cell index key
of this repository (`InvalidInput` otherwise). It is read with the same
index, revision, header, and digest checks, bound to the cell and input key
the key itself spells, and each observation is validated at its own tested
commit (`qualification::read_at_own_revision`). The result is one
`retained` entry per key, with origin `retained`: it shows that a finding
existed, and **never** counts as coverage, because it is never a candidate of
the resolution. A key whose index is gone yields an entry with no
observations and a `retained-record-absent` problem.

### Reason codes

Every reason starts with one code, then a colon. The codes from the
Git-note era keep their exact wording, so tools that read those strings keep
working.

| Code | Meaning |
| --- | --- |
| `failed-cell` | a qualifying failure survives; failing evidence is diagnostic only |
| `conflicting-evidence` | a pass and a failure for the same inputs, and nothing orders them |
| `incomplete-run` | the run did not complete |
| `gate-inputs-changed` | the evidence ran on inputs that differ from the head's |
| `equivalence-unproved` | the evidence ran on another commit, and the inputs cannot be compared here |
| `observation-report-unavailable` | a report or proof file a pass rests on is not retained, or its bytes differ from the recorded digest |
| `observation-proof-missing` | a proof file does not certify the cell |
| `revision-mismatch`, `environment-mismatch`, `malformed-receipt` | the document does not describe the commit or environment it was found for, or is not a valid document |
| `malformed-record` | an index or record in the bucket exists and does not validate |
| `not-reusable` | the plan says evidence never stands in for this cell |
| `check-not-covered` | a check has no passing per-cell L1 to stand in for it |
| `missing-receipt` | (a lint) no qualifying passing command evidence |
| `command-invocation-mismatch` | a command observation ran another invocation than the plan cell's |
| `command-proof-missing` | a passing command observation lacks its original status or completion record, or they do not match it |
| `narrowed-mismatch` | the accepted evidence is of another selection: another filter, the same filter of another kind, or narrowed evidence for a full tier |
| `execution-*` | an attempt proof does not match the plan (see [Execution qualification](#execution-qualification)) |
| `inbox-unavailable`, `durable-evidence-unavailable` | a source could not be read in full |
| `inbox-pending` | an inbox submission's tested source has not landed in an eligible scope yet (a diagnostic; the submission is not a candidate) |
| `freshness-exhausted` | a source changed in every round |
| `maintenance-mismatch` | a maintenance result was offered for a cell that asks for ordinary work only |
| `maintenance-unproved` | a maintenance cell was offered a result without its case results (for example an older owner L1) |
| `maintenance-host` | a maintenance result ran on another environment than the cell's |

## Maintenance cells

A cell is *maintenance-bearing* when one of its companion records carries a
`maintenance` attachment, such as the `sweep` suite's Bash cases. Such a
cell may be *companion-only* (`companions_only: true`: it runs the
attached cases and nothing else) or *mixed* (Cargo work plus the attached
cases in one cell).

**One identity.** Every producer records, and every reader verifies, the
same `gate_input_identity` for a maintenance-bearing cell:
`qualification::maintenance_gate_identity`. It is the SHA-256 of a
canonical JSON document tagged `maintenance-gate-input/v1` that holds the
cell's environment and gate, its mode (`companions-only` or `mixed`), a
narrowed cell's filter, each attachment's record identity (so its recipe,
cases, and input list) paired with the committed content of exactly its
declared input paths, and, for a mixed cell, the ordinary Cargo gate-input
identity (or `tree-<tree>` when the plan declares no closure). Changing the
script, the fixture runner, the shared companion runner, or the registration
record changes the identity, so earlier evidence misses.

**What a maintenance receipt looks like.** Its `report` names the cell's
staged case results, `companions/<gate>/<package>/companions.json` under the
stage. Counts come from the cases (added to the nextest counts in a mixed
cell), a failing case is named `<suite>::<case>` in `failed_tests`, and a
cell whose case results are missing is `partial`.

```json
{"package": "repo-deps", "gate": "L1", "outcome": "pass", "completion": "complete",
 "report": "companions/L1/repo-deps/companions.json",
 "counts": {"total": 14, "passed": 14, "failed": 0, "skipped": 0, "errored": 0},
 "gate_input_identity": "<maintenance identity>", "...": "..."}
```

**How reuse is decided.**

| Evidence offered | Plan cell | Decision |
| --- | --- | --- |
| a maintenance result from the same environment whose recorded identity equals the head's | maintenance-bearing, `reusable: true` | qualifies, on the exact tree or a later one |
| a maintenance result whose recorded identity differs (inputs or invocation changed), even on the exact tree | maintenance-bearing | `gate-inputs-changed` |
| a maintenance result from another environment, narrowed or not | maintenance-bearing | `maintenance-host`; a maintenance key is looked up only in the cell's own environment |
| an ordinary result (an older owner L1, or a run without case results) | maintenance-bearing | `maintenance-unproved` |
| a maintenance result | ordinary work only, including after the registration is removed | `maintenance-mismatch` |
| any | mixed and also running an ordinary companion | `not-reusable` |
| a narrowed mixed result | narrowed mixed | only on the exact tree with the exact filter |

A companion-only L1 never stands in for a `check` (`check-not-covered`): it
compiles nothing. Document-only narrowed cells keep their cross-host,
exact-tree route. A scheduled lint carrying a maintenance attachment, such
as the sweep syntax lint, always executes; release readiness
(`CommandPolicy::Release`) may reuse a passing command observation of it
whose invocation matches and whose recorded identity equals the head's.
Under a version-11 plan a companion-only attempt proof is held to its
checkout, platform, selection, and companions, never to a toolchain or
nextest. Its selection must be `kind: tests` with the cell's planned filter
(`execution-filter` otherwise). Such a proof is usually
[toolchain-free](contracts.md#attempt-proofs). When it does record a
target, that target must be the environment's. A toolchain-free proof
offered for a cell with Cargo work is `execution-build`, because nothing in
it shows the cell's Rust build.

**Reading a maintenance plan of version 13 or 15.** A requirement row's `coverage`
follows its cell:

| Row | `mode` | `profile` | Also allowed |
| --- | --- | --- | --- |
| companion-only L1 (`companions_only: true`, non-empty `companions`) | `native` | absent | `cargo_gap` |
| companion-only lint | `native` | absent | none |
| any other test gate | from the gate and environment | required | none |

`cargo_gap` is the governed gap on the cell's Cargo half (for example
Cargo L1 on WSL2). It is allowed only beside a companion-only L1 row whose
`gap` is null, must be a complete governed record, and must name the same
gap as its cell. A null `cargo_gap`, one on any other row, or one beside a
`gap` is `invalid-plan`. Versions 12 and 14 have no requirement rows, so only its
cells carry these shapes.

## Readiness of lint and check commands

`qualification::resolve_command_proofs` answers whether a lint or check
command was proven at a head, under one of two policies:

| Policy | Used by | A pass must also |
| --- | --- | --- |
| `CommandPolicy::Release` | release readiness | nothing more; a check that compiles dependents proves only the exact head and its exact dependent list |
| `CommandPolicy::Scheduling` | deciding what CI skips | carry an attempt proof of a native run on the planned environment with the planned invocation, tools, build settings, target kinds, and every companion activity |

A command observation qualifies for a plan cell when all of these hold:

- it is the same cell and environment;
- its recorded invocation is exactly the plan cell's: the same target kinds,
  the same dependents, and the same companion suites, each companion
  identified by the plan's own record for it (`command-invocation-mismatch`
  otherwise);
- its inputs are the head's: an equal tree or equal gate-input identity
  (`gate-inputs-changed`, `equivalence-unproved`). The identity of a check
  that compiles dependents covers their files as the plan states them
  (`dependent_seam.input_paths`); without them only the exact tree counts, and
  a release always needs the exact head;
- a pass comes with its original `status.json` and completion record, and
  both match the observation's digests and name its cell and run
  (`command-proof-missing` otherwise).

For scheduling, the attempt proof is then compared with the plan setting by
setting. A lint of the right package run with one other flag, feature, target
kind, profile, compiler, or build wrapper setting is refused, and the reason
names the setting. For a lint run without `-D warnings`:

```text
execution-build: … built with flags [], and a planned lint on ubuntu-latest builds with ["-D", "warnings"]
```

A failure needs no artifacts and stays visible as `failed-cell`. Attempts
are ordered as test observations are: a retry link within one run, a later
attempt of the same hosted workflow run, or Git ancestry. The decision is `Accepted` only when every surviving observation
is a fully proven pass.

```rust,ignore
let decision =
    resolve_command_proofs(&plan, &head, &cell, &command_groups, &artifacts, &git, CommandPolicy::Release).await?;
```

## How this is tested

The resolver is a port of the Python qualification code, and the frozen
qualification corpus ([fixtures.md](fixtures.md)) replays every recorded
call through the public API: 374 `verify_cells`, 5 `blocking_evidence`, 1
`_resolve`, 4 `_observation_refusal`, 115 `merge_observations`, and 4
`retry_predecessor` cases. Each must give the same accepted entries, the
same problem strings, and the same blocked cells. One difference is
normalized: Python's JSON decoder words its error detail differently, so a
`... is not valid JSON (...)` rejection is compared up to the parenthesis.
The behavior added for R2 (the plan's policy, collection-group retries, and
command readiness) and the plan and request validation have their own tests
in the same suite. `evaluate` is tested against a scripted store that fails
any listing, and through the production R2 adapter against a loopback S3
fake, which counts its requests by class and finds no listing for a main,
pull-request, or branch reader, narrowed or not.
Execution qualification is tested one contract edit per case against the
four `environments.json` version-3 records; the inbox transaction against a
scripted inbox whose relisting adds, removes, or moves refs between rounds;
and the advisory reader one document edit per refusal. `observe_cells` is
tested through the public client against the in-memory store: its decisions
equal `evaluate`'s for the same request, and each frontier row of the table
in [The observations behind a decision](#the-observations-behind-a-decision)
has its own case, as do expired attachments, an index rewritten between
reads, and retained keys.


## Resolve public inbox and durable candidates together

The hook and `evidence-client verify` discover attributed inbox refs before
checking R2 indexes. A candidate must belong to the requested scope and
its tested source must have landed. The same resolver applies input
matching and retry ordering to the original groups from both sources. A
newer unresolved durable failure still requires execution when an older
inbox submission passed.

A durable absence verified by listing leaves the inbox pass eligible.
When durable ordering is unreadable, pending passes stay unproved and
verified failures remain visible. Inbox diagnostics distinguish pending
sources, refused submissions, and unavailable capability. Reuse results
identify the inbox ref and exact synthetic commit, or the durable index
and its exact revision.

For a reporting plan, the command observations a submission carries are
candidates for its lint and check cells too. The pre-push hook submits the
lints and checks it ran. A public submission admits a command observation only
when its run is the submitter's own capture session (`local:capture`), so
nobody can submit one that claims to be a hosted run's
([local commands](recording.md#local-commands)).
