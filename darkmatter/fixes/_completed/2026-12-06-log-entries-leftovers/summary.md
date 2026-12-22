---
spec: "2026-12-06-log-entries-leftovers/spec.md"
created: "2026-12-10T11:45:09-08:00"
written-by: "claude/opus"
---

# Summary: Log entries leftovers

## What was built

This fix makes no change visible to users. It closes the native Windows
evidence gap left by `2026-11-30-log-entries`, which had carried
`os-failing: windows` since a Claudine CLI test took 7.2 s. That case now
passes on Windows in 2.4 s, and all five required Windows L1 suites pass on
one source tree. Several slow test groups now do less repeated setup. The
public command contracts that `2026-12-05-event-templates-own-their-messages`
had to preserve now have named L1 tests: exit codes, output streams, warning
severity, lifecycle `err.code`/`err.at` identity, and proof that refused ping
and provider calls never dispatch. The Biscuit Terminal component index now
explains the layout and style contract without sending readers to a feature
matrix.

No production code changed. Packages touched:

- **darkmatter-lsp** (tests only): `claudine_schema_discovery` builds the
  Claudine bundle once per content key, under a file lock with a rename
  into place, and copies it into each test's private repository.
- **darkmatter-cli** (tests only): `compose_after_initialize` and
  `supplied_section_recovery` are split into smaller tests. New or
  strengthened contract tests in `user_event_occurrences`,
  `user_event_timestamps`, `compose_missing_target_recovery`,
  `schema_validate`, and `ordinary_warning_events`.
- **darkmatter** (tests only): `markdown::compose::tests::icmp::an_empty_grant_sends_no_ping`.
- **claudine-cli** (tests only): two `dry_run_body_mode` cases split.
  `restored_events::selection_conflict_uses_the_active_entry` gains a
  positive launch control.
- **biscuit-terminal** (docs only): `docs/components/index.md` introduction.

## Departures from the spec

None from the spec. The implementation departed from the plan in five
places, which the implementation log's `decisions-for-review` records and
review 1 accepted:

- The claudine-cli test `initialize_state_matrix.rs` kept the names the
  event-templates fix gave it. The plan proposed new names, but the split
  it asked for already existed.
- The plan left open whether splitting the two `dry_run_body_mode` tests
  counted as a third attempt on Claudine's exhausted process-startup cause.
  It was counted as a new cause: the split removes duplicated work inside
  each test.
- The recovered missing-hyperlink test asserts `[x](gone.md)`, not
  `./gone.md`. Darkmatter composition already drops the `./` prefix.
- The provider-conflict test runs one extra process as a positive launch
  control.
- The 70 Windows cases from 5 to 10 s were timed alone in three serial
  `--test-threads 1` batches rather than 70 separate `cross-check` runs.

## The review/fix cycle

| Review | Reviewer | Findings (high / medium / low) | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 0 / 0 / 0 | None needed |

The first review found the fix production ready. The author made no rulings
(`needs-rulings: false`, `open-rulings: []`). The reviewer reran 433 focused
Linux tests and the documentation rendering. It reused the
implementation's full-suite evidence because the source matched.

## Lessons learned

The review had no findings. The lessons below come from friction recorded
in the plan and implementation log, most expensive first.

1. **The plan went stale before it ran.** The plan was written while
   `2026-12-05-event-templates-own-their-messages` was still in progress.
   That fix then restructured three of the same test modules and spent
   attempts this plan had counted as available. A refresh on 2026-12-08
   patched part of the plan. It left two questions "for the author": whether
   to rename `initialize_state_matrix`, and how to count attempts for
   `dry_run_body_mode`. Neither question needed a ruling, and the
   implementer settled both. **Prevention:** a plan whose spec has an
   unfinished `depends-on` should name the files it shares with the
   dependency and require a refresh against the dependency's final log
   before Phase 1. The plan-writing prompt under `prompts/` should require
   that a refresh rewrite the affected rules, not add caveats beside them.
   It should send only real product choices to the author.
2. **Overlapping OS legs made the Phase 1 timings useless.** Phase 1 ran its
   Windows, WSL2, and macOS cross-checks at the same time, as the phase
   instructions asked. Windows and WSL2 share a rig. The
   `.claude/skills/os/build-hosts.md` page already records that overlapping
   them slows both legs severalfold, so the slow-test lists were discarded.
   Phase 3 reran Windows alone. **Prevention:** the shared
   implementation prompt's cross-OS step should require that Windows and
   WSL2 legs run one after the other, at least when the timings will be
   used. The `os` skill's warning belongs where that step is written.
3. **Windows load evidence was incomplete.** The CPU sampler failed during
   the darkmatter and darkmatter-lsp legs. The implementer therefore treated
   every package-run figure as loaded and timed all 70 cases alone. It
   reached the right answer, but the loaded-host rule could only be inferred
   for those legs. **Prevention:** a dependable load sampler for
   `just cross-check --os windows` that records its readings with the run.
   This belongs to the `os` skill and the cross-check recipe.
4. **The plan made claims that it had not checked against the code.** The
   plan said the recovered link keeps `./gone.md` and asked for one
   cross-check per isolated case. The first claim was false. The second
   would have taken hours where serial batches took minutes. The implementer
   found and fixed both. **Prevention:** when a plan states expected output,
   the planner should run the command or take the value from an existing
   test. The `rust-testing` skill's test-speed page should name the
   `--test-threads 1` batch method as the standard way to time cases alone.

## Follow-up work

None is required by the reviews. Minor items noted while reading:

- The DMLS fixtures for language-server tests still pay for session startup
  and a private registration load. On Windows, that takes 1.9–3.8 s per test
  run alone. Earlier work has already used its two repair attempts on this
  cost. Any further work would be a new design spike, not this fix's
  repair.
- The diagram section of `biscuit-terminal/docs/components/index.md` still
  uses multi-level `../../../biscuit-visualized/...` links. Other pages still
  carry dated feature references. The spec deliberately excluded both.
- The implementation log's frontmatter ends with a duplicated `---` line, so
  the body begins with a stray horizontal rule. Its `spec:` value is an
  absolute path. These are cosmetic and can be fixed when the fix is
  closed.
