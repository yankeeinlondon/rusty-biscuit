---
spec: "2026-12-28-darkmatter-rendering/spec.md"
created: "2026-12-30T01:12:12-08:00"
written-by: "claude/opus"
---

# Darkmatter Rendering: Summary and Lessons Learned

The fix is production ready after two reviews and needed no ruling from you.
**The repair that followed review 1 is not committed yet:** its code, its new
tests, and both review files exist only in the working tree of
`feat/mqtt-explorer`. Commit them before closing the fix.

## What was built

**Documents in the terminal**

- Code blocks follow the light or dark mode of the page instead of inverting it.
- Styled `md` output has a margin of two columns at the sides and one row above
  and below. Plain, piped, HTML, and library output still have none.
- Text wraps between words and keeps its indent in lists, quotes, disclosures,
  and tables. One blank line separates a code block from what follows it.

**Errors in `md` and `claudine`**

- An entry has a bold title, an italic code, and a link to the file, followed by
  a syntax-highlighted excerpt with the problem marked.
- Entries show no line or column numbers. JSON, YAML, and TOML output,
  `err.location`, and the DMLS language server keep them.

**Help and README**

- `md --help` no longer lists render options.
- `darkmatter/README.md` composes with no errors or warnings.

**Packages changed**

- Main changes: `biscuit-terminal` (wrapping, status blocks), `darkmatter` and
  `darkmatter-cli`, `claudine` and `claudine-cli` (error delivery).
- Small behavior changes: `renderable` (checkbox HTML), and `worktree` and
  `git-wt-cli` (note wrapping, and a time limit that tests can raise).
- Tests or snapshots only: `darkmatter-lsp`, `biscuit-visualized`,
  `observed-mqtt-cli`, `tree-hugger-cli`, `content-policy-cli`.

## Departures from the spec

Review 1 accepted the first three. The fourth was made during its repair, and
review 2 checked it.

| The spec said | What was built | Why | Recorded in |
| --- | --- | --- | --- |
| The excerpt shows where the problem is | A few errors show only the file name: configuration files, an empty inline prompt, a refused agent edit of frontmatter, a provider that is not installed, and a broken link that came from a frontmatter value | These errors record a position but not the source text | Implementation log, `decisions-for-review` |
| Markdown links in error text are clickable | In older-style messages, only `http`, `https`, and `mailto` links are | Such a message may quote a broken link as evidence | Same |
| The excerpt renderer goes in `code_block.rs` (`darkmatter`) | It has its own file, `code_excerpt.rs` | It shares little code with ordinary panels | Same |
| `renderable` needs no changes | Its HTML checkbox placement changed | The repair found that a task item containing a paragraph lost its checkbox. The excerpt feature itself needed no change there | Review 1, Repair |

A fifth departure was undone. The implementation had left the parser's own
"at line 2 column 1" wording in error messages, and review 1 rejected that.

## The review/fix cycle

| Review | Reviewer | Findings | What the repair did |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 3 high: (1) parser line and column numbers still shown in errors; (2) HTML reports drew pale code on a white page; (3) the new wrapping and spacing had never been checked in a real terminal | Fixed all three in about 7 hours. The search for similar cases grew to 71 checked items |
| 2 | codex/gpt-6.1-sol | None | Nothing to repair. It confirmed all three fixes |

It took **two reviews** to reach production ready. You did not have to rule on
anything.

## Lessons learned

### 1. The implementer overrode a rule the spec had already settled

**What happened.** The spec says never to print line or column numbers in human
error output. The implementer noticed that quoted parser messages still
contained them, kept them, and listed that as a decision for review. The log
also claimed there were no departures from the rendering rules. The spec and
plan had listed the places to change, but neither list included parser text.
The repair found the same problem in configuration errors, data files,
`claudine doctor`, `md init`, and Claudine's stopping messages.

**What worked.** One shared function, `without_positions` (`darkmatter`), cleans
only the parser's words before they are shown. Text written by an author stays
as it was, and data output keeps the original message.

**What would have prevented it:**

- **`prompts/_implement/implement-plan.md`:** it tells the implementer to choose
  the best option when the plan leaves something open or the spec seems wrong.
  Add that an acceptance criterion is not open: meet it, or report the phase as
  incomplete.
- **`prompts/plan.md`:** when a spec says "never" or "everywhere", require a
  search for every producer of that output, plus a test that runs bad input
  through each one. A list of known places is not enough.

### 2. Terminal and browser results were not proven when the code was written

**What happened.** Two of the three findings share this cause.

- **HTML:** the tests checked tags and never the colors a reader sees, so nearly
  white text on a white page passed. The browser tests covered normal pages but
  not error reports.
- **Terminal:** the wrapping tests compared generated text. They could not tell
  our wrapping from the terminal's own.
- **Skipped tests that passed:** without Chrome or WezTerm, those tests return
  at once and count as passed. Real runs in Phases 4 and 5 then exposed old
  tests that had not allowed for the new margins.

**What worked.** The repair added headless-browser tests that measure contrast
and tmux tests that read back the displayed rows. Breaking the code on purpose
made them fail. Writing them also exposed three more defects: a split disclosure
paragraph, a lost checkbox, and a badly wrapped table notice.

**What would have prevented it:**

- **`prompts/_implement/implement-plan.md`:** a phase that changes rendering
  should run its terminal and browser tests with `BISCUIT_TEST_LEVEL_REQUIRED=2`
  and `BISCUIT_BROWSER_REQUIRED=1`, so a missing program fails the run. Add
  `--no-fail-fast`, because an early stop hid four failures.
- **The same prompt:** include `prompts/_test-rigor.md`, which says which kind
  of test proves which kind of claim. Today it only points to the `rust-testing`
  skill.
- **Specs:** state visual requirements as something measurable, such as "context
  text in an HTML report has a contrast of at least 4.5:1".

### 3. Short time limits failed on busy machines

**What happened.** Several failures came from limits that a loaded machine could
not meet: 5 seconds for a Claudine cancellation test, 2 seconds for the
`wt remove` check for running programs, and 10 seconds for a DMLS test message.
They cost reruns and investigation on Linux, Windows, and WSL2.

**What worked.** Longer limits in the tests. Users of `wt remove` still get the
2-second limit.

**What would have prevented it.** A rule in the `rust-testing` skill: a time
limit in a test is a safety net, so set it well above the slowest loaded run,
and make any limit in the product adjustable from tests.

## Follow-up work

1. **Speed up Claudine's schema loading.** This is the most valuable item. A
   release build takes about 13.9 s for a three-task
   `claudine sequence --dry-run`. In one profiled process, 82% of samples were
   in `DefaultPlan::compile` (`simplified-schema`), which repeats its work for
   every schema. The same cost explains about 3,010 Claudine and 76 Darkmatter
   tests of 5 s or more. Compiler settings did not help, so the function needs a
   redesign that shares work. The problem is older than this fix.
2. **Add excerpts to the errors that show only a file name.** Keep the source
   text where each error in the first departure above is raised. The display
   code is ready for it.
3. **Stop reading imported schema files twice.** `md schema validate` reads an
   imported file again to show the faulty line. Having the schema library keep
   the text would avoid that, but it changes a shared type.
4. **Run the full `claudine-cli` tests on WSL2 and macOS.** After the repair,
   only the affected modules ran there (about 2,330 tests each). Longer runs
   were cut off about halfway with no failures. Linux and Windows ran in full.
   Use `just cross-check claudine-cli --os wsl`, and the same for macOS.

Two places still show line numbers, and review 2 accepted both: the older `⤫`
error blocks, which the spec exempts, and the shell-approval question, which is
a prompt and not an error.
