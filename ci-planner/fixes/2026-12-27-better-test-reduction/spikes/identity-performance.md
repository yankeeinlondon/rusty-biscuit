# Spike 4 — Cost of identifying equivalent Rust inputs

**Cache file-local digests across commits in the same process. Prototype
persistent local reuse for repeat pushes.** With a cache populated from
only the oldest snapshot, analyzing an unseen head took 0.337 seconds
instead of 5.384 seconds cold. The result matched exactly. A fully warm
repeat took 0.010 seconds. These are local measurements of the input
fingerprint step. They do not predict end-to-end CI or hook duration.

## Comparison

The probe compared committed objects for six directories in one batch.
The head contained 2,125 regular Rust paths with 2,118 distinct blobs
(47,425,124 bytes). Five consecutive first-parent snapshots contained
10,626 such path visits and 2,168 distinct blobs (50,259,718 bytes).
The first four shared the same files inside these directories. The fifth
differed in 52 files. This deliberately favors reuse across similar trees.

| Input and cache state | Elapsed seconds | Rust parses | Cache hits |
|---|---:|---:|---:|
| Current v2 object identity, head | 0.009 | 0 | — |
| Current v2 object identity, five snapshots | 0.039 | 0 | — |
| Normalized head, empty disk cache | 5.384 | 2,118 | 7 |
| Same head, full disk cache | 0.010 | 0 | 2,125 |
| Oldest only, empty disk cache | 5.179 | 2,119 | 7 |
| Unseen head after oldest only | 0.337 | 49 | 2,076 |
| Five snapshots, no reuse | 30.165 | 10,626 | 0 |
| Five snapshots, one in-memory map | 7.448 | 2,168 | 8,458 |
| Five snapshots, empty disk cache with in-memory map | 6.370 | 2,168 | 8,458 |
| Five snapshots, full disk cache | 0.044 | 0 | 10,626 |

The unseen head parsed 2,795,276 new bytes. A cache covering all five
snapshots occupied 229,824 bytes as text. Parsing, serializing syntax and
hashing took 5.277 of the cold head's 5.384 seconds. On the in-memory
five-snapshot run the same work took 7.250 of 7.448 seconds. This explains
why changing the storage backend alone cannot speed up an empty cache.

Each row is one local wall-clock observation measured inside the optimized
Rust process, including tree reads and cache loading or saving. The probe
also prints external process times separately. Cold means an empty digest
cache. Git and OS caches were left alone. Disk mode loads a file into the
same map and writes it back if enlarged. Local load varied, so the cold
disk and in-process timing difference does not establish a ranking.

## Correctness checks

- The existing `evidence_client::git_inputs::path_identity` produced the
  same digest as the probe's reconstruction from sorted Git tree entries
  and the v2 domain. This API covers explicit paths. Full
  `gate_input_identity` additionally refines the closure and includes
  global inputs and recipes. The probe isolates the file cost.
- The prototype replaced only the Rust object field with the digest of
  [spike 1's syntax representation](formatting-equivalence.md) under a
  scratch version. It retained path and mode and would keep raw object IDs
  on parse errors. No parse failed here. This measures a candidate cost
  before all normalization rules exist. The probe compares cache modes
  within the same algorithm. Changing the algorithm changes the identity.
- The consumer control uses `ci-planner/lib/src/lib.rs`, blob
  `f1346b5e4b81f844db0d116581be1dd080bf19fa` across all five snapshots.
  Only for the second snapshot the probe injects a source reader for this
  path. The aggregate identity must change there and revert on the third
  snapshot, even with a warm cache. It also rechecks that file's digest
  independently after timing. The probe exercises a change in consumption.
  Production must establish readers separately.
- All normalized identities matched with caching disabled, in memory, and
  after a cold or warm persistent run. The incremental head matched
  the cold head. The driver fails on any mismatch.

## Implementation decision

Key file-local results by normalization version, parser and grammar version,
and Git blob ID. Reevaluate byte and location observers for each gate and
revision. Never store the gate's raw-versus-normalized choice under a blob
ID. Keep gate-input versioning independent of local cache format.

A short-lived local file makes repeat pushes worth investigating. Before
shipping persistent reuse, test invalidation, concurrent writers and recovery
from a missing or damaged cache. The temporary file in this experiment is
trusted only within one invocation of the driver. It supplies no evidence
to CI. Measure actual cold and repeated `just test-evidence` runs once the
normalizer and reader detection are integrated. Include small closures and
the cost of reader discovery before choosing a storage backend.

## Reproduce

From `ci-planner/`, run the [Python driver](identity_run.py). It compiles
the [Rust probe](identity_probe.rs) with the most recent matching workspace
release libraries in `target/release/deps`. This run used Rust 1.98.1,
Tree-sitter 0.26.9 and tree-sitter-rust 0.24.2 with the repository's v2
evidence client and Biscuit Hash. The driver prints its library paths and
uses temporary storage. It needs Git history through the five first-parent
commits ending at `1c537b5e7f` and reads newest first, except for the
oldest-to-head experiment.

```sh
RUSTUP_TOOLCHAIN=1.98.1 python3 fixes/2026-12-27-better-test-reduction/spikes/identity_run.py
```

The measured paths are `darkmatter/lib`, `tree-hugger/lib`, `ci-planner/lib`,
`evidence-client/lib`, `biscuit-terminal/lib` and `tools/test-toolkit`.
