---
spec: 2026-12-07-resume-keeps-permission-bypass/spec.md
created: 2026-12-09T11:53:59-08:00
written-by: claude/opus
---

# Summary: a resumed session keeps its permission bypass

## What was built

A prompt document that `resume`s its provider session now gets the same
launch as the one that opened the session. The resumed process keeps the
same permission bypass or ordinary permissions, write grants, model,
system prompt, and output settings. Before, Claude lost
`--dangerously-skip-permissions`, `--model`, and the appended system prompt
on resume. Each of the ten provider profiles now states what its resume
command replays and what the provider keeps on its own. If an edit changes
the effective settings, Claudine refuses before spawning, as before, with
`lifecycle/not-allowed/resume`. A setting the provider cannot carry is
refused with the new `lifecycle/not-allowed/resume-setting`. The only case
is OpenCode's replacement system prompt.

`resume` accepts `delay` and `backoff` (`fixed` or `exponential`), the same
as `retry`. Both directives now refuse a malformed, zero, or out-of-range
delay with the new `lifecycle/invalid-value/duration`. Before, `retry`
treated `"2 mins"` as no wait at all. In a prompt document the wait comes
before the document is reread. It runs only when the resume is eligible,
and Ctrl-C ends it with cleanup that runs once. When Claude reports an
overload (529) it is now classified as `system/network/error-response`,
`reason: provider_overloaded`, transient, even when the CLI exits 0. A
sequence's `failure` handler still sees the outer `agent/exited`, and now
also gets `err.cause`: the classified failure that ended the task, such as
a wall-clock timeout. DMLS completes and validates all of this.

Live checks passed for Claude Code 2.1.340 and Codex CLI 0.174.0. In each
run the resumed session wrote the number it had chosen before the resume.

**Packages changed:** `claudine`, `claudine-cli`, `darkmatter`,
`darkmatter-lsp` (DMLS).

## Departures from the spec

Each item below is recorded in the implementation log's
`decisions-for-review` frontmatter. Review 1 accepted each one, and none
needed an author ruling.

- **A document's own `retry` wait can now be cancelled.** The spec said
  `retry` behaves as it does today apart from delay validation. In
  `claudine-cli`, a prompt document's `retry` now uses the same cancellable
  waiter as `resume`, so Ctrl-C ends the wait immediately instead of after
  it. The delay arithmetic and placement are unchanged. A sequence or group
  `retry` still sleeps through its wait (`sequence/container.rs`), as the
  spec required.
- **A refused resume is recovered by the enclosing sequence, not the same
  document.** The spec asked for "an example of handling a resume refusal
  with `retry`." In `claudine-cli`, `route_resume_refusal` ignores
  recovery directives in the refused document, so the docs now show the
  `retry` in the enclosing sequence. The old same-document example was
  removed from four pages.
- **Additions beyond the spec, found during the work:**
    - `claudine-cli` now gives Codex's `--sandbox` the `workspace-write`
      mode. It used to send a bare flag that consumed the next argument.
    - `claudine`'s Claude parser no longer drops an assistant error frame
      that has no content, for any error kind.
    - `darkmatter`'s `compute_backoff_delay` now saturates at
      `Duration::MAX`, as its docs already said.
- **DMLS reports only the first invalid `delay` in a document**, because
  the lifecycle parser stops at its first error. The spec asked DMLS to
  flag invalid literals without limiting the count.

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | **High:** the permanent tests did not check every provider's resumed permission setting. Gemini, Qwen, Kimi, and Antigravity had no generated-launch case. Goose did not check bypass or ordinary direct launch. Codex and OpenCode did not assert the bypass was absent under ordinary permissions. A temporary audit showed the behavior was already correct. **Low:** the new docs said Ctrl-C ends the recovery wait without limiting that to prompt documents. A sequence `retry` was shown to sleep through its delay. | Added seven tests to `claudine-cli`'s `resume_delivery.rs`, covering the 7 provider rows that needed them; the other 3 were already clean. Checked with a mutation of Kimi's replay row. Limited the wait and cancellation text to prompt documents on five pages, described the container sleep, and republished `use-claudine`. Took about 23 minutes, and both full suites passed. |
| 2 | codex/gpt-6.1-sol | None. Both findings were verified fixed, with no regressions. | Not needed; it only corrected one stale sentence in the log. |

It took **two reviews** to reach production ready. The author did not have
to rule on anything. Review 1 also corrected two false claims in the log:
that 1 s was the smallest supported timeout (0.2 s works), and that the
docs already limited cancellation to document waits.

## Lessons learned

1. **The plan listed sample cases for an acceptance criterion that applies
   to each provider (the high finding).** Spec criterion 1 required tests
   "for each resumable provider that supports a bypass." The plan's task
   instead listed themes: CLI and document bypass, OpenCode and Kilo mode
   behavior, Pi, Goose's environment, and inline grants. The implementer
   satisfied that list, and the log mapped requirements to test groups,
   not to providers. So four providers had no permanent test, even though
   the code was right. **What worked:** the reviewer listed one row per
   provider, ran a throwaway audit for each, and the repair filled in the
   missing rows with the existing helper. **Prevention:** when a criterion
   says "each" or "every," `prompts/plan.md` should require the plan to
   list each instance (here, ten providers × bypass/ordinary) as a task
   row, and `prompts/_reviews/review-plan.md` should reject a plan that
   samples them. `prompts/_implement/implement-plan.md`'s
   requirement-to-test mapping should have one row per instance.
2. **The docs and the log said more than the code does (the low finding,
   plus both log corrections).** The implementer knew the container wait
   cannot be interrupted and recorded that limit in `decisions-for-review`.
   The documenter subagent was not given it. It wrote a general "Ctrl-C
   ends the wait" right after a section about containers. The log then
   stated the docs were scoped when they were not. In the same way, a
   slow-test note said fractional timeouts were unsupported, which nobody
   had checked. **What worked:** probes against the built binary (a SIGINT
   during a sequence retry, a 0.2 s timeout), followed by narrowing the
   text. **Prevention:** `prompts/_implement/implement-plan.md` should
   require the documenter brief to include every limit recorded in
   `decisions-for-review`. `prompts/_docs.md` should require a section
   that covers more than one kind of container to say which one each
   promise applies to. A claim in the log about what is impossible or
   unsupported should cite the command that showed it.

## Follow-up work

- **Make a sequence or group `retry` wait cancellable.** In `claudine-cli`,
  `sequence/container.rs` uses `std::thread::sleep`, so Ctrl-C takes
  effect only after the delay ends. Fix: send it through the shared
  recovery waiter (`loop_control/recovery_wait.rs`), add a cancellation
  test like the document-level one, and remove the limitation from
  `flow-control-reference.md`, `sequences.md`, and the `use-claudine`
  skill.
- **Report every invalid `delay` in DMLS**, not only the first. This needs
  the lifecycle parser in `darkmatter` to collect its errors, or DMLS
  (`dmls/src/diagnostics/frontmatter.rs`) to validate each action on its
  own.
- **Add the session ID to a timeout cause.** In `claudine`, the
  `session/timed-out/wall-clock` producer leaves out `session_id` even
  after the session header has arrived. This predates the fix.
- **Fix links in the published caller skills.** In `use-claudine`, a link
  written as a repository path does not resolve from `~/.claude/skills`.
  This predates the fix.
- **Speed up slow tests on Windows and WSL2.** In `claudine-cli`, 943 tests
  on Windows and 1,260 on WSL2 take at least 5 s in package runs. Most are
  in the `dry_run_*` and `research_sequence_artifacts` modules.
  `sequence_task_causes::a_direct_task_timeout_reaches_the_sequence_as_the_cause`
  takes 5.2 s on Windows and could use a 0.2 s timeout. The two split YAML
  `recovery_delay_entry_points` tests have not been remeasured in a full
  Windows or WSL2 run.
- **Move shipped prompts to `resume` (excluded by the spec).** The author
  can now switch the prompts' delayed `retry` to `resume`, using the
  2-minute exponential overload handler. The author can also decide which
  sequences, such as `prompts/fix.yaml` and `prompts/implement.yaml`, can
  safely retry as a whole with the guarded `err.cause` handler.
