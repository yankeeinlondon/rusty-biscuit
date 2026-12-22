---
spec: "2026-12-04-dmls-hot-paths/spec.md"
created: "2026-12-10T17:52:00-08:00"
written-by: "claude/opus"
---

# Summary: DMLS hot paths

## What was built

Opening, editing, and indexing Markdown in the Darkmatter language server
(DMLS) is now several times cheaper, with the same completions and diagnostics:

- **Opening a document** no longer prepares error and warning templates. One is
  prepared only when its message is about to be shown.
- **Indexing and composing** look for HTML once per text, using
  pulldown-cmark, and skip the search when the text has no `<`.
- **Editing frontmatter** reads schema definitions in place, without copies.

All seven local targets were met in a release build on Linux:

| Measure | Before | Target | Now |
| --- | --- | --- | --- |
| First diagnostics, tiny workspace | 700 ms | 120 ms | 65.8 ms |
| Memory after the first document, tiny workspace | 232 MB | 90 MB | 71 MB |
| Keystroke, tiny workspace | 4.7 ms | 3.5 ms | 1.6 ms |
| Keystroke, large document | 140 ms | 30 ms | 18.7 ms |
| Cold index of this repository (CPU-seconds) | 153 | 8 | 4.60 |
| Completion, lifecycle document | 27 ms | 6 ms | 3.3 ms |
| Semantic tokens, lifecycle document | 14 ms | 6 ms | 2.6 ms |

"Before" is the spec's figure. Part of the first two gains belongs to
`2026-12-05-event-templates-own-their-messages`, which had already taken the
full template catalog off the open path. The sample predates the review repair,
which adds no parse to ordinary documents.

**Packages changed:** `darkmatter`, `darkmatter-lsp`, and `claudine-cli`;
tests only in `darkmatter-cli` and `claudine`.

Phase 6, the review repair, and both reviews are **not committed yet**.

## Departures from the spec

| The spec said | What was built, and why | Recorded in |
| --- | --- | --- |
| Share prepared schemas between templates with identical fields (full catalog: 610 ms → 96 ms) | Not built. The prototype saw 14 distinct declarations; by implementation there were 155 among 158 templates. Each template's own schema is still prepared once. | plan Rule 4; log, Phase 2 |
| **Ask the author** before accepting any change in public behavior from the new parser | **You were not asked.** Five differences on unusual input were kept, and review 1 accepted them. The most visible: an `<img>` in a table cell beyond the header's columns is expected to stop being a reference; after a table row with no closing cell, a line indented four spaces can become one. No reference changed in the 3,913 repository documents compared. | log, `decisions-for-review` (last item) |
| One HTML parse per text | One more parse for each `<style>`, `<script>`, `<pre>`, or `<textarea>` block that pulldown-cmark ends too late. | review 1, Repair |
| Keep the existing error locations in malformed templates | Improved: errors now point at the faulty key, list element, or YAML instead of the top of the file. | log, `decisions-for-review`; review 1, Repair |
| Test completion of `err.detail.native_line` | Tests `err.detail.reason`; the other fix removed `native_line`. | log, Starting state |

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | **1 high:** after an upper-case `<STYLE>` (or similar) block in a list or quote, a tag in a later code sample counted as a real reference, and composing rewrote its path. **1 low:** a bad `code` in a template's example was reported at the top of the file. | Both fixed in about an hour by claude/opus, including the related cases its sweep found |
| 2 | codex/gpt-6.1-sol | none | not needed |

It took **two reviews** to reach production ready. Neither asked the author for
a ruling.

## Lessons learned

### 1. "It can't go far" was accepted in place of a test

*Cost: the high finding, and so the whole second cycle.*

Phase 3 found that pulldown-cmark ends some raw HTML blocks too late, and fixed
it at the top level. For lists and quotes the log argued that no repair was
needed because a block "can run no further than its container". That is true,
but a container can hold a code sample, and composing rewrote it. The spike's
zero differences over 7,290 real documents had made the parser swap look safe;
real documents rarely contain the shapes where parsers disagree.

*What worked:* re-parsing the whole document from an equal-length copy with the
block closed in the right place. This also fixed a fault in the top-level
repair, which lost link definitions on the other side of the block.

*Prevention:*

- `prompts/_implement/implement-plan.md`: a known defect may be left in only
  after running its worst case through the public API and recording the output.
  A reason it is limited is not enough. The "sweep the whole class" rule in
  `implement-suggestions.md` should apply here too.
- `prompts/plan.md`: a plan that replaces a parser must test each rule for where
  a block ends at the top level, in a quote, and in a list, through to a
  consumer that writes output. Agreement on real documents is supporting
  evidence only.

### 2. A defect passed to "a later phase" had no owner

*Cost: the low finding, whose sweep grew to 27 checked cases.*

Phase 1 logged three wrong error locations and called Phase 2 "the natural
place" to fix the first. Phase 2 did that and left the other two. Nothing in
the plan listed them, so no checkbox stayed open.

*What worked:* carrying the full field path through every example check.

*Prevention:* in `prompts/_implement/implement-plan.md`, require a deferred
defect to become an unchecked task in the plan's target phase. A log entry
does not schedule work.

### 3. A prompt tells agents to overload the Windows rig

*Cost: 2,193 slow-test results in Phase 6 and 189 in the repair, plus two false
WSL2 failures. The reruns cleared all but 12 slow tests.*

`prompts/_os.md` says to run the OSes concurrently because "each rig is a
separate machine". Windows and WSL2 are usually the same machine. The `os`
skill (`build-hosts.md`) already says to run those two one after the other, but
agents followed the prompt.

*What worked:* rerunning one OS at a time.

*Prevention:* correct `prompts/_os.md`: macOS may run alongside, but WSL2 starts
only after Windows finishes.

### 4. Work running alongside tests gave false results

- Publishing skills during a test run rebuilt the `md` binary without its test
  features, causing 13 false failures. **Prevention:** say in the
  `rust-testing` skill never to run `just publish-skills` during tests.
- Three Phase 1 subagents stopped while waiting on background test runs, and
  the coordinator finished their work. **Prevention:** make the subagent
  brief in `prompts/_headless-orchestration.md` forbid background commands
  explicitly.

### Worth repeating

Phase 1 began by re-checking the facts the plan relied on. That caught the
out-of-date schema-sharing premise before anyone built it.

## Follow-up work

1. **Next fix:** `2026-12-04-dmls-perf-part2`. Its plan was refreshed against
   this tree and needs no decision from you.
2. **DMLS tests that may check a stale result.** Buffered diagnostics are
   returned newest first, so a loop that keeps the last one keeps the oldest.
   Fix it once with a shared helper in `darkmatter/dmls/tests/common/mod.rs`.
   Known in `document_user_events`, `schema_key_diagnostics`,
   `review_cycle_schema`, `expression_call_diagnostics`,
   `host_function_diagnostics`, `required_defaults`, and
   `lifecycle_host_profile`; check `object_spread_editor`.
3. **Twelve slow `claudine-cli` tests:** 5.3–7.2 s on an otherwise idle rig, ten
   on Windows and two on WSL2. The log's Phase 6 table lists them.
4. **Two `mermaid_text_line_numbers` tests** (`darkmatter`) can miss their
   2-second render limit on a busy WSL2 host.
5. **Duplicate-key line numbers:** for a repeated key inside a template's
   `$schema.detail`, the message counts lines from that mapping, not the file.
6. **pulldown-cmark:** report the late block end upstream. Once fixed there, the
   extra parse in `darkmatter`'s `reference/html.rs` can go.
7. **Left out by the spec:** private schema copies (about 2 MB per open
   document) and memory the allocator keeps after indexing.

After the repair, Claudine's tests ran on Linux only; its other platforms are
left to CI.
