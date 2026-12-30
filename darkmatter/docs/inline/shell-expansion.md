# Shell Expansion

A `::shell` line runs a command while the document is being composed and replaces itself with the command's output.

```md
This repository is on:

::shell git branch --show-current
```

composes to:

```md
This repository is on:

main
```

Use it to put facts into a document that would otherwise go stale: a version, a file list, the state of a working tree. For several commands in a row, use a [shell block](./shell-blocks.md). To store a command's output in a frontmatter property instead of the body, use [frontmatter shell expansion](./fm-shell-expansion.md).

Every command must be approved before it runs. See [Pre-Flight Shell Approval](./preflight-checks.md).

## What gets inserted

- **Both output streams.** Standard output and standard error are captured together and inserted in place of the `::shell` line.
- **Nothing, if the command prints nothing.** A command that succeeds silently removes its line and leaves no gap.
- **Markdown, not a code block.** The output is spliced in as ordinary document text. Lines that follow one another become one paragraph when the document is rendered, and any Markdown in the output is live. Put a blank line above and below the directive, or the output joins the neighboring paragraph. A directive inside a fenced code block is not run; it is shown as written.
- **At the directive's indentation.** A directive inside a list item keeps the output inside that item:

```md
- Untracked files:

    ::shell git ls-files --others --exclude-standard

- Next item
```

## Using document values in the command

The command is interpolated before it runs, so it can use frontmatter and context values:

```md
---
base: main
---

::shell git log --oneline origin/{{ base }}..HEAD
```

The command can be approved as the command after interpolation, its exact bytes, which a value that changes from run to run makes new each time. It can instead be approved by its shape, a `template` rule such as `template git log --oneline origin/{{ string }}..HEAD`, which covers every value; it then runs as a template, each placeholder filling exactly one argument after its value is checked. See [Running a command as a template](./preflight-checks.md#running-a-command-as-a-template).

An interpolated value supplies **arguments only**. The directive, the program it runs, `&&`/`||`, and redirections must all be written in the document, so a value cannot choose what runs:

```md
::shell {{ exe }} --version        <!-- rejected: the program came from a value -->
::shell echo {{ note }} && ls      <!-- as bytes only while `note` holds no `&&`; as a template, always -->
```

A value holding quotes, `&&`, `;`, or other command syntax keeps the command from running as bytes. It can still run as a template, where that value is one argument.

A value that holds `::shell …` on its own line is inserted as text; it cannot start a directive.

## Output is data

The inserted output is never scanned again. A command that prints `{{ area }}`, `::file other.md`, or `$(date)` puts exactly that text into the document:

```md
::shell printf %s '{{{ area }}} and ::file log.md'
```

composes to `{{ area }} and ::file log.md`, with nothing evaluated or transcluded. See [Inserted Text Is Data](./interpolation.md#inserted-text-is-data).

## When a command fails

By default, a command that exits non-zero stops the composition:

```text
■ Error: Shell Command Failed (shell/failed)
┃
┃ The shell command `git log -1 v9.9.9` ran and exited with status 128.
┃
┃ The command wrote to stderr: fatal: ambiguous argument 'v9.9.9': unknown revision …
┃
┃ Run the command yourself to see why it fails, then correct it or the values it reads.
┃
┃ doc.md
┃
┃ ▶ ::shell git log -1 v9.9.9
┃   ^
```

That is the right default for a fact the document cannot do without. For a fact that may legitimately be absent, tell the directive what to insert instead. The options go between `::shell` and the command:

| Option | Inserts the text when… | Example |
|---|---|---|
| `--when-error <text>` | the command fails for any reason | `::shell --when-error "(not tagged yet)" git describe --tags` |
| `--when-exit-code <n> <text>` | it exits with exactly `n` | `::shell --when-exit-code 1 "(no matches)" git grep -n TODO` |
| `--except-exit-code <n> <text>` | it fails with any code *other than* `n` | `::shell --except-exit-code 2 "(unavailable)" just lint` |
| `--stderr-contains <find> <text>` | it fails and standard error contains `find` | `::shell --stderr-contains "unknown revision" "(no such ref)" git log -1 {{ ref }}` |
| `--stderr-lacks <find> <text>` | it fails and standard error does *not* contain `find` | `::shell --stderr-lacks "fatal" "(failed, but not fatally)" just check` |

Two more options leave the failure in place and improve its message, which helps whoever has to fix it:

| Option | Adds the text to the error… | Example |
|---|---|---|
| `--enrich-error <text>` | always | `::shell --enrich-error "Is the Rust toolchain installed?" cargo --version` |
| `--enrich-error-on <n> <text>` | only for exit code `n` | `::shell --enrich-error-on 2 "Exit 2 from rg means a bad pattern or an unreadable file." rg -c TODO src` |

```text
Error: Shell command failed (exit 1) at line 1: 'cargo --version'
Is the Rust toolchain installed?
```

**The same rules hold in a transcluded file.** A failure the directive does not handle stops the composition whether the `::shell` line is in the document being composed or in a file it includes with `::file`, and the error names the included file. Moving a command into a shared partial never turns a required fact into a silent gap. Other failures inside an included file are more forgiving; see [Block Transclusion](../transclusion/block-transclusion.md#when-an-included-file-fails).

**Put the options first.** Darkmatter recognizes them anywhere on the line, including after the command. `::shell false --when-error "x"` behaves the same as `::shell --when-error "x" false`, so an option placed last is taken by Darkmatter and never reaches the command.

## Combining commands

`&&` and `||` work as they do in a shell. The output of every command that ran is inserted, in order:

```md
::shell git describe --tags 2>/dev/null || echo "(not tagged yet)"
```

Darkmatter parses the line and starts each program itself; it does not hand the line to `sh` or `cmd`. The line therefore behaves the same on every operating system, and only a deliberate subset of shell syntax is accepted:

| Allowed | Meaning |
|---|---|
| `a && b` | run `b` only if `a` succeeded |
| `a \|\| b` | run `b` only if `a` failed |
| `2>&1` | merge standard error into standard output, in the order the program wrote them |
| `2>/dev/null`, `>/dev/null` | discard a stream |

Redirections apply from left to right. `2>&1 > /dev/null` discards stdout but keeps stderr on the original stdout destination; `> /dev/null 2>&1` discards both. A frontmatter `::result` therefore reports the surviving stderr text in its `stdout` field for the first spelling. The same rule applies to template execution and resolved commands.

| Rejected when the document is parsed | Message |
|---|---|
| a pipe, `a \| b` | `Shell pipes are not allowed` |
| a sequence, `a ; b` | `Command chaining (;) is not allowed` |
| a redirect to a file, `a > out.txt` | `Output redirection to arbitrary files is not allowed` |

To filter one command's output with another, do the filtering in the program itself (`git log --grep`, `rg` reading a file) or move the work into a script and run the script.

## Shell aliases

A program name that is not on `PATH` may be one of your shell aliases. Composition asks the login shell named by `SHELL` (for example `zsh -ic 'alias ll'`) and, if `ll` is an alias for `eza -l`, runs `eza -l` instead. Approval and the command cache see the expanded command.

`SHELL` is read from the request's environment, not from the process. `md` captures its own environment, so aliases work there as in your terminal. A library caller whose `RequestSnapshot` carries no `SHELL` gets no alias expansion and no shell start-up: an unknown name is reported as not found straight away.

Each login-shell query has a deadline and runs as an owned [process tree](../../../sniff/docs/topics/process-trees.md), so anything the shell profile starts in the background is stopped when the query ends.

Starting a login shell can take a second or more when its profile is heavy, so one composition asks it about each name at most once. Pre-flight approval, the pre-approval check, and execution all need the answer; the first lookup is remembered for the rest of the run, and so is "not an alias". A `$( … )` in frontmatter and a `::shell` directive that use the same name share that one lookup, and so do transcluded files.

```md
---
listing: $(ll docs)
---
::shell ll src
```

Here `zsh -ic 'alias ll'` runs once, not once for each stage and directive. Nothing is remembered between compositions: each `md compose` run, and each composition a library caller starts from a new `ComposeOptions`, asks the shell again, so an alias you edit takes effect on the next run. A caller that composes twice with clones of one `ComposeOptions` shares the lookups across both.

## Working directory

A command runs in the first of these that applies:

1. the directory set with `ComposeOptions::with_shell_working_directory()`;
2. the directory of the document that holds the command, so `::shell ls` in `docs/guide.md` lists `docs/`;
3. the request directory, which a library caller names in its `RequestSnapshot` and `md compose -` sets to the directory it was launched from.

The process's own current directory is never consulted, so a library that composes a string document gets the same directory whatever the process is doing.

## Timeouts

A command has 10 seconds. One that runs longer stops the composition:

```text
■ Error: Shell Command Timed Out (shell/timed-out)
┃
┃ The shell command `just ci-local --plan` was still running after its time limit of 10000 ms, so it was stopped and its output was not used.
┃
┃ Make the command finish sooner, or raise its time limit.
┃
┃ doc.md
┃
┃ ▶ ::shell just ci-local --plan
┃   ^
```

- `md compose --timeout <seconds>` changes the limit for every command in the run. In the library, use `ComposeOptions::with_shell_timeout()`.
- `md compose --allow shell-timeout` turns a timeout into an empty insertion and a warning instead of an error (see [Policy Flags](../cli/policy.md)). In the library, use `ComposeOptions::with_allow_shell_timeout(true)`.
- A single command can set its own limit: a `::shell` line with a `::timeout:60` suffix (`::shell cargo build ::timeout:60`), a [shell block](./shell-blocks.md) with `timeout=60`, or a [frontmatter expression](./fm-shell-expansion.md) with `::timeout:60`. The warning for an allowed timeout names these in its hint.

## Caching

A command that appears more than once runs **once per composition**, and every occurrence gets the same outcome, a failing exit status included. That holds across transcluded files, and for a frontmatter `$( … )` of the same command. It keeps a document consistent with itself (`git rev-parse HEAD` cannot change halfway down the page) and avoids repeated work. An occurrence reuses the outcome only when it would run in the same working directory under the same timeout.

It is the wrong behavior for a command whose output is supposed to differ each time. Opt out with `--no-cache`, which neither reads nor writes the cache:

```md
::shell uuidgen                 # the same value at every occurrence
::shell --no-cache uuidgen      # a fresh value at each occurrence
```

When a cached command is one that is known to vary (`uuidgen`, `date`, `openssl`), composition prints a one-time warning suggesting `--no-cache`.

The opt-out is spelled to suit each directive: `--no-cache` here, `::no-cache` in a frontmatter expression, and `no_cache=true` on a shell block.

## Inside `::map` and `::filter`

A `::shell` line inside a [`::map`](./map.md) or [`::filter`](./filter.md) body
may read the iteration's local bindings, such as `::shell echo {{ i.name }}`.
Because the value is unknown until the item is reached, approval is by
`template` shape rather than `exact` bytes, and a local that holds a number is
still checked as a number. Approval discovers the line even when the region is
empty or its gate is false. Null and container values are rejected when the
command is built. Identical commands may reuse the request-wide result cache;
use `--no-cache` to launch each occurrence.

## Reading what a command wrote

A body expression after a `::shell` line that reads a file, such as
`{{ load_data('d.toml', …) }}`, is evaluated after that line runs, so it sees
the command's write. The same holds for the arguments of a later `::shell`
line, and for the next item of a `::map` body:

```md
::shell git config --file d.toml a.b 2

::shell git config --file result.toml r.v {{ load_data('d.toml', '{ a: { b: number } }').a.b }}
```

The second line runs as `… r.v 2`. Pre-flight approval saw `… r.v 1`, so
the new bytes need an `exact` rule in `permissions.shell-commands` or the line's `template` shape;
see [Pre-flight checks](./preflight-checks.md#approval-vs-execution). See
[Reads after a command](../darkmatter-compose-pipeline.md#reads-after-a-command)
for the full rule.

## Approval

A command runs only if it is approved: allowed by a rule in
`permissions.shell-commands` of your configuration, or approved interactively
when the composition starts. The rules live in `~/.darkmatter.yaml` (and, for
a repository, its committed `.darkmatter.yaml`):

```yaml
permissions:
  shell-commands:
    - prefix just
    - exact git rev-parse HEAD
    - "!prefix git push"
```

A `!` entry is an exclusion: a command it matches is never pre-approved, so
it is asked about every time. A few commands, those on the built-in
blacklist, can never be approved at all. These checks happen before anything
runs, and they cover every `::shell` line in the document and in every file
it transcludes, including lines inside a `::block` whose condition is false.

```text
■ Error: Shell Command Is Never Allowed (shell/not-approved/rejected)
┃
┃ The shell command `rm -rf build` is on the built-in list of dangerous commands, so it never runs. No setting or approval overrides that list; remove the command, or do the work another way.
┃
┃ doc.md
┃
┃ ▶ ::shell rm -rf build
┃   ^
```

```text
Error: Approval required for 'just ci-local --plan'.
To allow in non-interactive mode, add one of these to `permissions.shell-commands` in /home/me/.darkmatter.yaml:
  exact just ci-local --plan
  prefix just
```

Each suggested line is a rule that approves the command as it is now, and
the list holds only the choices an interactive approval would offer. A
command with a placeholder also gets its shape, and its `exact` line holds
the resolved bytes, never the `{{ }}` text:

```text
Error: Approval required for 'git commit -m "{{ msg }}"'.
To allow in non-interactive mode, add one of these to `permissions.shell-commands` in /home/me/.darkmatter.yaml:
  exact git commit -m ""
  template git commit -m {{ string }}
  prefix git
```

A command whose value is not known yet, or whose value holds command syntax,
gets no `exact` line. A chain needs one `exact` or `prefix` line per command,
so each alternative is then headed by a `# all of:` or `# or all of:`
comment line.

A command an exclusion matches cannot be approved by adding a rule, so the
error names the exclusion instead:

```text
Error: Approval required for 'git push origin main': it is excluded by '!prefix git push' in /home/me/.darkmatter.yaml.
An excluded command runs only when approved interactively.
```

An approved program that is not installed is reported separately, so the two are easy to tell apart:

```text
Error: Command not found: 'ripgrep' (line 7)
Ensure 'ripgrep' is installed and available on your PATH.
```

A misspelled program name usually shows up as the *approval* message instead, because the misspelling has never been approved. The full policy, the built-in blacklist, and the rule format are in [Pre-Flight Shell Approval](./preflight-checks.md); where the rules live and how layers combine is in [Permissions](../topics/permissions.md).

---

> Return to [Darkmatter Pipeline](../darkmatter-compose-pipeline.md)
