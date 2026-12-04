---
description: |-
    Implements a plan phase by phase.

    - if an appropriately named _specification_ or _design_ file is found in the same directory then they will be referenced to in the log's frontmatter as well as the prose content
$schema:
    phase: number(required;default(1)) -> the phase of the plan to start with
    total-phases: number(required) -> the total number of phases the plan has
    plan: file(eager; required; match(**/*plan*.md)) -> the _plan file_ which is being implemented
    spec: file(eager; match(**/*spec*.md)) -> the _specification file_ which the plan was based on
    pass-icon: string
    commit-phase: boolean -> explicitly authorize a signed commit for each verified phase
    commit-message: string -> optional message for the signed commit
    log: file -> the implementation's log file
    stop-before-phase: number -> read from the plan; the first phase that must not start (a hold placed on the plan)
yolo: true
commit-phase: false
commit-message: ""
plan: "{{ spec ? dirname(absolute(spec)) + '/plan.md'  : null }}"
phase: "{{ file_exists(plan) ? frontmatter(plan, 'phase') || frontmatter(plan, 'start-phase') || 1 : null }}"
area: "{{ ctx.area ? ctx.area : ctx.is_monorepo ? 'monorepo-root' : 'repo-root' }}"
pass-icon: "{{ loop.is_last ? '✅' : '🧑‍💻' }}"
total-phases: |-
    {{
        file_exists(plan)
            ? frontmatter(plan, 'total-phases') || frontmatter(plan, 'phases') || 0
            : 0
    }}
spec: |-
    {{
        file_exists(plan)
            ? file_exists(dirname(absolute(plan)) + '/spec.md')
                ? dirname(absolute(plan)) + '/spec.md'
                :  null
            : null
    }}
stop-before-phase: "{{ file_exists(plan) ? frontmatter(plan, 'stop-before-phase') : null }}"
# The implementation's log file
log: "{{ dirname(absolute(spec || plan)) + '/implementation-log.md' }}"
env-allow: "{{ frontmatter(plan, 'env-allow') || [] }}"
# `depends-on` entries are `{date}-{name}` directories beside the spec or under
# its `_completed/` folder. The expression language has no list iteration, so
# the first three are checked explicitly; a longer list only warns.
dependency-dir: "{{ spec ? dirname(dirname(spec)) : null }}"
dependencies: "{{ spec ? frontmatter(spec, 'depends-on') || [] : [] }}"
dependency-0: "{{ length(dependencies) > 0 ? (file_exists(dependency-dir + '/' + dependencies[0] + '/spec.md') ? dependency-dir + '/' + dependencies[0] + '/spec.md' : file_exists(dependency-dir + '/_completed/' + dependencies[0] + '/spec.md') ? dependency-dir + '/_completed/' + dependencies[0] + '/spec.md' : null) : null }}"
dependency-1: "{{ length(dependencies) > 1 ? (file_exists(dependency-dir + '/' + dependencies[1] + '/spec.md') ? dependency-dir + '/' + dependencies[1] + '/spec.md' : file_exists(dependency-dir + '/_completed/' + dependencies[1] + '/spec.md') ? dependency-dir + '/_completed/' + dependencies[1] + '/spec.md' : null) : null }}"
dependency-2: "{{ length(dependencies) > 2 ? (file_exists(dependency-dir + '/' + dependencies[2] + '/spec.md') ? dependency-dir + '/' + dependencies[2] + '/spec.md' : file_exists(dependency-dir + '/_completed/' + dependencies[2] + '/spec.md') ? dependency-dir + '/_completed/' + dependencies[2] + '/spec.md' : null) : null }}"
unimplemented-dependencies: "{{ (dependency-0 && frontmatter(dependency-0, 'implemented') != true ? '- `' + dependencies[0] + '`\n' : '') + (dependency-1 && frontmatter(dependency-1, 'implemented') != true ? '- `' + dependencies[1] + '`\n' : '') + (dependency-2 && frontmatter(dependency-2, 'implemented') != true ? '- `' + dependencies[2] + '`\n' : '') }}"
initialize:
    # A spec built on unimplemented work would stop at its own prerequisite
    # gate only after a full Phase 1; refuse before launching an agent.
    - when: "unimplemented-dependencies"
      then:
          - message: |-
                ⏸️  `{{parent_dir(spec)}}` depends on work that is not implemented yet:

                {{unimplemented-dependencies}}
          - error: "the spec {{spec}} lists `depends-on` entries that are not `implemented: true`; implement them first"
    - when: "length(dependencies) > 3"
      then:
          - warn: "`{{parent_dir(spec)}}` lists {{length(dependencies)}} dependencies; only the first three were checked for `implemented: true`"
    # Fail before Phase 1 rather than discover the open rulings an hour into it.
    - when: "spec && frontmatter(spec, 'needs-rulings') == true"
      then:
          - message: |-
                ⏸️  `{{parent_dir(spec)}}` still needs rulings before it can be implemented:

                {{ as_ordered_list(frontmatter(spec, 'required-rulings') || []) }}
          - error: "the spec {{spec}} sets `needs-rulings: true`; record the rulings (or set `needs-rulings: false`) before running the implementation"
    - when: "!total-phases || total-phases <= 0"
      then:
          - warn: "The plan `{{plan}}` does not provide metadata on how many _phases_ the plan has!"
          - message: "The plan `{{plan}}` does not provide metadata on how many _phases_ the plan has!"
          - error: "for a plan to be implemented using the **implement-plan** prompt, you need to ensure the plan ({{plan}}) has set either `total-phases` or `phases` Frontmatter property!"
    - when: "!is_empty(frontmatter(plan, 'open-questions'))"
      then:
          - warn: |-
                the plan `{{parent_dir(plan)}}` has **{{ length(frontmatter(plan, 'open-questions')) }}** open question(s); resolve them in the spec, then remove `open-questions` from {{link(plan)}}:

                {{ as_ordered_list(frontmatter(plan, 'open-questions')) }}
          - error: "the plan `{{parent_dir(plan)}}` has unresolved `open-questions`; implementation will not start until they are resolved"
    - ensure_file: "{{log}}"
start:
    - when: "total-phases && phase > total-phases"
      then:
        - info: "every phase of `{{parent_dir(plan)}}` is already implemented"
        - break: { code: 0 }
    # Checked in `start` so every loop pass, not only the first, honors the
    # hold before an agent launches.
    - when: "stop-before-phase && phase >= stop-before-phase"
      then:
          - message: "⛔  `{{parent_dir(plan)}}` is on hold before phase **#{{stop-before-phase}}**; see the hold in {{link(plan)}}"
          - error: "the plan {{plan}} sets `stop-before-phase: {{stop-before-phase}}`; phase {{phase}} must not start until the hold is lifted"
    # A result left by an earlier attempt must never satisfy this one.
    - when: "frontmatter(log, 'phase-result')"
      then:
        - delete_frontmatter: ["{{log}}", "phase-result"]
    - message: "🎬  implementing phase **#{{phase}}** of `{{parent_dir(plan)}}` (**area:** {{ ctx.area || ctx.repo }}, **agent:** {{ctx.agent}}/{{ctx.model}}, **branch:** {{ctx.branch}}, **host:** {{ctx.hostname}})"
    # `start` (not `initialize`) because a loop re-enters each phase here; the
    # body renders the same message for the agent itself.
    - when: "frontmatter(log, 'message-to-agent')"
      then:
          - message: |-
                The previous phase's agent has passed a message to this agent:

                {{frontmatter(log, 'message-to-agent')}}
success:
    # A provider can exit 0 without finishing; only the agent's own result for
    # this phase, read from disk, may advance the plan.
    - set: { recorded: "{{ frontmatter(log, 'phase-result') || null }}" }
    - when: "!recorded || recorded.phase != phase"
      then:
        - error: "phase {{phase}} ended without recording its `phase-result` in {{log}}"
    - when: "recorded.status == 'blocked'"
      then:
        - error: "phase {{phase}} is blocked: {{ recorded.reason || 'no reason recorded' }} Prerequisite: {{ recorded.prerequisite || 'none recorded' }} (see `phase-result` in {{log}})"
    - when: "recorded.status != 'complete' || is_empty(recorded.checks)"
      then:
        - error: "phase {{phase}} recorded a `phase-result` in {{log}} that is not `status: complete` with its `checks`"
    - set_frontmatter: ["{{plan}}", "phase", "{{phase + 1}}"]
    - set_frontmatter: ["{{log}}", "completed-phase", "{{phase}}"]
    - when: "phase >= total-phases"
      then:
        - set_frontmatter: ["{{plan}}", "implemented", true]
        - set_frontmatter: ["{{plan}}", "completed-phase", "{{phase}}"]
        - set_frontmatter: ["{{log}}", "implemented", true]
        - when: "spec"
          then:
            - set_frontmatter: ["{{spec}}", "implemented", true]
            - set_frontmatter: ["{{spec}}", "implemented-by", "{{ctx.agent}}/{{ctx.model || 'default'}}"]
    - when: "commit-phase == true"
      then:
        - set:
            phase-commit-message: "{{ commit-message || 'Implement ' + basename(dirname(plan)) + ' phase ' + phase }}"
            phase-staged: "$(git add -A)::result::no-cache"
        - when: "phase-staged.ok && phase-commit-message"
          then:
            - set: { phase-commit: "$(git commit -S -m {{ phase-commit-message }})::result::no-cache" }
        # The commit records the work and the next-phase pointer together; a
        # refused commit leaves the work in place and the plan on this phase.
        - when: "!phase-staged.ok || !phase-commit || !phase-commit.ok"
          then:
            - set_frontmatter: ["{{plan}}", "phase", "{{phase}}"]
            - error: "the signed commit for phase {{phase}} failed; the work is left in the worktree and the plan stays on phase {{phase}}"
    - success: "Completed the implementation of <b>phase <yellow>{{phase}}</yellow></b> of the {{link(plan)}} plan (_on **{{ctx.hostname}}** host)"
    - message: "{{pass-icon}}  phase **{{phase}}** (_of {{total-phases}}_) of the plan `{{parent_dir(plan)}}` successfully completed ({{area}}, {{ctx.agent}}/{{ctx.model}})"
    - say: "Phase {{phase}} of the plan in the {{area}} {{ctx.area_description}}, was implemented successfully"
blocked:
    message: "💥  phase **{{phase}}** (_of {{total-phases}}_) was **blocked** because it has shell commands which were not approved for execution!"
failure:
    say: "Phase {{phase}} of a plan in {{ctx.area || ctx.repo }}, ran into problems!"
    message: "❌️  phase **{{phase}}** (_of {{total-phases}}_) failed in the plan `{{parent_dir(plan)}}` [repo: {{ctx.repo}}, agent: {{ctx.agent}}/{{ctx.model}}, host: {{ctx.hostname}}]: {{err.msg}}."
    effect: sad-trombone
loop:
    until: "phase >= total-phases"
    action: "increment(phase)"
---
::block when="total-phases"
# Implement Phase {{phase}} of {{total-phases}}
::end-block
::block when="!total-phases"
# Implement Phase {{phase}}

> ⚠️ there was no `total-phases` set on this plan! This metadata missing may indicate a problem
::end-block

::file "../_no_formatting.md"

::file "../_frontmatter_edits.md"

Your task is to implement phase {{phase}} of the plan found in '@{{area}}/{{plan}}'.

- check off tasks in the plan -- marked by GFM todos (aka., `[ ]`) -- once they are complete
    - don't wait until the end of the phase
    - marking tasks complete in real time allows graceful recovery of the implementation of the plan if anything were to go wrong with the initial implementation of the plan

::block when="spec"
> **NOTE:** this plan is based on the specification file: {{spec}}
::end-block

::file "../_headless-orchestration.md"

## Logging

You will log your implementation progress to: {{log}}

::block when="!file_exists(log) || (markdown_body_empty(log) && is_empty(frontmatter(log)))"
- the log file for this implementation has not been started yet
- add the following sections:
    - `# Implementation Log for {{parent_dir(spec)}} ({{total-phases}} phases)` for the logs title
    - `## Phase {{phase}}` for the log entries of this phase
- then add the following metadata:
    - set `spec` to "{{spec}}"
    - set `plan` to "{{plan}}"
    - set `implemented-by` to "{{ctx.agent}}/{{ctx.model}}"
    - set `started-phase` to "{{phase}}"
::end-block

::block when="file_exists(log) && (!markdown_body_empty(log) || !is_empty(frontmatter(log)))"
- the log file already has content from earlier work; keep it and append to it
- you'll need to add a new H2 section `## Phase {{phase}}` to the document for log entries during this phase of the implementation
::block when="phase > 1"
- do not read the entries of earlier phases: the plan is your guide, and anything an earlier phase needed you to know is in its message below. The log is a record you append to; the one part you may read is a `## Phase {{phase}}` section an earlier, unfinished attempt at this phase left
::end-block
::end-block

::block when="file_exists(log) && frontmatter(log, 'message-to-agent')"
### Message from the Previous Phase's Agent

The agent that implemented the previous phase left this message for you:

{{file_exists(log) ? frontmatter(log, 'message-to-agent') : null}}
::end-block

## Test Design Requirements

Before changing implementation code, map every behavior changed by this phase
to a concrete test. For regressions, first add or identify a test that fails
for the reported behavior and succeeds only after the fix.

For every changed behavior:

- test the public observable result, not implementation details
- include the original failing input exactly
- include relevant representation variants, such as native versus quoted
YAML values, missing versus present values, and boundary values
- assert dependent outputs and downstream state, not only the immediate value
- include negative/error behavior where malformed or invalid input is possible
- name the boundary the behavior depends on and choose the fidelity rung (F1/F2/F3) and tier
required by `rust-testing`; unit coverage alone
is insufficient when behavior crosses crate, CLI, filesystem, terminal, or
persistence boundaries
- log important details of your work to {{log}} under the `## Phase {{phase}}` section

When changing parsers, schemas, templates, prompts, or configuration-driven
behavior:

- add at least one end-to-end test using the real shipped artifact and normal
invocation path
- include a repeated read/write/read round trip when values are persisted

::file "../_input-robustness.md"

A broad test suite passing does not substitute for a targeted regression test.
Before declaring the phase complete, report the requirement-to-test mapping,
the exact targeted tests added, the broader gates run, and every skipped or
pre-existing failure.

::file "../_test-tiers.md"

## Completion

You are done when:

- all functionality defined in phase {{phase}} has been implemented
- all tests are passing (using `just test` in the {{ctx.current_package_area}} package area), and none is slow (see "A Slow Test Is a Failing Test")
- all tests meet the design requirements for testing (stated above)
- all lints are passing (using `just lint` in the {{ctx.current_package_area}} package area)
- all GFM tasks/todos in the plan have been completed (and have been marked as complete)
    - NOTE: you should mark tasks as complete as soon as you believe they are complete (e.g., implemented and any relevant tests suggest this is complete). Doing this allows an immediate feedback loop but also helps in recovering from a phase that didn't complete

### When the Test and Lint Gates May Be Skipped

`just test` and `just lint` are required unless the CI scope calculator shows
that this phase changed nothing any package reads. You do not decide that by
judgment; you decide it by running this from the repository root after all of
the phase's edits (including plan, log, and spec frontmatter) are saved:

```sh
git status --porcelain --untracked-files=all | awk '{print $NF}' \
  | xargs python3 scripts/ci/affected_scope.py
```

The uncommitted working tree is exactly this phase's changes, because each
earlier phase is committed when it succeeds.

- if the output has `"packages": []`, the gates may be skipped
    - record the command and its `packages` / `change_class` values in the log
      under `## Phase {{phase}}`, and state in your final summary that the
      gates were skipped and why
- in every other case run both gates, including when:
    - `packages` is non-empty: a "documentation" file such as a Markdown
      fixture, golden file, or `include_str!` target counts as source when
      compiled code reads it, and the calculator knows that while you may not
    - the command errors or its output cannot be read
    - you listed any file in `source_files_during_phase_{{phase}}`
- never skip a gate because the change is small, "only a rename", "only
  comments", or "only tests"; those all compile

### Plan and Log Frontmatter

- You must set the following Frontmatter properties to both the plan file ({{plan}}) and the implementation log ({{log}}):
    - `source_files_during_phase_{{phase}}` should be set to all source code files which were created or updated during this phase of the implementation; put an empty list (e.g., `[]`) if none
    - `docs_updated_during_phase_{{phase}}` should be set to all documentation files which were updated during this phase of the implementation; put an empty list (e.g., `[]`) if none
    - `docs_created_during_phase_{{phase}}` should be set to all documentation files which were created during this phase of the implementation; put an empty list (e.g., `[]`) if none
    - `skills_files_updated_during_phase_{{phase}}` should be set to all agent skill files which were updated during this phase of the implementation; put an empty list (e.g., `[]`) if none
    ::block when="ctx.is_monorepo"
    - set `packages` as a list of packages in the monorepo which were touched by the implementation in phase {{phase}}
        ::block when="phase > 1"
        - this is _not_ the first phase so be sure to _add_ the packages which were touched in this phase
        - the end goal when the plan is _fully_ implemented is to have this property represent the packages touched throughout all phases of the implementation
        ::end-block
    ::end-block

### Decisions Are Yours; the Human Reviews After Implementation

There is **no human in the loop between phases**. Every phase runs straight
into the next, and a human first looks at this work in the review that follows
the final phase. Never stop, pause, or wait for a sign-off, approval, or
ruling, even if the plan calls a step a "human gate" or a "sign-off": produce
the artifact, keep going, and let the review pick it up.

- when you meet a choice the plan does not settle, or find the plan or spec is
  wrong, choose the best option yourself, implement it, and keep going
- record each such choice by appending an item to the `decisions-for-review`
  list on the implementation log ({{log}}); keep the items earlier phases
  added. The first review reads this list. Each item is a YAML `|-` block,
  written without repo jargon, that states:
    - what you decided and what the plan or spec said
    - the alternatives and their trade-offs
    - what would need redoing if the reviewer picks another option
- do not add an item for something a repository rule already decides
  (verification scope, which test recipe ran, leaving cross-OS evidence to CI,
  not reformatting unrelated code, omitting tests of unchanged packages) or
  for the phase in which work landed; describe those in the log's narrative.
  Every item is something a reviewer must judge, so list only choices a
  reasonable author might reverse
- if later work depends on a decision a human might reverse, build it on your
  decision anyway; redoing it after review costs less than a stalled run
- the only reason to stop is that the phase **cannot be completed at all**
  because something outside this repository is missing: a credential, a
  host or service you cannot reach, or an action only the author can take
  (a merge, a production change, an account setup). Then fail the phase: say
  exactly what is blocked in your final output and in the log, and record a
  `blocked` result (see "Record the Phase Result")
- work you can do in this checkout is never a reason to stop, however large:
  code, tests, fixtures, workflows, docs, migrations, or rerunning a gate. A
  failing test, including one that guards older behavior this phase replaces,
  is work to finish, not a blocker. Keep going until it is done

### Handoff to the Next Phase

Set this property on the implementation log ({{log}}), never on the spec or plan:

- if something happened during the implementation that you think is important to know for the agent who will implement the next phase then set the `message-to-agent` property with that message and it will be passed to the agent; be sure you've provided enough context that what you're communicating is clear.
    - `message-to-agent` holds only your message: replace any message left by an earlier phase, and remove the property if you have nothing to pass on

::block when="spec"
### Spec Frontmatter

The following Frontmatter properties must be set on the spec file ({{spec}}):

::block when="!frontmatter(spec, '$schema')"
::file ../_set_spec_schema.md
::end-block
::end-block

::block when="phase == total-phases"
### Final Phase Metadata

After the work and gates are finished, set `source-code` and `documentation`
on the plan ({{plan}}) and log ({{log}}) to list the files created or updated
across all phases.
::end-block

### Record the Phase Result

The runner advances the plan only when the log ({{log}}) holds a
`phase-result` whose `phase` is the number {{phase}} (unquoted; the examples
below use 2). It removes any earlier result before you
start and owns the phase pointer, `completed-phase`, and the final
`implemented` flags; do not set those yourself.

After checking off the phase tasks and recording every required check, write
the result as your final file edit. Use a nonempty `checks` list with one
entry per required check. Each entry needs the command, its outcome, and
evidence such as the test count or a report path.

```yaml
phase-result:
  phase: 2
  status: complete
  checks:
    - command: just test
      outcome: passed
      evidence: "1,200 tests passed, zero slow tests"
```

For any check the affected-scope calculator exempts, use `outcome: scope-exempt`
and add `scope: { packages: [], change_class: <reported change class> }` to
the entry.

Record `status: blocked` only for a prerequisite outside this repository (see
"Decisions Are Yours"), never for work left in this checkout. The
`prerequisite` names what someone other than you must provide. Record the
problem and any work that finished, using an empty list when applicable.

```yaml
phase-result:
  phase: 2
  status: blocked
  reason: "The required verification command could not reach the test host."
  prerequisite: "Restore access to the test host."
  completed-work: []
```

**IMPORTANT:**

::block when="ctx.area && has_skill(ctx.area)"
- use the '{{area}}' skill during the implementation
::block when="phase == total-phases"
- do NOT move the spec directory into the `_completed` folder when the final phase is complete (that is done as a separate step which you are not responsible for)
::end-block
::end-block
- Do NOT commit or stage files to git, this will be done as a separate process.
- Report a summary of what you did including all the source files you changed.
- You do not need to run tests across the entire monorepo as this will take far too long. Only run the gates for the '{{ctx.current_package_area}}' package area plus the dependent-package tests described in "Test Scope", and skip the gates only as described in "When the Test and Lint Gates May Be Skipped".
- once the implementation is complete update the '{{ctx.current_package_area}}' if there were any notable changes needed in this skill
- you are running as part of a non-interactive session! Do not ask the user for feedback or permissions as they can not answer!

::file "../_finish-before-exit.md"

::file "../_test-scope.md"

::file "../_slow-tests-fail.md"

::file "../_os.md"
