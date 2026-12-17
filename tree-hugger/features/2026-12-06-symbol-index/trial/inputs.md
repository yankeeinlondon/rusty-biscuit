# Pinned trial inputs

Disposable trial record for the symbol index design: the inputs every later
measurement is pinned to. Removed with the trial once the feature's
`spikes.md` records the measured outcomes.

## Revision and host

| Input | Value |
| --- | --- |
| Commit (`git rev-parse HEAD`) | `763bfc21ba323cce60177ffb780bdf89fc77991d` |
| Base pinned by `ChangedCheckout::preflight` (`ChangedBase::Reference`, `StatusPolicy::Symbols`) | `763bfc21ba323cce60177ffb780bdf89fc77991d` |
| Tree entries read by `BaseTree::open` (files, symbolic links, submodules) | 22,755 |
| Host (Sniff `os`, `runtime`, `cpu`, `memory`) | Debian GNU/Linux 13, kernel 7.0.14-32-pve, native runtime, AMD EPYC 9175F (16 logical / 13 physical cores), 128 GB |
| Package table | Sniff `repo structure --json` at this commit: 105 package rows in 30 areas, recorded in [packages.tsv](./packages.tsv) |
| Pin wall time (release build, whole tree, one sample captured) | 1562 ms |

The working tree carried uncommitted edits of another feature when this was
recorded. Every count below is read from the pinned commit's tree, never from
disk, so those edits are outside the trial. None of them adds or removes a
package manifest, so Sniff's table (read from the working tree) matches the
commit.

## How to reproduce

```sh
git rev-parse HEAD                      # 763bfc21ba323cce60177ffb780bdf89fc77991d
sniff repo structure --json > /tmp/sniff-structure.json
cargo build --locked --release -p tree-hugger --example symbol_index_trial
export TREE_HUGGER_DB=/tmp/symbol-index-trial/private-cache.db   # never the shared cache
target/release/examples/symbol_index_trial pin "$PWD" 763bfc21ba323cce60177ffb780bdf89fc77991d \
  /tmp/sniff-structure.json /tmp/symbol-index-trial/pin.json darkmatter/lib claudine/lib
```

`pin` neither writes to the checkout nor opens a cache database (the private
`TREE_HUGGER_DB` stays absent after the run). Its classification lives in
`tree-hugger/lib/src/symbol_index_trial/pin.rs`.

## Classification

Each tree entry belongs to exactly one owning scope: the deepest Sniff
package containing it, else the deepest package area (a child area such as
`claudine/rendezvous` and every package are excluded from their parent),
else the checkout's residual directory scope. Within its scope, each path
gets the first class that applies:

1. **symlink**: a symbolic link; the scanner never follows one.
2. **nested boundary**: a submodule, or a path under a directory below the
   scope root that holds a package manifest (the scanner's `MANIFESTS` list)
   or `.git`, as `PackageInventory::capture_base` draws boundaries.
3. **unsupported**: no language for the name (`ProgrammingLanguage::from_path`,
   which reads the extension).
4. **ignored**: `SourceSelection::admits_deleted` rejects it with the
   scope root as scan root: the default exclusions
   (`**/fixtures/**`, `**/__fixtures__/**`, `**/snapshots/**`,
   `**/testdata/**`) or the pinned tree's own ignore files plus the
   repository and global excludes.
5. **eligible**: everything else; the paths an index captures.
6. **inaccessible**: a name this host cannot spell (none), or, in a sample
   only, an admitted blob that is not a readable source (none).

Repository-wide counts read entry metadata only (names, kinds and the
pinned ignore files). Only sample packages open source blobs, through
`PackageInventory::capture_base`, and a sample's captured count must equal
its metadata eligible count, which proves the two methods agree.

| Scope | Eligible | Unsupported | Ignored | Nested boundary | Symlink | Inaccessible | Eligible Rust | Eligible other |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| whole checkout | 7156 | 13383 | 497 | 1464 | 255 | 0 | 6539 | 617 |
| `darkmatter/lib` (package; size and upkeep sample) | 1178 | 740 | 70 | 9 | 0 | 0 | 1177 | 1 |
| `darkmatter` (area, without child area `darkmatter/dmls`) | 1702 | 2798 | 72 | 9 | 2 | 0 | 1681 | 21 |
| `claudine` (area, without child area `claudine/rendezvous`; suggestion sample) | 1770 | 3034 | 3 | 3 | 3 | 0 | 1747 | 23 |
| `claudine/lib` (package) | 851 | 124 | 1 | 0 | 0 | 0 | 851 | 0 |
| `claudine/cli` (package) | 793 | 395 | 2 | 0 | 0 | 0 | 793 | 0 |
| `claudine/gen` (package) | 62 | 6 | 0 | 0 | 0 | 0 | 62 | 0 |
| `claudine/catalog-types` (package) | 15 | 2 | 0 | 0 | 0 | 0 | 15 | 0 |
| `claudine/contract` (package) | 11 | 4 | 0 | 0 | 0 | 0 | 11 | 0 |
| `claudine` area residual (outside its packages) | 38 | 2503 | 0 | 3 | 3 | 0 | 15 | 23 |
| checkout residual (outside every area) | 30 | 2061 | 1 | 24 | 226 | 0 | 0 | 30 |

Eligible by language across the checkout: rust 6539, typescript 202, python 157, bash 59, lua 40, perl 35, go 33, javascript 28, scala 16, swift 12, cpp 9, c_sharp 8, java 5, zsh 5, c 4, php 4.

Scopes: 105 packages hold 6,768 eligible paths,
30 area residuals hold 358, and the checkout residual holds
30.

The plan's planning counts (supported-extension HEAD paths before ignore
rules: 1,225 for `darkmatter/lib`, 1,751 for `claudine`, 1,744 for
`darkmatter`) only selected the workloads. The admitted counts above replace
them: `darkmatter/lib` drops the 70 sources under its `tests/fixtures/`
(default exclusion) and 9 paths in nested fixture packages; the `claudine`
area also counts its area-level sources.

## Sample captures from the pinned blobs

| Package | Analyzed sources | By language | Inaccessible | Source bytes | Config captured | Equals metadata count |
| --- | --- | --- | --- | --- | --- | --- |
| `darkmatter/lib` | 1178 | python 1, rust 1177 | 0 | 25,580,012 | Cargo.toml | yes |
| `claudine/lib` | 851 | rust 851 | 0 | 15,165,169 | Cargo.toml | yes |

## Excluded inputs that can change an exact answer

These become typed coverage limits on any result whose scope they could
affect. No symbolic link in the tree has a source name, there are no
submodules and no unspellable names, and the samples have no inaccessible
sources. What remains are nested packages that hold scanner-admissible
sources but that no Sniff package row names, so no scope admits them: a
link from their code into a package is never seen.

| Nested package directory | Admissible sources |
| --- | --- |
| `.vscode/extensions/skill-schema` | 1 |
| `biscuit-test-harness` | 15 |
| `biscuit-visualized/bench` | 5 |
| `biscuit-visualized/features/_completed/2026-10-21-mermaid-embedded-font/spikes/ac-e1-widths` | 2 |
| `biscuit-visualized/features/_completed/2026-10-21-mermaid-embedded-font/spikes/ac-e9-identity` | 1 |
| `biscuit-visualized/features/_completed/2026-10-21-mermaid-embedded-font/spikes/s1-subset` | 1 |
| `biscuit-visualized/features/_completed/2026-10-21-merman/gallery` | 1 |
| `biscuit-visualized/features/_completed/2026-10-21-merman/spikes/s0-compiled-theme` | 1 |
| `biscuit-visualized/features/_completed/2026-10-21-merman/spikes/s1-comparison` | 13 |
| `biscuit-visualized/features/_completed/2026-10-21-merman/spikes/s2-measurement` | 12 |
| `biscuit-visualized/features/_completed/2026-10-21-merman/spikes/s3-gitgraph-geometry` | 1 |
| `claudine/features/_completed/2026-10-28-schema-enhancements/spikes/numeric-ingress/src` | 1 |
| `content-policy/features/2026-09-28-content-policy/spikes/filechanged-paths` | 1 |
| `content-policy/features/2026-09-28-content-policy/spikes/frontmatter-reader` | 3 |
| `messenger/features/2026-09-17-research-metadata-pipeline/spikes/publication/prototype` | 10 |
| `schematic/features/_completed/2026-10-14-schematic-definition-api/spike` | 6 |
| `schematic/reviews/2026-07-31-macro-review/spikes/pager-surface` | 35 |
| `schematic/reviews/2026-07-31-macro-review/spikes/pagination/prototype` | 4 |
| `schematic/reviews/2026-07-31-macro-review/spikes/typed-send` | 23 |
| `scripts/ci/fixtures/feature-attribution/vendor/base` | 1 |
| `scripts/ci/fixtures/feature-attribution/vendor/fwd` | 1 |
| `scripts/ci/fixtures/feature-attribution/vendor/leaf` | 1 |
| `scripts/ci/fixtures/feature-attribution/vendor/twin-1` | 1 |
| `scripts/ci/fixtures/feature-attribution/vendor/twin-2` | 1 |
| `seedling/src` | 1 |
| `worktree/fixes/_completed/2026-09-28-graph-continued-after-merge/spikes/s1-renderer-segments` | 1 |

Sniff lists some fixture workspaces as packages (for example
`scripts/ci/fixtures/feature-attribution` and its members). The default
exclusions are anchored at the scope root, so inside such a package root
they no longer apply and its sources are eligible; the `vendor/*` crates
under it are nested packages Sniff does not list, hence the entries above.
