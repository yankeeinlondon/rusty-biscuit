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
| `plan_schema_version` | the carried plan's version, which must equal the plan's own `schema_version`; `8` and `9` are current, and `7` is read for historical replay |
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
| `PlanNeed::Dispatch` | version 8 and 9 plans | version 7 |
| `PlanNeed::Reporting` | version 9 plans | versions 7 and 8, whose reporting facts are unknown |

For example, a reporting reader handed a version 8 receipt misses with:

```text
scope-schema: scope receipt carries a version 8 plan, this tool reads 9 for its reporting facts
```

`scope-verify` asks for `Dispatch`, so the workflow replays version 8 and 9
receipts. An older plan on the scope ref leaves both output files unwritten
and the planner recalculates scope from the exact tree. The library can still
read version 7 receipts for historical replay.
