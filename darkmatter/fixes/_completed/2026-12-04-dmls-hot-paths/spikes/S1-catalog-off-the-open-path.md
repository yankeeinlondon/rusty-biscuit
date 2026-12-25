---
spike: S1
spec: 2026-12-04-dmls-hot-paths
question: Can opening a document stop preparing the whole embedded user-event catalog?
answer: yes. Opening a document needs only each template's detail declaration, not the whole template. Preparing that alone, and sharing it between templates that declare the same detail, brings first diagnostics from about 700 ms to about 60 ms and memory from 232 MB to 67 MB. The same sharing makes the full catalog six times cheaper for the callers that do need it
confidence: high for the measurements; medium that 14 distinct detail declarations stays a small number as templates are added
date: 2026-12-04
---

## Answer

**The review's question was too narrow, and the fix is still small.** The
review asked whether `builtin_error_codes` could get its table of detail
*names* without preparing 153 templates. It can (12.6 ms for every template,
by reading only each template's frontmatter). But DMLS also reads each
template's **typed** detail fields, to complete and check `err.detail.*` in a
lifecycle `failure` event, so names alone do not remove the cost.

What does remove it:

1. **Prepare only the detail declaration.** A template's detail schema is one
   small part of preparing it. The profile of full preparation puts 70% of the
   time in `facts_schema`, which builds a second, larger schema DMLS never
   reads on this path.
2. **Share identical declarations.** The 153 embedded templates hold only
   **14 distinct** `$schema.detail` blocks; most templates repeat one shared
   64-field block. Preparing each distinct block once is the larger win.
3. **Build the host's code table once per process.** `KnownCodes::builtin` is
   rebuilt for every document on every keystroke.

## Measurements

Preparation alone (release, one thread, all 153 templates):

| What is prepared | Time |
| --- | --- |
| Whole catalog, as today | 550–610 ms |
| Whole catalog, sharing schemas between identical detail blocks | 96 ms |
| Detail schema only, every template | 98–108 ms |
| Detail schema only, sharing identical blocks | 20 ms |
| Detail field names only | 12.6 ms |

The shared and unshared catalogs were compared template by template: the
lowered detail schema, the lowered facts schema, and the facts shape are equal
for all 153, and the shared catalog passes the required verifier
(`PreparedCatalog::verify`) over all 167 active classifications.

In the server (tiny workspace, median of 2–3 runs):

| Configuration | First diagnostics | Resident memory | Keystroke |
| --- | --- | --- | --- |
| Today | 700 ms | 232 MB | 4.7 ms |
| Whole catalog, shared (step 2 only) | 170 ms | 108 MB | 4.0 ms |
| Detail only (step 1) | 114 ms | 85 MB | 5.0 ms |
| Detail only, shared (steps 1–2) | 59 ms | 67 MB | 4.4 ms |
| Steps 1–3 | 67 ms | 68 MB | 2.7 ms |

The review's pre-regression figures were 70 ms and 42 MB. Time is back; 25 MB
of the memory is not, and was not looked for.

In the lifecycle document, first diagnostics went from 800 ms to 190 ms and
resident memory from 272 MB to 109 MB.

**Tests.** The same 325 DMLS unit tests took 41.1 s of wall time with the
prototypes off and 7.3 s with them on. The review's estimate of about 2,000
CPU-seconds per `just test` run was not re-measured.

## What the spike got wrong first

The first prototype read the detail names from the template source on every
call. Keystrokes went from 4.7 ms to 14 ms, because the code table is rebuilt
per keystroke. That is how step 3 was found. Whatever replaces the catalog
lookup must be memoized, and the implementation needs a keystroke measurement,
not only a first-open one.

## Not determined

- Whether any DMLS path other than `select_host` still reaches
  `embedded_catalog()`. In the committed tree two call sites do
  (`host_profile::builtin_error_codes` and `overlay/error_codes.rs::template_detail`);
  the uncommitted worktree has reshaped the second.
- Why 153 templates carry 14 detail blocks. If the repetition is generated, the
  generator is the better place to share.
