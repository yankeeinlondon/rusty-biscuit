---
kind: fix
created: 2026-12-07
status: finalized-spec
area: claudine
owner: Ken Snyder <ken@ken.net>
packages:
    - claudine
    - claudine-cli
    - darkmatter
    - darkmatter-lsp
needs-rulings: false
reviewed: true
reviewed-by: codex/gpt-6.2-sol
reviewed-on: 2026-12-07
review-iterations: 2
implemented: true
depends-on:
    - 2026-12-06-one-state-passing-rule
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
implemented-by: claude/opus
ready: true
human-review: false
---

# YOLO approves no shell command

## The rule

An agent provider can ask for permission to use a tool during its session.
YOLO requests the provider's own permission bypass, where the provider and
session mode support it. Claudine separately approves the shell commands it
runs for a document, including sequence `shell:` tasks, `::shell` and
`::shell-block` directives, `$( … )` values, lifecycle `shell` actions, and
shell-valued lifecycle `set` actions.

The author ruled on 2026-12-07 that YOLO never grants Claudine shell approval,
that `--yolo` (including `-y`), `CLAUDINE_YOLO=true`, and
`yolo: true` in frontmatter all request the same provider behavior, and that
the frontmatter setting passes from a document to the documents it calls.

| Setting | Requests provider permission bypass | Grants Claudine shell approval |
| --- | --- | --- |
| `--yolo` or `-y` | Yes, for the invocation's provider launches | No |
| `CLAUDINE_YOLO=true` | Yes, for the invocation's provider launches | No |
| `yolo: true` | Yes, for a launch from that document and from the documents it calls | No |

An enabled flag or environment setting still requests bypass when the active
prompt document has `yolo: false`. An absent, null, or false document value
leaves the invocation setting in effect. A shell-only sequence has no
provider to launch. Keep the provider's existing support checks and continue
to report whether the provider actually received the bypass.

## The defect

Currently the flag and its environment equivalent also supply an automatic
answer to Claudine's own shell prompt. Frontmatter `yolo: true` supplies no
such answer. A caller who adds `--yolo` to let an agent work unattended
therefore also grants one-time shell approvals for commands that would
otherwise need the caller's consent.

The frontmatter setting also stops at the document that wrote it. The shared
registration schema declares it `boolean(isolated)`, so `yolo: true` on a
sequence reaches none of its tasks, and every unattended prompt has to repeat
it.

### Reproduction

[The sequence](./reproduction/sequence.yaml) sets `yolo: true` and has one
shell task, `git --version`. Copy it into a scratch directory outside any
repository and run it with isolated user configuration and no saved shell
rules. The repository containing this spec already allows Git commands.
Use a nonterminal stdin and clear any inherited `CLAUDINE_YOLO` before
running the first two commands. This example uses a POSIX shell.

```sh
claudine sequence sequence.yaml </dev/null                      # exit 1
claudine sequence sequence.yaml --yolo </dev/null               # exit 0, prints the version
CLAUDINE_YOLO=true claudine sequence sequence.yaml </dev/null   # exit 0, prints the version
```

These were the observed outcomes on the binary installed on 2026-12-05.
In the first run Claudine reported that `git --version` required approval
and that no approval handler was available. The other two ran the command
without asking. After the fix, all three fail before the task starts. With
`exact git --version` in the user's `permissions.shell-commands`, all three
succeed. The reproduction isolates the shell decision. A prompt that
launches a provider is needed to verify the provider behavior.

### Cause

In the Claudine CLI, [`apply_composition_shell_overrides`](claudine/cli/src/commands/wrap/harness_orch/shell_options.rs)
configures the shell prompt for composition. The flag and environment
setting make it replace the normal prompt with an unconditional allow-once
handler. The frontmatter setting reaches provider launch through a different
path.

The Claudine CLI's [`admit_deferred_graph`](claudine/cli/src/commands/wrap/sequence/task_run.rs)
checks a task whose target becomes known after a sequence starts. It drops
the requirement to use the sequence's recorded approvals when the flag or
environment setting is enabled. Removing the automatic answer alone would
leave that approval window open in runs that can prompt.

## The fix

Remove the automatic approval handler and the function that installs it.
Use the normal approval options at every caller, including a shell
substitution that supplies a sequence source, prompt preparation, lifecycle
shell checks, and nested sequence discovery. Keep the deferred task check
bound to the sequence's recorded approvals for every YOLO setting. If the
target would need a new approval, report `shell/failed` with
`err.detail.reason == 'approval_closed'` before its initializer or command
runs, even with a terminal attached.

Use the [existing shell approval policy](claudine/docs/topics/pre-flight-checks.md#approval-policy).
The built-in blacklist refuses first. A matching `!` exclusion removes
approval from configured allow rules. Otherwise those rules may cover the
command. For a repository rule to grant approval, the source document's
repository must allow the command in both the committed configuration and the
working copy. If a command still needs a decision, use a matching decision
from this run or ask the caller when the approval window is open and both
stdin and stderr are terminals. The same conditions apply to prompts before
interactive and non-interactive provider launches.

Preserve the existing timing. A known sequence graph is audited before its
tasks execute, including nested sequences, group members, referenced prompt
documents, and guarded lifecycle actions. A sequence source produced by a
shell substitution needs approval before the substitution runs, since the
result supplies the graph. After the graph's approval window closes,
rereads and deferred targets use the approvals already recorded. A `proxy`
or `prep` that has its own approval pass under the current flow-control
rules still uses the normal policy there. Keep dry runs passive.

> **Reader's note.** A sequence can discover a task after other work has
> already run. Keeping the recorded approval check in place prevents a late
> prompt or grant at that point. At the earlier approval pass the caller
> can still approve a specific command or a typed command shape, so
> commands with values filled in later keep their existing approval path.

### The frontmatter setting passes down

Remove `isolated` from `yolo` in the [shared registration schema](claudine/registration/shared.yaml).
The setting then follows the precedence that
`2026-12-06-one-state-passing-rule` defines for every property, with nothing
specific to YOLO, wherever a parent reaches a child: a sequence task, a
`proxy` or `prep` hand-off, and a transclusion. From highest to lowest:

1. the flag or the environment setting, for the whole invocation
2. `with: { yolo: … }` on the call
3. the child's own authored `yolo`
4. the parent's `yolo` at the point of the call

```yaml
# pipeline.yaml
kind: sequence
yolo: true
sequence:
    - name: implement
      prompt: ./implement.md      # authors no `yolo`: launches with the bypass
    - name: rulings
      prompt: ./rulings.md        # authors `yolo: false`: stays supervised
    - name: summary
      prompt: ./summary.md        # whatever it authors, this call turns it off
      with: { yolo: false }
```

- A child that authors `yolo: false` keeps it under a `yolo: true` parent,
  and a child that authors `yolo: true` keeps it under a `yolo: false`
  parent. Only a child that leaves `yolo` unset, or authors `null`, takes the
  parent's value.
- A child that received the setting passes it on to its own children. A
  document that wants its value to go no further declares
  `yolo: boolean(isolated)` in its own `$schema`: isolation is decided by
  the sender.
- The setting is read for the launch from the document's effective state,
  on the first launch and on a retry, resume, or proxy launch.

> **Reader's note.** `2026-12-06-one-state-passing-rule` lists `yolo` among
> the run controls the shared schema isolates, and tells a router to pass it
> in `with:`. The author's ruling here changes that one entry. The other
> isolated run controls stay as that spec leaves them, and this fix is
> implemented after it.

Audit the internal `prompts/` trees for a document that sets `yolo: true`
and reaches, by task, hand-off, or transclusion, an interactive or otherwise
supervised child that leaves `yolo` unset. Give each such child an authored
`yolo: false` in this change, and list them in the implementation log. No
prompt has `yolo: true` removed because a parent now supplies it.

### Preparing an unattended run

Run the document on a terminal and choose a saved approval offered for each
command, such as **Allow this exact command** or **Allow this command
shape**. **Allow once** lasts only for the current run. Alternatively, add
a rule to the user configuration ahead of time. Edit `~/.darkmatter.yaml`
when it holds the `permissions` mapping. When it points to another file,
edit the referenced file, typically `~/.claudine/config.yaml` after Claudine
setup.

```yaml
permissions:
    shell-commands:
        - exact git --version
```

This rule covers the reproduction. A later sequence task whose command
contains placeholders may need a typed `template` rule instead, even if
today's rendered text matches an exact rule. A matching exclusion still
requires a decision. [Saved approvals and command shapes](claudine/docs/topics/pre-flight-checks.md#user-prompt)

Audit the internal `prompts/` trees and the `just` recipes that launch
them, including composed fragments and referenced tasks. The implementation
log should list the documents and commands reached, the rule or approval
each needs, and whether the rules at the source already cover it. Identify
which unattended recipes need new approvals rather than counting every use
of `-y` as a break. Keep the provider flag where the recipe needs the
provider bypass. Use the existing configuration or saved prompt choices
for migration.

For example, `prompts/_implement/implement-plan.md` can run `git add`
followed by `just commit` or `git commit`. The repository already allows
Git and Just through its permission rules when those rules apply to the
source. A caller elsewhere should use the rules for the commands and task
shapes their own run actually reaches. This fix adds no compatibility
switch or broad allow rules to shipped configuration.

### Errors and editor support

When Claudine's preflight has an open approval window but cannot ask for a
needed decision, retain `shell/not-approved/non-interactive` and
`err.detail.reason == 'approval_required'`. When the launch path already
knows that YOLO requested provider bypass, add the optional boolean
`err.detail.provider_bypass_requested: true`. Add this fact before the
diagnostic is rendered, without threading YOLO through policy or evaluating
frontmatter early to determine it. An earlier refusal with unresolved launch
settings still gets the regular approval guidance. Refusals for a frozen
approval window, changed command text, dry run, blacklist, or explicit
denial keep their own established guidance.

Declare the optional fact in [Darkmatter's shell refusal template](darkmatter/user-events/shell/not-approved/event.md)
and have the template explain that YOLO applies to provider permissions.
Keep the applicable remedy from the same template, such as approval on a
terminal or a rule that can cover the command. Preserve any reported
exclusion and its remedy. The producer supplies the fact, while the template
supplies the words used in terminal output, structured reports, and lifecycle
handlers. Extend the producer contract and publish the updated detail schema
so DMLS can complete the field and check its type. Existing handlers can
still match the refusal by code and reason.

Document an example for an author handling a missing approval in a lifecycle
`failure` action. The check works whether or not the optional fact is set.

```yaml
failure:
    - when: "err.code == 'shell/not-approved/non-interactive' && err.detail.reason == 'approval_required'"
      warn: "Review shell approval for {{ err.detail.command }} before running again."
```

### Documentation

Update the Claudine README overview and its sequence, composition, preflight,
frontmatter, flow-control, and wrapped-execution guides. Use the preflight
guide for the corrected table and the unattended example. Correct the
Darkmatter permissions guide's reference to `--yolo` as a shell grant.
Review other non-research guides and caller skills for the same claim.

Describe the inheritance of `yolo` in the frontmatter, composition, and
sequences guides, with the example of keeping one task supervised.

Update the `yolo` description in the shared Claudine registration schema,
including the description shown in the editor. Regenerate the shipped
schemas and update the Claudine repo skill and the `use-claudine` caller
skill. Run `just publish-skills` in Claudine after updating the caller
skill sources.

## Acceptance criteria

1. The reproduction runs with an isolated user configuration. Every
   invocation exits `1` with `shell/not-approved/non-interactive` before
   dispatching the command. With `exact git --version`, each exits `0` and
   runs the command.
2. In `compose`, `inline-compose`, and a sequence that launches a referenced
   prompt, exercise the three YOLO forms independently. Use the Claudine
   CLI's process fixture to isolate configuration and record launches with
   a provider stand-in. For a permitted command, verify that the launch
   requests the provider's bypass and that the command
   runs. For an unapproved command, verify that neither the command nor
   its provider launches. Compare with a run that requests no bypass.
3. Exercise a shell substitution that supplies a sequence source and a
   known nested sequence task. An unapproved command is refused in both
   cases. In the nested case verify that no earlier task executed. For a
   target discovered after the sequence started, extend the existing
   deferred-target test to run with `--yolo`. Verify that the target's
   initializer and unapproved command do not run, and that the existing
   refusal for a closed approval window is preserved.
4. Use the existing scripted prompt test path to verify that an open
   approval window offers the same eligible choices with YOLO and honors
   the caller's answer. Verify that the built-in blacklist still wins
   over an approval, and that a matching exclusion still removes
   configured pre-approval. Keep these checks in process, with no terminal
   window or real provider.
5. Assert the unchanged diagnostic code and reason, the optional typed fact
   when bypass was requested, and the template's user-facing guidance.
   Check DMLS completion and validation for that field and the revised
   frontmatter description. Verify the unchanged reason for a command
   refused after the approval window closes.
6. A sequence that sets `yolo: true` launches a referenced prompt that does
   not set it with the bypass requested. The same holds through a `proxy`
   hand-off and a nested sequence. A child that authors `yolo: false`, and
   a task called with `with: { yolo: false }`, launch without it. A child
   that authors `yolo: true` keeps it under a parent that authors `false`.
   A sender whose schema isolates `yolo` passes nothing. A dry run predicts
   the same launch settings.
7. Inspect the approval paths for any remaining decisions that depend on
   YOLO. The handler that answers automatically is gone. The implementation
   log records the impact on unattended runs, and the docs, schemas, and
   skills reflect the new rule. Run the Claudine L1 suite and lint with
   `just test` and `just lint`. Verify the changed Darkmatter event catalog
   and run the targeted event and editor checks for the updated contract.