# Scope receipts

A scope receipt lets CI skip planning. When the pre-push hook plans a push,
it records what the planner selected for that exact commit; CI's scope job
then takes that plan instead of computing it again, but only when the
receipt matches the event's base, head, and head tree exactly. Any doubt is
a miss, and CI plans for itself.

Scope is not evidence of a test result, so it never moves to the evidence
bucket: a receipt is a Git note on `refs/notes/ci-local/scope`, attached to
the head commit, on every host. `evidence_client::scope` reads and checks
receipts; it never writes a note (the hook's Git transport publishes it).

```mermaid
flowchart LR
    plan[Hook plans base..head] --> record[scope-record prints the receipt]
    record --> note[ci-push adds it as a note on head]
    note --> push[push]
    push --> verify{CI: scope-verify}
    verify -->|hit| use[use the carried plan]
    verify -->|miss, exit 3| replan[CI plans itself]
```

## What a receipt holds

A receipt is one canonical JSON object (sorted keys, ASCII escapes, no
spaces), version 1:

| Member | Meaning |
| --- | --- |
| `schema_version` | `1` |
| `base`, `head`, `tree` | the exact comparison base, head, and head tree, as full commit and tree IDs |
| `plan_schema_version` | the carried plan's version, which must equal the plan's own `schema_version`; `10` and `11` are current, and `7`, `8`, and `9` are historical (stored plans that still carry the retired `archive_guard` member, which is required there and never interpreted) |
| `plan` | the resolved plan, exactly as written to `--plan-out` |
| `scope` | the plan's legacy scope projection; it must carry every projection member and name the plan's packages |

Recording the same inputs twice gives the same bytes.

## Recording

```rust
let git = evidence_client::git_inputs::GixObjects::open(repo)?;
let receipt = evidence_client::scope::record_scope(&git, &git, &plan, "plan.json", &scope, "scope.json", base, head).await?;
println!("{receipt}");
```

`base` and `head` are full commit IDs or reference names. As with `git
rev-parse --verify`, a well-formed full ID is taken as given; abbreviated
IDs and `~`/`^` suffixes are not resolved. An unresolvable revision, a head
that is not a commit, a document that is not a JSON object, or a receipt
that does not validate is `InvalidInput`, and nothing is produced. The
command is `evidence-client scope-record` (see `cli.md`).

## Verifying

`verify_scope(git, revisions, base, head, event)` returns `Hit(receipt)` or
`Miss(reason)`. It reads only the note on `head` itself (an older commit's
note never stands in) and checks, in this order:

| Check | Miss reason begins with |
| --- | --- |
| base and head resolve, head is a commit | `scope-missing` |
| a note exists on head | `scope-missing` |
| the note is a JSON object | `scope-malformed` |
| `schema_version` is 1 | `scope-schema` |
| `head`, `tree`, `base` equal the event's | `scope-head-mismatch`, `scope-tree-mismatch`, `scope-base-mismatch` |
| with `event`, the plan was planned for that event | `scope-event-mismatch` |
| the receipt is structurally valid | `scope-malformed` or `scope-schema` |

For example, a receipt recorded for a pull request and read for a push
misses with:

```text
scope-event-mismatch: the scope note on 62593f608 was planned for event 'pull_request', this run is 'push'
```

Every failure, a Git error included, is a miss, never an error. The reasons
are byte-identical to `local_evidence.py`'s, and a version that Python
compares equal to `1` (`1.0`, `true`) counts as `1`.

On a hit, `receipt.plan_text()` and `receipt.scope_text()` are the canonical
plan and scope projection that `scope-verify` writes to `--plan-out` and
`--scope-out`.

## Where it differs from `local_evidence.py`

- **The scope projection is the recorded one.** The Python re-derives
  `--scope-out` from the carried plan with the planner's projection code.
  That code belongs to the planner and is not duplicated here; the receipt's
  projection was written by the same planner run as its plan, at the tree the
  receipt is bound to, so the two agree for every receipt the hook records.
- **The carried plan is checked by the evidence client's plan reader.** Its
  version, field set, and base and head are checked exactly as the Python
  does; the rest is checked by the plan reading qualification uses, so a plan
  the planner's full validator would refuse for another field can read as
  valid, and a refusal's text after `the carried plan is invalid:` differs.
- **Strict JSON.** A note or projection with a duplicate key or a
  non-finite number is malformed here; Python's `json.loads` accepted it.

`current_scope(verification, need)` decides whether a hit can be replayed
for what the caller needs:

| Need | Replays | Recalculates (a `scope-schema` miss) |
| --- | --- | --- |
| `PlanNeed::Dispatch` | version 10 and 11 plans | historical versions 7, 8, and 9 |
| `PlanNeed::Reporting` | version 11 plans | version 10, whose reporting facts are unknown, and historical versions 7, 8, and 9 |

For example, a dispatch reader handed a receipt carrying a historical
version 9 plan misses with:

```text
scope-schema: scope receipt carries a version 9 plan, this tool reads 10 and 11
```

`scope-verify` asks for `Dispatch`, so the workflow replays version 10 and 11
receipts. A historical plan on the scope ref leaves both output files
unwritten and the planner recalculates scope once from the exact tree; the
old receipt is never rewritten in place. The library can still read version
7, 8, and 9 receipts for historical replay, so a receipt carrying one of them
is checked structurally first: a historical plan that is also malformed misses
as `scope-malformed`, not `scope-schema`. A receipt whose
`plan_schema_version` is unreadable, or names no generation from 7 to 11,
misses as `scope-schema`.
