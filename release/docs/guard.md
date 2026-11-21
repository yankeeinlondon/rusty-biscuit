# Verify a release edit

Run `release-guard check` with two full lowercase Git commit IDs. The first
commit holds the tested code. The second holds the proposed or accepted
release. The guard reads Git objects, so local changes in a checkout do not
change its verdict.

```sh
cargo run --locked -p release-guard -- check --repo . --base "$H" --head "$A"
```

The guard compares committed Cargo metadata, the lockfile graph, and the
new changelog sections. A package must already be eligible at the base and
its literal version must increase. An existing internal dependency
requirement can change to admit the new version. A renamed or target-specific
dependency is evaluated against the manifest its path names. Every other
manifest field stays equal, and third-party lockfile entries and edges stay
equal. A new changelog entry can describe the release in the reviewer's own
words. Older release sections and their reference definitions stay intact.

A verdict cites both commits and their trees, sorted changed paths,
the selected packages, and any located violation. The command exits 0 for a
conforming edit, 1 for a rejected edit, and 2 when the comparison could not be
made. The planner also refuses release equivalence for an embedded or
test-read changelog, even when the parsed edit conforms.

The optional version-bump rehearsal copies the checkout to a temporary
directory, increments five package versions, checks the lockfile change and
runs the affected CLI and golden tests with cached dependencies. Run it from
the repository root with `just -f release/justfile test-version-bumps`.
