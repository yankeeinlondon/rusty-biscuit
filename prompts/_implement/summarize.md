---
description: |-
    Writes `summary.md` beside a spec once its implementation is production
    ready: what was built, how the review/fix cycle went, and the lessons that
    would have shortened it.
$schema:
    spec: file(required;eager;match(**/*spec*.md)) -> the specification whose implementation and review/fix cycle are summarized
    summary: file -> the summary file this prompt writes
yolo: true
agent: claude
model: opus
dir: "{{ dirname(absolute(spec)) }}"
summary: "{{ dir + '/summary.md' }}"
last-review: "{{ file_exists(dir + '/review-1.md') ? find_last_index(dir + '/review-1.md') : null }}"
feature-or-fix: "{{ contains(spec, 'fixes') ? 'fix' : 'feature' }}"
start:
    message: "📝 summarizing the implementation and review/fix cycle of `{{ parent_dir(spec) }}` ({{ ctx.agent }}/{{ ctx.model }})"
success:
    - when: "file_exists(summary)"
      then:
          - message: "📝 the summary of `{{ parent_dir(spec) }}` is written; it is implemented, production ready, and waiting for you to close it [{{ ctx.repo }}, {{ ctx.branch }}]"
          - success: "wrote {{ link(summary) }}"
          - say: "The {{ feature-or-fix }} {{ without_date(parent_dir(spec)) }} is production ready and its summary is written"
      else:
          - error: "the summary of `{{ parent_dir(spec) }}` was not written to {{ summary }}"
failure:
    # An overloaded or unreachable provider usually recovers within minutes,
    # and a fresh session picks the work up from the files on disk. A timeout
    # is excluded: repeating a run that ran out of time would not help. Once
    # the retries are spent this item ends the event, so the actions after it
    # do not run for that last failure.
    - when: "err.disposition == 'transient' && err.type != 'session'"
      then:
          - message: "⏳ the summary of `{{ parent_dir(spec) }}` stopped on a temporary provider error; a fresh attempt starts while any of its 3 retries remain"
          - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
    - message: "💥 summarizing `{{ parent_dir(spec) }}` failed ({{ err.message }})"
---
::file "../_frontmatter_edits.md"

# Summary and Lessons Learned for {{ title_case(without_date(parent_dir(spec))) }}

The {{ feature-or-fix }} `{{ parent_dir(spec) }}` has been implemented and its
latest review found it production ready. Write a summary of the whole process
for the author, who will read it before closing the {{ feature-or-fix }}.

This is a reporting task. Do not change source code, tests, documentation,
skills, the spec, the plan, the implementation log, or any review.

## Key Documents

- **Specification:** @{{ spec }}
::block when="file_exists(dir + '/plan.md')"
- **Plan:** @{{ dir }}/plan.md
::end-block
::block when="file_exists(dir + '/implementation-log.md')"
- **Implementation log:** @{{ dir }}/implementation-log.md (the implementation
  of the plan, phase by phase)
::end-block
::block when="last-review"
- **Reviews:** every `review-N.md` in `{{ dir }}`, numbered in the order they
  ran; the latest is @{{ last-review }}. Each one carries its findings and, in
  its `## Repair` section, what the repair did about them.
::end-block

Read all of them. Use `git log` for the files they name when you need to know
what changed and when; do not create commits.

## What to Write

Save the summary to `{{ summary }}` with the frontmatter properties `spec`
("{{ parent_dir(spec) }}/{{ basename(spec) }}"), `created` ("{{ ctx.now }}"),
and `written-by` ("{{ ctx.agent }}/{{ ctx.model }}"), and these sections:

1. **What was built**: the behavior a user of the package now has, in a few
   sentences, then the packages that changed.
2. **Departures from the spec**: each place where what was built differs from
   what the spec decided, why, and where that is recorded. Write "none" when
   there are none.
3. **The review/fix cycle**: a table with one row per review (its number, the
   reviewer, its findings by priority, and what the repair did about them),
   then how many reviews it took to reach production ready and whether the
   author had to rule on anything.
4. **Lessons learned**: the root causes behind the findings, most expensive
   first. For each one say what happened, what finally worked, and the
   concrete change that would have prevented it. Name where that change
   belongs: a shared prompt under `prompts/`, an agent skill, a `docs/` page,
   a test, or the way specs and plans are written. Group findings that share a
   cause; a list of findings is not a lesson.
5. **Follow-up work**: anything the reviews accepted as out of scope or left
   for later, each with enough detail to be scheduled. Write "none" when there
   is nothing.

Keep it short enough to read in five minutes. Write for an author who has not
read the reviews: describe each finding by what it was about, never by its id
alone, and name the package every symbol you mention belongs to.

::file "../_finish-before-exit.md"
