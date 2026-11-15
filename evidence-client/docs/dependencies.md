# evidence-client Dependencies

The library's production dependencies are kept to what its public seams
need. Storage transport, Git object access, and hashing arrive with the
modules that use them.

| Crate | Why |
| --- | --- |
| `async-trait` 0.1 | keeps the injected `ObjectStore`, `GitObjects`, `Forge`, and `LocalBytes` traits object-safe, so a caller holds them as `Arc<dyn …>` |
| `biscuit-hash` (path; `sha256` only, default features off) | SHA-256 for canonical identities, observation and collection IDs, and blob digests |
| `bytes` 1 | the chunk type of a streamed object body and of write payloads |
| `futures-core` 0.3 | the `Stream` trait an object body is read through |
| `gix` `=0.90.0` (`sha1`, `parallel`; default features off) | `GixObjects`: committed tree entries, blobs, and ancestry for the gate-input identity, read from the object database, never the checkout. Pinned with `sniff` and `repo-deps`; `parallel` makes the repository handle `Send` and `Sync` |
| `serde_json` 1 | parses the embedded gate-input policy, `scripts/ci/gate-input-policy.json` |
| `thiserror` 2 | `EvidenceError`'s `Display` and `Error` implementations |
| `unicode-general-category` 1.1 | Python's `str.isprintable`, which decides how a frozen original-generation problem string's `repr` of a value escapes a non-ASCII character |

The CLI adds `clap` 4.5 (argument parsing) and `serde_json` 1 (machine-read
output).

## Planned

- `object_store` 0.14.2's AWS backend with default features off and `aws-base`,
  `reqwest`, and `ring` on. The `aws` convenience feature is never enabled: it
  pulls in `aws-lc`, which aborts while seeding randomness under parallel load
  on native Windows.

## Consumers

`repo-deps` (`scripts/`) depends on the library through its `local-tools`
feature only. The `ci-rollup` merge-gate build and the `build-tools` binaries
never compile it.
