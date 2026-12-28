# The `evidence-client` command line

`evidence-client` is the binary every launcher outside Rust calls: the
pre-push hook's helpers, `scripts/cross-check.sh`, `just ci-seed`, the
planner's Python shim (`scripts/ci/evidence_client.py`), and the protected
workflows. `ci-push` links the library instead and runs the same operations
in-process. This page is the command surface, its machine protocol, and its
exit codes; each command's documents are described on the page of the
library module that implements it.

## What every command shares

- **Output.** Every command that prints a document takes `--output` and
  `--width` (`terminal`, `plain`, `markdown`, `json`, `yaml`, …). A data
  target (`json`, `yaml`, …) prints exactly one value on stdout. Human
  output is a `biscuit-terminal` render tree. Commands that port a Python
  command whose callers read raw stdout (`retry-predecessor`,
  `anchors read`, `reuse check`, `reuse record`) keep that stdout byte for
  byte and say so below.
- **Flags.** A command that ports a Python command accepts **the same flag
  names with the same meaning**, so a launcher switches by changing only the
  program it runs. Flags that only managed Git-note transport (`--remote`,
  `--no-push`, `--artifact-repo`) are not accepted. New flags are listed
  below.
- **Configuration.** Storage comes from `EVIDENCE_R2_*` (protected writers),
  `EVIDENCE_R2_READ_*` (read-only jobs), or the owner-only host file
  `~/.rusty-biscuit/evidence-client/config.json`; see `storage.md`.
  Credentials are never accepted as arguments.
- **Order of refusal.** Input is validated first (exit 2, nothing read or
  written). A command that reads or writes the bucket then reads the
  evidence authority (below) and refuses with exit 7 unless it is `r2`.
  The `release` commands are an exception: they follow the release path's
  own immutable records (see `release.md`). So is `operator inventory`,
  which only reads and measures whatever the bucket holds.

## The evidence authority

Run `evidence-client operator cutover --output json` to see which path
canonical main selects. The command returns a version-1 `cutover_reading`.

```json
{"kind":"cutover_reading","schema_version":1,"repository_id":1131837348,"commit":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","authority":"notes","source":"canonical_main","reason":"Bootstrap and migration staging"}
```

The source is `canonical_main`, `local_cache`, or `unavailable`. The
`commit` is omitted when the main commit could not be resolved. See
[authority and offline behavior](cutover.md).

## The activation decision

Run `evidence-client activation` to learn which generations this binary
must plan and write: the previous ones (resolved-plan 14, version-1 cell
records and hosted envelopes) or the attempt-proof ones (resolved-plan 15,
version-2 records and envelopes). The decision combines canonical main's
authority, the trusted pin committed on main, and this binary's own
generation table; the rule is in
[activating the attempt-proof generations](cutover.md#activate-the-attempt-proof-generations).

```sh
evidence-client activation                                  # read canonical main
evidence-client activation --authority r2 --pin pin.json    # decide offline
```

- **Without `--authority`** the command reads the authority and
  `.github/ci/evidence-client-pin.json` from the same main commit, with the
  credentials and offline cache `operator cutover` uses.
- **`--authority notes|paused|r2`** decides offline. `--pin FILE` supplies
  the pin; without it the pin is treated as absent, and an unreadable or
  malformed file is an invalid pin. `--pin` without `--authority` is a usage
  error (exit 2, nothing printed).
- **Output** is always one JSON object on stdout, and the exit code is 0
  for every decision. There is no `--output` flag.

```json
{"authority":"r2","credit":true,"detail":"canonical main's authority is r2 and its pin advertises the attempt-proof generations","envelope_version":2,"plan_generation":15,"proof_writes":"attempt-proof","reason":"enabled","state":"active","writes":true}
{"authority":"r2","credit":true,"detail":"…","envelope_version":2,"plan_generation":15,"proof_writes":"attempt-proof","reason":"pin-absent","state":"active","writes":true}
{"authority":"r2","credit":false,"detail":"canonical main's pin enables the attempt-proof generations and this client does not advertise introduced.attempt_proof 1 (absent)","envelope_version":1,"plan_generation":14,"proof_writes":"legacy","reason":"runtime-not-capable","state":"refused","writes":false}
```

| Field | Meaning |
| --- | --- |
| `state` | `legacy`, `active`, or `refused`. |
| `reason` | `authority-notes`, `authority-paused`, `pin-absent`, `pin-unread`, `pin-invalid`, `pin-not-capable`, `runtime-not-capable`, or `enabled`. |
| `detail` | One sentence for a person. It never names a host path or a credential. |
| `authority` | The authority the decision used. |
| `plan_generation` | The resolved-plan version to write: 15 when `active`, otherwise 14. |
| `proof_writes` | The `capture finish --proof-writes` value: `attempt-proof` when `active`, otherwise `legacy`. |
| `envelope_version` | The `hosted emit --envelope-version` value: 2 when `active`, otherwise 1. |
| `credit` | `false` only when `refused`: reuse no evidence, so every planned cell executes. |
| `writes` | `false` only when `refused`: record, submit, and publish nothing new. |

`credit` and `writes` are this decision's restrictions only. A `paused`
authority still refuses reuse and publication through the
[order of refusal](#what-every-command-shares) above.

The runtime table is the running binary's own, so the decision is about
the client that will do the work. An installed client older than this
command fails with a usage error (exit 2); on `r2` the launcher below reads
that as `refused`.

## Launchers

`scripts/ci/evidence_client.py` is how Python and shell callers reach the
binary. It decides nothing about evidence: it starts the binary, checks the
exit code against the table below and that a data command printed exactly
one JSON value, and projects the result.

- **Which binary.** `BISCUIT_EVIDENCE_CLIENT` names the verified installation.
  Before the pin is committed, the launcher can use the repository's own
  build through `cargo run --quiet -p evidence-client-cli --`.
- **`authority`** prints `notes`, `paused`, or `r2` after running
  `operator cutover --output json`. A launch or protocol failure prints
  `paused`. Storage configuration has no effect on this command.
- **`activation [--authority A] [--pin F]`** prints the binary's
  [activation decision](#the-activation-decision) after checking its exact
  key set, types, and values. When the binary cannot start, exits nonzero
  (an older client without the command exits 2), or prints anything else,
  it prints a decision with reason `client-unavailable`, the error as
  `detail`, plan generation 14, and authority `paused` unless `--authority`
  named one. It is `legacy`, with `credit` and `writes` true, only where the
  rule answers without reading the runtime: `--authority notes` and
  `--authority paused`. Every other case (`--authority r2`, or no
  `--authority`, where the binary would have read main itself) is `refused`,
  with `credit` and `writes` false: the work runs and earns no credit.
  - **`--github-output FILE`** (requires `--authority`) is the CI scope
    job's form. It also appends the decision to `FILE` as the step outputs
    `plan_generation`, `evidence_proof` (the `proof_writes` value),
    `evidence_credit`, `evidence_writes`, `activation_state`,
    `activation_reason`, and `activation_detail` (folded onto one line).
    For `notes` or `paused` it launches no binary and prints the `legacy`
    decision with reason `authority-notes` or `authority-paused`, which is
    what the binary decides for those authorities whatever the pin says.
- **`dispatch-acceptances --decision D --plan P`** prints the `accepted`
  cells of the `verify` decision `D` that are also cells of the resolved
  plan `P`, the only cells an evidence overlay may mark reused. A missing or
  malformed document prints its reason on stderr and exits 7.
- **`verify --plan P --base B --head H [--rejections F] [--repo R]`** runs
  `verify --output json` and prints the decision's `accepted` array, writing
  `rejections` to `F`, exactly as `local_evidence.py verify --cells` did.
  The array carries no binding, so it is printed only when the decision
  names this repository, the SHA-256 of `P`'s bytes, `H`, and the scope
  asked for; any other decision is a protocol failure. A planner overlay
  never takes this projection: it passes the whole decision to
  `ci-planner apply --verification`. A failure prints its reason on stderr
  and exits nonzero (the binary's code, or 7 for a protocol failure);
  nothing is printed on stdout.
- **`exec -- <command> ...`** runs the binary with inherited input and
  output and exits with its code (7 when it cannot be started), for
  commands whose callers read raw stdout, such as `retry-predecessor`.

```sh
case "$(python3 scripts/ci/evidence_client.py authority)" in
  r2) python3 scripts/ci/evidence_client.py exec -- retry-predecessor --head HEAD \
        --environment wsl2-ubuntu --package sniff ;;
esac
```

From Python, `evidence_client.authority()`,
`activation(authority=..., pin=...)`, `run(args, expect=..., data=...)`,
and `verify(plan, base, head, repo)` give the same answers;
`verify` returns `(accepted, rejections, blocked)`, with `blocked` keyed by
`(package, environment, gate)`.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Completed. An evaluation in which every cell missed is still 0. |
| 1 | Command-specific refusal (named below), for example a release that may not proceed. |
| 2 | Invalid input; nothing was read or written. |
| 3 | `publish-receipt`: nothing was recorded. `hosted ingest`: an artifact was rejected. `failure-report check-publication` and `publish`: publication is disabled. |
| 4 | `publish-receipt`: recorded and retained locally, not uploaded. |
| 5 | `hosted ingest`: the run's artifacts could not be listed. |
| 6 | A document or protocol generation this client does not read. |
| 7 | Storage or a required service could not answer, or the authority is not `r2`. No cell becomes reusable. |

## Commands

| Command | Replaces | Reads/writes the bucket | Notes |
| --- | --- | --- | --- |
| `compatibility` | — | no | Prints the document-generation table. |
| `activation` | — | no (reads GitHub) | Prints the [activation decision](#the-activation-decision); exit 0 for any decision, 2 for `--pin` without `--authority`. |
| `verify` | `local_evidence.py verify --cells` | reads | Decision JSON (below). New: `--repo`, `--pull-request N`, `--branch REF`, `--advisory FILE`, `--migration-comparison`. |
| `inputs` | — | no | Each planned cell's input keys at `--head`. |
| `inspect` | `evidence_index.py` | no (local) | Retained, pending, and unpublished runs. |
| `record-cells` | `local_evidence.py record-cells` | no (local) | Stages a pending bundle; see [producers](#record-cells-and-publish-receipt). New: `--pull-request N` or `--branch REF` (one required), `--repo`. |
| `publish-receipt` | `observation_notes.py publish-receipt` | writes | `--kind hook\|rig`; exit 0/3/4. New: `--retry-of ID`, `--branch REF` (rig), `--repo`. |
| `retry-predecessor` | `observation_notes.py retry-predecessor` | reads | Prints an observation ID or an empty line. New: `--branch REF`, `--repo`. |
| `capture begin` | — | no | Binds a run before launch and prints its preflight; see [capture](#capture-begin-and-capture-finish). |
| `capture observe` | — | no | Prints the compiler, build settings, and runner tools a run uses on this host; see [capture](#capture-observe). |
| `capture finish` | — | no (local) | Stages the run with its attempt proofs; `--proof-writes legacy` by default. |
| `publish-bundle` | — | writes | Stores a pending bundle directly in the bucket with this machine's [writer key](recording.md#the-writer-key-of-a-host): `--bundle ID`; the retry of a `publish-receipt` that exited 4, and of a push whose results could not be stored. Exit 0 stored, 2 no such bundle or no writer key, 7 not stored. |
| `inbox submit` | — | Git | Replays one locally staged public bundle. |
| `inbox inspect` | — | reads | Verifies inbox attribution and proof. |
| `inbox ingest` | — | protected writes | Persists attributed, landed proof and its receipt, and publishes a selection-only submission's selection. |
| `hosted emit` | `hosted_observations.py emit` | no | Writes the artifact; exit 0 written, 1 refused. New: `--repo`, `--envelope-version 2` with a capture. |
| `hosted command-proof` | — | no | Writes a lint or check cell's attempt proof; exit 0 written, 1 refused. |
| `hosted ingest` | `hosted_observations.py publish` | writes | Protected jobs only. Downloads the run's artifacts itself, so `--directory` and `--expect-run-id` are gone; see [`hosted`](#hosted-emit-and-hosted-ingest). New: `--source-receipt-out FILE` also stores the attempt's run records. |
| `hosted source-receipt` | — | no (reads GitHub) | Writes the ingestion workflow's `source.json`; see [`hosted`](#hosted-emit-and-hosted-ingest). |
| `promote` | — | writes | Protected post-merge only; see [`promote`](#promote). |
| `anchors read` | `reuse_validation.py nightly-anchors` | reads | Stdout is the planner's `--anchors` input. New: `--plan`, `--event`, `--repo`. |
| `anchors certify` | `reuse_validation.py certify` | writes | Protected only; also advances each anchor. New: `--run-id` and `--attempt` (the form workflows call), `--repo`; `--plan` with `--gate-result` remains for fixtures. |
| `reuse check` | `reuse_validation.py check` | no (GitHub) | Writes `GITHUB_OUTPUT` as before. New: `--repo`. |
| `reuse record` | `reuse_validation.py record` | no | Writes `GITHUB_OUTPUT` as before. New: `--repo`. |
| `retention certify` | — | writes | One closed pull request's cleanup. |
| `retention sweep` | — | writes | A full maintenance sweep. |
| `release ready` | — | reads | Read-only; see `release.md`. |
| `release authorize` | — | writes | See `release.md`. |
| `release record-result` | — | writes | See `release.md`. |
| `release reconcile` | — | writes | Records every prepared batch's tags and classifies each batch; tags nothing. |
| `release distribution-proof` | — | reads | The versioned proof `distribution.py` consumes. |
| `release comparison` | `release_path.py comparison` | reads | Whether a pull request or admitted commit is the release App's recorded draft; exit 0 for every outcome. See `release.md`. |
| `plan put` | — | writes | Stores a resolved plan by SHA-256. |
| `plan publish` | — | writes | Stores the one [list of tests of a commit](storage.md#the-list-of-a-commit) with this machine's writer key: `plan publish FILE`. Exit 0 stored (or already stored), 2 not such a list or no writer key, 7 the commit has a different list. Allowed while the authority is `notes`. |
| `plan fetch` | — | reads | Writes a commit's stored list to a file: `--commit SHA --out FILE`. Exit 0 written, 7 none is stored. |
| `open-work read` | — | reads | Writes [what `main` still owes](open-work.md) at a head: `--head SHA --out FILE [--event push] [--repo DIR]`. Exit 0 written, 7 a list or a system's starting commit is missing, or history could not be read. |
| `open-work advance` | — | writes | Promotes the landed pull requests' results and moves each system's complete commit: `--head SHA [--event push] [--repo DIR]`. |
| `open-work start-at` | — | writes | Sets a system's first complete commit with this machine's writer key: `--environment NAME --commit SHA`. |
| `plan candidates` | — | reads | Writes the [lookup snapshot](plan-transport.md#the-lookup-snapshot-file) of a planning context: `--context FILE --snapshot-out FILE [--repo PATH]`; exit 0 written (unreadable sources recorded in it), 2 for an invalid or foreign context. |
| `operator cutover` | — | reads | The evidence authority. |
| `operator provision inspect` | — | no (Cloudflare API) | Bucket, public access, lifecycle, and tokens; read-only. See [operator](#operator). |
| `operator provision apply` | — | no (Cloudflare API) | Creates what is missing; exit 0 converged, 1 refused on drift. |
| `operator usage` | — | no (Cloudflare analytics) | Account-wide Free-plan usage; exit 0 ok, 1 alert, 7 unavailable. |
| `operator inventory` | — | reads | Objects and bytes per class of the layout; read-only. |
| `import-notes` | — | writes | The one-way, resumable note import; `--dry-run` is the inventory. See [migration](#import-notes-and-export-notes). |
| `export-notes` | — | reads | Writes post-cutover main evidence back to a repository's notes (the rollback). |
| `failure-report preview` | — | reads | Writes a `main` head's Windows and WSL2 failure-report files to `--out`; read-only. See [`failure-report preview`](#failure-report-preview). |
| `failure-report evaluate` | — | reads | The reporter workflow's evaluation: validates the event, writes the report files and, for a publishing run, `proposal.json`. See [the workflow commands](#failure-report-evaluate-check-publication-and-publish). |
| `failure-report check-publication` | — | reads | Read-only; exit 0 may publish, 1 refused, 3 disabled. |
| `failure-report publish` | — | reads (writes GitHub) | Workflow only: the draft pull request, spec, and comment of each environment. |

The `operator` commands that write the evidence authority (pause,
activate) and retire the old evidence store belong to the migration and
are **planned**.

### `verify`

```sh
evidence-client verify --plan plan.json --base <sha> --head <sha> \
  [--rejections rejected.json] [--advisory advisory.json] [--repo .] \
  [--pull-request N | --branch refs/heads/<name>] --output json
```

`verify` decides every cell of the plan at `--head` against stored
evidence and prints the decision. Callers pass `--output json`; without it
the decision is a human table. `--cells` is accepted for callers of
`local_evidence.py verify --cells` and changes nothing.

- **Scope.** With neither `--pull-request` nor `--branch` only `main/` is
  read. `--pull-request N` also reads the pull request's and its source
  branch's evidence, after GitHub (`GITHUB_API_URL`, `GITHUB_TOKEN` or
  `GH_TOKEN`) confirms the pull request comes from this repository and its
  head is `--head`; a mismatch is exit 2. `--branch refs/heads/<name>` also
  reads that branch of this repository.
- **Base.** `--base` must be a full commit ID (all zeros for none). It is
  recorded in the decision; evidence is found by input key, so the base no
  longer bounds what is read.
- **`--rejections FILE`** is written only for a completed evaluation, with
  the bytes the Python wrote (`json.dumps(rejections, indent=0)`).
- **`--advisory FILE`** also writes the
  [`ci-evidence-advisory`](contracts.md#ci-evidence-advisory) document of the
  same evaluation: one typed outcome per requirement of the plan. It needs a
  reporting plan, version 11, 13, or 15 or historical 9 (exit 2 otherwise, before the authority is read) and is
  written only for a completed evaluation. If it cannot be written, a
  `warning: advisory-unavailable: …` line goes to stderr and the exit code
  is unchanged.

Stdout is one `decision` document, version 1:

```json
{"accepted":[…],"accepted_policy":"decided","base":"<sha>|null","blocked":[{"environment":"macos-latest","gate":"L1","package":"sniff","reason":"…"}],
 "blocking_evidence":[{"environment":"macos-latest","gate":"L1","kind":"failure","package":"sniff","reason":"…",
                       "references":[{"identifier":"<observation id>","source":"r2:…#<observation id>"}]}],
 "cells":[{"blocker":null,"blocking_evidence":null,"candidates":["<observation id>"],"environment":"macos-latest","evidence":{…},
           "gate":"L1","package":"sniff","reasons":[],"state":"accepted"}],
 "consulted":[{"etag":"\"…\"","key":"rb/main/…"}],"head":"<sha>","kind":"decision",
 "plan_sha256":"<sha256 of the plan bytes>","policy_digest":"…","rejections":["…"],
 "repository":{"full_name":"yankeeinlondon/rusty-biscuit","id":1131837348,"segment":"rb"},
 "rounds":1,"schema_version":1,"scope":"main","tree":"<head tree>"}
```

| Member | Meaning |
| --- | --- |
| `cells` | one entry per plan cell, in plan order. `state` is `accepted`, `missing`, `rejected`, or `unavailable`; only `accepted` lets work be skipped, and its `evidence` is the entry the planner applies |
| `accepted_policy` | `decided` for a reporting plan (version 11, 13, or 15, or historical 9), `resolved` for any other |
| `accepted` | under `resolved`, exactly the array `verify --cells` printed: every resolved cell's accepted entry, before plan policy. Under `decided`, the evidence of every `accepted` cell in plan order, after plan policy: a check covered by its L1 says `covered_by: "L1"`, and a lint or check proved by its own command says `covered_by: "command"` and `completion: "complete"`, with no test counts |
| `rejections` | exactly the list the Python wrote to `--rejections` |
| `blocked` | `blocking_evidence`'s map as a list, for `ci-planner`'s inherited-blocker check |
| `blocking_evidence` | one `{package, environment, gate, kind, reason, references}` per blocked cell whose blocker is a qualifying `failure` or `conflict`, sorted and unique by cell; each `cells[]` entry carries the same `{kind, reason, references}` object, or `null`. See [Blocking evidence](qualification.md#blocking-evidence) |
| `known_failures` | each verified durable or inbox failure's evidence entry with its `reason`, for `ci-planner`'s known-failure reader on a main plan |
| `consulted` | every index and legacy key read and the ETag seen (`null` for absent) |
| `rounds` | evaluation rounds; more than one means evidence changed while it was read |

| Exit | Meaning |
| --- | --- |
| 0 | evaluated, even when no cell is accepted. A bucket or inbox that cannot be read, or evidence that kept changing in all three rounds, is still exit 0: the affected cells are `unavailable`, the failures that were read stay in the decision (unless evidence kept changing), and `rejections` names the outage (see [Outcomes](qualification.md#outcomes)) |
| 2 | an unreadable or invalid plan, a base or head that is not a full commit ID, a head not in `--repo`, an invalid `--branch`, both scopes, or a pull request that is not this repository's or whose head differs |
| 6 | a stored document of a generation this client does not read |
| 7 | GitHub or Git could not answer, or the authority is not `r2`; nothing is reusable |

`evidence_client::qualification::decision_document` builds the same
document in-process, and `accepted_text` and `rejections_file_text` give
the Python bytes of the two projections.

### `inputs`

```sh
evidence-client inputs --plan plan.json --head <sha> [--repo .] [--cell package/environment/gate ...] --output json
```

Prints the input keys each planned cell's evidence is stored and looked up
under at `--head` (every cell in plan order, or only each `--cell`), as a
record header spells them. It reads Git only: no storage and no authority.

```json
{"cells":[{"environment":"macos-latest","gate":"L1","inputs":["9f2c…","tree-4b1e…"],"package":"sniff"}],
 "head":"<sha>","tree":"<head tree>"}
```

A cell with a declared input closure has its gate-input identity first
(when Git can prove it) and always its exact tree; a narrowed cell has
`narrowed/<filter digest>/tree-<tree>`, or
`narrowed-test-code/<filter digest>/tree-<tree>` when its `filter_kind` is
`test-code`, preceded by the same key ending in its identity when the plan
states what its tests read. Exit 2 for an invalid plan, head,
or `--cell`, or a `--cell` the plan lacks.

### `inspect`

```sh
evidence-client inspect [--limit N] [--json] [--repo .]
```

Lists the local evidence directory (`BISCUIT_CI_EVIDENCE_DIR`, default
`~/.rusty-biscuit/ci-evidence`): the runs the hook retained and the
pending-upload bundles not yet acknowledged. `--json` prints
`evidence_index.py --json`'s document with a `pending` list added;
otherwise it is a table in the `--output` target. It reads Git and local
files only and exits 0 whenever the root can be named. See
`inspection.md`.

### `record-cells` and `publish-receipt`

```sh
evidence-client record-cells --plan plan.json --stage <dir> --base <rev> --head <rev> \
  --environment <env> --report-dir <abs dir> [--completion complete] [--prior-receipt FILE] \
  (--pull-request N | --branch refs/heads/<name>) [--repo .]
evidence-client publish-receipt --receipt record-cells.json --plan plan.json --head <rev> \
  --environment <env> [--json] [--repo .]
evidence-client publish-receipt --kind rig --plan plan.json --package <pkg> --reports-dir <dir> \
  --evidence-dir <abs dir> --run-id <id> --base <rev> --head <rev> --environment <env> \
  --exit-code <n> [--duration S] --capture <dir> --capture-session ID --capture-after ID \
  --rust VERSION [--observed JSON] [--archive-verdict verified|rejected] [--archive-sha256 SHA] \
  [--host-label TEXT] [--build-key SHA --build-digest SHA] [--retry-of ID] \
  [--branch refs/heads/<name>] [--proof-writes legacy|attempt-proof] [--repo .]
```

These record a finished hook run or rig leg; see `recording.md` for the
receipt they build and the bundle they stage.

- **`record-cells`** turns the staging directory (`manifest.jsonl`, the
  JUnit reports, the backend files, and each maintenance-bearing cell's
  case results under `companions/<gate>/<package>/`; see
  [Maintenance cells](qualification.md#maintenance-cells)) into a receipt,
  adapts it to a
  collection, and stages a pending bundle under the pull request's or
  branch's scope. `--pull-request N` is verified on GitHub (`/pulls/N` must
  be a same-repository pull request; its branch becomes the source ref) with
  `GITHUB_TOKEN` or `GH_TOKEN`; `--branch` needs a full `refs/heads/<name>`.
  `--report-dir` must be absolute and must already hold every report a
  complete cell names. It reads no evidence authority and writes no bucket
  object. Stdout is one line, `{"bundle":"<id>","outside_plan":["<pkg>/<env>/<gate>",…],"test":"passed|failed|incomplete"}`;
  `outside_plan` names the cells whose results were
  [not recorded](recording.md#results-outside-the-plan) because the plan does
  not hold them, each also on stderr (`record-cells: not recorded: …`).
  Exit 0, 2 for invalid input (nothing staged), 7 when GitHub or Git
  cannot answer.
- **`publish-receipt`** (`--kind hook`, the default) publishes the bundle
  `--receipt` (a file holding `record-cells`' stdout) names. `--head` and
  `--environment` must be the bundle's. With `--json` it prints
  `{"attempts":<0|1>,"error":<null|text>,"local":true,"published":<bool>}`.
  A hook run retries nothing, so `--retry-of` is refused (exit 2): a
  same-head hook attempt stays unordered beside the earlier one, and a
  deliberate retry is a `just cross-check` leg.
- **`publish-receipt --kind rig`** records one rig leg's L1 cell. The leg is
  judged by the facts the remote captured, not by which host or producer ran
  it, and so is its scope, which follows where the tested head is:
  `main/` (source `refs/heads/main`) when this checkout's `origin/main`
  reaches the head, otherwise the scope of the branch `--branch
  refs/heads/<name>` names (source `refs/heads/<name>`), as `record-cells
  --branch` records a hook run. An unmerged pull-request or branch head is
  therefore stored under its branch, under either `--proof-writes`.
  `just cross-check` passes the current branch, and nothing for a detached
  checkout. The remote runs `capture begin` twice in the
  checkout its tests read: once right before the tests and once after them.
  It ships both staging directories under `--capture` (`before/`, `after/`,
  and, for an archive leg, the verified `build-manifest.json`), and passes
  the two session IDs as `--capture-session` and `--capture-after`. The
  remote judges nothing itself, because the native Windows rig has no
  `python3`. In order, the command declines (exit 3, `cross-check:
  publishing no <env> observation - <reason>` on stderr):
  - under `--proof-writes legacy` (the default), an environment other than
    `wsl2-ubuntu` or `windows-latest`, because a version-1 record carries no
    proof of where it ran;
  - a missing or unusable before or after session;
  - a session for another cell, plan, or tree than this head's, or an after
    session that does not repeat the before session's bindings;
  - a smoke capture: a dirty checkout, a filter other than the plan's exact
    narrowing of the cell, a feature override, a native run on an
    archive-only environment, or a host that does not match the
    environment's contract;
  - a checkout the after session shows changed during the run;
  - an archive leg without `--archive-verdict verified`, the build key and
    digest, and `--archive-sha256`;
  - a plan without the cell; a head with no scope: `origin/main` does not
    resolve or does not reach it, and no `--branch` is named, or the named
    branch is `main` (a local `main` ahead of `origin/main` is not main's
    history); a missing report; or no `--rust`;
  - under `--proof-writes attempt-proof`, a native leg without `--observed`
    build settings (the remote's
    [`capture observe`](#capture-observe) output, which it prints as
    `cross-check-observed: unavailable` when it withheld them), or one that
    observed a build of another target than its tests ran. An archive leg's
    build settings are its verified manifest's; `--observed` supplies only its
    runner tools.

  It then reads the authority, copies the report into
  `<evidence-dir>/<head>/<env>/<pkg>-L1-<run-id>/`, and certifies it with the
  repository's `scripts/ci/completion.py` (run with `python3`, `python` on
  Windows, or `BISCUIT_PYTHON`). Finally it finishes the capture as
  `capture finish` would, so `--proof-writes attempt-proof` stages a
  version-2 attempt proof. A leg run with the planner's narrowing records
  that filter as the cell's `test_filter`, so the record proves only that
  narrowing and never the whole tier. A declined leg leaves no proof
  directory. When the plan row also names companion suites, a Unix leg runs
  them at the remote and leaves their results in the staging directory as
  `companions/<package>-L1.json` (what `companion_suites.py --out` writes);
  the command records each suite's outcome with the leg's proof, as the
  pre-push hook records its own. Only a cell whose every planned suite passed
  is reusable. A suite that failed, was not run (the native Windows leg runs
  none), or whose results cannot be read leaves the cell recorded without
  being reusable, and stderr says why (`cross-check: unproved: <cell>
  requires companion suite <name>, and this run recorded no activity of
  it`).

  With `--retry-of ID` (the predecessor `retry-predecessor` printed before
  the leg started, which the remote's `capture begin --retry-of` bound), the
  command reads that observation's recorded chain from the leg's own scope
  (`main/` or its branch) and records a
  new collection holding the chain unchanged beside the leg's observation,
  which names it in `retry_of`. A retry link resolves only inside its own
  collection, so this is what lets the retry supersede the predecessor
  once both are stored. For example, a failure `f1` recorded at a head and a
  later passing leg at the same head produce a second collection holding
  `f1` and the pass (with `retry_of: f1`); the record keeps both
  collections, and the pass clears `f1`. When the chain cannot be read or
  carried at publication, stderr says so (`cross-check: unlinked: …`) and
  the leg is recorded without a retry link: it then clears nothing, and the
  predecessor stays visible.
  Success prints `cross-check: published a passing|a FAILING <env>
  observation for <pkg> at <head9>.`; a leg kept locally prints `cross-check:
  recorded … locally; it could not be stored (<reason>)` on stderr.

| Exit | Meaning |
| --- | --- |
| 0 | published |
| 2 | invalid flags or a receipt that is not `record-cells` output |
| 3 | nothing recorded: the bundle is not pending here, or the rig leg was declined |
| 4 | recorded and retained locally: the authority is `paused`, or the results could not be stored, for example because this machine has no writer key (`publish-receipt: local only - <reason>` on stderr) |
| 7 | the authority is `notes`, or it could not be read |

### `retry-predecessor`

```sh
evidence-client retry-predecessor --head <rev> --environment <env> --package <pkg> [--gate L1] \
  [--branch refs/heads/<name>] [--repo .]
```

- **`retry-predecessor`** prints, byte for byte as the Python did, the ID of
  the one unsuperseded whole-tier observation of the cell at `--head` in the
  scope the leg will record under, decided as for `publish-receipt --kind rig`
  from `origin/main` and `--branch` (read under the head's exact tree), or an
  empty line when there is none. A branch leg therefore retries its branch's
  earlier failure, never `main/`'s. It names one only when a rig leg's public submission can carry its
  recorded chain: every observation of the chain has producer metadata the
  inbox admits (a rig or hook observation, never a hosted one) and every
  report and proof file it cites is stored. Otherwise it prints an empty
  line and says why on stderr (`retry-predecessor: naming no predecessor:
  …`), and the leg runs unlinked. A hosted failure is retried by re-running
  its job, which links attempts of one workflow run. Exit 0; 7 with an empty
  line when the authority is not `r2` or storage cannot answer; 2 with
  nothing printed when `--head` does not resolve, and 2 with an empty line
  for an invalid `--branch` or a head that has no scope. `just cross-check` asks
  for no predecessor for a filtered leg, which covers less than the tier.

### `capture begin` and `capture finish`

```sh
evidence-client capture begin --plan plan.json --cell <pkg>/<env>/<gate> [--cell ...] \
  --mode native|archive --checkout <abs dir> --isolation private-snapshot|disposable-checkout|shared \
  --staging <new abs dir> [--retry-of ID ...] [--filter EXPR]
  [--native-environment ENV] [--features ARGS] [--output PATH ...]
evidence-client capture finish --staging <dir> --session <id> --run-root <dir> \
  [--collection FILE] [--command FILE --command-argv JSON ...] --outcome completed|failed|cancelled \
  --rust V [--nextest V] [--tool NAME=VERSION ...] --target TRIPLE --profile P [--rustflags TEXT] \
  [--cargo-config JSON] --linker L [--archive-build-key K --archive-sha256 S --archive-verdict verified|rejected] \
  [--companion <pkg>/<gate>/<name>=pass|fail:REPORT[,REPORT] ...] \
  (--pull-request N | --branch refs/heads/<name>) [--proof-writes legacy|attempt-proof] [--repo .]
```

A shell or hosted runner wraps one run in these two commands; the hook calls
the same library functions. [recording.md](recording.md#capturing-a-run)
explains what each checks and records. Neither reads the evidence authority
or the bucket.

- **`capture begin`** validates the selection against the plan, checks the
  checkout (`HEAD`, tree, index, tracked, untracked, ignored), reads the
  host's OS, WSL2 status, and architecture with Sniff, and creates
  `--staging` owner-only with the session in it. Before you launch the run,
  it prints the preflight on stderr:

  ```text
  capture: cells alpha/ubuntu-latest/L1
  capture: mode native
  capture: reusable
  ```

  or one `capture: smoke: <code>: <detail>` line per reason in place of
  `reusable`. Stdout is one line,
  `{"cells":[…],"mode":"native","reusable":<bool>,"session":"<id>","smoke":[…]}`.
  A smoke session exits 0: the run goes ahead and is recorded as smoke.
  `--filter EXPR` is the filter the run applies to every `--cell` it names,
  so each must be planned with exactly that `test_filter`; cells selected
  differently need separate captures, or the library's per-cell `filters`
  (as the pre-push hook binds them). `--native-environment ENVIRONMENT`
  names where the run executes when it is not the cells' environment, for
  example a macOS host running a Linux cell's changed-document tests:

  ```sh
  evidence-client capture begin --plan plan.json --cell alpha/ubuntu-latest/L1 \
    --native-environment macos-latest --filter "$filter" \
    --mode native --checkout "$PWD" --isolation disposable-checkout --staging "$staging"
  ```

  The session then holds `alpha/macos-latest/L1`. It exits 2 for a cell that
  only its own environment can prove, and when the plan already has that
  package and gate on the named environment; see
  [Running another environment's cell](recording.md#running-another-environments-cell).
- **`capture finish`** needs the `session` ID `begin` printed and refuses a
  session file that changed. `--collection` and the `--command` files are
  read once; every report they cite is copied into staging before it is
  recorded. `--nextest` is required with `--collection`; the three
  `--archive-*` flags are required in archive mode and refused in native
  mode. `--cargo-config` is the effective Cargo configuration list (default
  `[]`); the proof records its SHA-256 identity. `--pull-request` and
  `--branch` choose the scope as for `record-cells`. Diagnostics go to
  stderr (`capture: after: …`, `capture: unproved: …`,
  `capture: not recorded: …` for each cell
  [outside the plan](recording.md#results-outside-the-plan)); stdout is one line,
  `{"after":{…},"bundle":"<id>","outside_plan":[…],"proof_writes":"legacy|attempt-proof","proofs":[…],"reusable":<bool>,"smoke":[…],"test":"passed|failed|incomplete"}`.
  `--proof-writes legacy`, the default, stages exactly what recording the
  same collection without capture stages; `attempt-proof` stages version-2 cell records with the proofs. The
  staging directory is left in place; delete it when you no longer need it.

| Exit | Meaning |
| --- | --- |
| 0 | the session was written, or the run was staged (smoke or not) |
| 2 | invalid flags, a selection the plan does not hold, a changed session, or an observation of a planned cell the session did not bind; nothing new is staged |
| 7 | Git, the host, GitHub, or the disk could not answer |

### `capture observe`

```sh
evidence-client capture observe --plan plan.json --cell <pkg>/<env>/<gate> [--cell ...] \
  --checkout <abs dir> --profile test|dev [--provides NAME ...] [--tool NAME=VERSION ...] [--tools-only]
```

Prints, as one canonical JSON line, what a run of the cells uses on this
host, in the spelling `capture finish` records (see
[recording.md](recording.md#observing-the-execution)). Run it in the
environment the run itself will have, after any provisioning step:

```json
{"cargo_config":[],"linker":"cc","profile":"test","rust":"1.98.1","rustflags":"","target":"x86_64-unknown-linux-gnu","tools":[{"name":"l2-serial","version":"provided"}]}
```

- `--profile` is the profile the run's command builds: `test` for nextest,
  `dev` for `cargo check` and `cargo clippy`.
- `--provides` names a capability the caller's recipe provides
  (`ai-provider-stubs`, `l2-serial`); `--tool` passes a version only the
  caller knows, such as a pinned download's commit. Only the tools the cells
  require are printed; a required tool that is neither provided, given, nor
  found on `PATH` is left out, so the attempt proves no cell that needs it.
- `--tools-only` prints `{"tools":[…]}` alone, for an archive consumer whose
  build settings are its verified manifest's.

| Exit | Meaning |
| --- | --- |
| 0 | printed |
| 2 | invalid flags, a malformed cell, or a plan that does not read |
| 7 | the build settings are withheld (`the build settings are withheld: <reason>` on stderr), or the compiler could not be asked |

### Inbox commands

```sh
evidence-client inbox submit --bundle <id> [--repo .] [--remote origin]
evidence-client inbox inspect [--reference <full-ref>] [--repo .] --output json
evidence-client inbox ingest [--reference <full-ref>] [--expected-main SHA] [--acknowledge] [--repo .] --output json
```

`submit` uses a create-only lease and preserves the bundle for replay; it
reports `submitted` or `stored` (see [inbox.md](inbox.md#submitting-submitted-and-stored)),
and [a failed push and its retry](inbox.md#a-failed-push-and-its-retry)
explains when an explicit retry can push again. It needs the `r2`
authority. `inspect` shows verified entries and reports pending, refused,
and unavailable submissions. With live `r2` authority and a protected writer
credential, `ingest` appends eligible evidence and rereads the receipt it
writes; a selection-only submission is published as a shared selection
without waiting for its source to land (see
[inbox.md](inbox.md#selection-only-submissions)). Automatic lease deletion after acknowledgment is planned.

### `hosted emit` and `hosted ingest`

```sh
evidence-client hosted emit --plan plan.json --cell <pkg>/<env>/<gate> --stage <dir> \
  [--completion FILE] --gate-outcome <outcome> --run-id <id> --attempt <n> --workflow <ref> \
  [--host-os TEXT] [--host-kernel TEXT] --out FILE [--repo .] \
  [--envelope-version 1|2] [--status FILE] [CAPTURE]
evidence-client hosted command-proof --plan plan.json --cell <pkg>/<env>/<lint|check> \
  --status FILE [--completion FILE] --command-argv JSON --run-id <id> --attempt <n> \
  --workflow <ref> --out FILE [--repo .] CAPTURE
# CAPTURE: --capture-staging DIR --capture-session ID [--rust TEXT --target TRIPLE
#   --profile NAME --linker NAME] [--nextest VERSION] [--tool NAME=VERSION]...
#   [--rustflags TEXT] [--cargo-config JSON] [--archive-build-key KEY
#   --archive-sha256 HEX --archive-verdict verified|rejected]
# The bracketed Rust facts travel together; a Bash-only cell gives none of them.
evidence-client hosted ingest [--repository owner/name] (--run-id N [--attempt N] | --recent N) [--expected-main SHA] [--repo .]
evidence-client hosted ingest [--repository owner/name] --run-id N --attempt N --source-receipt-out FILE [--expected-main SHA] [--repo .]
evidence-client hosted source-receipt [--repository owner/name] --source-run-id N --source-attempt N \
  --ingestion-run-id N --ingestion-attempt N --ingestion-event workflow_run|workflow_dispatch \
  --ingest-outcome OUTCOME --certify-outcome OUTCOME [--receipt FILE] --out FILE
# OUTCOME: success, failure, cancelled, skipped, or unknown
```

- **`hosted emit`** writes the cell's envelope to `--out` (atomically) and
  prints `hosted emit: recorded <outcome> observation <id12> for <cell>`.
  It reads no credential and no authority. A refusal is exit 1: `--out` is
  removed, `hosted emit: no observation for <cell>: <reason>` goes to stderr
  and, under GitHub Actions, a `::warning title=no observation recorded::`
  line to stdout.
  `--envelope-version` defaults to 1, the bytes the Python emitter wrote.
  A capture (the `CAPTURE` flags, from `capture begin`) is accepted only
  with version 2, which finishes it into the envelope's attempt proof; a
  proof that cannot be finished leaves a version 2 envelope without one and
  a `::warning title=no attempt proof recorded::` line. `--status` is the
  producer status a proof cites for companion suites.
- **`hosted command-proof`** writes a lint or check cell's attempt proof,
  uploaded as `attempt-proof-{package}-{gate}-{environment}`. It needs a
  capture; a refusal is exit 1 and removes `--out`. See
  [hosted.md](hosted.md#a-lint-or-check-cells-proof-hosted-command-proof).
- **`hosted ingest`** validates a run's artifacts against GitHub and writes
  a pull-request run's under `prs/<n>/`, and a `push`, `schedule`, or
  `workflow_dispatch` run of `main` under `main/` when `--repo`'s objects
  verify the run's head as `main`'s history (the checkout needs `main`'s
  full history). A fork's run, or a push to another branch, is refused.
  `--recent N` recovers both kinds. `--repository` (default
  `GITHUB_REPOSITORY`) must be this repository (exit 2 otherwise). Its
  summary document, checks, and exit codes 0/1/3/5/7 are in `hosted.md`.
  `--source-receipt-out FILE` (exact attempt only: it needs `--run-id` and
  `--attempt` and conflicts with `--recent`) also stores the attempt's run
  records under `rb/runs/` and writes their receipt to `FILE`, even when
  ingestion is refused or cannot start; a bucket write that fails is exit 7.
  See [hosted.md](hosted.md#storing-the-attempts-run-records).
  When a `main` push run uploaded its pristine selection
  (`ci-pristine-selection-<attempt>`), `hosted ingest` verifies it against
  the run and publishes it as a shared selection; the summary's per-run
  `selection` member reports `published`, `already_published`, or
  `conflicted`. A pull-request run's upload is refused
  ([plan transport](plan-transport.md)).
- **`hosted source-receipt`** writes `source.json` for the ingestion
  workflow from GitHub's facts of the exact source attempt and its
  admission, citing `--receipt` when given. It reads no credential but
  GitHub's token and never the bucket. Exit 2 for an invalid argument or
  receipt, 5 when GitHub cannot be read, 1 for a run of another repository
  or a fork; on any failure nothing is written and a stale `--out` is
  removed. See [hosted.md](hosted.md#the-ingestion-source-receipt-hosted-source-receipt).

### `promote`

```sh
evidence-client promote --head <sha> --plan plan.json [--cell package/environment/gate ...] [--repo .]
```

Promotes the evidence of every pull request merged since the last
completed promotion boundary into `main/` at the admitted head, for every
plan cell or only the `--cell`s named, and prints the `promotion_boundary`
it wrote (see `promotion.md`). An empty boundary (a direct push) is still
exit 0. It needs the writer credential: `EVIDENCE_R2_READ_*` is refused
with exit 2 before anything is read. It reads merged pull requests from
GitHub at `GITHUB_API_URL` with `GITHUB_TOKEN` or `GH_TOKEN`.

| Exit | Meaning |
| --- | --- |
| 0 | the boundary was written (or already existed) |
| 2 | a head that is not a full commit ID, an invalid plan, a malformed or unplanned `--cell`, or a read-only credential |
| 7 | GitHub or storage could not answer, or the authority is not `r2`; no boundary was written |

### `import-notes` and `export-notes`

For a protected cutover, `import-notes --inventory <journal.json>` requires
the dry-run journal from the same plan and note refs. It checks the planned
proof and writes before the bucket is changed. While main is paused,
`verify --migration-comparison` compares the durable imported records at
that exact head without applying inbox data or enabling normal reuse. See
[the cutover workflow](cutover.md#rehearse-and-run-the-switch).

These two commands move evidence between Git notes and the bucket; the
procedure, the journal, and every disposition are in `cutover.md`.

```sh
evidence-client import-notes --plan plan.json [--repo .] [--evidence-dir DIR] [--dry-run] --output json
evidence-client export-notes --repo <target> --output json
```

`import-notes` reads the note refs of `--repo`, decides every note on
`main`'s history, and writes the import, saving the journal
`rb/control/migration.json` after every write. `--plan` is the resolved
plan pinned at `main`'s tip; its `head` must be a full lowercase commit ID.
`--evidence-dir` (absolute; default `BISCUIT_CI_EVIDENCE_DIR`, else
`~/.rusty-biscuit/ci-evidence`) holds the pending bundles it reports and
the `migration/` directory it stages into. With `--dry-run` it reads the
journal if storage is configured, writes nothing, and creates no
directory. Without it the writer credential is required, and the
authority must not be `r2`. Report bytes are read from the host's report
directory, and from GitHub artifacts when `GITHUB_TOKEN` or `GH_TOKEN` is
set.

```json
{"kind":"migration_import","dry_run":false,"completed":3,"state":"reconciled",
 "dispositions":{"imported":4,"duplicate":1,"rejected":2,"unavailable":0,"superseded-not-imported":5},
 "journal":{"kind":"migration_journal","schema_version":1,"...":"..."}}
```

`completed` counts the writes this run finished; `journal` is the whole
journal as stored (or, for a dry run, as it would be stored).

| Exit | Meaning |
| --- | --- |
| 0 | the journal is planned (dry run) or saved; `state` says whether every write is complete |
| 2 | an invalid plan or a plan without `head`, a repository that cannot be opened, a relative `--evidence-dir`, no store configured, or a read-only credential |
| 7 | storage or Git could not answer, another import holds the journal, or the authority is `r2`; the journal keeps every acknowledgment reached |

`export-notes` writes every `main/` observation the journal does not name
to `refs/notes/ci-local/<environment>` of `--repo` and prints one entry
per note:

```json
{"kind":"migration_export","notes":[
 {"ref":"refs/notes/ci-local/macos-latest","commit":"<commit>","observations":["<id>"],"action":"written"},
 {"ref":"refs/notes/ci-local/ubuntu-latest","commit":"<commit>","observations":["<id>"],"action":"skipped","reason":"<commit> is not a commit of the target repository"}]}
```

| Exit | Meaning |
| --- | --- |
| 0 | every note was `written` or `unchanged` |
| 1 | at least one note was `skipped`; the others were still written |
| 2 | `--repo` is missing or not a Git repository, or no store is configured |
| 7 | storage could not answer, no migration journal exists, or the target could not be written |

### Anchors and reuse

These four commands port `reuse_validation.py`; see `anchors.md`. Their
stdout is what the Python printed, so they take no `--output`; an error
goes to stderr only.

```sh
evidence-client anchors read [--plan plan.json] [--event push] [--repo .] > anchors.json
evidence-client anchors certify --run-id ID --attempt N --out certifications [--repo .]
evidence-client anchors certify --plan plan.json --gate-result success --out certifications [--repo .]
evidence-client anchors historical [--repo .]
evidence-client reuse check --wait-minutes 90 [--repo .]
evidence-client reuse record [--repo .]
```

- **`anchors read`** resolves the anchor of every environment in
  `<repo>/.github/ci/environments.json` that `--event` (default `push`)
  plans cells for, at the plan's `head` (with `--plan`) or the checkout's
  `HEAD`. Stdout is one line of compact JSON, the planner's `--anchors`
  input; a one-line-per-environment summary goes to stderr and, when
  `GITHUB_STEP_SUMMARY` is set, under `## Coverage anchors`. A missing,
  invalid, or unreadable anchor is a full-recovery entry, never an error.
  Unless the authority is `r2` it exits 7 with nothing on stdout, so the
  caller keeps its notes path.
- **`anchors certify`** with `--run-id` and `--attempt` validates that
  exact completed attempt as a scoped `main` request (its admission, plan,
  and `main` ancestry, read from GitHub; a cancelled attempt is refused) and
  then evaluates each environment on its own: every required cell must be
  covered by a verified inherited contract, a proven execution or durable
  reuse, or an accepted gap. It writes `outcome.json` (one outcome per
  environment) and each built certification under `--out`, advances each
  certified environment's anchor independently, and appends
  `scoped_request=true|false` to `GITHUB_OUTPUT` when that is set.
  `outcome.json` (`anchor_certification_outcome` version 1) gives each
  environment's `outcome` (`created`, `advanced`, `unchanged`, `refused`,
  `blocked`, or `error`), its `reasons`, and its covered and blocked cells;
  [certify each environment](../../docs/cicd/evidence-ingestion.md#certify-each-environment)
  explains each. Stdout is one new line, for example `run 900 attempt 2:
  validated scoped request: ubuntu-latest unchanged, wsl2-ubuntu blocked`,
  and stderr and the step summary (`## Coverage anchors certified`) list
  each environment with its reasons. The
  legacy `--plan` form (both `--plan` and `--gate-result` required) takes run
  facts from the Actions environment; the two forms cannot be combined.
- **`anchors historical`** reports audit-only historical schedule context.
  It never advances an anchor or grants covered cells.
- **`reuse check`** reads `GITHUB_EVENT_PATH`, `GITHUB_SHA`,
  `GITHUB_EVENT_NAME`, `GITHUB_REF`, `GITHUB_REPOSITORY`, and
  `GITHUB_OUTPUT`, and appends `reuse=true|false` and `run_id=<id or
  empty>` to `GITHUB_OUTPUT`, and `## PR validation reuse` with the reason
  (and, on reuse, the original run's link and tree) to
  `GITHUB_STEP_SUMMARY` when it is set. Any GitHub or Git failure is the
  decision `reuse=false`, not an error. It reads no evidence authority.
- **`reuse record`** reads `GITHUB_EVENT_PATH` and `GITHUB_OUTPUT`, writes
  `ci-validation.txt` (the receipt name and a newline) in the current
  directory, and appends `receipt=ci-validation-v1-<tree>-<base>-<head>`.

| Exit | `anchors read` | `anchors certify` | `reuse check` | `reuse record` |
| --- | --- | --- | --- | --- |
| 0 | printed | every environment evaluated (advanced, blocked, or refused) | decided, reuse or not | recorded |
| 1 | | the attempt is not a validated scoped request; no anchor written | | the checkout is not the pull request head; nothing written |
| 2 | an unknown `--event`, an unreadable or invalid table or plan | as `anchors read`, a missing variable, a read-only credential, `GITHUB_REPOSITORY` not this repository (`--run-id`), or a `GITHUB_EVENT_NAME` other than `push`, `schedule`, or `workflow_dispatch` (`--plan`) | a missing variable, an unreadable event payload, or a negative wait | a missing variable, or an event with no `pull_request.base.sha`/`head.sha` |
| 7 | storage could not answer, or the authority is not `r2` | GitHub, Git, or storage could not answer, an environment's anchor write failed (after every environment was attempted), or the authority is not `r2` | `GITHUB_OUTPUT` could not be written | Git could not answer, or a file could not be written |

### Retention

```sh
evidence-client retention certify --pull-request <N> [--repo .]
evidence-client retention sweep [--repo .]
```

Runs one closed pull request's cleanup or a full sweep (see
`retention.md`) and prints a `retention_run` summary:

```json
{"cancelled":[],"certificate":"rb/maintenance/certificates/<sha256>.json","complete":true,
 "counts":{"compacted":2,"consulted":40,"deleted":0,"preserved":31,"sealed":0},
 "kind":"retention_run","plans":{"covered":false},
 "request":{"kind":"pull_request_closed","merged":true,"number":152},
 "rounds":1,"schema_version":2,"sweep":null,"time":1800000000}
```

`certificate` is the stored certificate's key; `cancelled` says why nothing
was deleted. `plans` is the certificate's plan coverage: `{"covered":false}`
for a pull-request cleanup, and for a sweep `covered: true` with the
`withheld` reasons and the `lookups`, `bytes`, and `conflicts` counts
described in [retention.md](retention.md#the-certificate-and-its-documents).
The maintenance workflow keeps the sweep's output as its
`retention-sweep-<attempt>` artifact. Both commands need the writer credential and exit 0 whenever a
certificate was stored, 2 for invalid input or a read-only credential, and 7
when GitHub or storage could not answer or the authority is not `r2`.

### `release reconcile` and `release distribution-proof`

Their documents and exit codes are in `release.md`. Like the other release
commands they follow the release path, not the evidence authority:
`reconcile` takes `release authorize`'s `--request`/`--plan` and exits 1
when a batch or candidate needs publication or an operator;
`distribution-proof --tag <tag>` is read-only and exits 0 only for a proven
tag.

### `failure-report preview`

```sh
evidence-client failure-report preview --out DIR [--head SHA] [--environment ENV] [--repo PATH]
```

Evaluates the failure report of one `main` commit and writes, under `DIR`,
`spec.md`, `comment.md`, and `summary.md` for each environment (in a
directory named after it) plus one `summary.md` for the whole run. It writes
nothing to the bucket, Git, or GitHub. `--head` defaults to a fresh pin of
`refs/remotes/origin/main` (else `refs/heads/main`), `--environment`
(`windows-latest`, `wsl2-ubuntu`, `windows`, or `wsl2`) to both, and `--repo`
to the repository containing the current directory. How findings, statuses,
and verdicts are decided is in [failure-reports.md](failure-reports.md).

`--output json` prints one document:

```json
{"complete":true,"environments":[{"accepted_gaps":0,"active":1,"environment":"wsl2-ubuntu",
  "inactive":1,"plan_digests":["<sha256>"],"proven_cells":1,"required_cells":2,
  "unverified_work":0,"verdict":"active"}],
 "events":[],"files":["wsl2-ubuntu/spec.md","wsl2-ubuntu/comment.md","wsl2-ubuntu/summary.md","summary.md"],
 "head":"<sha>","kind":"failure-report-preview","out":"DIR","pinned_from":null,
 "reads":{"bytes":48213,"gets":31,"heads":6,"list_pages":9},"rounds":1}
```

`pinned_from` names the ref a pinned head was read from, or is `null` for
`--head`. `complete` is `false` when the evidence could not be read
completely; `events` then says why. `reads` counts what the evaluation asked
of the evidence bucket: object reads (`gets`), version checks (`heads`),
listing pages, and the bytes of the objects returned. Each is one logical
request; transport retries are not counted again. The evaluation reads the
bucket through a store that refuses every write, so a report cannot change
the bucket. The prose output ends with the same counts in one sentence.

| Exit | Meaning |
| --- | --- |
| 0 | the files were written, whatever the verdicts and even when incomplete |
| 2 | an invalid `--head` or `--environment`, no store configured, a repository that cannot be found or opened, a head that is not in it, or no `main` ref to pin; nothing is written |
| 7 | the authority is not `r2` (checked before anything else is read), storage or Git could not answer, or a file could not be written |

### `failure-report evaluate`, `check-publication`, and `publish`

```sh
evidence-client failure-report evaluate --event-file FILE --repo PATH --out DIR
evidence-client failure-report check-publication --proposal FILE
evidence-client failure-report publish --proposal FILE
```

The three steps of the reporter workflow
(`.github/workflows/os-failure-reports.yml`); they read the run's identity,
event, and credentials from the environment GitHub Actions sets. What they
check and write, and every variable they read, is in
[failure-reports.md](failure-reports.md#delivery).

`evaluate` validates the event in `FILE` (a completed `Evidence ingestion`
run of this repository, or a dispatch on `main` with valid inputs), then
writes `preview`'s files to `DIR`, and `proposal.json` with
`proposal.sha256` when the run may publish. Its `--output json` document
has `kind` `failure-report-evaluation` and `preview`'s fields plus `event`,
`mode`, `proposal` (the file name or `null`), `proposal_sha256`, and
`withheld` (why a publishing run wrote no proposal, or `null`). Its
`summary.md` ends with the `reads` sentence, so the workflow run's summary
shows what each evaluation read.

`check-publication` and `publish` take the `proposal.json` that this run's
`evaluate` wrote; `proposal.sha256` must be beside it. A refusal prints
`{"kind":"failure-report-publication","may_publish":false,"disabled":…,"reasons":[…]}`.
`publish` prints one outcome per environment:

```json
{"kind":"failure-report-publication","operation":"publish","evaluated_head":"<sha>",
 "preview_artifact":{"run_id":900,"artifact_id":901,"expires":"2026-12-23 10:00 UTC"},
 "preview_artifact_problem":null,
 "outcomes":[{"environment":"windows-latest","result":"delivered","stage":"complete",
   "branch":"ci/os-failures/windows/2026-11-23","pull_request":12,"comment":34,"handoff":null,
   "suppressed_by":null,"failed_step":null,"reason":null,"writes":7,"rounds":1}]}
```

`result` is `delivered`, `unchanged`, `summary-only`, or `stopped`.

| Exit | Meaning |
| --- | --- |
| 0 | `evaluate`: the files were written. `check-publication`: publication may proceed. `publish`: no environment stopped |
| 1 | `check-publication` or `publish`: publication refused (the reasons are printed, nothing is written); `publish`: an environment stopped, its pending step kept |
| 2 | an invalid or untrusted event, an unreadable or invalid proposal, or a missing variable (named); nothing is written |
| 3 | `check-publication` or `publish`: `OS_FAILURE_REPORTS_ENABLED` is not `true` (never for a resume, which is refused with 1) |
| 7 | the authority is not `r2`, or storage, Git, or GitHub could not answer |

### Operator

The provisioning, usage, and inventory commands are described task by task
in [operations.md](operations.md). What they share with the rest of this
page:

- **Credentials.** `provision` and `usage` read `CLOUDFLARE_ACCOUNT_ID` and
  `CLOUDFLARE_API_TOKEN` from the environment, never from arguments; either
  missing is exit 2 with empty stdout and nothing sent. `inventory` uses the
  object credentials of the [configuration](#what-every-command-shares).
  No output, error, or journal line carries a secret or the account ID.
- **Flags.** `provision inspect|apply [--host NAME]... [--secrets-dir DIR]`;
  `provision apply`, `usage`, and `inventory` also take `--journal PATH`
  (default `~/.rusty-biscuit/evidence-client/operations/journal.jsonl`).
- **Documents.** `operator_provision`, `operator_usage`, and
  `operator_inventory`, each one value on stdout for a data target. A usage
  result that is `alert` or `unavailable` still prints its document.
- **`CLOUDFLARE_API_BASE_URL`** overrides the API base: any `https://` URL,
  or `http://` to a loopback address (tests).

### `operator retire-worker-store`

- `inventory --expected-main SHA --output json` produces the redacted v1
  inventory for the protected workflow.
- `verify --expected-main SHA --inventory FILE --output json` rereads the
  exact targets against that inventory.
- `apply --expected-main SHA --inventory FILE --journal FILE --output json`
  checks the identities again, deletes the eligible resources, and reports
  the surviving resources. It appends a journal entry before each deletion.

The commands read the short-lived `CLOUDFLARE_RETIREMENT_API_TOKEN` and
`CLOUDFLARE_ACCOUNT_ID`. Use the
[protected retirement workflow](retirement.md) for inventory and apply so
the run can prove their source commit, prerequisites, and receipt chain.
