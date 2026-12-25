# Verify a release edit

`release-guard` decides whether one commit differs from another only by a
generated release edit: package version bumps, the internal requirements and
lockfile entries that follow them, and each bumped package's new changelog
section. CI uses the answer to skip retesting a release; publication uses it
to refuse an accepted commit that changed anything else.

## Run a check

Pass two full lowercase Git commit IDs. The base holds the tested code; the
head holds the proposed or accepted release.

```sh
cargo run --locked -p release-guard -- check --repo . --base "$H" --head "$A"
```

The guard reads Git objects only. Uncommitted changes, the checkout's line
endings, and your Git configuration do not change its verdict. A branch or tag
name is refused as input: only a commit ID identifies what was compared.

## What a release edit may change

Everything is read from the base commit's root `Cargo.toml` (workspace members
and exclusions) and `release-plz.toml` (which packages may release, and where
their changelogs live). Both files must stay byte-identical.

- **Package version.** An eligible member's literal `package.version`
  increases. Build metadata alone (`0.1.0` to `0.1.0+rebuild`) is not an
  increase, and a version inherited from `[workspace.package]` cannot be
  bumped here.
- **Internal requirements.** A member's existing `version` requirement on a
  bumped package may change, and must admit the new version afterward, in
  normal, build, dev, and target-specific tables, including renamed
  dependencies. Every other dependency field stays equal. A requirement
  inherited from the root's `[workspace.dependencies]` cannot be edited here,
  so a root requirement that excludes the new version is refused; change it in
  an ordinary pull request first.
- **Manifest formatting.** Comments and layout may change in a manifest that
  also carries one of the edits above. A formatting-only edit to any other
  manifest is an ordinary change.
- **Lockfile.** After substituting each bumped package's new version for its
  old one, the root `Cargo.lock` must be the same graph: every third-party
  version, source, checksum, dependency edge, and the format version stay
  equal.
- **Changelog.** Each bumped package's changelog (its directory's
  `CHANGELOG.md` unless `changelog_path` says otherwise) gains one section
  whose `## [version]` heading names the new version. The notes inside it, and
  a reference definition keyed by that version, are free text. Every older
  section, the header, and any `Unreleased` section stay as they were. Two
  bumped packages cannot share one changelog.

Any other added, deleted, renamed, or mode-changed file, and any symlink, is
outside the edit. For example, this pair conforms:

```diff
 # crates/app/Cargo.toml
-version = "0.1.0"
+version = "0.1.1"
 # crates/consumer/Cargo.toml
-app = { path = "../app", version = "=0.1.0" }
+app = { path = "../app", version = "=0.1.1" }
```

provided `Cargo.lock` moves `app 0.1.0` to `app 0.1.1` and
`crates/app/CHANGELOG.md` gains `## [0.1.1]`.

## Read the verdict

The command prints one JSON document and exits `0` for a conforming edit, `1`
for a rejected edit, and `2` when it could not compare the commits.

```json
{
  "schema_version": 1,
  "base": "<H>", "head": "<A>", "base_tree": "<tree>", "head_tree": "<tree>",
  "outcome": "rejected",
  "packages": [],
  "paths": ["Cargo.lock", "crates/app/CHANGELOG.md", "crates/app/Cargo.toml", "crates/app/src/lib.rs"],
  "violations": [{ "path": "crates/app/src/lib.rs", "code": "unsupported-path", "detail": "edit is outside generated release content" }]
}
```

`packages` lists `{name, manifest, changelog, from, to}` by name on a
conforming verdict. `paths` lists every changed path; a path that is not UTF-8
is written with reversible byte escapes. The guard stops at the first
violation.

An error document carries `outcome: "error"`, the IDs it was given, and one
violation:

```json
{ "schema_version": 1, "outcome": "error", "base": "<H>", "head": "<A>",
  "violations": [{ "path": "crates/app/CHANGELOG.md", "code": "object-unavailable", "detail": "…" }] }
```

| Code | Meaning |
| --- | --- |
| `invalid-input` | Missing, duplicate, or malformed arguments; IDs that are not distinct full commit IDs; a file that is not UTF-8 |
| `object-unavailable` | The repository, a commit, a tree, or a blob cannot be read (exit `2`) |
| `unsupported-path` | A change outside the edit: an extra, deleted, renamed, mode-changed, or linked path |
| `manifest-change` | The root policy changed, a manifest is malformed or ambiguous, or a manifest changed beyond the edit |
| `invalid-version` | A version is missing, not SemVer, inherited, or does not increase |
| `ineligible-package` | `release-plz.toml` does not let the bumped package release |
| `dependency-requirement` | A requirement on a bumped package excludes the new version, was removed, or cannot be parsed |
| `lockfile-change` | The lockfile is missing, malformed, ambiguous, or changed beyond the substitution |
| `changelog-change` | The new section is missing or misnamed, older text changed, or packages share a changelog |
| `no-version-bump` | No eligible version increased |

Read an accepted changelog section's byte offsets with the companion command,
which uses the same section rules:

```sh
release-guard changelog-section --repo . --commit "$A" --path sniff/cli/CHANGELOG.md --version 0.3.1
# {"schema_version":1,"heading_start":…,"heading_end":…,"body_start":…,"body_end":…}
```

The planner also refuses release equivalence for an embedded or test-read
changelog, even when the parsed edit conforms.

The draft Release PR is built on these two commands. `release_path.py
draft-content` checks that release-plz's calculated commit conforms for
exactly the calculated packages, reports each package's section offsets, and
after AI notes are spliced into those offsets, checks every byte and runs the
guard again before the drafted commit is used. `release/guard/tests/draft_content.rs`
runs that path over a report and edit captured from the patched release-plz,
and explains how to recapture them.

## Rehearse a version bump

The release edit is only safe to skip testing if no test pins a package
version. This opt-in local check shows that the four test groups that used to
do so pass at bumped versions:

```sh
just -f release/justfile test-version-bumps
```

It copies the checkout's tracked and untracked, nonignored files into a
temporary directory and commits them to a scratch Git repository. It then
raises `queue-cli`, `unchained-ai-cli`, `sniff-detection-cli`, `tree-hugger`,
and `tree-hugger-cli` by one patch and lets `cargo update --workspace
--offline` move their lockfile entries. Three checks follow:

1. The lockfile comparison accepts the change, so no third-party resolution
   moved.
2. The guard compares the two commits over the real workspace and rejects them
   only because the bump includes packages that `release-plz.toml` does not
   enable. It stops at the first one, `queue-cli`. `sniff-detection-cli` is
   eligible, and a bump of that package alone would conform.
3. Each area's `just test` runs its version tests at the new versions and must
   report the expected number of passing tests.

Dependencies must already be in Cargo's cache, because every step runs
offline. Builds reuse your Cargo target directory. Nothing in your checkout
changes, and slow-test history is not recorded for the copy.
