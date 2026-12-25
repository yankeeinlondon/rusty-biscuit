---
$schema:
    spec: file(required;eager;match(**/*spec*.md)) -> the specification file providing the basis for this review's findings
    design: file(match(**/*design*.md)) -> the design file (_optional_) that compliments the spec
    focus: file(match(**/*review-focus*.md)) -> a brief (_optional_) of what this spec's review should check first; `review-focus.md` beside the spec is found automatically
    iteration: number -> the review's iteration number, found from the review files beside the spec
    review: file -> the review file which will be created based on this prompt's execution
    spec-name: string -> the name of the spec (which is really just the spec's folder name)
    next-spec: file(match(**/*spec*.md)) -> if the current spec is part of a multi-spec/multi-plan process then this points to the NEXT spec in the sequence
    next-plan: file(match(**/*plan*.md)) -> if the current spec is part of a multi-spec/multi-plan process then this points to the NEXT plan in the sequence
    human-in-the-loop: string[] -> filled out with review items when it has determined that a human review is required
description: |-
    Reviews a _feature specification_ to make sure that the specification has been fully implemented. This prompt is also aware of the likelihood of more than one review being necessary and therefore names the reviews `review-{iteration}.md` in the same folder where the feature was specified.

    There are two special cases in the review cycle that can be activated:

    1. **First Review**

        When we are in the first review cycle, the very first thing we will consider is whether there is a need for human-in-the-loop review.

        - if there is then this review will be repurposed to focus on getting the review feedback from the caller
        - if there is not then this review will be conducted like a normal review that compares the implementation against what was specified
    
    2. **Next-spec refresh** (_in a multi-spec pipeline_)

        In the first review -- but _only_ when a `next-spec` is passed and no human ruling is pending -- the next spec and plan are
        refreshed against what this spec actually built, and the outcome is recorded as `next-spec-refresh` on the review file.
agent: codex
model: gpt-6.1-sol
yolo: true
dir: "{{dirname(absolute(spec))}}"
design: |-
    {{ file_exists(dir + '/design.md') ? dir + '/design.md' : null }}
focus: |-
    {{ file_exists(dir + '/review-focus.md') ? dir + '/review-focus.md' : null }}
# The latest review file beside the spec, whatever state it is in.
last-review: "{{ file_exists(dir + '/review-1.md') ? find_last_index(dir + '/review-1.md') : null }}"
# A review file without `ready` is an attempt that failed before it finished;
# this run replaces it instead of starting the next iteration.
iteration: "{{ last-review ? file_index(last-review) + (frontmatter(last-review, 'ready') == null ? 0 : 1) : 1 }}"
review: "{{ dir + '/review-' + iteration + '.md' }}"
previous-review: "{{ iteration > 1 ? dir + '/review-' + (iteration - 1) + '.md' : null }}"
spec-name: "{{ parent_dir(spec) }}"
next-plan: |-
    {{
        next-spec
            ? replace(next-spec, "spec","plan")
            : null
    }}


feature-or-fix: "{{ contains(spec, 'fixes') ? 'fix' : 'feature' }}"
initialize:
    # Reviewing before the author has ruled would review code the rulings are
    # about to change.
    - when: "previous-review && file_exists(previous-review) && !is_empty(frontmatter(previous-review, 'human-in-the-loop')) && frontmatter(previous-review, 'human-resolved') != true"
      then:
          - warn: "{{basename(previous-review)}} is waiting on a human: run `just fix {{spec}}` in a terminal to record the rulings"
          - error: "{{basename(previous-review)}} is waiting on a human"
start:
    message: "🏃‍♂️ starting review #{{iteration}} of `{{parent_dir(spec)}}` (_{{feature-or-fix}} in the **{{ctx.area || ctx.repo}}**_)"
success:
    # The spec carries the state the review/fix cycle is driven by; the review
    # file stays the record of why.
    - set_frontmatter: ["{{spec}}", "review-iterations", "{{iteration}}"]
    - set_frontmatter: ["{{spec}}", "ready", "{{ frontmatter(review, 'ready') == true }}"]
    - set_frontmatter: ["{{spec}}", "human-review", "{{ !is_empty(frontmatter(review, 'human-in-the-loop')) && frontmatter(review, 'human-resolved') != true }}"]
    - when: "!is_empty(frontmatter(review, 'human-in-the-loop'))"
      then:
          - message: |-
                🛑  review #{{iteration}} of `{{parent_dir(spec)}}` in **{{ctx.area || ctx.repo}}** needs your rulings before the cycle can continue:

                {{ as_ordered_list(frontmatter(review, 'human-in-the-loop') || []) }}
    - when: "frontmatter(review,'ready') == true"
      then:
          - success: "{{feature-or-fix}} review {{iteration}} of `{{ parent_dir(spec) }}` in **{{ctx.area}}** finished and deemed code to be **production ready**"
          - message: |-
                ✅  review #{{iteration}} of `{{parent_dir(spec)}}` in **{{ctx.area || ctx.repo}}** completed successfully (_**production ready**_)
          - effect: small-group-cheer
    - when: "frontmatter(review,'ready') == true && frontmatter(review,'human-review') == true"
      then:
          - message: |-
                🤷  {{feature-or-fix}} review of `{{ parent_dir(spec) }}` -- while production ready -- requires human review. Review items include:

                {{ as_ordered_list(frontmatter(review,"human-review-items") || []) }}    
          - info: |-
                review #{{iteration}} of `{{ upper(feature-or-fix) + ' ' + parent_dir(spec) }}` -- _while production ready_ -- requires human review ({{length(frontmatter(review, 'human-review-items') || [])}} items):
    
                {{ as_ordered_list(frontmatter(review, 'human-review-items') || []) }}
    - when: "frontmatter(review,'ready') != true"
      then:
          - warn: |-
                {{feature-or-fix}} review {{iteration}} of `{{ parent_dir(spec) }}` in the {{ctx.area}} package area has completed successfully but <i><yellow>not</yellow></i> production ready: <blue>{{link(review)}}</blue>
          - message: |-
                ⚠️  review #{{iteration}} for the _{{feature-or-fix}}_ `{{parent_dir(spec)}}` in the **{{ctx.area_description || ctx.repo}}** _completed_ but is NOT production ready! Findings include:

                {{ as_ordered_list( map(frontmatter(review,"findings") || [], f => f.id ? f.id + ' (' + f.priority + '): ' + f.description : f) ) }}

                {{ 
                    frontmatter(review,'human-review') == true
                        ? '- in addition to the code findings blocking readiness there are some rulings that require **human review**:\n' + as_ordered_list( frontmatter(review, 'human-review-items') || [] )
                        : '- no _human review_ is required at this point'
                }}
          - effect: sad-trombone
failure:
    # An overloaded or unreachable provider usually recovers within minutes,
    # and a fresh session picks the work up from the files on disk. A timeout
    # is excluded: repeating a run that ran out of time would not help. Once
    # the retries are spent this item ends the event, so the actions after it
    # do not run for that last failure.
    - when: "err.disposition == 'transient' && err.type != 'session'"
      then:
          - message: "⏳ review #{{iteration}} of `{{parent_dir(spec)}}` stopped on a temporary provider error; a fresh attempt starts while any of its 3 retries remain"
          - retry: { max_attempts: 3, delay: "2m", backoff: exponential }
    - stderr: |-
          {{feature-or-fix}} review {{iteration}} for `{{parent_dir(spec)}}` in the {{ctx.area}} package area failed to complete!
      message: |-
          💥 {{feature-or-fix}} review #{{iteration}} for `{{parent_dir(spec)}}` in **{{ ctx.area || ctx.repo }}** failed to complete ({{err.message}})!
      effect: phase-jump-3
finalize:
    # Read the refresh outcome after the agent writes the review file.
    - when: "!err && next-spec && file_exists(review) && frontmatter(review, 'next-spec-refresh') == 'refreshed'"
      message: |-
        - the next spec in the pipeline, `{{parent_dir(next-spec)}}`, and its plan were refreshed:

        {{ frontmatter(review, 'next-spec-refresh-summary') }}
      info: |-
        - the next spec in the pipeline, {{link(next-spec)}}, and its plan were refreshed:

        {{ frontmatter(review, 'next-spec-refresh-summary') }}
    - when: "!err && next-spec && file_exists(review) && frontmatter(review, 'next-spec-refresh') == 'not-needed'"
      message: |-
        - the next spec in the pipeline, `{{parent_dir(next-spec)}}`, was checked and needed no refresh
      info: |-
        - the next spec in the pipeline, {{link(next-spec)}}, was checked and needed no refresh
    - when: "!err && next-spec && file_exists(review) && frontmatter(review, 'next-spec-refresh') == 'blocked'"
      message: |-
        - refreshing the next spec in the pipeline, `{{parent_dir(next-spec)}}`, hit a blocking decision:

        {{ frontmatter(review, 'next-spec-refresh-summary') }}
      info: |-
        - refreshing the next spec in the pipeline, {{link(next-spec)}}, hit a blocking decision:

        {{ frontmatter(review, 'next-spec-refresh-summary') }}
      stop: null
---
# Review of {{title_case(without_date(parent_dir(spec)))}}

> - {{capitalize(feature-or-fix)}}: `{{parent_dir(spec)}}`
> - Review File (_output_): `@{{review}}`
> - Review Iteration: #{{iteration}}

::file ../_senior-reviewer.md

## Context

You are performing a review of the functionality defined by the `{{spec-name}}` spec:

::block when="spec"
- **Specification:** "@{{spec}}"
::end-block
::block when="design"
- **Technical Design:** "@{{design}}"
::end-block

::block when="previous-review"
### Previous Finding Verification

This is iteration #{{iteration}} of the review/fix cycle. Read @{{previous-review}}
before reviewing new work: its `## Repair` section holds the repair's
`### Finding Ledger`, and each entry of its frontmatter `findings` carries the
`result` the repair claims. (A review repaired before this form has its ledger
in `log.md` beside the spec, and no `result`.) Completion flags, results, and
ledger rows are claims to verify against the implementation, not evidence.

Write a `## Previous Finding Verification` table with these columns: finding ID
and title, required instances, outcome, verification evidence, and what remains.
Include every finding from the previous review and any still-open finding from
earlier reviews.

- Use outcomes **verified fixed**, **partially fixed**, **regressed**, **still
  blocked**, **newly unblocked**, or **unresolved**. A finding is verified fixed
  when every required instance is checked; the ledger's child rows are that list.
- Do not reopen accepted decisions. For a blocked finding, cite the decision or
  changed prerequisite that unblocked it; newly unblocked work that is already
  repaired can be verified fixed.
- Carry every remaining defect into `## Unblocked Findings` or `## Blocked
  Findings` with its original ID and what remains. Any open finding, whatever
  its priority, keeps `ready: false` (see "What blocks readiness"); a pending
  human review alone does not.

When an earlier review or implementation log recorded a measurement (run
time, memory, output bytes, a count of work done) and the latest repair
changed the code it measured, repeat the measurement. A material worsening is
a **regression** finding even when every functional check passes.

If an earlier review in this directory has a `## Human rulings` section, each
ruling there is the author's decision, with the same authority as the spec;
where a ruling and the spec disagree, the ruling wins. A ruling that requires
a change is a **high** finding until the change is done (cite it as
"review-N.md, item M"). Never ask about a ruled item again.
::end-block

## Task

::block when="iteration == 1"
### Gather the implementer's decisions

The implementation ran unattended and was told to decide rather than stop.
Before comparing it with the spec, have two sub-agents read, in parallel, the
implementation log in `{{dir}}` (starting with its `decisions-for-review`
frontmatter list and any "Decided during implementation" heading) and the spec
(including any decision that pre-authorizes bounded implementer autonomy).
Each returns lists, not prose:

- every decision the implementer made where the spec did not dictate the answer
- every decision it flagged for the author
- every piece of work it deferred, and why

Judge each item with "Stopping for a human" below. Record every item that does
not need a human under `## Implementation decisions (informational)` in the
review body; they never stop the cycle. Only an item that passes the readiness
rules' **worth the author's time** test also goes in `human-review-items`;
expect most runs to have none.
::end-block

### Correcting the implementation record

When the implementation log or implementation record in `{{dir}}` states
something about behavior that you have verified to be false (for example, it
says a command fails when a direct run shows it succeeds), correct that
statement in place and add a dated note saying what was wrong, what is true,
and how you verified it. This is not a finding and not a `human-review-items`
entry. It applies only to those two records: a false statement in code, tests,
a `docs/` page, or a skill is a finding, and the spec is never edited this way.

### Stopping for a human

Every stop halts the pipeline until the author is at a terminal, so the
default is **not to stop**. An item needs a human only when at least one of
these is true **and** you cannot recommend an option that stays within the
spec, its decisions, and the author's rulings:

1. **Hard to reverse:** it fixes a public API, an error or wire format, a
   persisted format, or a name that dependents or later specs build on.
2. **Contradicts a decision:** every way forward departs from something the
   spec decided or the author ruled, and the spec does not pre-authorize the
   departure.
3. **Changes scope:** it adds or removes scope, or moves work to or from
   another spec (for example, a finding that cannot be repaired until another,
   unimplemented spec lands).
4. **Safety or trust:** it sets a default affecting credentials, network
   reach, data loss, or security beyond what the spec states.
5. **No safe default:** the options trade off things the author would weigh,
   the wrong choice is costly, and the spec supplies no default.
6. **Human-only verification:** the spec requires evidence only a human can
   produce.

These never need a human:

- a decision the implementer made that you would recommend anyway, or one the
  spec pre-authorizes and whose conditions it met
- a choice that is cheap to change later (names inside one crate, test
  layout, internal structure, a test's measurement method when the stated
  purpose of the acceptance criterion is kept)
- a decision the author already made; ask again only when new evidence breaks
  its premise, and then quote the decision and say what changed
- anything whose answer would be "go with your recommendation"

A finding whose repair needs a decision that does **not** meet the test is an
ordinary, unblocked finding: state the option you recommend in the finding,
and the repair step implements it. Never mark such a finding blocked and never
write that a decision is "reserved for the author".

When at least one item meets the test:

- still do the full spec review below, so the repair after the rulings can fix
  every finding in the same cycle
- write at most **5** items to `human-in-the-loop`, ranked by the rework a
  wrong choice would cause; each item says, in plain language that assumes no
  knowledge of this repository, what it is, which test it meets, 2–4 options
  with pros and cons, your recommendation and why, and which findings wait on
  it. Use YAML's `|-` for long items; Markdown and Mermaid are allowed
- set `human-resolved` to `false`, and set `blocked` and `has-blocked-findings`
  as the readiness rules describe; a finding is blocked only when it waits on
  one of these items
- end the review body with a `## Human rulings` heading and one
  `### Item N` subheading per item containing `Ruling: (pending)`
- the `just fix` loop collects the rulings interactively and then continues;
  do not try to stop it yourself

When no item meets the test, set `human-in-the-loop` to `null`.

## Spec Review

Read the specification and any supplied design document, then review the implementation:

- look for gaps in functionality that were designed but not implemented
- features who's implementation is broken or incomplete
- functionality the spec asks for which is light on test coverage
- are there any changes which would make the code more ergonomic, more performant, or both?

::block when="focus && file_exists(focus)"
### Review focus for this spec

The author wrote this brief for the review of this spec. Cover everything in
it as well as the general review above; it does not narrow the review.
::end-block

::file "{{focus}}" when="focus && file_exists(focus)"

## What blocks readiness

A review's job is to find the defects that matter, not to find every defect
it can construct. The review/fix cycle is complete only when every finding,
high, medium, and low, is fixed, so every finding costs a fix cycle and adds
code; a missed contrived edge case costs little in a repository with no
external users.

Every finding cites its **authority**, in its first paragraph:

- **spec**: the acceptance criterion, decision, or sentence of the spec (or
  design) it violates, quoted or numbered; or
- **regression**: behavior that worked on the base branch, or that an earlier
  review in this cycle verified, and no longer does, reached by a **realistic
  input**: one an existing call site, template, or fixture produces, or one a
  user would plausibly type. A material loss of speed or memory on the same
  command counts; or
- **defect**: code you read during the review, whether or not this spec added
  or changed it, that gives a wrong result for a realistic input.

An issue with none of these is not reported. A behavior the spec does not
require is not made a requirement by a `docs/` page, a CommonMark or other
external standard, or a reviewer's own expectation of how the code ought to
behave.

When the spec says how an incomplete result is reported (a limit, a
diagnostic, a fallback, a documented bound or unsupported case), that report
is a correct result. If the implementation reports a gap that way for an
input it does not fully handle, a more precise answer for that input has no
authority. Report it only when the disclosure is missing, wrong, or attached
to the wrong place, or when the spec names that input as one it must handle
precisely. For example, under a spec that permits "report the file without
detailed analysis, with a reason", a file reported that way with a correct
reason is not a finding. The same file silently reported as having no
changes is.

| Priority | Meaning | Blocks `ready` |
|---|---|---|
| high | has authority and a realistic input gives a wrong result, or an acceptance criterion is unmet or untested at the level it needs | yes |
| medium | has authority, but only an unusual input reaches it | yes |
| low | polish, naming, ergonomics | yes |

Priority orders the repair work (high first); it never decides whether the
cycle can end.

A defect in code this spec did not add or change is a finding like any other:
it gets a priority, blocks `ready`, and is repaired in the next cycle. Write it
as a defect report: where it is, the input that reaches it, and the wrong
result.

When a fix for a finding would be large next to the harm it prevents (a new
escaping or protection layer, new syntax in generated output, a matrix of
synthetic payloads), say so and describe the smallest repair that removes the
harm; the implementation fixes it either way.

## Sweep the class before you write

A review that reports one instance of a defect the code has in several places
is an incomplete review, and it costs a full review/fix cycle for every
sibling it leaves out. For example: five consecutive reviews each report that
one more parser coerces a missing, null, or wrong-type field to a permissive
default. One review that swept every parser for that class would have
replaced all five.

The sweep is bounded by the spec: siblings are sites this spec added or
changed, and the call sites that reach them. A sibling you notice outside that
boundary is reported as a finding of its own.

For every high or medium finding:

- give it a stable ID, `R{{iteration}}-F1`, `R{{iteration}}-F2`, …, in its heading
  and its frontmatter `findings` entry. A carried finding keeps its original ID;
  a newly found sibling of an earlier finding gets a new ID that names the earlier
  one. For a legacy review without IDs, use its filename plus the finding title
- classify it in one sentence that names the defect class, not the file
- enumerate every sibling site within the boundary: each parser, reader,
  detector, or projection that handles the same kind of input or makes the
  same kind of decision
- check each one, using the same reproduction you used for the first (copy a
  real fixture, change one field, run the shipped CLI or public API)
- report the class as **one finding** with an instance table: child ID
  (`R{{iteration}}-F1.1`, …), site, shape tested, observed result, expected
  result. The repair's finding ledger uses these IDs row for row
- include the sites that were clean. A site is clean when its reproduction
  gives the expected result, or a stated contract or invariant in the code rules
  the defect out; agreement between two code paths alone does not show it
- when the defect is in a value a later decision reads (an identity, scope,
  category, or count), follow that value to the decisions within the boundary
  that accept, reject, or classify with it. Each one is a site; the reader
  alone is not the sweep

Low findings get an ID too, without a sweep.

Do not stop at the first high finding. Finish the sweep, then write. Every
finding goes in the titled findings and the frontmatter `findings`
list, including one discovered in a robustness or verification section, so the
repair inventory is complete.

::block when="previous-review"
### Recurrence

Compare each finding in this review with the findings of every earlier review
in this directory. If a finding belongs to the same class as an earlier one:

- say so under a `## Recurrence` heading, naming the earlier review and finding
- state whether it is an unchanged instance, a regression the repair caused, or
  a sibling the earlier sweep missed, and which sites that fix should have
  swept and did not
- for a regression the repair caused, recommend the narrowest change that
  restores the verified behavior and keeps the earlier finding fixed, not a
  wider version of the earlier repair
- sweep them all now, within the spec boundary, so this review carries the
  complete list
- set the frontmatter property `recurrence` to `true`; the review loop does not
  stop on it, so the next repair cycle implements exactly the list this review
  carries

A class that keeps recurring because each repair adds new machinery, which the
next review then finds a new edge in, is a sign the requirement has no
boundary. Say so, and recommend the repair that sets the boundary: the
remaining shapes of the class produce the incomplete result the spec allows,
and nothing extends the machinery further. Mark the finding medium unless an
acceptance criterion names the failing case. When the spec has no way to
report an incomplete result, the boundary is a scope question; raise it under
"Stopping for a human" (it changes scope).
::end-block

::file "../_input-robustness.md"

::file ../_writing-clearly.md 

## Test Rigor — Level 1 / Level 2 / Level 3

Test count is not test rigor. Phrases like "covered by substantial unit and integration tests" are banned from this review unless you can pair each user-facing requirement with a verification level:

- **Level 1 (in-process / PTY).** 

    Unit tests, plus tests that spawn the binary in a pseudo-TTY and feed it manufactured input bytes. Useful and necessary, but does NOT verify the terminal emulator's encoder/decoder behaviour — *we* generate those bytes. Cannot catch bugs like "WezTerm does not emit bare-modifier press events because we forgot to push `REPORT_ALL_KEYS_AS_ESCAPE_CODES`."

- **Level 2 (run-in-real-terminal with IPC).** 

    Spawn the binary inside an actual terminal emulator (WezTerm, Kitty) or multiplexer (tmux), capture the rendered pane text via the terminal's CLI(`wezterm cli get-text`, `kitty @ get-text`, `tmux capture-pane`). Verifies that glyphs, widths, SGR styling, and scrolling render correctly through the real terminal. Input is still byte-level injected via the terminal's CLI, so the terminal's input encoder is NOT exercised.

- **Level 3 (OS keyboard injection).** 
 
    Real OS keyboard events (`cliclick` on macOS, `xdotool` on
    Linux) injected into the spawned terminal window. The terminal's input encoder fires — this is the only level that can verify "what bytes does the terminal actually emit when the user presses bare Ctrl?" Required for any UX requirement of the form "when the user holds/presses key X, Y happens." Currently env-gated behind `RUN_LEVEL3=1` because focus stability is platform-specific.

When reviewing, for each requirement that asserts user-observable behaviour (modifier-press visibility, hotkey activation, keybinding behaviour, paste / IME / mouse, scroll on overflow, etc.), classify the verification level present and call out any mismatch:

- "Spec requires modifier-press to surface badges" + only Level-1 tests = **gap, not "ready"**.
- "Spec requires hotkey chord activation" + Level-2 in tmux but no Level-1 chord-byte test = fine.
- "Spec requires `^X` badges with specific colors" + Level-1 unit tests on style only = needs
  Level-2 capture verifying real-terminal rendering.

A feature MAY be marked production-ready only when each user-observable requirement of the spec has at minimum
the level of verification appropriate for it. Reviewers MUST list any requirement whose strongest
test is at the wrong level under "Findings" with severity at least "high".

::file "../_test-tiers.md"

::file "../_slow-tests-fail.md"

## Closure

### Review Frontmatter

- Save your review suggestions/findings to "@{{review}}"
- Save the following frontmatter properties to the review file (@{{review}}):
    - set `$schema` to "feature-review.yaml"
    ::file "../_ready.md"
    - set `reviewed-by` property to "{{ctx.agent}}/{{ctx.model}}" 
    - set `human-in-the-loop` (and `human-resolved: false`) only as "Stopping for a human" describes; otherwise set `human-in-the-loop` to `null`
    - set `recurrence` to `true` when any finding repeats the class of a finding in an earlier review (see "Recurrence" above), otherwise `false`
    - set `created` property to "{{ctx.now}}"
    - set `spec` property to "{{ parent_dir(spec) }}/{{ basename(spec) }}"
    - set `implemented` property to `false`
    - set `description` property to "A **{{feature-or-fix}}** review of `{{ parent_dir(spec) }}/{{ basename(spec) }}`"
    - set the `{{feature-or-fix}}` property to "{{ parent_dir(review) }}/{{ basename(review) }}"
    ::block when="iteration > 1"
    - set the `previous` property to "{{parent_dir(previous-review)}}/{{basename(previous-review)}}"
    ::end-block
::block when="iteration >  1"
- Now set the frontmatter properties of the _previous review_ located at @{{previous-review}}:
    - set the `next` property on the _previous review_ to "{{parent_dir(review)}}/{{basename(review)}}"
    - leave its `implemented` and `implemented-by` unchanged: they record the
      implementer's claim, and this review's verification table records your
      own assessment
::end-block

### Spec Frontmatter

Do not edit the frontmatter of the spec ({{spec}}). When you finish, this
prompt copies the review's outcome to it: `review-iterations`, `ready`, and
whether rulings are waiting on the author (`human-review`).


::block when="iteration == 1 && !is_empty(next-spec)"

### Spec and Plan Refresh

We are in a multi-plan based implementation:

- the next spec is '{{next-spec}}', it has a plan located at '{{next-plan}}'
- both the **spec** and the **plan** were written _before_ the current spec was implemented
- we must now refresh the next spec and plan based on:
    - what was learned and built while implementing this spec (its implementation log, the landed code, and this review's findings)
    - every decision recorded in this review, adopted or ruled
- skip this section when "Stopping for a human" requires a ruling; the next spec then stays `refresh-required: true` until the blocking decisions are ruled

Refresh the next spec ({{next-spec}}):

- check its "Refresh notes" (or similar) section and every assumption it makes about this spec: symbol names, file paths, contracts, serialized formats, counts, version constants, and builder or runtime surfaces; verify each against the landed code, not against this spec's text
- correct stale facts in place and add a dated reader note summarizing what changed and why; keep decided requirements unless the landed code forces a change, and say so when it does
- resolve choices using "Stopping for a human": adopt a recommendation that stays within the spec and author rulings and record it; request a ruling only when that test requires one
- set its `refresh-required` frontmatter property to `false`

Refresh the next plan ({{next-plan}}):

- update rules and tasks that cite stale names, files, counts, or prerequisites; a prerequisite gate that the landed code now satisfies must say so, listing the actual symbols and locations, and must not wait on rulings already recorded
- if its implementation log already exists from a run that stopped at a prerequisite gate, set that log's `human-review` to `false`, remove its `human-review-items` and `message-to-agent`, append a dated note explaining the refresh, and set the plan's `phase` back to the first phase that did no real work

Record the outcome on this review file ({{review}}):

- `next-spec-refresh`: `refreshed`, `not-needed`, or `blocked` (only when a blocking decision stops the refresh)
- `next-spec-refresh-summary`: a short Markdown list of what changed, or of the blocking decision

::end-block

### Summarize

- Summarize to the caller whether the review deemed the {{feature-or-fix}} to be **production ready**, the new findings by ID, and (after the first review) the outcome of every previous finding, distinguishing a partial repair from a newly found sibling.


**IMPORTANT:**

::block when="ctx.area && has_skill(ctx.area)"
- use the '{{ctx.area}}' skill during the implementation
::end-block
- you are running as part of a non-interactive session! Do not ask the user for feedback or permissions as they can not answer!
