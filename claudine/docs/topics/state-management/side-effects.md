---
kind: canonical-documentation
---
# Side Effects

A **side effect** is an operation that changes something: a value held in memory, a Markdown file, a log, or a remote service. For example, a workflow might mark a document as `done` after an agent finishes its task.

Darkmatter, the library that processes Markdown for Claudine, provides these operations. Claudine decides when to call them as part of a workflow. This page explains the available operations, their limits, and how to inspect them.

## View the available operations

Run:

```sh
claudine context --side-effects
```

This command **only displays documentation**. It does not run the operations, change files, or send requests. The report groups operations by purpose and shows each one's signature, description, and safety classification. When the terminal is at least 70 columns wide it also shows an `Example` column.

The two columns answer different questions:

- **Capability** is the signature, written with placeholder parameter names: `set_frontmatter(file, prop, value)` says the operation takes a file, a property name, and a value. An operation with more than one form, such as `ensure_file(file)` and `ensure_file(file, content)`, has one row per form.
- **Example** is a concrete call written as one YAML list item, ready to paste into a lifecycle event's list:

  ```yaml
  start:
    - ensure_file("new.txt", "hello")
    - set("ready", true)
  ```

  YAML ends a plain value at `: ` or ` #`, so an example containing either is printed as a block value instead. Paste it as shown:

  ```yaml
  start:
    - |-
        merge_frontmatter("d.md", {"owner": "ken"})
  ```

The report also lists the lifecycle `shell(command)` action, in its own `Shell` group with the `ShellCommand` safety class. It is not a Darkmatter side effect; it appears here so the call form is shown beside the operations. Its example, `shell('echo ' + ctx.current_package_area)`, builds the command from an expression. Before any event runs, Claudine resolves that expression once, for example to `echo claudine`, and asks for approval of exactly those bytes. Only the approved bytes run. A command that reads a value known only when the event runs, such as `seq.index`, is refused with `lifecycle/not-allowed/shell-call`; write it as a `shell:` mapping instead.

An operation appearing in the report does not mean a particular workflow is allowed to use it. The caller's configuration and permissions still apply, and so do the event's rules: for example, `initialize` runs no shell command.

## When side effects run

The [expression engine](expression-engine.md) reads values and calculates results. The side-effect engine changes state. Reading a document's `status` is an expression; saving a new `status` to the file is a side effect.

Claudine can invoke side effects at **lifecycle events**: points in a workflow such as its start or successful completion. For example, this configuration updates `state.md` when the workflow succeeds:

```yaml
success:
  - set_frontmatter: ["state.md", "status", "done"]
```

Here, `success` holds a list of actions, run in order. `set_frontmatter` changes a property in the YAML metadata block at the top of the named Markdown file. If its frontmatter contains `status: in-progress`, the action replaces that value with `status: done`.

See [Lifecycle: Side-Effect Actions](../flow-control/lifecycle.md#side-effect-actions) for how to configure these actions.

The responsibilities are separate:

- **Darkmatter** implements the operations and enforces the engine's limits.
- **Claudine**, or another application using Darkmatter, chooses when to call them and supplies their configuration.
- **The context report** describes them without executing them.

Darkmatter's document composition pipeline does not invoke this effects engine. That is a specific boundary, not a promise that all composition is free of side effects: composition also supports shell execution. See [Composition](../composition.md) for that broader workflow.

## What you can change

### Values held in memory

`set(key, value)` changes a top-level value in the caller's runtime state and returns the previous value, or `null` if the key was absent. It does not write the value to disk.

This differs from `set_frontmatter`, which saves a change to a Markdown file. In Claudine lifecycle YAML, write an in-memory update as the call `set('ready', true)` or the mapping `set: {ready: true}`; the call's first operand must be a literal key name. See [Lifecycle](../flow-control/lifecycle.md) for the action syntax.

### Markdown frontmatter

Frontmatter is the YAML metadata between `---` lines at the start of a Markdown file. These operations change that metadata:

| Operation               | What it does                                                                                        |
|-------------------------|-----------------------------------------------------------------------------------------------------|
| `set_frontmatter`       | Sets one property and returns its previous value, or `null`.                                        |
| `merge_frontmatter`     | Merges an object's properties into frontmatter and returns the merged object. The merge is shallow. |
| `delete_frontmatter`    | Removes a property and returns its previous value, or `null`.                                       |
| `increment_frontmatter` | Adds one to a number and returns the new number. A missing property becomes `1`.                    |
| `decrement_frontmatter` | Subtracts one from a number and returns the new number. A missing property becomes `-1`.            |
| `append_frontmatter`    | Adds a value to the end of an array and returns the updated array.                                  |
| `prepend_frontmatter`   | Adds a value to the beginning of an array and returns the updated array.                            |

`set_frontmatter` takes a file, a property name, and a value. The value may
be null: that stores an explicit null rather than deleting the key. Use
`delete_frontmatter` when the key itself should disappear.

```yaml
success:
  - set_frontmatter: ["state.md", "reviewer", null]
```

`merge_frontmatter` takes only a file and an object; there is no property-name
argument. For example, if frontmatter declares
`changes: { status: done, reviewer: null }`, the following action merges those
two properties. A scalar or list in place of that object is rejected.

```yaml
success:
  - merge_frontmatter: ["state.md", "{{ changes }}"]
```

When a Claudine lifecycle action or sequence `side_effect:` writes a value
with `set_frontmatter`, `merge_frontmatter`, `append_frontmatter`, or
`prepend_frontmatter`, that value was produced by evaluating the action, so it
is **data**. Each string in it that contains `{{` or `$(` is written as a
Darkmatter literal token, and the next run reads it back as the exact text
instead of scanning it as a template:

```yaml
success:
  - set_frontmatter: ["doc.md", "note", "{{ frontmatter('log.md', 'message') }}"]
```

If `log.md` holds `message: see {{…}} siblings`, `doc.md` receives
`note: '{{!data:v1:c2VlIHt74oCmfX0gc2libGluZ3M}}'`, and `{{ note }}` in the
next run renders `see {{…}} siblings`. Strings without those two sequences,
numbers, and mapping keys are written as they are. The in-memory value that
later actions in the same event read stays raw. A tool that reads the YAML
file directly sees the token.

### Files and directories

These operations return the resulting absolute path.

| Operation                    | What it does                                                                        |
|------------------------------|-------------------------------------------------------------------------------------|
| `ensure_file(file)`          | Creates an empty file if it is missing.                                             |
| `ensure_file(file, content)` | Creates a file with initial content if it is missing. Existing files are unchanged. |
| `ensure_dir(dir)`            | Creates a directory and any missing parent directories.                             |
| `append_line(file, text)`    | Adds text followed by a newline to a file.                                          |
| `append_jsonl(file, obj)`    | Adds one JSON record followed by a newline, useful for logs.                        |

### Remote services

`http_post(url, body)` sends an HTTP POST request, for example to notify a webhook that a task finished. It returns an object containing the response `status` and `body`. Network access must be explicitly allowed as described below.

## Limits on changes

The application that creates the engine configures its limits:

- **Filesystem location (`mutation_root`).** File and directory operations are restricted to a configured directory. Containment is checked by where a path leads on disk, not only by its spelling: the deepest existing ancestor of the target is resolved through symlinks before the comparison, so a symlink inside the root that points outside it is refused, a sibling directory whose name only starts with the root's name is outside it, and a path that names the root through an alias (such as `/var` and `/private/var` on macOS) is inside it. A missing tail below that ancestor is checked lexically. Claudine builds every engine with the working tree it was launched in as the root (the repository or worktree top level containing the launch directory, or that directory outside a repository), and refuses a lifecycle run whose launch repository could not be read rather than fall back to the launch directory; a lifecycle action's relative path is resolved from its authoring document before the check, never joined to the root. See [Where file actions write](../flow-control/lifecycle.md#where-file-actions-write).
- **Network destinations (`allowed_hosts`).** No hosts are allowed by default. `http_post` rejects a host that is not allowed before making a network request.
- **Markdown hashes (`auto_rehash`).** Enabled by default. When a frontmatter operation changes a document with a `hash:` field, the engine recomputes that hash so it reflects the updated document, and advances `last_updated` to the current UTC date when the edit changed the hashed content. A malformed stored `hash:` fails the operation instead of being overwritten.

The report's **Safety** column identifies which kind of change an operation makes:

| Classification     | Meaning                                                           |
|--------------------|-------------------------------------------------------------------|
| `InMemoryState`    | Changes runtime state without filesystem or network I/O.          |
| `MarkdownMutation` | Changes Markdown within the mutation root and honors auto-rehash. |
| `FilesystemWrite`  | Writes within the mutation root.                                  |
| `Network`          | Uses the configured host allowlist.                               |

## Implementation reference

The remaining sections are for contributors extending the engine or its report.

### Creating an engine in Rust

`EffectEngine` is defined in [`effects/mod.rs`](../../../../darkmatter/lib/src/effects/mod.rs). Its builder configures the limits described above:

```rust
use darkmatter::effects::EffectEngine;

let engine = EffectEngine::builder()
    .mutation_root("/path/to/repo")
    .allowed_hosts(["example.com"])
    .auto_rehash(true)
    .build();
```

Building an engine configures it; calling a mutating method performs the change. The methods live in [`verbs.rs`](../../../../darkmatter/lib/src/effects/verbs.rs). File-content writes use `atomic_write_guarded`, which writes a temporary file and renames it into place.

### How the report gets its descriptions

The catalog in [`effects/catalog.rs`](../../../../darkmatter/lib/src/effects/catalog.rs) contains an `EffectDescriptor` for each documented operation: its signature, description, category, safety classification, display order, and example. `effect_descriptors()` exposes the `EFFECT_DESCRIPTORS` collection.

Claudine's [`render_side_effects_report`](../../../cli/src/commands/context/effects.rs) prints the rows `capability_rows()` returns: one per descriptor, in catalog order, followed by the lifecycle `shell` row. Adding a catalog entry therefore updates the report without changing its renderer. The `Example` column prints each descriptor's `example().invocation`. Descriptors also implement the shared `Described` trait for exact lookup, suggestions, and error descriptions.

The tests in [`context/tests/lifecycle_call_form.rs`](claudine/cli/src/commands/context/tests/lifecycle_call_form.rs) read the same rows. For every row they check that the printed list item decodes back to its invocation, that Claudine accepts it in a `start` list with the same parse and design-time checks preparation runs, and that it binds the form its row names (for example, `ensure_file("new.txt")` binds `ensure_file(file)`). The `shell` example is resolved with a supplied package area and approved by a test handler, which must see only the exact bytes `echo claudine`. None of the examples runs. A catalog entry without an example fails these tests.

The engine exposes typed Rust methods, rather than a dispatcher that executes an arbitrary operation name. The catalog describes those capabilities; callers such as Claudine provide their own action syntax and dispatch.

### Documentation-only guarantee

The CLI test `metadata_reports_construct_no_engine_and_attempt_no_network` in [`context/tests.rs`](../../../cli/src/commands/context/tests.rs) exercises the three documentation reports and checks that none constructs an engine or calls its network operation.

It uses Darkmatter's optional `effects-instrumentation` feature, which counts engine construction and entry into `http_post` (including refused calls). Neither counter may increase while rendering the reports. Production builds do not enable this instrumentation.

### Adding an operation and keeping the catalog accurate

1. Add an `EffectEngine` method in `verbs.rs`, honoring the applicable filesystem, network, and hash rules.
2. Add an `EffectDescriptor` to `EFFECT_DESCRIPTORS`, including an example.
3. Add an entry to the test-only `EFFECT_VERBS` table that calls the real method.
4. Type the operation's parameters in `darkmatter/registration/partials/mutations.yaml`, written in the expression-function catalog grammar (one `function(...)` per overload). These types are the operation's argument contract: a lifecycle action's arguments are bound to them when the event runs, before the engine is called, and the generated lifecycle schema projects them (`just -f darkmatter/justfile regen-lifecycle-schema`).

Two tests in `effects/catalog.rs` check the result:

- `verb_signature_set_equals_descriptor_signature_set` checks that the test table and descriptor catalog contain exactly the same signatures, and that every descriptor has an example.
- `every_verb_maps_to_a_reachable_method` exercises each test-table entry in a sandbox. The HTTP entry checks the default host refusal without sending a request.

A third test in `effects/types.rs`, `every_effect_descriptor_has_exactly_one_typed_overload`, fails when a descriptor signature has no typed entry in `mutations.yaml`, or a typed entry has no descriptor.

These tests catch disagreement between the two tables, including missing entries for alternate signatures such as `ensure_file(file, content)`. They **cannot detect a new public method omitted from both tables**. Reviewing new methods for catalog coverage remains necessary.

Public mutating methods deliberately excluded from the catalog belong in `INTENTIONALLY_UNCATALOGUED`, with a rationale in the code-review discussion. That list is currently empty. See [Drift Control](drift.md#next-steps) for the remaining coverage limitation.
