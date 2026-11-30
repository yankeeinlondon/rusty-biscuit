# The `change` command

`change` describes what a Git change touched and what it *may* affect. It
compares two sides of the repository you are standing in and prints one
report: the changed files, what changed inside them, the possible effects on
other packages and documents, and the limits of the analysis.

This page is the reference for the command: its invocations, options,
output streams, and exit codes. [How change detection works](overview.md)
explains the comparison modes and what the evidence means, and
[the change report](report.md) explains every field of the JSON report.

## Install

From the rusty-biscuit repository root:

```sh
just -f change-detection/justfile install   # builds in release mode, installs `change`
change --version
```

`just install` inside `change-detection/` does the same.

## Invocations

`change` works on the repository that contains the current directory; it
looks upward from there for the Git repository, exactly as `git` does. There
is no option to name another directory, so `cd` into the repository first.

| Invocation | Old side | New side |
|---|---|---|
| `change` or `change repo` | `HEAD` | The working tree: final on-disk bytes of tracked and nonignored untracked files |
| `change repo --staged` | `HEAD` | The index (what `git commit` would record) |
| `change repo --base REV --head REV` | The `--base` commit's tree | The `--head` commit's tree |

In a repository with no commits yet, the old side of the first two modes is
an empty tree, so every file is `added`.

### Options

| Option | Accepted on | Meaning |
|---|---|---|
| `--json` | `change` and `change repo` | Write exactly one JSON report (schema version 1) to stdout. |
| `--plain` | `change` and `change repo` | Write the text report with no ANSI or OSC escape sequences. |
| `--staged` | `change repo` | Compare `HEAD` with the index instead of the working tree. |
| `--base <REV>` | `change repo` | The old-side commit of a commit-to-commit comparison. Requires `--head`. |
| `--head <REV>` | `change repo` | The new-side commit of a commit-to-commit comparison. Requires `--base`. |
| `-h`, `--help` | everywhere | Print help (`-h` for the summary). |
| `-V`, `--version` | `change` | Print the version. |

Rules the parser enforces, each a usage error (exit `2`) when broken:

- `--json` and `--plain` cannot be combined, wherever each is written:
  `change --json repo --plain` is rejected too.
- `--staged` cannot be combined with `--base` or `--head`.
- `--base` and `--head` must be given together.
- `--staged`, `--base`, and `--head` belong to `repo`: `change --staged` is
  rejected; write `change repo --staged`.
- There is no `help` subcommand: use `change --help`.

`--json` and `--plain` may appear before or after `repo`, so
`change --plain repo --staged` and `change repo --staged --plain` are the
same.

### Revisions

`REV` is anything Git resolves to a commit in the local repository: a branch
or tag name, a full or abbreviated commit id, or an expression such as
`HEAD~2` or `main^`. Annotated tags are peeled to their commit. Only local
refs and objects are read; nothing is fetched. A revision that does not
resolve fails the comparison with `revision_not_found`, and one that names a
tree or blob with `revision_not_commit`.

A commit-to-commit comparison reads only the two commits' trees: your
working tree and index can be in any state, so it is the mode to use in CI
and for reviewing a branch:

```sh
change repo --base origin/main --head HEAD
```

## Output

Every invocation writes the same report in one of three forms.

| Form | Selected by | stdout | stderr |
|---|---|---|---|
| Terminal text | default | Summary, limits, and effects, styled | Diagnostics, styled |
| Plain text | `--plain` | The same summary with no escape sequences | Diagnostics, plain |
| JSON | `--json` | Exactly one pretty-printed JSON report, newline-terminated | Nothing |

Terminal text is styled only when that stream is a color terminal; stdout
and stderr are checked separately, so `change | less` gets plain text on
stdout and keeps styled diagnostics on the terminal. Use `--plain` when you
want plain text regardless.

In text output, a **failed** comparison writes nothing to stdout (an empty
summary would read as "nothing changed"); the reason is on stderr. In JSON
output a failed comparison still writes its one report to stdout, with
`"outcome": "failed"` and the reason in `diagnostics`, so a script always
receives exactly one JSON document.

### Text output

The text report has three parts: what changed, the **Limits** (what the
analysis could not establish), and the **Effects** (possible effects, each
with its origin and the side it was found on). The examples on this page
come from a small workspace in which package `app` depends on package
`parser`, and `docs/parsing.md` declares `parser/src/lib.rs` in its
`blast_radius` frontmatter:

```sh
change repo --base v1 --head v2 --plain
```

```text
Changes comparing commit v1 with commit v2

2 changed files: 2 modified.

- modified config.yaml
- modified parser/src/lib.rs

Within them: 1 configuration key, 1 declaration.

Limits

- cross_file_reference in source, both sides: parser/src/lib.rs
- unresolved_reference in source, both sides: parser/src/lib.rs (from declaration parse (parser/src/lib.rs))
- trait_dispatch in source, both sides: parser/src/lib.rs (from declaration parse (parser/src/lib.rs))
- test_input_facts_missing in test_input, both sides

Effects

- package parser (parser/Cargo.toml) -> package app (app/Cargo.toml) (cargo_declared, old side)
- package parser (parser/Cargo.toml) -> package app (app/Cargo.toml) (cargo_declared, new side)
- path parser/src/lib.rs -> document docs/parsing.md (documentation_declared, old side)
- path parser/src/lib.rs -> document docs/parsing.md (documentation_declared, new side)
```

Reading it: `parser` changed, so `app` (which depends on it) may be
affected, and `docs/parsing.md` asked to be reviewed whenever
`parser/src/lib.rs` changes. Each effect is listed once per side because both
commits declare it; an effect found only on the old side means the change
removed the connection. The limits say that references leaving the file,
calls through traits, and tests reading files were not analyzed, so the list
of effects is a lower bound, not a complete answer.

Rust forwarding effects show the written visibility form and the exported
name. A label such as `[re-export, scoped]` gives the confidence of the
same-file binding. An `unresolved` label keeps the written forward visible
when the analysis cannot establish the binding.

In worktree and staged modes each file says how it reached the comparison:

```sh
change --plain
```

```text
Changes comparing HEAD with the working tree

2 changed files: 1 added, 1 modified.

- added notes.toml (untracked)
- modified parser/src/lib.rs (staged)

Within them: 1 configuration key, 1 declaration.
...
```

When no effect is found, the report says so and points back at the limits:
"No possible effects were found. This does not mean nothing else is
affected; read the limits above."

### JSON output

`--json` is the form to script against. Its shape is fixed by
[`change-report-v1.schema.json`](change-report-v1.schema.json) and explained
field by field in [the change report](report.md). For example, listing each
effect with [`jq`](https://jqlang.org/):

```sh
change repo --base v1 --head v2 --json \
  | jq -c '.relationships[] | {origin, side, from: (.from.package // .from.path.utf8), to: (.to.package // .to.path.utf8)}'
```

```text
{"origin":"cargo_declared","side":"old","from":"parser","to":"app"}
{"origin":"cargo_declared","side":"new","from":"parser","to":"app"}
{"origin":"documentation_declared","side":"old","from":"parser/src/lib.rs","to":"docs/parsing.md"}
{"origin":"documentation_declared","side":"new","from":"parser/src/lib.rs","to":"docs/parsing.md"}
```

and the configuration keys that changed (values are never reported, only the
key, its type, and where it is):

```sh
change repo --base v1 --head v2 --json | jq -c '.config_changes[] | {path: .new_path.utf8, key, change, old_type, new_type}'
```

```text
{"path":"config.yaml","key":["service","timeout"],"change":"value_changed","old_type":"integer","new_type":"integer"}
```

Paths in JSON are objects (`{"utf8": "…"}`, or `{"hex": "…"}` for a Git name
that is not valid UTF-8), which is why the queries read `.path.utf8`.

## Exit codes

| Code | Meaning | What was written |
|---|---|---|
| `0` | The comparison completed (`"outcome": "completed"`). Limits and input diagnostics, such as a malformed config file, do not change this. | The report |
| `1` | The report is **partial** (some input could not be captured reliably, for example a file changed while it was being read; the other results are usable) or the comparison **failed** (a revision did not resolve, the index is conflicted, the directory is not in a repository, an object is missing). | The report; in text form a failed comparison writes only its diagnostics, to stderr |
| `2` | Usage error: an unknown, conflicting, or incomplete argument. | Clap's error message on stderr; no report |

`--help` and `--version` exit `0`. One more case exits `0`: bare `change`
(no `repo` and no output option) run outside any Git repository prints the
help instead of an error, so typing `change` anywhere is a safe way to learn
the command. `change --plain` or `change --json` outside a repository is a
failed comparison with `not_a_repository` and exits `1`.

```sh
change repo --base no-such-branch --head HEAD --plain; echo "exit $?"
```

```text
error: the comparison could not be performed.

- error: the revision did not resolve [revision_not_found], old side
exit 1
```

Because a partial report and a failed one share exit `1`, a script that
needs to tell them apart reads `outcome` from `--json`.

## What you can do with a report

The report is **advisory**: it selects no CI work, it is not a test plan,
and it proves nothing passed. Within that, it answers practical questions:

- **Before you commit**, `change repo --staged` shows what the commit would
  touch, including packages that depend on what you changed. Each
  `cargo_declared` effect names a package worth building and testing.
- **Before you merge**, `change repo --base origin/main --head HEAD` lists
  the documents whose `blast_radius` names a changed file
  (`documentation_declared`), the documents a reviewer should check for
  drift.
- **In a script or hook**, `change --json` gives one stable document to
  query: warn when a `possible_interface_change` declaration appears, when a
  dependency was added, or when a malformed config file produced a
  diagnostic.

Before concluding that nothing else is affected, read `limits`. The
standalone command never has test-input facts, so every completed or
partial report it writes carries `test_input_facts_missing`: it cannot say
which tests read a changed file. A failed report (`outcome: failed`, exit 1)
stops before analysis, so its `limits` list is empty and its diagnostics say
why the comparison could not be captured. [What the evidence means](overview.md#what-the-evidence-means) lists
the other limits.
