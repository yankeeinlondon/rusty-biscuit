---
spec: "2026-12-05-built-in-schema-registration/spec.md"
created: "2026-12-11T12:12:16-08:00"
written-by: "claude/opus"
---

# Summary: built-in schema registration

## What was built

Darkmatter's built-in globals (`fm`, `ctx`, `current`, `env`, `err`, `timing`)
now come from six `kind: namespace-schema` files under
`darkmatter/registration/`. Darkmatter's shipped libraries, catalogs, and
document definitions moved there too. `darkmatter/schemas/` now holds only the
repository-local event-template trigger, and that trigger imports its payload
from the embedded `@darkmatter:user-event-template` library. An installed `md` or
DMLS works the same way inside or outside a checkout. In a matching checkout,
hover and go-to-definition lead to the moved files.

Lifecycle errors are now typed. `err` and `err.cause` each have a typed common
envelope. Each one's `detail` is a closed contract selected by its exact code
from that code's event template. Integer facts such as `shell/failed`'s
`exit_code` are integers, and finite facts are enums. Claudine's
`composition.cancelled` has its own contract. `md schema validate`, DMLS
completion, hover, and diagnostics, and composition preflight (in both `md
compose` and Claudine preparation, including nested sequences and groups) now
reach the same verdict on the same handler. DMLS also warns when a handler
compares an error field with a value that field can never have.

**Packages changed:** `simplified-schema` (namespace preparation, checking of
unused local types), `darkmatter`, `darkmatter-cli`, `darkmatter-lsp` (DMLS),
`claudine`, and `claudine-cli`. The `content-policy` tests and `.github/ci/permission-inputs.json`
were updated for the move.

## Departures from the spec

All of these are recorded in the implementation log's `decisions-for-review`
and in its per-phase "Departures and notes". The reviewers accepted each one.

- **Text fields in authored error records are converted.** The spec asks for
  strict validation with "no automatic value conversion". Darkmatter's
  `darkmatter` frontmatter reader turns `title: 3` into `"3"` before a record is
  judged, so five cells of the test matrix are accepted. The implementer kept
  the general conversion rule. Captured facts and every `detail` stay strict:
  `exit_code: "1"` is refused. A test pins this behavior.
- **External hosts lost editor types for the shared `dm.list.*` fields.** The
  spec makes every external host's fields names-only, so DMLS (`darkmatter-lsp`)
  now shows "type is unknown" where it used to show types.
- **DMLS no longer merges legacy sequence-state codes into a built-in host's
  error table.** Claudine never raises them, and merging them replaced real
  contracts such as `sequence/not-allowed`. External hosts are unchanged.
- **Additions the spec did not name:** a new `unknown_event_value` reason for
  `expression/unknown`; hover shows the declaring file everywhere, not only
  outside a checkout; `fm.<key>` go-to-definition prefers the document's own
  key.
- **Plan-level departures:** three integer facts (`arm`, `authored_column`,
  `collides_with`) were added beyond the plan's "exactly these names" list. The
  caller skills write out the guarded handler example instead of transcluding
  it.

## The review/fix cycle

| Review | Reviewer | Findings | What the repair did |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 3 high: built-in namespace registration and the move not done; error records accepted mismatched segments, extra detail, and fractional integers; runtime preflight checked handlers without the event types DMLS uses | The review ran on 2026-12-05, before any implementation existed, so the plan was written to close it. By the repair (2026-12-11, 3 h 36 min), 21 of its 53 instances were already fixed by Phases 1–6. Sweeps for each defect class then found and fixed 27 more, including 5 found during the repair. The other 5 were clean |
| 2 | codex/gpt-6.1-sol | none | Production ready; all 53 instances verified fixed |

Reaching production ready took two reviews. The author made no rulings during
the cycle. The spec's two rulings were made before implementation began.

## Lessons learned

1. **A defect fixed at one site stayed broken at its siblings.** This was
   the most expensive cause: 27 repairs in one long session. The implementation
   fixed exactly what the plan named. The repair's class sweeps found the same
   defect elsewhere:
   - 24 direct and 25 nested integer facts were still declared `number`, because
     the plan gave a fixed list of names.
   - Finite domains were left as strings.
   - DMLS still completed inactive, planned codes.
   - Runtime call checks covered only root handlers. Referenced and inline
     sequences and groups, called Markdown sequences, and `shell:` and
     `on_error` text in DMLS were not checked.
   - `simplified-schema` whole-file validation skipped unused namespace types.

   What finally worked was a guard test for each class. For example,
   `darkmatter`'s `every_declared_fact_has_a_precise_type` walks every active
   contract, and the Claudine container tests cover every placement.
   **Prevention:** when a requirement covers a class, the plan (`prompts/plan.md`)
   should state the rule and the test or scan that enforces it everywhere,
   and should not enumerate instances. For a check that "runtime and editor
   agree", the plan should list every entry point that parses a lifecycle
   stack. That list also belongs in the `darkmatter` repo skill's
   `lifecycle.md`.

2. **The first review ran before the implementation existed.** Review 1 could
   only restate the spec as findings. Its instance tables then fed the plan,
   and the repair spent time showing that 21 rows were "already fixed".
   **Prevention:** the review prompts (`prompts/review.md`,
   `prompts/_reviews/feature-review.md`) should refuse to run when the spec
   says `implemented: false` and no implementation log exists. A spec review
   belongs to `review-spec-inline.md`.

3. **A guard test passed without checking anything.** The `content-policy`
   baseline test never turned on file watching, so it compared an empty list.
   It would have passed whatever the source layout was. **Prevention:** add a
   rule to the `rust-testing` skill and `prompts/_testing-anti-patterns.md`.
   A test that scans or watches must assert that it saw a non-empty set before
   it judges that set.

4. **Builds running side by side replaced binaries under a running suite.**
   This happened twice. In Phase 6, `just _repo_md` rebuilt `target/debug/md`
   during a full run and caused 13 false failures. In review 2, Claudine's
   `just lint` ran its `lint-transport` step, which rebuilds `claudine-cli`
   without `test-fixtures`, and caused 6 false failures. Rerunning one job at a
   time passed both times. **Prevention:** make `lint-transport` in
   `claudine/justfile` build into its own target directory, and add the hazard
   to the `rust-testing` skill's `verification-scope.md`. That page already
   warns about concurrent suites, but not about replaced binaries.

5. **The Windows and WSL2 slow-test counts are unusable.** The two legs ran at
   the same time on one machine and reported 612 and 846 slow tests. The `os`
   skill already says not to do this (`build-hosts.md`). **Prevention:**
   `just cross-check` should run those two legs one after the other when
   `BUILD_WIN` and `BUILD_WSL` resolve to the same host.

## Follow-up work

The reviews accepted nothing as out of scope and left no findings open. These
items are optional and worth scheduling:

- **Permission report for the move.** The base revision's checker reads the old
  config schema path, so it reports this pull request's permission comparison
  as unknown. The spec requires that report to stay visible. When the pull
  request opens, check that the report shows the comparison as unknown and
  does not show a false change.
- **Types for external hosts' `dm.list.*` fields.** Give these shared list
  errors a declaration in `darkmatter`'s `EventTypeCatalog::external` to restore
  their editor types for hosts other than `md` and Claudine.
- **`just test-slice` does not work in `simplified-schema/`.** Agents fell back
  to ad hoc `cargo nextest run`. Add the recipe there.
- **Unmeasured Windows and WSL2 slow tests.** Only the 50 slowest
  `claudine-cli` tests were timed alone on each rig. Time the full set once,
  with the legs run one after the other, to confirm that none is really slow.
