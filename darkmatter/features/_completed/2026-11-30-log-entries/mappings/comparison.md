# Comparing the three classification mappings

Three drafts map the same 221 codes (the facts are in `../classification.md`)
onto `type/subtype` under different premises. Nothing here is agreed; this page
is for choosing between them.

| | A. Construct first | B. Problem first | C. Stage first |
|---|---|---|---|
| File | `./a-construct-first.md` | `./b-problem-first.md` | `./c-stage-first.md` |
| A type is… | what the author wrote, or the outside thing involved | the kind of problem | a broad phase of the author's timeline, saying who must act |
| A subtype is… | what went wrong, from one shared vocabulary | the thing the problem is in | the specific problem, with a qualifier |
| Types | 25 | 15 | 10 |
| Subtypes | 167 | 112 | 164 |
| Codes placed | 221 of 221 | 221 of 221 | 221 of 221 |

All three were checked independently: every code appears in each file, and each
passes `md validate refs`.

## The same mistakes in each

| Mistake | A | B | C |
|---|---|---|---|
| `nmae` in body text | `interpolate/undefined-value` | `undefined/value` | `document/undefined-value` |
| `::file` target missing | `transclude/missing-file` | `missing/file` | `files/missing-transclusion` |
| required input not given | `input/missing-required` | `missing/input` | `inputs/missing-required` |
| value of the wrong type | `input/wrong-type` | `invalid/input` | `inputs/wrong-type` |
| frontmatter YAML broken | `frontmatter/syntax` | `syntax/frontmatter` | `document/frontmatter-syntax` |
| shell command not approved | `shell/not-approved` | `not-approved/shell` | `approval/shell-refused` |
| weekly plan limit reached | `provider/plan-cap` | `quota/plan` | `provider/plan-limit` |
| agent output repeating | `guard/repeating` | `limit/repetition` | `run/stopped-repeating` |

## The eight handlers

"One test" means a single comparison on `err.type`, `err.subtype`, or
`err.code`.

| # | Scenario | A | B | C |
|---|---|---|---|---|
| 1 | any undefined value | one test (`subtype`) | `\|\|` of 3 codes | prefix rule (`starts_with(subtype, 'undefined-')`) |
| 2 | any missing file | one test (`subtype`), misses 2 edge codes | one test (`code`) | prefix rule |
| 3 | anything wrong in a sequence | partial | partial, `\|\|` | `\|\|` of 1 extra code |
| 4 | provider account limit | `\|\|` of 3 subtypes | one test (`type`) | suffix rule |
| 5 | anything that needed an approval | one test (`subtype`) | one test (`type`) | one test (`type`) |
| 6 | any syntax error | one test (`subtype`), misses structure errors | one test (`type`) | suffix rule |
| 7 | Claudine's run guards | one test (`type`) | `\|\|` of 5 codes | prefix rule, also catches Darkmatter limits |
| 8 | problems with supplied values | one test (`type`) | one test (`subtype`), `\|\|` for command line | one test (`type`) |
| | **clean single tests** | **6** | **5** | **2** (5 rely on naming rules) |

## What the comparison shows

**A and B are the same two axes, transposed.** Both classify by *what the
author wrote* and *what went wrong*; they differ only in which comes first.
The difference is consistency: in A the second half is a mistake
(`missing-file`, `syntax`, `not-approved`) and the same word means the same
mistake under every type. In B the second half is "the thing", and things come
at every granularity (`file`, `input`, `sequence`, `plan`, `repetition`), so
B's own report lists subtypes that are not uniform as its main weakness.

**C has a hidden third level.** With only ten broad types, the questions
authors actually ask ("any missing file", "any syntax error") cut across them,
and C can only answer them through prefix and suffix conventions inside the
subtype (`missing-`, `-syntax`, `stopped-`). A two-level enum cannot enforce
those conventions, so one misnamed subtype silently drops out of a handler.
Its `document` type holds about 45 subtypes.

**Some questions are not the classification's job.** "Anything that went
wrong during a sequence" (handler 3) fails in all three, because a step's bad
input is an input problem that happened *in* a sequence. That is location
(the task trail), not classification. Likewise, "an account limit" in A can be
`err.type == 'provider' && err.disposition == 'throttled'` using the separate
disposition field, rather than a new subtype.

**Findings common to all three:**

- the same catch-alls must be split before migration; B and C found that
  `dm.expression.evaluation_failure` and `dm.schema.prepare` hide several
  mistakes each, so the catch-all list is 10 to 15 depending on how they are
  counted;
- a syntax error in a `when=` condition has no code of its own today (it shares
  the interpolation parse code), and neither does a sequence step with no
  `name`;
- about 14 mistakes have two or three codes depending on which tool reports
  them; every variant collapses them, which is where `md` and Claudine stop
  disagreeing.

## Recommendation

**A, with its subtypes made a closed, shared vocabulary.** It gives the most
single-test handlers, reads the way the reference image does
(`interpolate/undefined-value`, `provider/plan-cap`), and gives authors both
axes: `err.type` for what they were writing and `err.subtype` for what went
wrong.

Its weakness is size (25 types, 167 subtypes) and the risk that subtype names
drift. Both are addressed by one rule: the subtype is chosen from a single
list of mistakes (`missing-file`, `undefined-value`, `syntax`, `wrong-type`,
`not-approved`, …), a Rust enum of its own that every type draws from, so a new
subtype name is a deliberate addition to that list, not a spelling choice.
Two things worth taking from the others: B's argument that account limits are
unlike other provider failures (handled by `disposition` rather than a new
type), and C's stricter splitting of the catch-alls.

**A's vocabulary is not shared yet.** Its 167 subtypes use 146 distinct
names, and 137 of them appear under only one type. Only a handful are truly
shared: `syntax` (10 types), `unknown`, `not-approved`, `missing-file`,
`deprecated` (3 each), and a few used twice. So today A's cross-type handlers
work for those few mistakes and no others. Making the vocabulary closed means
consolidating the one-off names into a short list (most are a common mistake
plus a qualifier that belongs in detail, such as `invalid-sort-key` →
`invalid-option` with `option: sort`). That consolidation is the next piece of
work, and it should be agreed as its own list before A is reviewed row by row.
