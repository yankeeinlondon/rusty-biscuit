---
description: |-
    Runs when a round of the review/fix cycle ended without a production-ready
    review. Decides whether another round is worth running and records that
    decision as the spec's `cycle-verdict`.
$schema:
    spec: file(required;eager;match(**/*spec*.md)) -> the specification whose review/fix round ended without a ready review
    last-review: file -> the newest `review-N.md` beside the spec
yolo: true
agent: codex
model: gpt-6.1-sol
dir: "{{ dirname(absolute(spec)) }}"
last-review: "{{ file_exists(dir + '/review-1.md') ? find_last_index(dir + '/review-1.md') : null }}"
initialize:
    - when: "!last-review"
      then:
          - error: "`{{ parent_dir(spec) }}` has no review beside its spec, so there is no round to judge"
start:
    message: "⚖️ a review/fix round for `{{ parent_dir(spec) }}` ended without a production-ready review; deciding what follows ({{ ctx.agent }}/{{ ctx.model }})"
success:
    - when: "is_null(frontmatter(spec, 'cycle-verdict'))"
      then:
          - warn: "no `cycle-verdict` was recorded on the `{{ parent_dir(spec) }}` spec"
          - retry: 1
    - when: "frontmatter(spec, 'cycle-verdict') == 'extend'"
      then:
          - message: "🔁 verdict for `{{ parent_dir(spec) }}`: **extend**; another round of review and repair will run"
    - when: "frontmatter(spec, 'cycle-verdict') == 'needs-human'"
      then:
          - message: "🛑 verdict for `{{ parent_dir(spec) }}`: **needs-human**; see `## Cycle verdict` in {{ basename(last-review) }}"
          - say: "The review cycle for {{ without_date(parent_dir(spec)) }} needs your attention"
    - when: "frontmatter(spec, 'cycle-verdict') == 'stop'"
      then:
          - message: "⛔ verdict for `{{ parent_dir(spec) }}`: **stop**; see `## Cycle verdict` in {{ basename(last-review) }}"
failure:
    # An overloaded or unreachable provider usually recovers within minutes,
    # and a fresh session picks the work up from the files on disk. A timeout
    # is excluded: repeating a run that ran out of time would not help. Once
    # the retries are spent this item ends the event, so the actions after it
    # do not run for that last failure.
    - when: "err.disposition == 'transient' && err.type != 'session'"
      then:
          - message: "⏳ the verdict on the review/fix round for `{{ parent_dir(spec) }}` stopped on a temporary provider error; a fresh attempt starts while any of its 3 retries remain"
          - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
    - message: "💥 deciding the verdict of the review/fix round for `{{ parent_dir(spec) }}` failed ({{ err.message }})"
---
::file "../_frontmatter_edits.md"

# Verdict on the Review/Fix Cycle for {{ title_case(without_date(parent_dir(spec))) }}

A round of the review/fix cycle has just ended for this specification without
a review that found the implementation production ready. A round alternates a
review of the implementation against the spec with a repair of that review's
findings, for up to five reviews.

Your job is to decide what happens next. You do **not** repair anything, and
you do not write a new review.

## Key Documents

- **Specification:** @{{ spec }}
- **Latest review:** @{{ last-review }}
- **All reviews:** every `review-N.md` in `{{ dir }}`, numbered in the order
  they ran. Each one carries its findings and, in its `## Repair` section, what
  the repair did about them.

## What to Establish

Read every review in order, and check the claims that decide the verdict
against the code itself:

1. **Is the count of open findings falling?** Compare the findings of each
   review with the one before it, by priority.
2. **Are the same classes of finding coming back?** A review sets
   `recurrence: true` and writes a `## Recurrence` section when they are.
   Distinguish a class that shrinks each time from one that is replaced by a
   new edge of the same problem each time.
3. **Does a finding wait on a decision only the author can make?** That
   includes a finding the repair disputed and the next review raised again, a
   requirement in the spec that two reviews read differently, and a repair
   that would have to leave the spec's boundary.
4. **Is what remains small and well defined?** State what the latest review
   still asks for and whether one more repair would plausibly close it.

## The Verdict

Choose exactly one:

| Verdict | Choose it when |
| --- | --- |
| `extend` | the findings are converging and nothing waits on the author: another round is likely to end with a ready review |
| `needs-human` | progress depends on a decision the author must make, or the reviewer and the repair disagree and neither is clearly wrong |
| `stop` | the rounds are not converging and no single decision would change that: the spec or the approach has to be reworked first |

When the evidence is mixed, prefer `needs-human` over `extend`: another round
costs hours, and a question costs the author minutes.

## Record the Verdict

1. Add an H2 section `## Cycle verdict` at the end of the latest review
   (@{{ last-review }}), after its `## Repair` section when it has one. Leave
   everything above it unchanged. In it give:
    - the verdict and, in two or three sentences, the reason
    - a table with one row per review: its number, its findings by priority,
      and how many of those the repair fixed, disputed, or left open
    - for `needs-human`: each decision the author must make, in plain
      language, with the options, what each one costs, and your recommendation
    - for `stop`: what would have to change in the spec or the approach before
      the cycle is worth running again
    - for `extend`: what the next round has to do differently so that it does
      not repeat this one
2. Set the frontmatter property `cycle-verdict` on the spec (@{{ spec }}) to
   `extend`, `needs-human`, or `stop`. Change no other property of the spec.

Write for an author who has not followed the round: name each finding by what
it is about, never by its id alone.

::file "../_finish-before-exit.md"
