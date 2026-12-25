## This Session Is Headless: Ending Your Turn Ends the Run

Nobody resumes this session. When you end your turn the process exits, any subagent still
working is abandoned, and every task you have not started is silently skipped, while the
run still reports success. Earlier runs failed exactly this way: the orchestrator sent a
follow-up to a subagent, ended its turn with "waiting on the follow-up", and the remaining
tasks were never attempted.

- run every subagent in the **foreground** and take its result in the same turn; never
  start one in the background
- for concurrency, launch several foreground subagents in a single message; that runs them
  in parallel and still returns every result before you continue
- never continue a subagent by messaging it (Claude Code's `SendMessage`); that resumes it
  in the background. For follow-up work, launch a **new foreground** subagent and give it
  what the previous one reported
- never end your turn while you are "waiting" on anything; waiting is not a final state
- end your turn only after the task's closing steps are done (final log entries, metadata
  updates, or final report). If something truly blocks you, say so in that closing output
  and record what is unfinished; do not end silently mid-task

## Subagents Verify Their Slice; You Verify the Phase

Parallel subagents share one host. A package area's full `just test` is about ten thousand
tests. Three subagents each running it at once pushed the host's load average to about
200, and timing-sensitive tests then failed or timed out. Each failure caused another full
rerun, which added more load. A 30–40 minute phase took over three hours that way, and
every timeout passed when it was rerun on its own.

- a subagent runs tests **only** with `just test-slice '<filterset>'` from the package
  area, never with `cargo nextest run`, `cargo test`, or `cargo build -p … --features …`.
  The slice is the area's `just test` build narrowed to the filter, so every subagent and
  your final gate share one build. A hand-picked `-p`/`--features` combination is a
  different build that every edit forces Cargo to redo. The slice also queues behind any
  other slice on the host, so parallel subagents cannot overload it
- a subagent's verification is **scoped to what it changed**: the test files it added or
  edited, plus the modules that exercise the code it touched. Anchor each filter to a
  module or a test: `test(/^dry_run_check::/)`, `test(=list_sequence_routes::name)`.
  `test(word)` matches module names too: `test(sequence) | test(dry_r)` selected 4,847
  claudine tests, about half the area. Write the exact `just test-slice` commands into
  the subagent's prompt
- when `just test-slice` refuses a filter as too wide (over 200 tests), narrow the filter.
  Never raise `BISCUIT_SLICE_MAX_TESTS`; only you may raise it, and only for a reason you
  record in the log
- iterate on the failures, not the slice: after an edit, rerun the failing tests by exact
  name (`test(=…)`), and run the subagent's whole slice once, when its work is done
- never give a subagent the phase's completion gates. The area's full `just test`,
  `just lint`, and `just check-tier-coverage` run **once per phase**, by you, after every
  subagent's work is merged, and while no subagent is running
- a subagent may run `just lint` (it is cheap) but not a full `just test`, and never
  `--no-fail-fast` (`just test-slice` refuses it)
- when a test fails, rerun **that test alone** before rerunning anything wider. If it passes
  alone, record it as load-sensitive in the log rather than rerunning the suite
- wait on long commands with a background task and its completion notice, never with
  `sleep` polling. A `sleep 600` costs ten minutes even when the command finished after one
- if the host is loaded while your subagents are running, assume they are the cause
  before blaming anything else on the host
