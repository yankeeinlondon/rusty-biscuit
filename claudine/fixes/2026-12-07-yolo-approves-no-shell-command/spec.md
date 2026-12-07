---
kind: fix
created: 2026-12-07
status: draft-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
    - claudine
    - claudine-cli
needs-rulings: false
reviewed: false
review-iterations: 0
implemented: false
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
---

# YOLO approves no shell command

## The rule

Two different things can ask for permission during a Claudine run, and YOLO
answers only one of them.

- **The agent** asks its provider for permission to use a tool. YOLO turns on
  the provider's own permission bypass, so the agent is not stopped.
- **The document** contains shell commands that Claudine itself runs:
  `::shell`, `$( … )`, and lifecycle `shell` actions. Claudine finds every
  one of them before anything runs. A command the caller's allow rules do
  not cover is shown to the caller, one at a time, to approve or deny. For
  a sequence this happens once, before the first task, so that no approval
  can be missing hours into the run.

The author's rulings, given on 2026-12-07:

1. YOLO never approves a shell command. It is not an answer to the second
   question in any form.
2. `--yolo`, `CLAUDINE_YOLO`, and `yolo: true` in a document's frontmatter
   mean the same thing.

## The defect

Today `--yolo` and `CLAUDINE_YOLO` answer both questions, and frontmatter
`yolo: true` answers only the first.

| Form | Provider permission bypass | Approves the document's shell commands |
| --- | --- | --- |
| `--yolo`, `-y` | yes | **yes, every command not on the built-in blacklist** |
| `CLAUDINE_YOLO` | yes | **yes, the same** |
| `yolo: true` in frontmatter | yes | no |

So a document author who writes `yolo: true` and a caller who passes `--yolo`
get different runs, and a caller who passes `--yolo` to let an agent work
unattended has also, without being asked, approved every shell command the
document and every document it calls contain.

### Reproduction

[The sequence](./reproduction/sequence.yaml) sets `yolo: true` and has one
task, `git --version`. This repository's own rules allow every `git`
command, so copy the file to a scratch directory outside the repository,
where no rule covers it, and run it there with no terminal attached:

```sh
claudine sequence sequence.yaml </dev/null                      # exit 1
claudine sequence sequence.yaml --yolo </dev/null               # exit 0, prints the version
CLAUDINE_YOLO=true claudine sequence sequence.yaml </dev/null   # exit 0, prints the version
```

Observed on the `claudine` binary installed on 2026-12-05. The first run is
refused before the task starts:

```text
pre-flight shell approval failed: Shell command 'git --version' … requires
approval but no approval handler is available.
```

The second and third run the command without asking. After the fix all three
are refused the same way, and all three run once the command is allowed.

### Cause

`apply_composition_shell_overrides` in
`claudine/cli/src/commands/wrap/harness_orch/shell_options.rs` receives the
command-line YOLO flag and, when it is set, replaces the approval handler
with `YoloApprovalHandler`, which approves whatever it is asked about. The
frontmatter `yolo` never reaches that function, which is why the two forms
differ.

The documentation describes this behavior as intended, so it is wrong in the
same way:

- `claudine/docs/cli/sequence.md`: `--yolo` "approves every shell command
  during preflight without prompting"
- `claudine/docs/topics/pre-flight-checks.md`, approval policy: an undecided
  command is settled by "the prompt (or `--yolo`)"
- `claudine/docs/topics/frontmatter-properties.md` and
  `claudine/docs/topics/composition.md`: frontmatter `yolo` "does not approve
  Claudine's own shell pre-flight; only `--yolo` or `CLAUDINE_YOLO` do that"
- the `use-claudine` caller skill: "`--yolo` approves everything for one run"

## The fix

1. **Remove the shortcut.** No form of YOLO installs an approval handler or
   otherwise decides a shell command. `YoloApprovalHandler` is deleted.
   Shell approval is decided only by the existing policy: the built-in
   blacklist, the caller's and the repository's `permissions.shell-commands`,
   a decision already made in this run, and the caller's answer at the
   prompt.
2. **One meaning for the three forms.** `--yolo`, `CLAUDINE_YOLO`, and
   frontmatter `yolo: true` each request the provider's permission bypass and
   nothing else. The existing precedence between them is kept.
3. **Nothing else about approval changes.** The prompt, its choices, where an
   "always allow" choice is saved, the once-per-sequence timing, and the
   refusal without a terminal (`shell/not-approved/non-interactive`) stay as
   they are.

### What a caller does instead

An unattended run needs its commands allowed before it starts. There are two
ways, both existing:

- Run the document once on a terminal and choose one of the "always allow"
  answers for each command. The rule is saved to the caller's own
  configuration and covers later runs, with or without a terminal.
- Write the rules by hand:

    ```yaml
    # ~/.darkmatter.yaml
    permissions:
        shell-commands:
            - exact just commit
            - template git add {{ string }}
    ```

### What this breaks

Every run that relied on `--yolo` to approve shell commands now asks, or
fails without a terminal, until the commands are allowed. There are no users
outside this repository, so the change is made outright, with no transition
flag. The implementation finds and reports what is affected here:

- About fifteen files under `prompts/` contain a shell command. The implementation
  log lists, for each, the commands a caller must allow. Known so far:
  `prompts/_implement/implement-plan.md` runs `git add {{ctx.repo_root}}`
  and `just commit` after each phase, or `git add ..` and
  `git commit -m "{{commit-message}}"` when a commit message is passed.
  This repository's `.darkmatter.yaml` already allows `prefix git` and
  `prefix just`, so those four are covered here without YOLO.
- `just` recipes pass `-y` or `--yolo` to `claudine` in about nineteen
  places. Each keeps the flag for the provider bypass; none is edited to add
  approvals.
- No prompt and no recipe is changed to work around the fix. A prompt whose
  commands a reasonable caller would refuse to allow is reported in the
  implementation log, not rewritten.

### Errors

A caller who passes `--yolo` and is then refused must be told why in the
terms of the rule above. When a run is refused with
`shell/not-approved/non-interactive` and a YOLO form was in effect, the
explanation says that YOLO does not approve shell commands and names the two
ways to allow one. This is detail on the existing code (a boolean such as
`err.detail.yolo`), not a new code, so existing handlers keep matching. The
DMLS guardrails for that code learn the new detail field.

### Documentation

- Correct the four passages listed under "Cause" so that each states the
  rule, and remove `--yolo` from the approval policy's last step.
- `claudine/docs/topics/pre-flight-checks.md` gains a short section, "What
  YOLO does and does not approve", with the two questions, a table like the
  one above showing the corrected behavior, and the example of allowing a
  command for an unattended run.
- `claudine/docs/topics/wrapped-execution-switches.md` and
  `claudine/docs/cli/sequence.md` describe `-y` as the provider's bypass only.
- Search every non-research page under `claudine/docs/` and `darkmatter/docs/`
  that mentions YOLO and correct any that repeats the old behavior.
- Update the `use-claudine` caller skill (its fifth fact, its gotchas, and
  `cli.md` and `composition.md`), then `just publish-skills`. Update the
  `claudine` repo skill where it describes shell approval.

## Acceptance criteria

1. All three commands of the reproduction exit non-zero with
   `shell/not-approved/non-interactive` when `git --version` is not allowed,
   and none runs the command.
2. With a rule that allows `git --version`, all three commands of the
   reproduction run it and exit `0`.
3. A test for each of `--yolo`, `CLAUDINE_YOLO`, and frontmatter `yolo: true`
   shows the same two outcomes: the provider's bypass is requested, and an
   unallowed shell command is not approved. This covers `compose`,
   `inline-compose`, and `sequence`, and a command in a nested sequence and
   in a document a `prompt:` task names.
4. On a terminal, with any YOLO form set, an unallowed command is asked about
   exactly as it is without YOLO. A test drives the prompt and asserts the
   question was asked.
5. The built-in blacklist still refuses its commands under every YOLO form.
6. `YoloApprovalHandler` no longer exists, and no code path passes a YOLO
   value into shell approval.
7. The refusal's explanation, when a YOLO form was in effect, says that YOLO
   does not approve shell commands. A test asserts the detail field and that
   the code is unchanged.
8. The implementation log lists every file under `prompts/` with a shell
   command and the rules a caller needs for it.
9. The documentation and skills above are corrected, and a search of the
   non-research docs finds no statement that YOLO approves a shell command.
   `just test` and `just lint` pass in `claudine/`.
