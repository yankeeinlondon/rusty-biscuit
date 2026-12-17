# The Repository Blast-Radius Report

A blast-radius report answers "what can this change affect?" for a whole
Git checkout: which files and declarations changed against a base, which
tests to run, which documents may need an edit, and how much of the
repository was actually searched. This page describes the report's data
shape (version 1), which the Darkmatter library defines in
`darkmatter::blast_radius`. `claudine blast-radius --json` will print this
data and the `blast_radius()` expression function will return it; both are
**planned**.

## Getting a report

A report is produced by a provider for one request:

```rust
use darkmatter::blast_radius::{BlastRadiusOptions, BlastRadiusRequest, blast_radius_with};

let request = BlastRadiusRequest {
    checkout: checkout_root,              // the admitted checkout
    relative_roots_from: launch_directory, // where `./docs` resolves from
    options: BlastRadiusOptions::default(),
};
let report = blast_radius_with(&provider, &request)?;
println!("{}", serde_json::to_string(&report)?);
```

- `BlastRadiusOptions::default()` compares against `default` (the point the
  branch left the default branch), follows references 2 steps, and scans the
  default document roots. `document_roots: Some(vec![])` scans no documents.
- A provider implements `BlastRadiusProvider` and returns the whole report,
  coverage included. `blast_radius_with` returns the provider's report in
  report order (see [Ordering](#ordering)), so two providers holding the same
  facts serialize the same bytes. The in-process provider built on Tree
  Hugger and Sniff, and `darkmatter::blast_radius::blast_radius()` that uses
  it, are **planned**.
- When no report can be produced, the error says why, with a registered code:
  `blast-radius/no-checkout`, `blast-radius/invalid-base`,
  `blast-radius/git-observation-failed`, or
  `blast-radius/invalid-document-root`. Each carries a snake_case `reason`
  token, such as `unresolved_reference` for a base that names no local
  commit. Registration of these codes as user events is **planned**.

## The report

Every field is always present: an unknown value is `null` and an empty list
is `[]`. Paths are relative to the checkout root and use `/`.

```json
{
  "version": 1,
  "base": { "requested": "default", "commit": "0123456789abcdef0123456789abcdef01234567" },
  "changes": [
    {
      "status": "moved",
      "current": {
        "path": "darkmatter/lib/src/user_events/event.rs",
        "owner": { "manifest": "darkmatter/lib/Cargo.toml", "name": "darkmatter", "area": "darkmatter" }
      },
      "base": {
        "path": "darkmatter/lib/src/user_events/record.rs",
        "owner": { "manifest": "darkmatter/lib/Cargo.toml", "name": "darkmatter", "area": "darkmatter" }
      },
      "language": "rust",
      "analysis": "compared",
      "declarations": [
        {
          "qualified_name": "UserEvent::title",
          "kind": "method",
          "change": "modified",
          "classes": ["signature"],
          "exported": true,
          "test": false,
          "interface_changed": true,
          "current": { "line": 10, "column": 5, "end_line": 12, "end_column": 6 },
          "base": { "line": 8, "column": 5, "end_line": 10, "end_column": 6 }
        }
      ]
    }
  ],
  "brackets": [],
  "documents": [],
  "coverage": [
    { "stage": "changes", "scope": { "kind": "repository" }, "status": "searched", "reason": null }
  ],
  "diagnostics": []
}
```

| Field | Contents |
| --- | --- |
| `version` | Always `1`. Tree Hugger's package-level `hug blast-radius` report has its own version. |
| `base` | The base as requested (`head`, `upstream`, `default`, or a ref as written) and the pinned commit; `commit` is `null` only for `head` on a repository with no commits. |
| `changes` | One row per changed file. A move is one row with both `current` and `base`; an addition has `base: null` and a deletion `current: null`. Each side names its owning package by manifest; a deleted file's owner comes from the base. |
| `brackets` | Test runs in workflow order (below). |
| `documents` | Documents that may need an edit, each with every reason on one row. |
| `coverage` | What each stage searched, for which scope, with a typed reason when it was `skipped` or `limited`. |
| `diagnostics` | Findings about authored `blast-radius` entries, in Darkmatter's diagnostic record format. |

### Changed files

`analysis` says whether a file's declarations were compared: `compared`,
`not_source` (no language claims the file, such as a document or fixture),
`grammar_unavailable` (the language is recognized but this build leaves out
its grammar; see `tree-hugger/docs/grammar-tiers.md`), `unreadable`, or
`parse_failed`. A file is listed even when nothing in it could be analyzed.

Each declaration change is `added`, `removed`, or `modified`; a modified
declaration lists its `classes` (`signature`, `body`, `docs`,
`formatting`). `interface_changed` is true for an exported, non-test
declaration that was added, removed, or changed in signature or visibility.

### Brackets

| `bracket` | Meaning |
| --- | --- |
| `1` | Tests that the changed declarations reach inside their packages. |
| `2` | Each changed package in full (`run: "full_package"`), plus focused runs of tests elsewhere that read a changed file (`run: "changed_input"`). |
| `3` | Tests in packages that depend on a changed shared interface (`run: "narrowed"`). |

Each entry has a `status` (`proposed`, `skipped`, or `needs_review`) and,
when it is not simply proposed, a `reason` (`seam_unchanged`,
`covered_by_full_run`, `no_trusted_selector`, `evidence_incomplete`,
`too_large_for_full_run`). A bracket 2 entry carries the package's `seam`
decision: `changed` with the `triggers` that changed it, `unchanged`, or
`undetermined` when the search was incomplete.

`launch_directory` is where this repository's `just test` recipes run for
the package; it is separate from `package.area`, and `null` where no recipe
applies.

A candidate test has a `distance` (reference steps from the change, `0` for
a changed test, `null` for a test reached only because it reads a changed
file), a `proof` (`changed_test`, `established`, `resolved`, `name_only`, or
`file_read`), the `source` of the test, the shortest `evidence` witness for
each kind of evidence, and a `selector`. A selector names its runner:

```json
{ "runner": "nextest", "package": "darkmatter", "target_kind": "test", "target_name": "l1",
  "test_name": "events::title", "name_match": "exact",
  "filter": "package(=darkmatter) & binary(=l1) & test(=events::title)" }
```

`filter` is data: pass it as one argument (for example to `just test-slice`
from the launch directory), never through a shell. A test without a runnable
placement has `"runner": "unplaced"`, a `reason`, and whatever nextest facts
are known.

### Coverage

A record names a `stage` (`changes`, `declarations`, `references`,
`input_reads`, `dependents`, `documents`), a `scope` (`repository`, a
`package` by manifest, a `path`, or a `document_root`), a `status`
(`searched`, `skipped`, `limited`), and a `reason`, which is `null` exactly
when the status is `searched`. An empty list elsewhere in the report means
"nothing found" only for the scopes recorded here as `searched`.

## Ordering

The report always comes back in one order:

- `changes` by current path (base path for a deletion), then base path;
  declarations by qualified name, kind, change, then position
- `brackets` by bracket, then package manifest, then run kind; candidates by
  distance (candidates with no distance after all numbered ones), then proof
  from strongest (`changed_test`) to weakest (`file_read`), then selector and
  source
- `documents` by path; reasons by location, kind, then target
- `coverage` by stage, scope, status, then reason
- `diagnostics` by file, line, column, code, then message

Exact duplicate coverage records, document reasons, witnesses, and seam
triggers are removed.
