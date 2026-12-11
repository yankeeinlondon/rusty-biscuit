---
spec: "2026-12-04-dmls-perf-part2/spec.md"
created: "2026-12-11T00:21:05-08:00"
written-by: "claude/opus"
---

# Summary: DMLS performance, part 2

The fix is production ready after two reviews, with no ruling needed from you.

Before you close it:

- **Speed was not measured again.** Counters prove the repeated work is gone,
  as the spec requires. The spec's timing figures are still estimates.
- **Phase 8, the repair, and both reviews are uncommitted.**
- **Your installed `use-claudine` skill was replaced by accident**
  (lesson 4).

## What was built

Darkmatter's language server, DMLS, now does each piece of editor work once:

- **An edit refreshes only the open documents it can affect.** A burst of
  typing publishes when it pauses, or every 500 ms if it does not.
- **Hover, completion, and similar requests reuse the analysis** made for the
  last edit.
- **A request canceled while still queued does no work.**
- **Saving an unrelated file costs nothing.** Repository packages are
  rediscovered only when a file such as `Cargo.toml` or `go.work`, or Git's
  own files, change.
- **A registered host such as Claudine no longer delays the first
  diagnostics** with its hover text, which is prepared afterward. The total
  work and memory are not reduced.
- **`diagnostics.debounce_ms` is gone**, and old settings that carry it still
  load.

Packages changed: mainly `darkmatter-lsp`, with supporting changes in `sniff`
(which files decide a repository's packages), `biscuit-file` and
`simplified-schema` (which folders a `%` search covered), and `darkmatter`
(its template cache). The repair also fixed the shared `just publish-skills`
recipe, with a test in `darkmatter-cli`.

## Departures from the spec

All are in `implementation-log.md` unless noted. Review 1 accepted the first
five.

| The spec said | What was built, and why | Recorded in |
| --- | --- | --- |
| Refresh only the affected documents | A file appearing or disappearing refreshes every open document, because nothing records who asked whether it exists. The repair added reported folder changes. The spec permits this fallback | Phase 8; Review 1's repair |
| Publish when no message is queued | Startup publishes once before its "listing files" progress ends, even with messages queued, to keep an existing promise | `decisions-for-review` |
| A cache decides whether its input changed | A reported schema file counts as changed even if its bytes match. Comparing could miss a save landing mid-read | `decisions-for-review` |
| Every worker result retires reused analysis | A host's finished hover text does not, because the spec also says it must not rerun diagnostics | Phase 7 |
| Hover text updates documents without frontmatter | Nothing to update: a host recognizes a document by a frontmatter key | `decisions-for-review` |
| (not mentioned) | Results that depend on a `%` search are no longer shared process-wide, so some reuse is lost. Rechecking one would mean repeating the search | Review 1's repair |

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 2 high: schemas found by a `%` search went stale; published skills had broken links | Both fixed by claude/opus in 1 h 36 min |
| 2 | codex/gpt-6.1-sol | None | Not needed; both fixes verified |

It took **two reviews** to reach production ready. You ruled on nothing during
the cycle; your five rulings were made in the spec beforehand.

## Lessons learned

### 1. Removing a broad cache reset exposed every cache that relied on it

**What happened.** DMLS used to discard nearly everything when any file
changed, which hid caches that did not track their own inputs. The spec named
two things that relied on this and said one cause was not found. The plan
then named a cause from reading code, and it did not cover `%` searches,
which record no path they tried. Phase 6 fixed some caches. Review 1 found
trigger, kind, and folder cases still stale, and the repair found 18 more
gaps, including two process-wide caches.

**What worked.** A grid of every cache against every kind of change (nearer
file, reported folder, deleted folder, change during preparation), most rows
seen failing first, and one shared record of searched folders.

**Prevention.** In `prompts/plan.md`: a plan that narrows or removes an
invalidation must list every cache behind it, process-wide ones included, and
give each kind of change a test. In the `darkmatter` skill's `dmls.md`:
a new schema cache must join the grid in `darkmatter-lsp`'s
`generation_reads` tests.

### 2. Both findings were already in the implementation log

**What happened.** The log listed the stale trigger schemas as a "known
limit" and the broken links as "found, not changed". The first was also
understated: it blamed unwatched folders, but reported files failed too. The
whole review/fix cycle went to defects the implementer had seen.

**What worked.** The reviewer reproduced both notes instead of accepting them.

**Prevention.** `CLAUDE.md` already says to fix what you find, but
`prompts/_implement/implement-plan.md` has no check for it. Add a final-phase
step: reproduce each known limit, then fix it or list it under
`decisions-for-review` with the reproduction.

### 3. Checks passed where the failure could not show

**What happened.** Published links looked fine inside the repository, where
the files could still be found. One schema case Review 1 called clean passed
only because the test folder was near a tracked one. Several new tests passed
with the code they tested disabled.

**What worked.** Checking the skills from outside the checkout, and running
tests with the new code removed.

**Prevention.** Have `just/skills.just` validate each composed skill in a
temporary directory outside the repository before installing it. In
`implement-plan.md`, extend "a test that fails first" to new behavior:
disable the code once and see the test fail.

### 4. A subagent overwrote installed skills

**What happened.** While checking links, a subagent told not to install
anything lost its destination argument. The recipe fell back to
`~/.claude/skills` and replaced three skills. The old `use-claudine` copy
cannot be recovered.

**What worked.** Nothing prevented it; the installed copy now holds this
worktree's text, with working links.

**Prevention.** In `just/skills.just`, require an explicit destination or
install flag, and keep the replaced copy as a backup.

### 5. "It passes alone" nearly hid a real bug

**What happened.** One test stalled for 10 s in the full run and took 0.2 s
alone. The shared rule is to record that as load-sensitive and move on. It
was a real scheduling bug: optional hover work could delay startup.

**What worked.** Running 64 copies at once reproduced it immediately.

**Prevention.** In `prompts/_headless-orchestration.md` and the `rust-testing`
skill's `verification-scope.md`: if a test times out waiting on the server's
own background work, run many copies before calling it load.

### 6. Two slow-test rules disagree

**What happened.** `prompts/_slow-tests-fail.md` calls any test of 5 s or more
slow. The `rust-testing` skill allows up to 10 s on a loaded host if the test
is under 5 s alone. The repair and Review 2 therefore judged the same 18
tests differently.

**Prevention.** Choose one rule and have the prompt point to the skill.

## Follow-up work

None blocks closing.

1. **Reinstall `use-claudine`.** Run `just publish-skills` in `claudine/` from
   the tree you want installed.
2. **Two published links to repository docs** start with `./`, so they point
   to the wrong place: one each in `use-dmls/schemas.md` and
   `use-darkmatter/authoring.md`. The fault is in `darkmatter`'s
   `resolve_absolute` (`link_resolve.rs`), for links with a fragment.
3. **Skill publication on native Windows** (Git Bash) is untested; the new
   test is Unix-only.
4. **Two small test gaps in `darkmatter-lsp`:** the hover text a whole-YAML
   document keeps when preparing it again fails, and `%` searches made while
   reading property values.
5. **Eighteen tests over 5 s** on the Windows or WSL2 rigs (5.1–7.4 s in a
   package run, under 3 s alone), listed in Review 1's repair. No speedup was
   tried. The earlier slow `darkmatter-lsp` tests were under 5 s in the
   repair's final runs; the cause was not recorded.
