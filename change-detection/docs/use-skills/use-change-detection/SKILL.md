---
name: use-change-detection
description: How to USE Change Detection as a caller — running the `change` CLI (`change` for HEAD vs the working tree, `change repo --staged` for HEAD vs the index, `change repo --base REV --head REV` for two commits; `--json`, `--plain`; exit codes 0/1/2) or calling the `change-detection` Rust library (`analyze`, `AnalysisRequest`, `Comparison`, `Report`). Also covers reading a change report — `outcome`, `files`, `config_changes`, `declarations`, `dependency_changes`, `test_changes`, `relationships` and their origins (`cargo_declared`, `documentation_declared`, `file_local`, `test_input`, `candidate`), `limits`, and `diagnostics`. Use when asking what a Git change touched or may affect, which packages depend on a change, which `blast_radius` documents need review, or when scripting against `change --json`. For changing Change Detection's own source, load the repo's `change-detection` skill instead.
---

# Using Change Detection

Change Detection describes what a Git change touched and what it *may*
affect. It has two surfaces that produce the same report:

- the **`change` CLI** (crate `change-detection-cli`);
- the **`change-detection` library** (crate path `change-detection/lib` in
  the rusty-biscuit monorepo), whose `analyze` function returns the report
  as a value.

This skill is for **callers**. If you are changing Change Detection's own
source inside rusty-biscuit, load the repo's `change-detection` skill.

## Pick your page

| You want to… | Read |
|---|---|
| Run `change`, choose a mode, read its exit code | [cli.md](cli.md) |
| Understand modes, outcomes, and how much an effect proves | [overview.md](overview.md) |
| Read or script against a JSON report, field by field | [report.md](report.md) |

## Is `change` the right tool?

| Question | Narrower tool | Use `change` when you also need |
|---|---|---|
| Which docs list a changed file in `blast_radius`? | `sniff blast-radius` | Any two commits, old-side matches for deletions and moves |
| Which workspace packages depend on which? | `sniff repo package-dependencies` | Only the dependents of *this* change, with the path (`via`) |
| What does a changed file declare now? | `hug functions --changed` | Added, removed, and modified declarations and tests between two sides |

Worked examples (a CLI change, a dependency bump, a config edit, your
uncommitted work) are in [overview.md](overview.md#what-you-can-use-it-for).

## Rules that answer most questions

1. **Pick the mode for your question.** `change`: everything not yet
   committed. `change repo --staged`: what the next commit holds.
   `change repo --base A --head B`: what a branch or release changes; it
   ignores the working tree and index, so use it in CI.
2. **Run it inside the repository.** There is no directory option; `change`
   discovers the repository from the current directory.
3. **For a script, use `--json` and the exit code.** `--json` writes exactly
   one report to stdout (also on failure) and nothing to stderr. Exit `0`
   completed, `1` partial or failed (read `outcome` to tell them apart), `2`
   usage error with no report.
4. **The report is advisory.** It is not a test plan and proves nothing
   passed. An empty `relationships` list never means "nothing is affected":
   read `limits` first. The CLI never has test-input facts, so every
   completed or partial report carries `test_input_facts_missing`; a failed
   report stops before analysis and has no limits.
5. **Weigh effects by origin.** `cargo_declared` (a path dependency) and
   `documentation_declared` (a `blast_radius` entry) are declared links;
   `file_local` is established within one Rust file, including a resolved
   re-export of a changed declaration. `candidate` includes forwarding edits
   and unresolved source targets. Effects are per side: an old-side-only effect means the change
   removed the link. A `source-inputs` declaration can produce a candidate
   for a changed source file outside the declaring package. See the report's
   [relationship rules](report.md#relationships).
6. **Values never appear.** Config changes name the key, type, and location,
   never the value; no source text or parser message is ever included.
   Arrays are compared in order and reported whole, so an edit inside an
   array names only the key that holds it.
7. **Filter before you read.** A report on a large monorepo routinely has
   more than a hundred limits, and `declarations` lists every declaration of
   a changed file, including `"change": "unchanged"` ones. Filter limits by
   `path` and declarations by `change`.
8. **Read Rust roles and placement limits together.** A helper can have
   both roles when its source is loaded in production and test contexts.
   A known test target can share source with a build script and appear
   alongside a `build_script` limit. A test placement names its consuming
   Cargo package. Its file owner can be a different package. Test names
   and module paths omit Rust's raw identifier prefix. See
   [declarations](report.md#declarations) and [test changes](report.md#test-changes).

## CLI in 30 seconds

```sh
change                                          # HEAD vs working tree (styled text)
change --plain                                  # same, no escape sequences
change repo --staged                            # HEAD vs index
change repo --base origin/main --head HEAD      # two commits
change repo --base v1 --head v2 --json | jq '.relationships[] | {origin, side}'
change repo --base v1 --head v2 --json | jq -r '.outcome'   # completed | partial | failed
```

## Library in 30 seconds

```toml
[dependencies]
change-detection = { path = "../change-detection/lib" }   # adjust the relative path
serde_json = "1"
```

```rust
use change_detection::{AnalysisRequest, Comparison, analyze};
use change_detection::report::{Origin, Outcome};

let report = analyze(&AnalysisRequest::new(
    std::env::current_dir()?,
    Comparison::Commits { base: "origin/main".into(), head: "HEAD".into() },
));
match report.outcome {
    Outcome::Failed => eprintln!("could not compare: {:?}", report.diagnostics),
    Outcome::Partial | Outcome::Completed => {
        for effect in report.relationships.iter().filter(|r| r.origin == Origin::CargoDeclared) {
            println!("{:?} may affect {:?}", effect.from.package, effect.to.package);
        }
    }
}
let json = serde_json::to_string_pretty(&report)?;   // identical to `change --json`
std::process::exit(report.exit_code());
```

`Comparison::Worktree` and `Comparison::Staged` are the other modes.
`Report` also implements `Deserialize`, so a saved `change --json` document
reads back into the same type. `AnalysisRequest` has two optional fields:
`repository_id` (an opaque, nonsecret identifier used instead of the local
Git directory digest) and `test_input_facts` (which tests read which files,
each set applying to every side whose reported `inventory_id` equals the
set's ID). Both sides share one ID only when they capture the same commit,
such as a branch and a tag on it; two distinct commits with the same tree, or
a clean index or worktree and `HEAD`, have different IDs and need one set each.
