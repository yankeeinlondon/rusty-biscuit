---
kind: topic
area: schema
---

# Schema Validation

Schema validation checks a document's frontmatter, or a whole YAML document,
against the schema that applies to it: the baseline, the document's own
`$schema`, and any schema trigger that matches it. `md schema validate`
reports the result on the command line, and the `DarkmatterSchemas` library
API does the same for a program. How the effective schema is assembled, the
command's flags, output formats, and exit codes are described in
[Schema Definition](./definition.md#cli-md-schema-validate). A prompt that
Claudine runs is judged by when Claudine needs each value; see
[Validating a Claudine prompt](#validating-a-claudine-prompt).

## What is prepared ahead and what runs per validation

The schemas compiled into Darkmatter are prepared before any process runs:
the baseline, the global catalog, and the shipped kind definitions are read
from Darkmatter's [shipped artifact](./definition.md#the-shipped-artifact),
and a host such as Claudine reads its [prepared trigger
bundle](./definition.md#prepared-bundles) from its own. A validation still
does the work only the document can decide: it finds and matches triggers,
resolves the document's own `$schema` and any trigger read from disk, merges
the layers, and compiles the merged schema into a validator.

That validator is cached for the rest of the process under the identity of
the layers it was merged from, so the next document with the same baseline,
triggers, and `$schema` reuses it instead of compiling again. For example,
`md schema validate notes/*.md` over fifty notes that all match one trigger
and declare no `$schema` compiles one validator, not fifty. See
[Validator Cache](./definition.md#validator-cache) for what makes two
identities differ.

## Validating against a schema with slots

A schema whose values come from `{{ … }}` [slots](./schema-slots.md) is a
**template**, and a template is never what a document is validated against.
Validation first resolves it, evaluating each slot under the read approvals,
and checks the document against the **resolved** schema:

```sh
md schema validate provider.md
# resolves the slots of provider.md's schema, then checks provider.md
```

When the template cannot be resolved (a read nobody approved, a denied read,
a slot that failed), the document gets the slot's classified diagnostics, such as
`schema/not-approved/non-interactive`, instead of a verdict, and `md schema validate` exits `1` with the
file's check unavailable (`error: slots`). A schema missing its loaded values
never makes a document look valid.

Validating the schema file itself resolves it too, through the same approval
gate: every slot in the file runs (template constraints and template types,
including slots in named types the file's `$schema` does not use), and the
resolved schema is then checked. There is no mode that passes a template
without running it, because a template's slots decide whether it is valid:

```sh
md schema validate schemas/provider.yaml
# resolves every slot in provider.yaml, then checks the resolved schema
```

A template type whose data returns something that is not a type definition,
a refused or unapproved read, or a slot that fails makes the check
unavailable: exit `1`, `error: slots`. See
[`md schema validate`](../../cli/schema.md).

Which commands resolve, and with which approvals, is in
[When a slot is evaluated](./schema-slots.md#when-a-slot-is-evaluated); the
diagnostic codes are in [Failures](./schema-slots.md#failures).

## Validating a Claudine prompt

A prompt that Claudine runs is not finished when you write it. Claudine
checks its frontmatter twice: at **launch**, before the agent starts, and at
**completion**, after the agent returns. A `required` property is due only at
completion unless it is also `eager`, because a lifecycle action or (for an
inline prompt) the agent itself can still write it during the run. See
[`eager`](simplified-schema/docs/topics/global-type-constraints.md#eager)
for the timing rules.

`md schema validate` therefore judges a recognized Claudine prompt in one of
two views:

| View | Select it with | What it answers | A missing `required` property |
| --- | --- | --- | --- |
| run | the default | "Can a caller launch this prompt?" | a warning, never a failure |
| composed | `--composed` | "Is this finished prompt complete?" | a problem; the file fails |

```mermaid
flowchart LR
    Doc["Markdown file"] --> Q{"claudine host selects it<br/>as a prompt?"}
    Q -->|no| Normal["normal validation<br/>(--composed changes nothing)"]
    Q -->|yes| Flag{"--composed?"}
    Flag -->|no| Run["run view:<br/>launch check + warnings"]
    Flag -->|yes| Done["composed view:<br/>every required present and valid"]
```

### Which documents are Claudine prompts

A Markdown document is a Claudine prompt when the registered `claudine`
host selects it with one of its prompt triggers: the compose prompt trigger
(`schemas/composition.yaml`, the documents `claudine compose` runs) or the
inline prompt trigger (`schemas/inline-composition.yaml`, the documents
`claudine inline-compose` runs). A document that one of Claudine's sequence,
task, group, or group catalog triggers also selects is a container, not a
prompt, and validates normally.

Recognition needs Claudine's [host registration](../host-registration.md).
Without it, under `--disable schema-triggers`, and for ordinary Markdown,
YAML documents, and documents another host selects, `md schema validate`
behaves exactly as it does for any other file, with or without `--composed`.

### The run view (default)

The run view checks the stored frontmatter the way Claudine checks it at
launch, with no caller. Nothing is run: no lifecycle action, no
interpolation, and no shell command.

- **Values that are written** are checked against their declarations as
  usual. A type or constraint problem fails the file.
- **A missing `required; eager` property** is an input the caller supplies
  at launch, for example as `spec=…` on the `claudine` command line. Its
  absence is a `parameters/missing` **warning**.
- **A missing `required` property that is not `eager`** is never reported as
  missing. Instead, Darkmatter reads the document's lifecycle stacks (without
  running them) to see whether anything writes the property before the
  completion check. When it cannot show that something does, it reports an
  `output/required-property` **warning** at the property's declaration under
  `$schema`. An inline prompt whose `prompt` text names the property as a
  whole word leaves it to the agent, and gets no warning.

The warning points at the line that declares the property, wherever the
document's `$schema` puts it:

| The property is declared | The warning points at | Related location |
|---|---|---|
| Directly under `$schema` (`ticket: string(required)`) | the `ticket` key | none |
| In one alternative of a root union (`$schema:` followed by a list of mappings) | the `ticket` key in the alternative the document can still match | none |
| In a referenced file (`$schema: ./ticket.yaml`) | the `$schema` line | the `ticket` key in `ticket.yaml`, inside the matching alternative when that file's root is a union |
| In one file of a list of references (`$schema: [./a.yaml, ./ticket.yaml]`) | the list entry `./ticket.yaml` | the `ticket` key in `ticket.yaml` |
| In the baseline or a trigger | the document, with no line | none |

```yaml
---
agent: claude
kind: review
$schema:
  - ./draft.yaml
  - ./review.yaml    # warning: output/required-property, related to review.yaml
---
```

Warnings never fail a file: a run whose only findings are warnings exits
`0`.

```yaml
---
agent: claude
$schema:
  agent: string
  spec: string(required; eager)
  ticket: string(required)
---
Review it.
```

```text
$ md schema validate review.md
- ✔ the document review.md …
    - warning [parameters/missing] …
    - warning [output/required-property] The required property `ticket` may be missing at completion. Supply it at launch, set it in a lifecycle action that runs before completion, or mark it eager so the caller is asked for it.
      ▶   ticket: string(required)
          ^^^^^^^^^^^^^^^^^^^^^^^^
```

The first warning is for `spec`, which a caller must pass at launch; the
second is for `ticket`, which is due at completion and which nothing in the
document writes. Adding `start: [{ set: { ticket: T-1 } }]` clears the
`ticket` warning, and so does writing a `ticket` value.

A written value counts as present at launch even when it is a template, as
long as text surrounds the `{{ … }}` (`ticket: "T-{{ n }}"`) or it is a
`$( … )` shell expression: rendering it always produces a value. Only a
value that is entirely one `{{ … }}` (`ticket: "{{ issue }}"`) can render to
nothing, so it is still judged as possibly missing.

A `key=value` assignment is a value the caller supplied:

```sh
md schema validate review.md spec=./spec.md ticket=T-1   # no warnings, exit 0
```

### The composed view (`--composed`)

`--composed` validates a prompt that has already run, such as the document
an inline prompt left behind, as the finished artifact Claudine's completion
check reads. Every `required` property must be present and valid in the
stored frontmatter. Nothing is run and no completion analysis is done, so
there are no `output/required-property` warnings.

```sh
md schema validate --composed review.md
# fails (exit 1) while `ticket` is missing or is not a string
```

Because the composed view judges only what is stored, a `key=value`
assignment cannot be combined with it. When any argument is a recognized
prompt, `--composed` with an assignment refuses the whole run before
validating anything: exit `2`, with one `parameters/invalid-value` record per
assignment whose `detail.reason` is `composed_setter`. Remove the assignment,
or drop `--composed` to check the prompt as a caller launches it.

### From a program

`DarkmatterSchemas::validate_prompt_summarized(&markdown, view)` runs the same
two views. `PromptView::Composed` returns the finished-artifact verdict;
`PromptView::Run { authored, lifecycle, mode }` returns the launch verdict
together with the missing caller inputs (`caller_inputs`) and the completion
findings (`findings`), each with the byte range of its declaration.
`registered_prompt_mode` (in `darkmatter::lifecycle::prompt_completion`)
tells whether, and in which mode, the selected host runs a document as a
prompt.
