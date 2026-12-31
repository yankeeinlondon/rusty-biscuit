# ci-planner Dependencies

The planner is a deterministic calculator, so its dependencies are kept to
reading the workspace, hashing, and the plan contract it shares with the
evidence client, and searching Rust code for affected tests. None of them
brought a new crate into the workspace graph.

| Crate | Why |
| --- | --- |
| `evidence-client` (path) | the shared plan contract: strict JSON, canonical bytes, SHA-256 identities, plan versions and validation, policy dates, the plan transport documents (planning context, lookup record, conflict marker, compatibility report), and `git_inputs`: gate-input identities and each package's refined inputs |
| `biscuit-hash` (path; `xx_hash` and `sha256`, default features off) | `planned_build_key` (XXH64), the same function behind `ci-build key`, so a build key has one implementation; SHA-256 for the planning context's policy and approval digests |
| `sniff` (path) | `package_area_from_manifest_dir`: the area grouping CI fans out by, so the planner and `sniff repo package-area` cannot disagree; and the status walk and line-ending rules behind a plan for uncommitted changes |
| `tree-hugger` (path; default features off, `lang-rust`) | `blast_radius::snapshot`: the tests a change to test code reaches, from two commits. Only the Rust grammar is linked; the crate also brings its bundled SQLite, which the planner never opens |
| `gix` `=0.90.0` (`sha1`, `parallel`, `blob-diff`, `revision`; default features off) | committed diffs for anchors and release comparisons, read from the object database rather than the checkout. Pinned with `sniff`, `evidence-client`, and `repo-deps` |
| `toml` 1 | the strict reader for the baseline, the toolchain file, the release configuration, and the manifests read directly |
| `regex` 1 | test markers, the toolchain channel, and the test-input scanner |
| `tempfile` 3 | the inherited-coverage plan `evidence-client verify` reads, written to a temporary directory outside the checkout |
| `thiserror` 2 | the planner's error type |

The build script uses `biscuit-hash` (`sha256` only) to embed the SHA-256 of
the framed selection sources as the implementation digest, which the
planning context and the compatibility report carry.

The CLI (`ci-planner-cli`) adds `clap` 4.5 (`derive`, `wrap_help`) for
argument parsing, `evidence-client` (path) for canonical plan output and
policy dates, `tempfile` 3 for `--plan-out`'s same-directory temporary file,
and `biscuit-file` (path; default features off) for `canonicalize_simplified`,
which resolves `--repo` without Windows' `\\?\` prefix so it matches Cargo's
`workspace_root`.

Dev-dependencies of both crates add `biscuit-test-harness`, `test-toolkit`
(the test-layout gate), and `tempfile` 3; the library also adds `serde_json`
1 to edit JSON fixtures and `biscuit-file` to resolve a fixture checkout's root
as the CLI does.

## Consumers

`repo-deps` (`scripts/`) depends on the library through its `local-tools`
feature only, so the pre-push hook (`ci-push`) plans in process. The
`ci-rollup` merge-gate build and the `build-tools` binaries never compile it.
CI does not build the planner; it installs the released CLI (see
[installation](installation.md)).
