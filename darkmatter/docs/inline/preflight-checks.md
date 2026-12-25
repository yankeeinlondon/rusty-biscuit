---
kind: canonical-documentation
---

# Pre-Flight Shell Approval

A shell template lets you approve a command whose arguments may change between runs. For example, `template just clean --out {{ string }}/build` permits the same command structure with a different output directory. Each value is checked before it fills one argument; it cannot add shell syntax.

Every command still passes through pre-flight approval. This page explains exact, program-wide, and typed-template rules, what the approval prompt offers, and the checks that remain when an approved command runs.

## Why This Exists

Shell commands can appear in these places during Darkmatter composition:

1. **`::shell` directives** — inline shell expansion in the document body
2. **`::shell-block` / `::end-block` directives** — multi-command sequential execution
3. **Frontmatter `$(cmd)` expressions** — shell expansion in top-level frontmatter string values
4. **Lifecycle actions** — `shell` and whole-value `$( … )` commands in lifecycle `set` actions; see [Lifecycle](../topics/lifecycle/index.md). Initialization remains shell-free.

Without pre-flight approval, an unguarded shell directive could execute destructive or unintended commands during what should be a safe document composition.

## Approval vs Execution

Pre-flight separates two concerns that used to be conflated:

- **The approval set is condition-blind.** Collection walks frontmatter, body
  `::shell`/`::shell-block`, and the transclusion graph **without** evaluating
  any `when=` or page-block condition. Both sides of every `$(...)` ternary,
  every `::block` (even `when=`-false ones), and every conditionally-transcluded
  document contribute their commands. The set is deduped by normalized command
  string and approved **once, up front**, in a single batched prompt.
- **The execution set is condition-aware.** Each shell stage runs only the
  commands whose branch is actually reached given the document's final state
  (after page blocks have pruned dead regions and frontmatter is resolved).

The governing invariant is:

```
execution_set ⊆ approval_set      (always)
```

At execution, membership must match the approved bytes or typed shape. A shape
member still needs value validation, the built-in blacklist and exclusion
checks, and direct-target
validation before execution or result reuse. Re-preparing a document with
changed state requires another audit; an exact decision cannot cover new bytes.
A dead-branch command is **approved but never executed**.

One case has bytes the walk could not see: a command whose argument reads a
file (`load_data`, `frontmatter`, `file_exists`, …) after an earlier command
ran. Pre-flight read the file before anything ran, so it approved the bytes
the old content gave. When the command's bytes change, they run only if an
`exact` rule in `permissions.shell-commands` names them (and no exclusion
matches them), the rule the walk itself would have applied, or if the
command's `template` shape was approved. Otherwise the
command fails as not pre-approved, and nothing about it runs:

```markdown
::shell git config --file d.toml a.b 2

::shell git config --file result.toml r.v {{ load_data('d.toml', '{ a: { b: number } }').a.b }}
```

Pre-flight sees `… r.v 1`; the second command runs as `… r.v 2`. Approve it
with `exact git config --file result.toml r.v 2` or with its template shape.

### Guarded inclusions

An inclusion (`::file`, `::code`, `::url`) can sit behind guards: its own
`when=`, the `when=` of an enclosing `::block`, `::map`, or `::filter`, and a
collection's item selection (a `::filter` predicate, `filter=`, `while=`, or
`until=`). The approval walk and composition treat those guards differently.

```mermaid
flowchart TD
    A["approval walk (discovery):<br/>every branch and every<br/>candidate collection item"] --> B{"target of the<br/>inclusion"}
    B -->|"guarded, and the complete target<br/>is null or empty, or no<br/>local file matches"| C["skipped, no error"]
    B -->|"an existing local child,<br/>or an allowed remote Markdown child"| D["child read;<br/>its commands collected"]
    B -->|"unguarded and missing"| E["ordinary missing-target failure"]
    D --> F["command approval boundary:<br/>one prompt, before anything runs"]
    C --> F
    F --> G["composition reaches the inclusion:<br/>enclosing guards, selection,<br/>then its own when="]
    G -->|"a guard does not hold"| H["inclusion removed:<br/>target never evaluated"]
    G -->|"all guards hold"| I["evaluate the target now,<br/>resolve it, read the child"]
    I --> J["each command it runs:<br/>approved set, or ordinary<br/>shell authorization"]
```

**The approval walk ignores guards.** It visits every branch and every
candidate copy of a collection body, evaluates targets, probes paths, and
reads each available Markdown child, so that a command in that child is
approved before anything runs, even if a guard will leave the child out. A
guarded site whose target is `null` or `""`, or whose local lookup finds no
file, has nothing to inspect and is skipped without an error or a warning.
A path template is judged by the complete target it renders, not by one of
its values. A `null`, `""`, or unset value contributes empty text, and the
walk then reads whatever the full path names. With `suffix: ""`,
`"./child{{ suffix }}.md"` names `./child.md`: if that file exists, the
walk reads it and offers its commands, exactly as it would for the literal
`./child.md`. The same holds for a single expression that still produces a
path, such as `"{{ suffix || './child.md' }}"`. The rendered target stays one
path whatever its values hold: with `name: authors' notes`,
`'./notes/{{ name }}.md'` names `./notes/authors' notes.md`, and its
apostrophe does not end the quoted target. If the rendered target
names nothing usable, the guarded site is skipped: `"{{ dir }}/notes.md"`
with `dir: null` renders `/notes.md`, which matches no local file and is
no URL, so `::file`, `::code`, and `::url` all pass over it without an
error.

A guarded target whose expression reads a file that does not exist yet,
such as `load_data('state.json')` before a command writes `state.json`, is
skipped too, as is one that reads a value a command before it produces.
Inside a `::map` or `::filter` body, a target that reads the item local
(`"./{{ i }}.md"`) is judged once per candidate item, with that item bound.

Every other failure keeps its ordinary handling, guard or not, because the
walk cannot tell which commands the target leads to. With `bad.json`
holding `{ bad json`, the walk stops with `data/malformed` at the
directive below, before anything runs:

```md
::file "{{ load_data('bad.json').path }}" when="false"
```

The same holds for a malformed target as written (`::file https://` is
`transclude/malformed-path`), a parse or type error in the expression, and
a failure inside an existing child, such as its own `::file ""`
(`directive/malformed`). In a collection, each candidate copy is judged
with its own item, so a copy whose item names the malformed file fails
while a copy whose item names a missing one is skipped.

An unset property the expression also reads changes nothing: it reads as
`null`, so `{{ load_data(prefix + 'bad.json').path }}` with `prefix` left
out fails with `data/malformed` just as it does with `prefix: ''`. Likewise
a target that reads an unset property but still renders a concrete value
is judged by that value.

An unguarded missing target keeps its ordinary failure. For example, with
`focus` unset, the walk skips the first line below, and it still reads
`./setup.md` and offers its commands even though `full` is `false`:

```md
---
full: false
---
::file "{{ focus }}" when="focus && file_exists(focus)"
::file ./setup.md when="full"
```

The same applies to the copies of a selecting collection. Declare `paths`
as `string[](required)` in `$schema`, and the walk reads each path that
exists and skips each one that does not; composition then includes only the
paths the predicate keeps:

```md
::filter paths "path => file_exists(path)"
::file "{{path}}"
::end-filter
```

**Remote children are inspected under a false guard too.** A remote
Markdown child (`::url`, or `::file https://…`) is inspected even when a
guard would leave it out: with `docs.example.test` allowed, discovery
requests `notes.md` for `::url https://docs.example.test/notes.md when="false"`,
and any command it holds joins the approval prompt. Composition then omits
the inclusion and reports only the `condition/always-false` warning for the
literal `false`. Discovery keeps the run's network permissions. It never
contacts a host the configuration denies or that still needs approval, and
it never reads a remote `::code` target; that content is fetched only when
composition includes it. When
discovery cannot obtain a remote child (a refused host, or a failed fetch
such as an HTTP 500), it moves on without an error; composition reports the
failure with its usual network diagnostic only if it reaches that
inclusion. Discovery and composition fetch through one runtime per prepared
request, so the child is requested once across both.

**Composition decides the guards.** It checks them outside in, and only
when every guard holds does it evaluate the target, at the point the
inclusion is reached. A file an earlier approved `::shell` command created
is therefore visible to both the guard and the target, even though the
walk did not see it. A child that appears only after the walk still meets
the approval checks: each command it runs must be in the approved set or
pass ordinary shell authorization, and one that does not never runs. A copy
repeated by `::map` or `::filter` must match the target the walk discovered
for it; a target the walk did not see is refused, even when the walk found
no children at all.

**A dry run that cannot decide a guard** (for example, one that reads a
command's output) keeps the directive or region as written and records it
as deferred, with the reason; see [Dry runs](#dry-runs). Its target is not
evaluated, so it adds no warning and makes no request.

### Missing values

A shell command never runs with a missing value. A placeholder is missing
when its expression evaluates to `null`, which is also what an absent
property reads as. Pre-flight evaluates every placeholder of every
`::shell`, `::shell-block`, and frontmatter `$( … )` command, in every
branch, and fails with `MissingValue` before any command runs:

```md
---
target: null
---
::shell ls {{ target }}
```

```text
shell command 'ls {{ target }}' reads 'target', which is missing (line 4)
```

An empty string, `0`, and `false` are present, and so is a fallback that
yields a value (`{{ target || 'src' }}`). The error names the command and
the expression, never the value. Like `NotPreApproved`, it always fails the
composition: no `--when-error`, timeout fallback, transclusion notice, or
`as_markdown(…) || fallback` absorbs it. Everywhere outside a shell command
(body text, other frontmatter), `null` still renders as an empty string.

Collection resolves every transclusion target the way composition does, from
the same repository-aware context, so a `::file &README.md` or
`::file ^docs/guide.md` reaches the same file in both, whatever directory `md`
was launched from.

Collection walks each transcluded child with the inputs composition gives it:
the parent's composed values as inherited defaults, the directive's `set.*`
overlay on top, and the same replace settings. So a partial's
`::shell git show {{ base }}` is approved with the `base` its parent resolved,
whether that value was a parent default, derived from another key, or supplied
by the caller. A remote (`::url`, `https://`) child composes with its parent's
options only, and is collected the same way.

A miss surfaces as `NotPreApproved`, which after collection is purely a bug
sentinel. It always fails the composition: the transclusion stage does not
replace the failing child with a "could not transclude" notice, a
`when_error` fallback does not apply (it covers a command that ran and
failed), and an `as_markdown(…) || fallback` does not fall back. A
user-authored command whose shape depends on a frontmatter value still pending
frontmatter-shell expansion (the chicken-and-egg case) is rejected up front as
`DynamicCommandShape` rather than surfacing as a late `NotPreApproved`; the
same holds in a child that inherits the pending value.

Content passed to `as_markdown(...)` is part of the graph. Preflight never
composes it: statically known content (string-literal arguments, in every
branch, and arguments discovery can evaluate) is walked like a transcluded
child, relative to the root document. Discovery answers shell probes
(`has_alias`, `has_builtin_function`, `has_user_function`, `can_execute`) with
`false`, returns `""` for `as_markdown`, and answers `ping`/`ping_under` with
`null`, and observes no lazy `current.*` value, so a command,
transclusion target, or nested content whose shape depends on one of those is
rejected up front as `UnevaluatedDependencyShape`. That includes reading one
indirectly: through a frontmatter value that reads it, in the same document or
inherited by a transcluded child. A caller override of that frontmatter value
makes the command approvable again.

```md
---
flag: "{{ has_alias('ll') }}"
---
::shell echo alias-{{ flag }}   <!-- UnevaluatedDependencyShape: frontmatter.flag -->
```

Callback bindings keep their lexical meaning during discovery. A bare `part`
and `local.part` below both refer to the literal callback item, even though
`fm.part` awaits shell execution. Preflight accepts the local forms and
includes `echo child` in the approval set without running it. Replacing the
argument with `fm.part` rejects the unknown nested shape.

```md
---
part: "$(echo pending)"
---
{{ map(['::shell echo child'], part => as_markdown(part)) }}
```

### Recoverable reads in `try`

A discovery pass, such as this approval walk or the reference check
`md compose` runs first, evaluates expressions before composition does. This
section covers what it does with
[`try(expr, fallback)`](../functions/try.md), which returns `fallback` when
`expr` fails to read its data (see
[Recovering from read failures](../topics/darkmatter-expressions.md#recovering-from-read-failures)).

- **A real recoverable failure takes the fallback.** When the pass reads a
  missing file, it uses the fallback and keeps going. With no `build.yaml`,
  it approves `ls src`, and composition later runs the same command:

  ```md
  ::shell ls {{ try(load_data("build.yaml", "{ dir: string }"), {dir: "src"}).dir }}
  ```

- **A read the pass cannot perform is deferred.** The reference check has no
  network permission, so it does not fetch a remote `load_data`. It does not
  treat that as a failure and does not take the fallback: the expression is
  left for composition, which reads the real value. A fallback chosen during
  discovery never becomes the final value.
- **Both arguments are inspected.** Like both sides of a ternary, a command or
  a file the fallback would need is collected even when `expr` succeeds.
- **`try` loosens nothing.** It does not approve a command, does not absorb
  `NotPreApproved` or `MissingValue`, and does not relax fetch policy: a
  denied host stays an error inside `try`.

## ICMP Effects

Shell commands are not the only approvable effect. `ping` and `ping_under` are
network effects under their own grant, and the same condition-blind walk
reports them on `ComposePreflightReport::icmp_probes` — typed
`PlannedIcmpProbe` records (function, target, per-attempt timeout, attempt
count, and whether a grant already permits the target), not command strings.
Collecting them sends no packet: discovery records the plan and answers `null`.
A probe inside `as_markdown` content is discovered the same way, because that
content is walked as a child of the document that named it.

The grant itself comes from `--allow host=HOST` (`ComposeOptions::with_allowed_host`),
which is one entry point for two disjoint policies:

- An **exact IP literal** grants ICMP to that address and, as before, HTTP to
  that exact host. A grant that spells an IPv6 zone (`fe80::1%en0`) permits
  only that zone; an unscoped one permits any.
- A **strict CIDR** grants ICMP to every address whose bits fall inside it, of
  that family only. It authorizes no HTTP at all — no URL host can spell a
  range — so it is withheld from the fetch allowlist rather than left to fail
  an exact-string comparison.
- A **hostname or wildcard** grants HTTP only. It never authorizes an address
  indirectly.

At runtime the actual target is revalidated against the grant before anything
is sent. An ungranted target answers `null` and records one compose warning,
having sent nothing — even for a multi-attempt call. Evaluating an expression
never acquires consent as a side effect, and a nested `as_markdown` child runs
under the root's grants rather than its own.

`md compose --shell` prints the discovered ICMP probes alongside the shell
approval candidates.

## Security Policy

Every shell command discovered during composition is judged in this order,
and the first step that decides it wins:

1. **The built-in blacklist** refuses a set of dangerous commands. It is
   compiled into Darkmatter, and nothing configures, extends, or overrides
   it: no `shell-commands` rule, no approval, no cached decision, and no
   host's "approve everything" mode.
2. **An exclusion** (a `!` entry in `permissions.shell-commands` of the user
   configuration, or of the repository's at `HEAD` or in the working copy)
   that matches any segment of the command means no rule pre-approves it.
   It is asked about like any uncovered command, and an approval of this
   run (a prompt answer, or a host's pre-approval) still lets it run.
3. **An allow** pre-approves the command when, for every segment of an
   `&&`/`||` chain, a rule of the user configuration, or rules of **both**
   the repository's committed and working-copy configuration, cover it.
4. **Anything else** is asked about interactively, or fails with an
   approval-required error when nothing can ask.

A command whose program is missing fails when it runs. An invalid
`permissions` block runs nothing: every command fails with the
configuration error, and nothing is asked.

```mermaid
flowchart TD
    A[command] --> B{built-in blacklist?}
    B -->|yes| R[refused]
    B -->|no| C{any segment excluded?}
    C -->|yes| P{approved this run?}
    C -->|no| D{every segment allowed?}
    D -->|yes| X[runs]
    D -->|no| P
    P -->|yes| X
    P -->|no| Q[approval required]
```

Where the rules live, how the user and repository layers combine, and the
commit rule are described in [Permissions](../topics/permissions.md).

### Blacklisted Commands and Syntax

The built-in blacklist refuses:

- `rm`, `rmdir`, `shred`, `find … -delete`
- `mkfs*`, `fdisk`, `parted`, `dd`
- `chmod`, `chown`, `chgrp`
- `shutdown`, `reboot`, `halt`, `init`, `systemctl`
- `apt`, `yum`, `dnf`, `brew`, `pacman`, `pip`, `npm`, `cargo`
- `git reset`, `git clean`, `git push --force`, `git push -f`
- `docker system prune`, `docker rm`, `docker rmi`
- `psql DROP…`, `mysql DROP…`, `curl -X DELETE`
- `nc`, `ncat`, `kill`, `killall`, `pkill`
- `vi`, `vim`, `nano`, `emacs`
- `sh`, `bash`, `zsh`, `fish`, `cmd`, `powershell`, `pwsh` (and their `-c`
  forms)
- the `>` and `>>` redirection tokens

### Shell rules

A command is pre-approved by a rule in `permissions.shell-commands`, one rule
per entry, in `~/.darkmatter.yaml` or a repository's `.darkmatter.yaml`:

```yaml
permissions:
  shell-commands:
    - exact just ci-local --plan
    - prefix ls
    - template just clean --out {{ string }}/build
    - "!prefix git push"
```

| Rule | Matches |
|------|---------|
| `exact <command>` | that command, argument for argument |
| `prefix <executable>` | the executable with any arguments |
| `template <shape>` | a command with the same argument list, where each `{{ type }}` hole stands for one argument value of that type |
| `!<rule>` | an exclusion: a command the rule matches is never pre-approved, in any layer |

Matching compares parsed arguments: quoting and whitespace variants have the
same shape, but changing a literal, argument count, hole position, chain
operator, or ordered redirection changes it. For example, `tool "{{ x }}"`
and `tool {{ x }}` share a shape; `tool prefix-{{ x }}` needs a rule retaining
that literal prefix. Adjacent holes such as `{{ x }}{{ y }}` stay in one word.

Before considering guard refinements, only a bare top-level property (`out`
or `fm.out`) gets its declaration from the effective schema of the document that owns the command. Named declarations
resolve there, including in a transcluded child with its own schema. Other
expressions (`env.OUT`, `last(seq.outputs)`, `out || 'dist'`), undeclared properties,
and schemas without a SimplifiedSchema projection use a broad `string` hole.

| Rule hole | Candidate declaration | Covered? |
| --- | --- | --- |
| `string` | any declaration | yes; its original validator still applies |
| `alphanumeric(allow-slashes)` | `alphanumeric` | yes, the declaration is narrower |
| `alphanumeric` | `alphanumeric(allow-slashes)` | no |
| `alphanumeric` | `string`, a number, or a union | no |

Constraints such as `min(3)` remain runtime validators and are omitted from the
saved shape. Numeric and union declarations save a `string` hole; the prompt
discloses their retained validator. A rule never narrows a broad declaration
by inspecting today's value.

A `template` hole holds one type with its options and nothing else:
`{{ string }}` or a narrower string-like type such as
`{{ alphanumeric(allow-slashes) }}`. A literal containing spaces, quotes,
braces, or shell characters is double-quoted, with `\\`, `\"`, `\{`, `\}`,
`\n`, `\r`, and `\t` as escapes. To store literal braces rather than a
placeholder, escape them: `"\{\{ x \}\}"` represents the literal argument
`{{ x }}`. Unescaped braces inside a quoted rule literal are rejected.

A malformed entry is never skipped: it makes the whole `permissions` block
invalid, and no command runs until it is fixed. These entries are malformed:

| Entry | Why |
|-------|-----|
| `exact` (or `prefix`, `template`) with nothing after it | names no command |
| `template build {{ alphanumeric(allow-slashes; min(3)) }}` | a constraint |
| `template build {{ alphanumeric(min(3)) }}` | a constraint, written without `;` |
| `template build {{ number }}` | not a string-like type |
| `template build {{ slug }}` | a named type |
| `template {{ string }} run` | a hole in the program word |

As an exclusion, a `template` rule matches any command whose arguments it
matches, whatever the hole types: `!template deploy {{ string }}` matches
`deploy prod`, including a command written without any placeholder. A
single-command rule matches that command anywhere in an `&&`/`||` chain.

A `template` allow approves a command at pre-flight when no `exact` rule
covers its bytes: an `exact` rule wins, then a `template` rule, then a
`prefix` rule. The approval records the command's shape, not its bytes, and
the command then runs as a template.

### Running a command as a template

A command with a placeholder runs one of two ways, decided by what approved
it:

| Approved by | Runs as |
|-------------|---------|
| an `exact` rule, an earlier exact decision, or a `prefix` rule | its **resolved bytes**: the text after interpolation, split into words, exactly as before templates existed |
| a `template` rule, an earlier shape decision, or the "this command shape" choice | a **template**: each placeholder fills exactly one argument |

A command can also run only as a template: when a value it reads is produced
later in the run (see [Late values](#claudinedarkmatter-boundary)), or when a
value holds quotes, operators, or other command syntax so the interpolated
text no longer reads as a command. Such a command is approved by its shape,
or by `prefix` rules for its programs, never by bytes.

```md
---
dir: "a b"
---
::shell ls {{ dir }}/build
```

With `exact ls a b/build` this runs `ls` with the two arguments `a` and
`b/build`. With `template ls {{ string }}/build` it runs `ls` with the one
argument `a b/build`.

A single argument can still select a program option. For example, a value
beginning with `-` may be treated as a flag by its program. Use `--` before
value arguments where the program supports it, and choose a restrictive type
when approving a reusable operation.

When the bytes are split into words, a quoted empty word (`""` or `''`) is
one empty argument, and the exact key spells it `""`. An unquoted placeholder
that resolves to an empty string adds no word, as in a shell:

```md
---
msg: ""
---
::shell git commit -m "{{ msg }}"
::shell git commit -m {{ msg }}
```

The first line's exact key is `git commit -m ""`, and `git` receives an empty
third argument. The second line's key is `git commit -m`, and `git` receives
two arguments. Neither key approves the other command, and an older
`exact git commit -m` rule never approves the quoted form. The same spelling
is used for every key a resolved command or a filled template is matched
against, `exact` exclusions included.

In template mode, before anything runs:

1. **Every placeholder expression is evaluated once** against the document's
   current state and checked; when the same expression fills several
   arguments, that one checked value fills each of them. `null` is a missing
   value (`MissingValue`). An array or
   object, or a string holding a NUL byte, is refused, even under a `string`
   rule. The original value must pass the placeholder's declared type,
   constraints included (`min`, `pattern`, …); nothing is converted first, so
   a number never passes `alphanumeric`. A placeholder typed by a recursive
   named type (`data: [string, number, "{ items: data[] }"]`) is checked
   against that type's definition: with `value: data(required)`, `3` and
   `"a b"` pass `{{ value }}`. A placeholder typed under a guard
   (see [Guarded values](#guarded-values)) must also pass the type
   the guard narrowed it to. A refused value fails with
   `TemplateValueRejected`, which names the placeholder and its declared type
   and never shows the value.
2. **The value becomes text** (a string as is, a number or boolean as written)
   and joins the literal text of its word: `{{ dir }}/build` is one argument,
   `{{ a }}{{ b }}` is one argument, and an empty value is one empty argument.
   The value is never read again for spaces, quotes, operators, or
   placeholders.
3. **The whole filled command is checked** against the built-in blacklist,
   every segment of an `&&`/`||` chain before the first starts, so
   `template git {{ string }}` cannot run `git reset`. Then against the
   exclusions: when only an allow rule approved the shape, filled values an
   exclusion matches (`!exact git add secrets` against
   `git add {{ string }}`) need an approval of their own
   (`ApprovalRequired`). A shape this run approved explicitly, or one an
   exclusion already matched (so it was asked about), runs.
4. **Each program is found without a shell.** It must be on `PATH` and run
   natively: on Windows an `.exe` or `.com`, never a `.cmd` or `.bat`; on Unix
   a native executable or a `#!` script, never a file the system would hand to
   `/bin/sh`. A shell builtin or alias is not found. A refusal is
   `TemplateTarget`.

These four failures, and `MissingValue`, are not command failures: no
`--when-error` handler, allowed timeout, or transclusion notice absorbs them.
A command's result is cached for the composition by its filled program and
argument list, so the same approval with different values runs again, while
the same filled command runs once.

Authorization and results are separate caches. Authorization includes the
execution mode and typed shape or exact bytes; one composition judges every
command against one captured configuration. A result hit grants no
permission: the current template is filled and validated, and the built-in
blacklist, exclusion, and target checks run before a result can be reused. A
saved shape contains no runtime values.

Template grammar permits fixed program words, literal argument fragments,
placeholders, `&&`/`||`, and only `> /dev/null`, `2> /dev/null`, `2>&1`, and
`>&2` redirections. Pipes, semicolons, background execution, append/input
redirection, and variable program words or redirect targets are refused in
template mode, including under prefix or once approval. Values containing
those characters are still argument data. Redirection order matters:
`2>&1 > /dev/null` keeps stderr on the original stdout destination;
`> /dev/null 2>&1` discards both.

The shell runtime rejection chain omits a refused value. Earlier document
schema validation has its own diagnostics and may display that value; this
is not a secrecy guarantee for every composition error.

```mermaid
flowchart TD
    A["::shell tool {{ x }}"] --> B{approved by}
    B -->|exact or prefix| C[run the interpolated bytes]
    B -->|template or shape| D[evaluate and check each value]
    D --> E[fill one argument per word]
    E --> F[check the filled chain against the built-in blacklist and the exclusions]
    F --> G[resolve each program without a shell]
    G --> H[run, or reuse the result of the same filled command]
```

## Interactive Approval

When the built-in blacklist does not refuse a command and no rule
pre-approves it (or an exclusion matches it), and both stdin and stderr are
terminals, `md` asks about it on stderr. The prompt lists only the choices
the command is eligible for, numbered in this order:

| Choice | Listed when | Saves to the user's `permissions.shell-commands` |
|--------|-------------|-------|
| Allow this exact command | resolved-byte approval is eligible and every value is known now | `exact <resolved command>` |
| Allow this command shape | the command has a placeholder and valid template grammar | `template <shape>`; the command runs as a template |
| Allow this program with any arguments | every program word is fixed | `prefix <program>` for each distinct program of the chain |
| Allow once | always | nothing; this run only (for a command with no exact choice, its shape for this run) |
| Deny for this run | always | nothing; the run stops, and the next run asks again |

There is no "always deny": the only list that refuses is the built-in one. To
make a command always ask, add a `!` entry yourself.

The program-word restriction comes from the authored command, even when a host
allows it to run as resolved bytes after template grammar fails. For example,
`{{ tool }} probe` and `git --version && {{ tool }} probe` cannot offer or save
program approval; their eligible choices remain exact, once, and deny. This
does not enable interpolated executables in document shell directives,
blocks, or frontmatter shell values.

A command with a placeholder shows each one as `{{ name: type }}`, and its
resolved bytes beside it when they are known:

```text
  ⚠  Shell Approval Required
  Source:   /work/doc.md:line 4
  Command:  just clean --out {{ out: string }}/build
  Resolved: just clean --out dist/build

  1 │ Allow this exact command               (saves "exact just clean --out dist/build" to your shell-commands)
  2 │ Allow this command shape               (saves "template just clean --out {{ string }}/build" to your shell-commands; runs as a template)
  3 │ Allow this program with any arguments  (saves "prefix just" to your shell-commands)
  4 │ Allow once                             (this session only)
  5 │ Deny for this run                      (stops the run; asks again next time)
```

A placeholder whose declared type is not string-like is approved with the
broad `string` type, and the prompt says which validator still checks the
value: `seq {{ count: string (validated as number) }}`. A value that is not
known yet is never shown, and never shown as an empty string: such a command
has no `Resolved:` line and no exact choice.

A command an exclusion matches adds an `Excluded:` line naming the `!`
entry and the file that holds it. No choice removes the exclusion.

A number that names no listed choice is refused and the prompt is shown
again. Input that ends without an answer denies. Without a terminal there is
no prompt: the command fails with the approval-required error, which names
the user configuration and the rules that would allow it, or, for an
excluded command, the exclusion (no rule can approve that one).

`md compose` decides each command site once, before anything runs. An
"always allow" choice saves its rule to the user's
`permissions.shell-commands` (in `~/.darkmatter.yaml`, or the file its
`permissions` reference names), and the rule approves matching commands for
the rest of the run. Saving never changes what the run already captured,
never edits a repository's file, and never removes an exclusion. When the
rule cannot be saved (an exclusion still matches it, there is no home, or
the file cannot be written), the command is still approved for this run and
the run reports a `system/file/not-writable` warning saying why. A saved rule
answers the next run without a prompt, and a rule already in the list is not
written again.

The approval request a handler receives says which choices it may offer
(`ShellApprovalRequest::offered`) and, for a command with a placeholder,
carries its template (`ShellApprovalRequest::template`): the shape a
"this command shape" choice persists, and the display form
`git --version {{ word: string }}`. A command whose value is produced later
in the run (see below) has no bytes yet, so it is never offered the exact
choice, and its request leaves `normalized_exact` empty. A decision for a
choice the request did not offer is treated as a denial.

A handler installed on composition itself (`with_shell_approval_handler`) is
offered the shape the same way. Choosing it (`AllowTemplatePersist`) saves the
`template` rule and runs the command as a template; "allow once" on a request
that offers no exact choice approves the shape for the rest of the
composition. `darkmatter_cli::approval::approve_with_io` runs one prompt
session over any reader and writer, which is how the prompt is tested.

## Dry runs

A dry run composes a document to show what it would produce, with no effect
at all: no command runs, no login shell is started, no network packet is
sent, no provider API is queried, no approval is asked for, and no cache is
read or written. A library caller asks for one with
`ComposeOptions::with_dry_run()`:

```rust
use darkmatter::markdown::compose::ComposeOptions;

let options = ComposeOptions::new().with_dry_run();
assert!(options.is_dry_run());
let session = options.passive_session().expect("a dry run records into a session").clone();
// compose with `options`, then read what was left as written:
for deferral in session.deferrals() {
    println!("{:?}: {}", deferral.construct, deferral.reason.describe());
}
```

### What a dry run leaves as written

Work that needs an effect is not an error in a dry run. It is *deferred*: its
authored text stays in the output exactly as written, and the session
records a `Deferral` saying which construct was left (`construct`), why
(`reason`), its authored text, and its frontmatter key or line when known.
Everything that does not depend on it composes as usual.

Given this document:

```md
---
branch: $(git branch --show-current)
title: Release
---
# {{ title }}
On {{ branch }}.
::shell git log -1
::block when="branch == 'main'"
Ship it.
::end-block
Alias {{ has_alias("ll") }}.
```

a dry run composes:

```md
# Release
On {{ branch }}.
::shell git log -1
::block when="branch == 'main'"
Ship it.
::end-block
Alias {{ has_alias("ll") }}.
```

and records five deferrals: the `branch` value, the `{{ branch }}` span that
reads it, the `::shell` line, the `::block` whose condition reads `branch`,
and the `has_alias` call. `title` composed, because it reads nothing deferred.

| Construct (`DeferredConstruct`) | Left as written when | Reason (`DeferralReason`) |
| --- | --- | --- |
| `FrontmatterValue` | a `$( … )` value, or a value that reads one | `Command`, `DependsOn` |
| `Interpolation` | a `{{ … }}` span that reads a deferred or absent value, calls an effectful function, or reads a file the host declared created or changed (`load_data`, the frontmatter readers, `find_files`) | `DependsOn`, `MissingInput`, `WrittenAtLaunch`, `CreatedAtLaunch`, `ChangedAtLaunch`, `ShellProbe`, `NetworkProbe`, `ProviderQuery` |
| `ShellDirective` | a body `::shell` line | `Command` |
| `ShellBlock` | a body `::shell-block` region | `Command` |
| `BlockCondition` | a `::block when=…` whose condition reads a deferred value or asks about a file the host declared created or changed (`file_exists`, a content or listing reader); the whole region stays, directive lines included (inside a `::map`/`::filter` copy too, where its body is still expanded) | `DependsOn`, `MissingInput`, `WrittenAtLaunch`, `CreatedAtLaunch`, `ChangedAtLaunch` |
| `Collection` | a `::map`/`::filter` whose `when=`, source, positional callback, `filter=`, `while=`, `until=`, or `sort=` reads a deferred or absent value or calls an effectful function; the whole region stays as written and inert, so nothing inside it (a `{{ i }}`, a `::file` target) runs, and `authored` is the region | `DependsOn`, `MissingInput`, `WrittenAtLaunch`, `ShellProbe`, `NetworkProbe`, `ProviderQuery` |
| `Transclusion` | a `::file`/`::code` whose target or `when=` reads a deferred value, or whose target is a file the host declared created or changed, or a `prologue`/`epilogue` that does; the directive stays as written, its target unread. The condition-blind pre-flight walk (`Markdown::compose_preflight`) sets the same directives and sections aside instead of parsing or resolving them | any |
| `SchemaTemplate` | a `$schema` slot whose read would need approval; the schema's checks are not run | `ReadNeedsApproval` |
| `SchemaCheck` | a schema problem with a value the host declared written at launch; that value is judged when it is known | `WrittenAtLaunch` |

A transclusion deferred for network approval also records the
`prologue` or `epilogue` key for a frontmatter section. The section
adds no text to the preview until the host can read it.

The effectful functions are those that start the login shell (`has_alias`,
`can_execute`, …), send packets (`ping`, `ping_under`), or query a
provider's API (`pr`, `cicd`, …). A pure function such as `upper` still
evaluates.

### How deferral spreads

A read of a deferred value is unavailable, and that travels through the
expression like any evaluation error: through lookups, conditions,
collections, function arguments, member paths (`branch.name`), and values
derived from it. `try(…)` and `||` never turn it into a value, so a fallback
cannot hide what a dry run skipped. The surface that started the evaluation
keeps its own text: a span, a whole `::block` region, a whole `::map` or
`::filter` region, or a frontmatter value, which is then deferred in turn.
A collection that meets an unavailable value at a later item keeps none of
the copies earlier items produced. A failure on values the dry run does
know is still a failure: a boolean `sort=` key is
`directive/invalid-option` and `i => i / 0` is
`expression/arguments/invalid-value`, `expression/invalid-type`, `expression/malformed`, `expression/unknown`, dry run or not. The session is shared by every clone of the
options, so a transcluded document, a schema slot, and a callback report
into the same list.

### Did this evaluation defer?

The session's list is the report: it holds each deferral once, however
many times it was recorded. Two frontmatter values, two sequence tasks, or
two `with:` bindings holding the same `{{ file_exists('gen/facts.md') }}`
record equal deferrals, and the list grows only for the first. So a host
that needs to know whether one evaluation deferred opens a recording scope
around it and reads the scope, never the list's length:

```rust
use darkmatter::markdown::compose::passive::PassiveSession;

let session = PassiveSession::new();
let recording = session.recording_scope();
// evaluate one value with options holding `session`
let deferred = recording.deferred();
drop(recording);
```

A scope keeps every deferral recorded through the session while it is
open, repeated ones included, from any handle that shares the session
(a `forking_declarations` fork, a transcluded child), and scopes nest. Each
deferral still reaches the session's list once. Open a scope around one
evaluation at a time: two unrelated evaluations running at once on one
session would share it.

### Values a host declares absent

A host that reports a missing input itself (Claudine's dry run reports each
missing required input as its own finding) can declare that name absent
before composing, with `PassiveSession::defer_absent(name, reason)`. A read
of an absent name that finds no value is then unavailable for that reason
(`MissingInput` for a missing input), so it stays as written and spreads
like any deferred value, and the schema stage does not report the same name
as a missing required property. A value the read does find (a default, a
setter) reads as itself:

```rust
let options = ComposeOptions::new().with_dry_run();
let session = options.passive_session().cloned().unwrap();
session.defer_absent("topic", DeferralReason::MissingInput { name: "topic".into() });
// `Topic is {{ topic }}.` composes as written; `$schema: { topic: string(required) }` passes.
```

A host that knows the run will *replace* a value before this composition
(Claudine's sequence dry run, for a key an earlier task's lifecycle `set`
writes, or a later step's `seq.outputs`) declares it with
`PassiveSession::defer_written(path, reason)`. Unlike an absent name, a
written one is unavailable *whatever it holds now*: the document's own
`topic: missing` is not what the run will read. `path` is a top-level name
(`topic`) or a member path (`seq.outputs`); a read of it or below it
(`seq.outputs[0]`) is unavailable for `WrittenAtLaunch`, while a sibling
(`seq.index`) reads as itself. What decides is the value a read selects,
not how it is written: `seq.outputs`, `seq['outputs']`, `(seq).outputs`,
and `seq['out' + 'puts']` all select `seq.outputs`, so all four are
unavailable, in an interpolation, a `when=` condition, a frontmatter value,
an inclusion target, and a `::map`/`::filter` callback or option alike. An
explicit `fm.` read names the document's own property, so when the host
binds a global `seq`, `fm.seq.outputs` (or `fm['seq'].outputs`) reads the
document's authored `seq:` and is not the written value. A schema problem
with a written top-level value is not reported; a `SchemaCheck` deferral
names it instead:

```rust
session.defer_written("topic", DeferralReason::WrittenAtLaunch { name: "topic".into() });
// With `topic: missing` and `$schema: { topic: enum(a) }`, no constraint
// error: one `SchemaCheck` deferral. `::block when="topic == 'a'"` stays
// whole as a conditional.
```

### Files a host declares created

A dry run runs no lifecycle event, yet a real run's `initialize` can create
a file a later read needs, append to one that exists, or rewrite an existing
file's frontmatter:

```yaml
initialize:
  - ensure_file: [gen/notes.md, "Notes."]
```

with `::file gen/notes.md` in the body. A host finds such writes with
`lifecycle::created_files(stack)`, which lists every side effect that writes
a file and whose file operand is text (one under a `when:` branch too,
marked `conditional`; a `{{ … }}` operand is listed with `template: true`).
Which effects write a file comes from the effect catalog itself: every
`EffectDescriptor` declares a `file_change`, and `lifecycle::file_change(verb)`
reads it, so a new effect cannot be missed. `CreatedFile::change()` says
what the effect does:

| `InitializerChange` | Effects | Absent file | Existing file |
|---|---|---|---|
| `CreatesIfAbsent` | `ensure_file` | created | left as it is |
| `CreatesOrAppends` | `append_line`, `append_jsonl` | created | content changes |
| `ChangesExisting` | the seven frontmatter verbs (`set_frontmatter`, `merge_frontmatter`, …) | still missing | content changes |

`ensure_dir`, `set`, and `http_post` write no file. `CreatedFile::properties`
lists the frontmatter keys a write changes: the key a single-key verb names
as literal text (`set_frontmatter: [gen/facts.md, ready, true]` → `[ready]`),
the fields of a literal `merge_frontmatter` object
(`"{{ {ready: true} }}"` → `[ready]`), or nothing for an effect that writes no
frontmatter. It is `None` when the keys are known only when the event runs.

`created_files` lists only the writes an effect declares. A stack can also
change files in ways no listing names: a `shell` command (or a `set` with a
whole-value `$( … )`), an `edit` the user saves, or a `prep` or `proxy`
whose target runs its own events. `lifecycle::writes_unknown_files(stack)`
answers whether a stack holds any of these, so a host that summarizes what
runs before a later read treats such a stack as possibly writing anything:

```yaml
start:
  - shell: "publish ./doc.md"   # writes_unknown_files → true
  - set_frontmatter: [doc.md, ready, true]   # listed by created_files
```
Two writes to the same destination keep both effects
(`InitializerChange::combine`): `ensure_file` and then `append_line` on one
file, literal or templated, behaves as the append alone. An ensure paired
with a frontmatter rewrite retains both effects as `CreatesOrRewrites`.
The host can use `appended_body(path)` to check whether an existing
document's cached body may gain more text.

`CreatedFile::target(source, context, mutation_root)` resolves a literal
operand exactly as the effect will, and gives `None` for a template and for
a target the effect refuses because it lies outside the engine's mutation
root, which the run never writes. For a template, the host either resolves
its text itself and calls `CreatedFile::target_as(resolved, …)`, or, when it
cannot know the value before the event runs, calls `CreatedFile::pattern(…)`,
a `WritePattern` of the operand's literal text with anything where a span
stands (`logs/{{ day }}.jsonl` reaches only `logs/*.jsonl`; an operand that
starts with a span reaches anything below the mutation root). The host then
declares each one:

```rust
let session = options.passive_session().cloned().unwrap();
session.declare_initializer_write(&target, InitializerChange::CreatesIfAbsent,
    DeferralReason::CreatedAtLaunch { path: "gen/notes.md".into() });
// or, for a destination it cannot resolve:
session.declare_unresolved_write(pattern, change, reason);
// `::file gen/notes.md` stays as written: one `Transclusion` deferral.
```

`PassiveSession::defer_created(path, reason)` is the `CreatesIfAbsent`
declaration. Every reader then asks one of three questions before it treats
what it finds as a verdict:

| Question | Answers | Asked by |
|---|---|---|
| `initializer_changes(path)` | a file that may not exist yet, or an existing one an append or frontmatter rewrite targets (`ChangedAtLaunch`) | `::file`/`::code`, `prologue`/`epilogue`, `::toc-linking` (`Transclusion`), the pre-flight walk and reference graph (not walked), `load_data` (`Interpolation`), `frontmatter`/`try_frontmatter`/`markdown_title`/`markdown_body_empty`/`validate_schema` and the schema files and named-type imports `validate_schema` reads |
| `created_file(path)` / `created_among(candidates)` | a missing file the run may create; an existing file always exists | `file_exists` (`BlockCondition`), every missing-file reader, `::toc-linking` target selection (composition, the reference graph, and the pre-flight walk), reference validation |
| `changes_listing(folders, matches)` | a file absent now that the listing would select, or an unresolved write below one of the folders | `find_files`, `::file-links` (glob and `--dir`) (`Transclusion`) |

A `::toc-linking` chain is walked in order: an alternative that is missing
now but may be created would be selected first, so the directive waits for
launch, as it does when the run changes the first existing alternative's
headings. A `::file-links` listing waits only when the run may add a file it
would list; appending to a file it already lists changes no listing.

A declared file is matched by the entry it names, not by its spelling:
`sub/../gen/notes.md`, a folder reached through a symbolic link, and, on a
volume that opens another case's spelling, `GEN/Notes.md` are the same
file. A pattern is matched by text. A file no declaration reaches is read
as it is, and every other missing file is still refused.

A host can load a document before a lifecycle action rewrites its
frontmatter. For example, `set_frontmatter: [doc.md, prologue, ./intro.md]`
can run before the host composes the document it already loaded. The
host names the rewritten fields so composition can defer reads of those
fields on the cached copy:

```rust
session.declare_rewritten_field(&document, Some("prologue"),
    DeferralReason::WrittenAtLaunch { name: "prologue".into() });
// `None` instead of `Some(key)`: every field may change (a `merge_frontmatter`
// of a value whose keys are known only when it runs).
```

A host with an unresolved destination can declare the same field with
`declare_unresolved_rewrite(pattern, key, reason)`. Composition, preflight,
and reference analysis treat a rewritten `prologue` or `epilogue` as a
`Transclusion` deferral, including a section absent from the cached
document. The readers still inspect unaffected fields and documents.
A host that reads a field by name itself asks `rewritten_field(document, key)`.
`rewrites_unknown_keys(document)` tells a host when a document-wide
check needs to wait because the declaration cannot name the affected keys.

### What a dry run still refuses

A dry run never turns a refusal into a deferral:

- a blacklisted command is refused first, as a real run would refuse it;
- a remote read the configuration denies keeps its typed refusal, and one it
  allows is fetched without being stored;
- a function or call the document may not make at all fails as it would in
  a real run.

Claudine's passive document check (`--dry-run` on `compose`,
`inline-compose`, and `sequence`) composes through this mode, marks each
deferred construct in its preview, and reports each as its own not-checked
row.

## Timeouts

- Default timeout: 10 seconds
- Override globally: `--timeout <seconds>` (CLI) or `ComposeOptions::with_shell_timeout()` (library)
- Override per-command: `$(cmd)::timeout:<seconds>` (frontmatter only)
- Default timeout behavior: compose error
- With `--allow shell-timeout`: timed-out commands are replaced with an empty string and compose emits a warning instead of failing

## Integration with External Tools

When Darkmatter is used through an external orchestrator (such as Claudine), the pre-flight flow can be bypassed in favor of the orchestrator's own approval system. In this mode, Darkmatter receives a set of pre-approved commands and skips its own rule and interactive approval checks; each command it runs still meets the built-in blacklist. See the [Claudine/Darkmatter boundary](#claudinedarkmatter-boundary) below for details.

### Claudine/Darkmatter Boundary

**Darkmatter's role is discovery.** It walks the document graph condition-blind — following transclusions, resolving interpolation, parsing `::shell`/`::shell-block` directives, and scanning frontmatter for `$(...)` expressions. `Markdown::compose_preflight(&request)` takes the same [`ComposeRequest`](../topics/compose-requests.md) the compose pass will use and returns a `ComposePreflightReport` whose `approval_set()` is every command that could run under any state, without checking policy files or making approval decisions. (`collect_shell_commands` remains as the lower-level entry point that returns the raw entries.)

**Every file target is checked.** Discovery resolves the target of every `::file`, `::code`, and `::toc-linking` directive, including those in false branches. A `::file` child is walked for commands. A `::code` or `::toc-linking` target is only resolved: pre-flight never reads it, fetches it, or looks inside it for commands. A `::toc-linking` fallback chain follows composition's rule: the first existing alternative wins, a trailing `false` suppresses the directive, and otherwise the first alternative's failure is reported. A target that does not resolve fails pre-flight with the same [`failure` class](../errors/file-reference-failures.md) composition would report:

```md
::code &src/main.rs                     resolved; recorded in the report's graph
::toc-linking "&missing.md | false"     suppressed; no error
::toc-linking &missing.md               fails pre-flight with the class `no-match`
```

In a dry run, a target the run's initializer may create or change first is
not resolved here: a `::toc-linking` chain whose selection may differ at
launch is skipped, as composition leaves it unchecked (see
[Files a host declares created](#files-a-host-declares-created)), while a miss no
declared write reaches still fails.

The library returns that failure as a typed error, whose block ends in a
`failure: no-match` row. `md compose` finds the same target in its earlier
reference check and lists it in the
[reference report](../errors/file-reference-failures.md#the-reference-report), whose
data outputs carry the class in each diagnostic's `detail.failure`.

Each resolved `::code` and `::toc-linking` target appears in `ComposePreflightReport::preflight_graph` as a `PreflightTargetEdge` on its document's node (`targets`), separate from the `::file` edges that composition reuses.

**Before the body exists.** An orchestrator that must run a step before the body's includes exist (Claudine's `initialize`) reads the frontmatter first with `ComposeOptions::only_frontmatter_surface()`. That projection never walks the body graph; its approval set is `collect_frontmatter_shell_commands`, the document's frontmatter `$(...)` commands alone. The full condition-blind discovery above runs after the step, on the settled document.

**Claudine's role is authorization.** It takes the approval set from Darkmatter, merges in commands from its harness, checks everything against the captured `permissions.shell-commands`, and prompts the user once for anything missing. The merged, authorized set is handed back to the pipeline as the execution membership source.

**Each command site is reported.** Besides the deduped resolved-byte entries, the report's `candidates` holds one `ShellCandidate` per command site, never merged by bytes: its authored template, typed against the schema of the document that owns it (a transcluded child uses its own), whether it may run as resolved bytes, and the bytes discovery resolved for it.

**Late values.** A host whose commands read values the run produces later (Claudine's sequence outputs, for example) declares those roots with `ComposeOptions::with_deferred_shell_roots`. Discovery does not evaluate a placeholder that reads one, directly or through a frontmatter value derived from one, and marks it `HoleTiming::Deferred`. Its command has no resolved bytes, so it can be approved only as a template (`ModeRequirement::TemplateRequired`); one whose authored text is not a valid template fails pre-flight with `TemplateGrammar`. Declaring a root late does not make it readable: availability stays with the host's globals. The command's other placeholders are still checked for missing values. A late root names a host global: `fm.<root>` reads the document's own property of that name and is an approval-time value.

#### Parsed-once syntax for a host

A host that analyzes the same authored text several ways (Claudine's sequence preflight) builds one `expression::PreparedInterpolation` per text and reads it through `view(range)` instead of re-parsing. The collection retains each placeholder occurrence with its range, trimmed text, and the spanned syntax or the located `PreparationError`; `PreparedPlaceholder::expr()` gives the plain `Expr` (erased once, cached). A view translates coordinates for a sub-range, such as the command inside a `$( … )` wrapper found by `authored_shell_command`. The parsed counterparts — `validate_interpolation`, `parse_authored_prepared`, `CommandTemplate::project_types_prepared`, `project_hole_expr`, `DeferredShellRoots::late_roots_of_expr`, and `placeholder_guard_expr` — share their analysis bodies with the text functions, which remain. The collection holds syntax only: no values, schema, guards, or approval decisions, and evaluation is unaffected.

#### Guarded values

A guard that encloses a command proves things about the values it reads. In
a document body, a command inside `::block when="…"` runs only when the
condition held, because composition removes a false block before any command
runs:

```md
::block when="release_tag"
::shell git tag {{ release_tag }}
::end-block
```

`release_tag` is present whenever `git tag` runs, even when it is missing
while commands are approved. Such a placeholder waits for its command
(`HoleTiming::Guarded`): the command can be approved only as a template, and
the value is read and checked when the block is actually selected, before any
segment of the chain starts. If the guard is false, the block is removed and
nothing is read or run. The same applies to every command of a
`::shell-block` inside the block. Nested blocks combine: a command inside
`::block when="a"` and then `::block when="b"` has both guards.

Only a guard excuses a missing value, and only for what it proves on its true
side:

| Around `::shell tool {{ x }}` | Missing `x` at approval |
| --- | --- |
| no block | `MissingValue` |
| `::block when="x"`, `when="x != null"`, `when="file_exists(x)"`, `when="is_string(x)"`, `when="a && x"` | waits for the command |
| `::block when="!x"`, `when="is_null(x)"`, `when="x != ''"`, `when="x \|\| y"`, `when="x.a"` | `MissingValue` |

A schema declaring the property required does not excuse a missing value, and
`when="x"` does not excuse a missing `y` in `tool {{ x }} {{ y }}` or a read
of `x` outside the block. A frontmatter `$( … )` value is never guarded, even
when a block that reads its key is the only use of it. A command that must
wait this way and is not a valid template fails with `TemplateGrammar`.

A host that runs commands under its own conditions types each command under
those guards through the same type scope, so the rules above apply there too:
a placeholder its guard proves present waits for its command, and a `null`
read once the guard has selected the action fails that action with
`MissingValue`. Claudine does this for a lifecycle item's `when:` (its `then:`
and the actions written beside the `when:` get the true side, its `else:` the
false side, nested items combining) and for a sequence task's `when:`, which
covers that task's `shell:` command and `with:` values but not the document a
`prompt:` task composes. A lifecycle `set` ends what a guard proved about each
key it writes for the actions after it, including after the item that
contains it.

A guard also narrows the type a placeholder approves as. Under
`::block when="mode != 'release'"` with `mode: enum(release, debug, test)`, the
placeholder in `deploy {{ mode }}` approves as `{{ enum(debug,test) }}`, and a
saved rule for the whole enum still covers it. A narrowing to a non-string
type keeps the broad `{{ string }}` approval and is shown as
`string (validated as number)`. Discovery and the compose pass type a body
command under the same enclosing blocks, so the narrowed shape approved before
composition is the shape that runs. When the command runs, the value must pass
both its declaration and the narrowed type; a value that changed type after
the guard (for example through a `set`) fails with `TemplateValueRejected`.
A host's late-value barrier never reads a guarded placeholder, and checks a
late value only against its declaration, leaving the narrowed type to the
command that is reached.

The whole path, from the guard to the command that runs:

```mermaid
flowchart TD
    A["placeholder {{ x }} in a command"] --> B["type scope at the site:<br/>declaration + enclosing guards"]
    B -->|"x proven present by a guard"| C["hole waits for its command<br/>(HoleTiming::Guarded)"]
    B -->|"x not proven present, value missing"| F["pre-flight fails: MissingValue"]
    B -->|"x present at pre-flight"| D["resolved bytes or template"]
    C --> E["approved only as a template,<br/>typed with the narrowed type"]
    D --> G["approved by exact, template, or prefix rule"]
    E --> H{"guard at run time"}
    H -->|"false"| I["region removed: nothing read, nothing runs"]
    H -->|"true"| J["read the live value"]
    J -->|"null"| K["MissingValue: no segment starts"]
    J -->|"fails declaration or narrowed type"| L["TemplateValueRejected: no segment starts"]
    J -->|"passes"| M["fill one argument per hole,<br/>built-in blacklist and exclusions, then run"]
    G --> M
```

Which guard forms prove what, how equality treats missing values, and when a
write ends a fact are in
[What a Guard Proves](../topics/darkmatter-expressions.md#what-a-guard-proves).

A host that places commands where their values may change before they run (a sequence task after the first) also calls `DeferredShellRoots::with_placeholders_template_required()`. Every command with a placeholder is then `TemplateRequired`, even when all its values are known: it contributes no resolved bytes, is never offered "this exact command", and an `exact` rule for its current bytes does not cover it. Its approval-time placeholders are still evaluated and checked for missing values, and a command with a placeholder that is not a valid template fails with `TemplateGrammar`. A command with no placeholder is unaffected.

```md
---
latest: "{{ last(seq.outputs) }}"
---
::shell just test {{ last(seq.outputs) }} --package {{ pkg }}   <!-- template only; `pkg` must be present -->
::shell just clean {{ latest }}                              <!-- template only, through `latest` -->
```

**During composition**, Darkmatter receives the pre-approved set via `pre_approved_commands` on `ComposeOptions` (a `ShellPreApprovals` holding resolved bytes and template shapes) and bypasses its own approval flow. Each command must prove membership: its resolved bytes are in the exact set, or its authored shape, re-typed against its owner's schema, is in the template set. A template-only site is never admitted by bytes, and execution never adds the bytes it resolved to either set. A command admitted by its shape runs as a template, with the checks of [Running a command as a template](#running-a-command-as-a-template); a pre-approval never skips them.

Membership is judged after the warnings of the collection walk are judged against the request's blocking policy (`ComposeOptions::with_blocking_policy`). A denied warning only that walk finds, such as an invalid schema trigger in a child that composition skips (`::file child.md when=false`), stops composition with `MarkdownError::BlockedDiagnostics` before any command runs, whatever the pre-approved set holds. `Markdown::compose_preflight_approvals` applies the same check before it reads a policy file or asks the approval handler, and returns the stop as `ShellExpansionError::Preflight`.

**Running templates elsewhere.** A host that runs commands itself (Claudine's sequence and lifecycle runners) uses the same checks from `shell_expansion::template`: `fill_template` to fill a template through a `HoleEvaluator`, `resolve_late_values` to check values the run produced before a step's first command, `check_filled_chain` for the built-in blacklist, `filled_template_needs_approval` for the exclusions (`LifecycleHost::shell_exclusions` supplies them), and `resolve_direct_target` for each program. A host-owned whole-value `$( … )` (Claudine's lifecycle `set`) is a `ResolvedShellValue`; `with_template` makes it run as its typed template, `with_late_values` hands it values already checked at a barrier, and `execute_shell_values_with` reads its other placeholders through the host's own `HoleEvaluator`. Its pre-approval is then its shape, not its bytes. `ResolvedShellValue::template_only` keeps such a value whose interpolated text no longer reads as a command, so it can run only as its template.

**Values that do not exist yet.** A host global declared `Availability::ExecutionDependent` (Claudine's `loop` before a loop's first iteration) has no value at discovery. A placeholder reading one is unknown, not missing, and a body `::shell` or `::shell-block` command reading one contributes neither bytes nor a site: the preparation that binds the value discovers and audits it.

This separation ensures:

- The orchestrator never needs to understand transclusion, interpolation, or the document graph
- Darkmatter never needs to understand the orchestrator's harness, interactive prompting, or session lifecycle
- There is exactly one place where shell approval decisions are made

## See Also

- [Shell Expansion](../inline/shell-expansion.md) — `::shell` directive syntax, output handling, and error exit codes
- [Frontmatter Shell Expansion](../inline/fm-shell-expansion.md) — `$(cmd)` expressions in frontmatter
- [Shell Blocks](../inline/shell-blocks.md) — `::shell-block` / `::end-block` multi-command directives
- [Darkmatter Compose Pipeline](../darkmatter-compose-pipeline.md)
