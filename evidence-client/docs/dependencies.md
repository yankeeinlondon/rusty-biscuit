# evidence-client Dependencies

The library's production dependencies are kept to what its public seams
need.

| Crate | Why |
| --- | --- |
| `async-trait` 0.1 | keeps the injected `ObjectStore`, `GitObjects`, `Forge`, and `LocalBytes` traits object-safe, so a caller holds them as `Arc<dyn …>` |
| `biscuit-file` (path; `file-reference` only, default features off) | `FileReference`: a recording resolves the report and proof paths an observation cites against its explicit run root, and recognizes a path native to another host instead of reading it here |
| `biscuit-hash` (path; `sha256` only, default features off) | SHA-256 for canonical identities, observation and collection IDs, and blob digests, including the incremental `Sha256Hasher` for streamed blobs |
| `bytes` 1 | the chunk type of a streamed object body and of write payloads |
| `futures-core` 0.3 | the `Stream` trait an object body is read through |
| `futures-util` 0.3 (`alloc`; default features off) | `buffered`: evaluation's bounded parallel bucket reads, whose results keep the order they were asked in. Already in the lock file through the HTTP client |
| `http` 1 | status and header access in `R2Store`'s HTTP connector, which owns retries |
| `gix` `=0.90.0` (`sha1`, `parallel`; default features off) | `GixObjects`: committed tree entries, blobs, and ancestry for the gate-input identity, read from the object database, never the checkout. Pinned with `sniff` and `repo-deps`; `parallel` makes the repository handle `Send` and `Sync` |
| `object_store` `=0.14.2` (`aws-base`, `reqwest`, `ring`; default features off) | the S3 backend `R2Store` wraps: request signing, conditional `PutObject`, listings. The `aws` convenience feature is never enabled: it pulls in `aws-lc`, which aborts while seeding randomness under parallel load on native Windows |
| `roxmltree` 0.21.1 (`std` only; default features off) | JUnit report counts when a staged hook run becomes a receipt (`recording::staged::junit_counts`); its parser refuses a DTD, an entity declaration, and a duplicate attribute |
| `quick-xml` 0.38 | the failure reports' strict Nextest JUnit reader (`failure_reports::junit`): per-test outcomes, timings, and diagnostics, refused with a byte offset and element path. The version `repo-deps`' JUnit readers already use |
| `zip` 6 (`deflate-flate2` only; default features off) and `flate2` 1.1 (`rust_backend`; default features off) | hosted ingestion reads GitHub Actions artifact archives, which are deflated zips; inflation is pure Rust (`miniz_oxide`), with no C zlib, on every OS |
| `reqwest` 0.13.2 (`http2`, `rustls-no-provider`; default features off) | the HTTP client behind `R2Store`'s connector |
| `rustls` 0.23 (`ring`, `std`, `tls12`; default features off) and `webpki-roots` 1 | the connector's TLS configuration on the ring provider with WebPKI roots |
| `thiserror` 2 | `EvidenceError`'s `Display` and `Error` implementations |
| `toml` 1 | `recording::observe` parses a Cargo configuration file outside the checkout to tell a neutral setting (a cache wrapper, a job count) from one that changes the build, which withholds an attempt's build settings; `failure_reports::threshold` reads the slow threshold from `.config/nextest.toml`, shared with `repo-deps`' `slow-tests`; `git_inputs::routes` reads committed `Cargo.toml` files |
| `tokio` 1 (`time` only) | the production retry delay and revision publication deadline |
| `uuid` 1 (`v4`) | independent OS-random revision attempt IDs |
| `unicode-general-category` 1.1 | Python's `str.isprintable`, which decides how a frozen original-generation problem string's `repr` of a value escapes a non-ASCII character |

Platform-specific: `libc` 0.2 on Unix (`geteuid`, so the protected
configuration file must belong to the current user) and `windows` 0.62 on
Windows (`Win32_Foundation`, `Win32_Security`,
`Win32_Security_Authorization`, `Win32_System_Threading`: the configuration
file's owner and access-control list, set on the private files the client
creates and checked on every one it reads; the L1 tests also use it to make
`Administrators` their process's default file owner).

Dev-dependencies add `tokio` 1 (`rt`, `net`, `time`) for the loopback S3
fake's transport tests.

The CLI adds `clap` 4.5 (argument parsing), `serde_json` 1 (machine-read
output), `biscuit-terminal` and `renderable` (path; `--output`/`--width`
dispatch and the render tree of human output), `async-trait` 0.1 (its
`GitHubForge` implements the library's `Forge`), `reqwest` 0.13.2 (`http2`,
`rustls-no-provider`; the forge's GitHub REST client on the library's ring TLS
configuration), `sniff` (path; default features; the operating system, WSL2
runtime, and CPU architecture `capture begin` records as the host's facts),
and `tokio` 1 (`rt`, `net`, `time`; a current-thread runtime for the async
library calls). Its tests add `tempfile` 3 for an empty
repository and `HOME`.

## Consumers

`repo-deps` (`scripts/`) depends on the library through its `local-tools`
feature only. The `ci-rollup` merge-gate build and the `build-tools` binaries
never compile it.

The authority reader uses `base64` to decode GitHub Contents and
`tempfile` to replace the owner-restricted cache atomically. The shared
forge adapter uses `serde_json` for GitHub facts.

The CLI depends on the private [release library](../../release/docs/guard.md)
to recompute a reviewed commit comparison before authorization.
