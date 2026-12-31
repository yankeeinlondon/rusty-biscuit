# Release guard dependencies

- `gix` opens the named Git repository in isolation and reads exact objects.
- `toml` and `semver` compare manifest and lockfile values and requirements.
- `globset` matches Cargo workspace member and exclusion paths.
- `pulldown-cmark` identifies source spans of headings and reference definitions.
- `serde` and `serde_json` emit the verdict for the planner and release job.
- Tests use `tempfile` for isolated commits and `biscuit-test-harness` to
  resolve the CLI in a local or archived nextest run.
- The version-bump rehearsal example reads `cargo metadata` with `serde_json`
  (a development dependency of `release`) to find the Cargo target directory.
