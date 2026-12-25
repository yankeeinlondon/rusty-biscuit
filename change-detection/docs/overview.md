# How change detection works

Change detection answers one question about a Git change: *what did it
touch, and what else may it affect?* You ask it through the `change` command
([CLI reference](cli.md)) or the `change-detection` library's `analyze`
function. Both return the same report, described field by field in
[the change report](report.md).

This page explains the ideas behind that report: which two sides are
compared, how a report is built, what its outcome and exit code mean, and
how much weight each piece of evidence can bear.

## What you can use it for

Each example below is a common question, the command that answers it, and
what the report tells you. The repository paths come from this monorepo.

**"I added a CLI subcommand. What did I change, and which docs need a
review?"** Run `change repo --base HEAD~1 --head HEAD` after committing.
For a commit that adds `sniff repo language`, the report lists:

- the 8 modified files;
- the 13 declarations that changed (functions such as `run` and
  `render_text` modified, six test functions added);
- 6 added tests, under `test_changes`;
- about 36 `sniff/docs/cli/*.md` pages, as `documentation_declared`
  effects, because their `blast_radius` lists `sniff/cli/src/args.rs` or
  `sniff/cli/src/commands.rs`.

**"I bumped a dependency. Who is affected?"** Run the same command on a
commit that raises `resvg` from `0.45` to `0.47` in two manifests and
updates `Cargo.lock`. The report lists:

- each manifest record that changed, with old and new requirements, for
  example `biscuit-terminal/lib/Cargo.toml` `resvg` `0.45 → 0.47`;
- each `Cargo.lock` record that changed, for example `kurbo` `0.11.3 →
  0.13.1`, or `gif` removed;
- every workspace package that depends on the edited packages, directly
  or through other packages, as `cargo_declared` effects. For this commit,
  that is 31 packages.

**"I edited CI configuration. What changed?"** For a commit that removes
`"schedule"` from two `events` arrays in `.github/ci/environments.json`, the
report says that key `environments` changed value, that it was an array
before and after, and where it starts. Arrays are compared in order and
reported whole, and values never appear in a report. So the report says
which top-level key changed, not which item inside it. Use `git diff` to
see the value.

**"What does my uncommitted work touch?"** Run `change`. It reads every
tracked and nonignored untracked file from disk, so it takes longer than the
two-commit mode. On this monorepo a run takes tens of seconds. The report
covers staged, unstaged, and new files together: changed declarations, added
and removed tests, and every package that depends on a package you edited.

### When a simpler tool is enough

Some questions have a faster, narrower answer elsewhere in this monorepo:

| Question | Narrower tool | Use `change` when you also need |
|---|---|---|
| Which documents list a changed file in `blast_radius`? | `sniff blast-radius` (dirty, staged, or last commit) | Any two commits, matches on the old side of a deletion or move, and the reason for each match |
| Which workspace packages depend on which? | `sniff repo package-dependencies` | Only the packages that depend on *this* change, with the path between them |
| What does a changed file declare now? | `hug functions --changed` (Tree Hugger) | What changed between the two sides: added, removed, or modified declarations and tests |
| Which files changed? | `git diff --name-status` | Configuration keys, Cargo records, and declarations inside those files |

### What to expect in a report

- **Many limits.** On a large monorepo a report commonly carries more than
  a hundred limits: macros, trait dispatch, unresolved references, and
  packages whose ownership is ambiguous. The limits apply to the whole
  analysis, so filter them by `path` to the files you care about. In JSON,
  for example:

  ```sh
  change repo --base HEAD~1 --head HEAD --json \
    | jq '.limits[] | select((.path.utf8 // "") | startswith("sniff/"))'
  ```

- **Unchanged declarations are listed too.** `declarations` holds every
  declaration in a changed file. Filter on `change` for those that changed.
- **Effects are possibilities, not facts.** See
  [What the evidence means](#what-the-evidence-means).

## Comparison modes

Every report compares an **old side** with a **new side**. Pick the mode
that matches the question you are asking:

| Mode | CLI | Old side | New side | Use it to ask |
|---|---|---|---|---|
| `worktree` | `change` | `HEAD` | Final on-disk bytes of tracked and nonignored untracked files | "What have I changed so far, committed or not?" |
| `staged` | `change repo --staged` | `HEAD` | The index | "What will my next commit contain?" |
| `commits` | `change repo --base A --head B` | Commit `A`'s tree | Commit `B`'s tree | "What does this branch or release change?" |

Before the first commit, `HEAD` does not exist, and the old side of
`worktree` and `staged` is an empty tree.

What each mode reads:

- **`commits`** reads only the two resolved commits and their objects. The
  working tree, the index, and the state of your checkout play no part, so
  the same two commits give the same report on any machine.
- **`staged`** reads `HEAD` and the index, and file contents from the object
  store. A conflicted index (an unfinished merge) fails the comparison.
- **`worktree`** additionally reads every tracked and nonignored untracked
  file from disk, byte for byte, without following symbolic links and
  without running Git filters or end-of-line conversion. The `new` side
  analyzes changed files and Rust, TOML, JSON, YAML, and Cargo inputs from
  those disk bytes, even when Git stores the same bytes. A `HEAD` file with
  the same bytes is read from that copy too, so a missing or corrupt stored
  object is reported only on a side that must read it from Git. A path that was staged but then restored on disk is reported as
  `unchanged_on_disk`, with what was staged kept in its `staging` record.

Nothing in any mode runs a `git` process, a hook, a filter, or code from the
repository, and nothing is written to the repository.

## How a report is built

```mermaid
flowchart TD
    req["AnalysisRequest<br/>(start directory, mode)"] --> cap["Capture both sides once"]
    cap -->|"bad revision, conflicted index,<br/>missing object"| failed["outcome: failed"]
    cap --> old["Old-side snapshot"]
    cap --> new["New-side snapshot"]
    cap --> files["File rows<br/>(added, modified, renamed, ...)"]
    old --> analyzers
    new --> analyzers
    files --> analyzers
    subgraph analyzers ["Analyzers (each reads one side at a time)"]
        config["Config<br/>TOML, JSON, YAML keys"]
        cargo["Cargo<br/>owners, dependencies, Cargo.lock"]
        rust["Rust source<br/>declarations, tests"]
        docs["Documentation<br/>blast_radius declarations"]
    end
    cargo --> impact["Impact join<br/>reverse dependents, source inputs,<br/>test-input facts"]
    rust --> impact
    docs --> impact
    config --> report["Report<br/>sorted, deduplicated"]
    impact --> report
    failed --> report
    report --> json["JSON (--json)"]
    report --> text["Text (terminal or --plain)"]
```

1. **Capture.** Both sides are captured once, at the start. A commit is
   pinned to its tree; the index is copied out; worktree files are read and
   hashed. If something changes while it is being read (an editor saves a
   file mid-capture), that path gets a `capture_changed` diagnostic and the
   report becomes `partial`. If a side cannot be captured at all, the report
   is `failed` and carries no results.
2. **Snapshots.** Each side becomes a snapshot: a complete list of its
   entries and a way to read their bytes. From here on nothing reads the live
   checkout, so every fact describes exactly the side it was captured from.
3. **Analyzers.** Each changed file goes to the analyzer for its type:
   - **Config** compares TOML, JSON, and YAML files as values, key by key.
   - **Cargo** reads every `Cargo.toml` on each side to decide which package
     owns each file, compares dependency declarations, and compares
     `Cargo.lock` rows.
   - **Rust source** parses both versions of a `.rs` file (with
     [Tree Hugger](../../tree-hugger/README.md)), pairs declarations, and
     reports what changed in each and which tests changed. The first Rust
     comparison walks captured Cargo targets and build scripts for literal
     module paths and their gates. For example, an unchanged integration
     test can establish a placement for a changed file in another package.
     The walk reads module syntax. Declaration and reference extraction
     runs for the changed-file comparison, reusing any corresponding syntax
     tree already read by the walk.
   - **Documentation** reads every Markdown document's `blast_radius`
     frontmatter and matches it against the changed paths.

   A problem in one analyzer (a malformed manifest, say) becomes a limit or
   diagnostic for that path and never hides another analyzer's results.
4. **Impact join.** On each side separately, changed packages are followed
   backwards through Cargo path dependencies to their dependents, and
   declared source inputs and any supplied test-input facts are matched.
5. **Report.** Every collection is sorted and deduplicated, so the same
   inputs produce byte-identical JSON.
6. **Render.** The `change` command writes the report as JSON or as text;
   the library returns it as a value.

## Outcomes and exit codes

| Outcome | `change` exits | Meaning |
|---|---|---|
| `completed` | `0` | Both sides were captured. Limits do not change this. |
| `partial` | `1` | Some input could not be captured reliably; the rest of the report is usable. |
| `failed` | `1` | The comparison could not be performed; no result describes it. |

A usage error exits `2` with no report. See [exit codes](cli.md#exit-codes)
for the command's streams and its one special case.

## Versions and identities

A report carries two version numbers. `schema_version` changes when the JSON
shape changes; `analyzer_version` changes whenever *what* is reported
changes, even if the shape does not. Compare two reports only when both
match.

A completed report also carries a `comparison_id`: a digest of both captured
sides, the mode, the analyzer version, the analysis options, any supplied
test-input facts, and how any rooted or native-spelled `blast_radius` path was
interpreted. Two reports with the same `comparison_id` describe the same inputs
analyzed the same way, so it is a safe cache key. It is the same on any machine
when every `blast_radius` declaration uses portable slash-separated relative
paths (such as `src/lib.rs` or `./src/./lib.rs`). Rooted paths depend on where
the checkout sits, and native spellings such as `src\lib.rs` or `C:src/lib.rs`
are interpreted differently on Windows and Unix, so those entries yield a
distinct `comparison_id` whenever their interpretation differs. A partial or
failed report has no `comparison_id`.
[Comparison and identities](report.md#comparison-and-identities) gives the
exact inputs.

## What the evidence means

A report keeps two kinds of statement apart.

**Observed changes** are facts about the two captured sides: which files
differ, which configuration keys, which Rust declarations (and which facet
of each: body, signature, visibility, attributes, documentation), which
dependency declarations, and which tests. These are as reliable as the
capture.

**Possible effects** (`relationships`) are directed links from something
that changed to something that may be affected. Each says *why* it exists,
its `origin`, and the strength of the evidence differs by origin:

| Origin | The link exists because | Strength |
|---|---|---|
| `file_local` | A reference or re-export inside one Rust file resolves to a changed declaration in that file. | Established, within that file |
| `cargo_declared` | A captured `Cargo.toml` declares a path dependency on the changed package (directly or through `via`). | Declared by the build graph |
| `documentation_declared` | A document's `blast_radius` names the changed file. | Declared by the document's author |
| `test_input` | Test-input facts supplied for that exact side say a test reads the changed file. | Declared by the facts' producer |
| `candidate` | A written re-export changed, or other advisory evidence suggests a possible effect. | A lead to check |

Effects are found **per side**. An effect present only on the old side
means the change removed the connection (a dependency was dropped), and it
stays in the report because the former consumer may still be affected.

### Limits

Every gap in the analysis is recorded as a **limit**, so an empty
`relationships` list never means "nothing else is affected". The gaps you
will meet most often:

- **References across files are not resolved.** Rust references are
  resolved within one file only (`cross_file_reference`,
  `name_only_reference`, `unresolved_reference`).
- **Dynamic behavior is out of reach.** Calls through a trait
  (`trait_dispatch`), macro expansion (`macro_expansion`), `cfg`-dependent
  code (`conditional_compilation`), build scripts, generated code, and files
  read at run time (`runtime_input`) are flagged, not followed.
- **Which tests read a file is unknown without test-input facts.** The
  `change` command supplies none, so every completed or partial report it
  writes carries `test_input_facts_missing`. A failed report, whose
  comparison could not be captured, has no limits. A library caller can pass
  facts for each side.
- **Only Rust, TOML, JSON, YAML, and Markdown frontmatter are analyzed in
  detail.** Other files are reported at file level with
  `unsupported_language` or `unsupported_format`.
- **Size bounds.** A file larger than 8 MiB on a side, Markdown frontmatter
  larger than 1 MiB, or more than 10,000 effects from one origin produces
  `analysis_limit_reached`. A Markdown document's bytes are read once to
  compute its identity, and only its frontmatter is kept and parsed, so a
  body of any length cannot hide the document's `blast_radius` declarations.
  A Rust module at a `.md` path is the one full reader. It is held to the
  same 8 MiB bound as any other file, and a worktree copy Git does not have
  can be read only when it is within 1 MiB plus 4 KiB. A `.md` file whose
  frontmatter closes within its first 1 MiB plus 4 KiB is never read as
  Rust: in every mode its module route ends with `module_path_unknown`,
  however long its body. A fence that closes later is not recognized, so
  the file goes through the full read above like any other `.md` module; see
  [Limits and diagnostics](report.md#limits-and-diagnostics).

[Limits and diagnostics](report.md#limits-and-diagnostics) and
[Rust analysis limits](report.md#rust-analysis-limits) list every code.

### What a report never contains

A report never contains configuration values, source text, parser error
messages, absolute paths, host names, or clocks. It names keys, types,
declarations, and locations, so it is safe to log or attach to a pull
request; for repositories using portable slash-separated `blast_radius` paths,
two runs on different machines can be compared byte for byte.

## Using the library

```rust
use change_detection::{AnalysisRequest, Comparison, analyze};
use change_detection::report::Outcome;

let request = AnalysisRequest::new(
    std::env::current_dir()?,
    Comparison::Commits { base: "origin/main".into(), head: "HEAD".into() },
);
let report = analyze(&request);

if report.outcome == Outcome::Failed {
    eprintln!("{:?}", report.diagnostics);
}
for effect in &report.relationships {
    println!("{:?} {:?} -> {:?}", effect.origin, effect.from, effect.to);
}
let json = serde_json::to_string_pretty(&report)?; // the same JSON `change --json` writes
```

`analyze` never panics on repository content and never fails silently: a
comparison that cannot be performed returns a `failed` report with a
diagnostic. `AnalysisRequest` also takes an opaque `repository_id` and
optional `test_input_facts`, each set naming the `inventory_id` it describes.
A set applies to every side whose reported `inventory_id` equals the set's
ID. Both sides share one ID only when they capture the same commit, for
example a branch and a tag on that commit. Equal file content is not enough:
a commit and its empty child commit have the same tree but different side
identities, and a clean index or worktree has an identity distinct from
`HEAD`'s, so each of those sides needs its own set. Facts whose ID matches
neither side are reported as stale.
