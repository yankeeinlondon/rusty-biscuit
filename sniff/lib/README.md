# Sniff Library

**sniff** is a comprehensive cross-platform system and repository detection library for Rust. It provides structured, type-safe access to operating system information, hardware capabilities, network interfaces, and filesystem metadata including Git repositories and monorepo detection.

## Features

- **OS Detection**: Distribution, kernel, architecture, package managers, locale, timezone
- **Hardware Detection**: CPU with SIMD capabilities, GPU with Metal/Vulkan support, memory, storage, audio devices
- **Network Detection**: Interface enumeration with IPv4/IPv6 addresses, flags, and WAN IP lookup
- **Filesystem Usage Queries**: `filesystem::query::query_path_usage` finds observable processes holding a file or directory tree, with a shared scheduling budget and explicit coverage. Supports Linux/WSL2 inotify, macOS descriptors/cwd, and Windows handle owners/modules. See [filesystem usage queries](../docs/topics/filesystem-query.md).
- **Process Trees**: `process::ProcessTree` owns a spawned child and every process it starts, so a caller can stop or release them together; `process::ForegroundHandoff` lends such a child the terminal's foreground on Unix and gives it back afterwards, so an owned editor or prompt can read the keyboard. See [process trees](../docs/topics/process-trees.md).
- **Filesystem Analysis**: Git repositories, monorepo tools, structured language detection, broad file associations, EditorConfig, blast radius, justfile detection, recent commits
- **Indentation Resolution**: `filesystem::indentation` answers which indentation a worktree wants for a file or extension, ranking the root `.editorconfig`, fifteen formatters' configuration files, and built-in language conventions, with provenance and diagnostics. See [indentation resolution](../docs/topics/indentation.md).
- **Package Management**: Unified abstraction for 110+ OS and language package managers
- **Programs Detection**: 10 categories (editors, utilities, package managers, TTS, terminals, headless audio, AI tools, notification helpers, test runners)
- **Services Detection**: Init system detection and service listing across systemd, launchd, OpenRC, etc.
- **Dependency Enrichment**: Network-based registry queries for latest versions
- **Type-Safe Errors**: Structured error types with `thiserror`
- **Serde Support**: Full serialization/deserialization for all types

## Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
sniff = { path = "../sniff/lib" }

# Optional: Enable network features for dependency enrichment
sniff = { path = "../sniff/lib", features = ["network"] }
```

## Quick Start

### Simple Detection

```rust
use sniff::detect;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let result = detect()?;

    if let Some(os) = result.os {
        println!("OS: {} {}", os.name, os.version);
    }
    if let Some(hw) = result.hardware {
        println!("CPU: {} ({})", hw.cpu.brand, hw.cpu.arch);
        println!("Memory: {} GB", hw.memory.total_bytes / (1024 * 1024 * 1024));
    }

    Ok(())
}
```

### Plan-Based Detection (DetectionPlan)

`DetectionPlan` is the primary API for callers who need cost control. Each domain
(OS, hardware, network, filesystem) can be included at a chosen detail level or
excluded entirely, and filesystem sub-sections (git, repo, docs, etc.) compose
independently.

```rust
use sniff::{detect_with_plan, request::*};

let plan = DetectionPlan::new()
    .os(OsRequest::summary())
    .hardware(HardwareRequest::summary())
    .without_network()
    .filesystem(FilesystemRequest::new()
        .git(GitRequest::summary())
        .repo(RepoRequest::structure())
        .without_docs());

let result = detect_with_plan(plan)?;
```

### Legacy SniffConfig

`SniffConfig` predates `DetectionPlan` and offers coarser boolean toggles. It
remains supported but cannot express per-subsection detail levels.

```rust
use sniff::{detect_with_config, SniffConfig};
use std::path::PathBuf;

let config = SniffConfig::new()
    .base_dir(PathBuf::from("."))
    .deep(true)
    .commit_count(20)
    .skip_network();

let result = detect_with_config(config)?;
```

### Module-Level Detection

```rust
use sniff::{
    hardware::{detect_hardware, detect_hardware_summary},
    network::detect_network,
    os::{detect_os, detect_os_with_request},
    filesystem::git::GitRepo,
    filesystem::repo::{detect_repo_structure, detect_repo_with_request},
    request::{OsRequest, RepoDetailRequest, RepoRequest},
};
use std::path::Path;

// Detect only hardware (full, includes audio + GPU + storage)
let hw = detect_hardware()?;
println!("CPU: {} ({})", hw.cpu.brand, hw.cpu.arch);

// Lightweight hardware summary: CPU + memory only, skips ~1.5s audio detection
let hw_summary = detect_hardware_summary()?;

// Detect only network
let net = detect_network()?;
for iface in &net.interfaces {
    println!("Interface: {}", iface.name);
}

// OS with tuned detail level: core identity only, no package-manager scan.
// (NTP is already off in the default plan; `full()` opts back into it.)
let os = detect_os_with_request(&OsRequest::summary())?;
println!("OS: {} {}", os.name, os.version);

// Expert composition: discover a git repo and sniff workspace structure only
let git = GitRepo::discover(Path::new("."))?;
let repo = detect_repo_structure(Path::new("."))?;

// Add one manifest-backed fact without enabling full inventory enrichment.
let managers = detect_repo_with_request(
    Path::new("."),
    &RepoRequest::focused(RepoDetailRequest::package_managers()),
)?;
```

See [../docs/sniff-library-architecture.md](../docs/sniff-library-architecture.md) for a full breakdown of per-subsection costs, shared-work strategies, and common caller profiles.

## Architecture

### Module Organization

```
sniff/
├── os/             # Operating system detection (distro, locale, time, package managers)
├── hardware/       # CPU, GPU, memory, storage, audio devices
├── network/        # Network interfaces
├── filesystem/     # Git, monorepo, languages, file types, docs, blast radius, just
├── package/        # Package manager abstraction (110+)
├── programs/       # Program detection (10 categories; 8 installable)
├── remote/         # Remote repo inspection (GitHub, GitLab, Gitea, Bitbucket)
├── services/       # System service and init system detection
├── request         # Fine-grained detection control (DetectionPlan, request types)
└── error           # Error types
```

### Core Types

#### `SniffResult`

The top-level result type containing all detection data:

```rust
pub struct SniffResult {
    pub os: Option<OsInfo>,
    pub hardware: Option<HardwareInfo>,
    pub network: Option<NetworkInfo>,
    pub filesystem: Option<FilesystemInfo>,
}
```

#### `DetectionPlan`

Fine-grained request controlling which domains are collected and at what detail level. Each domain accepts a typed request (`OsRequest`, `HardwareRequest`, etc.) or can be excluded with `without_*()`. See `sniff::request` for all request types.

```rust
pub struct DetectionPlan {
    pub base_dir: Option<PathBuf>,
    pub os: Option<OsRequest>,
    pub hardware: Option<HardwareRequest>,
    pub network: Option<NetworkRequest>,
    pub filesystem: Option<FilesystemRequest>,
}
```

#### `SniffConfig`

Legacy builder with coarser boolean toggles:

```rust
pub struct SniffConfig {
    pub base_dir: Option<PathBuf>,
    pub deep: bool,               // Enable deep git inspection
    pub commit_count: usize,      // Recent commits to retrieve (default: 10)
    pub skip_os: bool,
    pub skip_hardware: bool,
    pub skip_network: bool,
    pub skip_filesystem: bool,
}
```

## Module Reference

### OS Module

Detects operating system information across Windows, macOS, Linux, and BSD systems.

**Key Types:**

- `OsInfo` - Complete OS information
- `OsType` - OS classification (Windows, Linux, macOS, etc.)
- `LinuxDistro` - Linux distribution details with family classification
- `LinuxFamily` - Distribution family (Debian, RedHat, Arch, etc.)
- `SystemPackageManagers` - Detected system package managers
- `LocaleInfo` - Locale and encoding information
- `TimeInfo` - Timezone, UTC offset, NTP status, DST
- `NtpStatus` - NTP synchronization state (Synchronized, NotSynchronized, Unknown)

**Detection Strategy:**

1. **OS Type**: Runtime detection via `std::env::consts::OS`
2. **Linux Distribution**: Parses `/etc/os-release`, `/etc/lsb-release`, `/etc/system-release`
3. **Package Managers**: PATH-based detection of 40+ package managers
4. **Locale**: Parses `LC_ALL`, `LANG` environment variables
5. **Timezone**: System API queries for timezone, offset, DST
6. **NTP Status**: Platform-specific detection (macOS: `sntp`, Windows: `w32tm`, Linux: `timedatectl`)

**Timezone API cost:** `detect_timezone()` reports the **full** `TimeInfo`,
which means it runs the NTP probe in step 6 — a network round-trip that can take
several seconds (up to ~10 s on Linux). Callers that need only local timezone
data should call `detect_timezone_with_options(false)`, which returns
immediately with `ntp_status: NtpStatus::Unknown` and spawns no external
command. Steps 1–5 are identical either way.

**Example:**

```rust
use sniff::os::{detect_os, detect_linux_distro};

let os = detect_os()?;
println!("OS: {} {}", os.name, os.version);
println!("Kernel: {}", os.kernel);

if let Some(pkg_mgrs) = os.system_package_managers {
    println!("Primary package manager: {:?}", pkg_mgrs.primary);
    for pm in &pkg_mgrs.managers {
        println!("  - {} at {}", pm.manager, pm.path);
    }
}

if let Some(locale) = os.locale {
    println!("Locale: {:?}", locale.lang);
    println!("Encoding: {:?}", locale.encoding);
}
```

### Hardware Module

Cross-platform hardware detection with detailed CPU, GPU, memory, and storage information.

**Key Types:**

- `HardwareInfo` - Aggregate hardware information
- `CpuInfo` - CPU brand, cores, SIMD capabilities
- `SimdCapabilities` - SIMD instruction sets (SSE, AVX, AVX-512, NEON)
- `GpuInfo` - GPU details with capabilities
- `GpuCapabilities` - Raytracing, mesh shaders, unified memory
- `MemoryInfo` - Total, available, used memory
- `StorageInfo` - Disk type (SSD/HDD), filesystem, mount point
- `AudioDevices` - Input and output audio devices with sample rates
- `AudioDeviceInfo` - Individual audio device details

**SIMD Detection:**

Uses architecture-specific intrinsics:

- **x86_64**: SSE, SSE2, SSE3, SSSE3, SSE4.1, SSE4.2, AVX, AVX2, AVX-512, FMA
- **aarch64**: NEON

**GPU Detection:**

- **macOS**: Metal API with full capability detection
- **Other platforms**: Returns empty vector (future: Vulkan/D3D12 support)

**Audio Device Detection:**

- **macOS**: Core Audio API for input/output devices with sample rates
- **Linux**: PulseAudio (`pactl`) and ALSA (`arecord`/`aplay`) enumeration
- **Windows**: PowerShell `Get-AudioDevice` or `Get-PnpDevice` fallback

**Example:**

```rust
use sniff::hardware::{detect_hardware, SimdCapabilities};

let hw = detect_hardware()?;

// CPU with SIMD capabilities
let cpu = &hw.cpu;
println!("CPU: {} ({} logical, {:?} physical)",
    cpu.brand,
    cpu.logical_cores,
    cpu.physical_cores
);

if cpu.simd.avx2 {
    println!("AVX2 supported - can use 256-bit vectors");
}

// GPU capabilities
for gpu in &hw.gpu {
    println!("GPU: {} ({:?})", gpu.name, gpu.device_type);
    println!("  Backend: {}", gpu.backend);
    if let Some(mem) = gpu.memory_bytes {
        println!("  Memory: {} GB", mem / (1024 * 1024 * 1024));
    }
    println!("  Raytracing: {}", gpu.capabilities.raytracing);
    println!("  Unified Memory: {}", gpu.capabilities.unified_memory);
}

// Storage
for disk in &hw.storage {
    println!("Disk: {} ({:?})", disk.mount_point.display(), disk.kind);
    println!("  Total: {} GB", disk.total_bytes / (1024 * 1024 * 1024));
}
```

### Network Module

Network interface enumeration using `getifaddrs` system call.

**Key Types:**

- `NetworkInfo` - All interfaces with primary detection
- `NetworkInterface` - Interface name, addresses, flags
- `InterfaceFlags` - Up/down, loopback, running status

**Features:**

- IPv4 and IPv6 address collection
- Primary interface detection (default-route interface when detectable)
- WAN IP lookup when the `network` feature is enabled
- Permission denied error handling
- Interface filtering utilities
- `ScopedIpAddr` - an IP address with an optional IPv6 zone (`fe80::1%en0`);
  `host_addresses` returns a sorted, deduplicated list that keeps link-local
  scopes (interface name on Unix, numeric index on Windows)
- `contains_cgnat_address` - true when any address is inside `100.64.0.0/10`
  (the range Tailscale uses)
- `detect_default_gateways` - primary default IPv4 and IPv6 gateways, as a
  separate call from interface detection; an on-link default route yields no
  gateway, and a missing IPv6 table is not an error
- `network::icmp::ping` - ICMP echo to an IP literal (no DNS, no subprocess,
  no privilege escalation) under a checked `ProbeBudget`; a missing reply is a
  `PingVerdict`, never an error, and an `IcmpError` means the host could not
  send. Linux and WSL2 require the process group to be inside
  `net.ipv4.ping_group_range`. `ping_with` accepts an `EchoProbe` stub for
  deterministic tests.

**Example:**

```rust
use sniff::network::{detect_network, detect_network_filtered};

// All interfaces
let net = detect_network()?;
if !net.permission_denied {
    println!("WAN IP: {:?}", net.wan_ip_address);
    for iface in &net.interfaces {
        println!("Interface: {}", iface.name);
        println!("  Up: {}, Loopback: {}", iface.flags.is_up, iface.flags.is_loopback);
        for addr in &iface.ipv4_addresses {
            println!("  IPv4: {}", addr);
        }
    }
}

// Only active, non-loopback interfaces
let filtered = detect_network_filtered()?;
// All interfaces here are up and not loopback
```

```rust
use sniff::network::{ScopedIpAddr, detect_default_gateways};
use sniff::network::icmp::{ProbeBudget, ping};

let gateways = detect_default_gateways()?;
println!("gateway: {:?}, gateway_v6: {:?}", gateways.v4, gateways.v6);

let target: ScopedIpAddr = "127.0.0.1".parse()?;
let report = ping(&target, ProbeBudget::from_millis(100.0, 3.0)?)?;
println!("{:?}", report.verdict()); // AllReplied | NoneReplied | Unstable
```

### Filesystem Module

Comprehensive filesystem analysis including Git, monorepo detection, language breakdown, and markdown document discovery.

**Submodules:**

1. **Git Detection** (`filesystem::git`) - Repository status, commits, worktrees, remotes
2. **Repository Detection** (`filesystem::repo`) - Monorepo tools, package enumeration
3. **Language Analysis** (`filesystem::languages`) - File extension-based language detection
4. **File Type Classification** (`filesystem::file_types`) - Broad file association (programming, config, docs, etc.)
5. **EditorConfig** (`filesystem::formatting`) - Formatting rule detection
   - **Indentation** (`filesystem::indentation`) - Per-file indentation from EditorConfig, formatter configs, and language conventions ([topic](../docs/topics/indentation.md))
6. **Document Discovery** (`filesystem::docs`) - Markdown documents with content hashing
7. **Blast Radius** (`filesystem::blast_radius`) - Impact analysis for changed source files
8. **Justfile Detection** (`filesystem::just`) - Justfile discovery and recipe parsing
9. **Recent Commits** (`filesystem::git::recent_commits`) - `RecentCommits::collect` with count/duration/date/hash selection, filters, remote links, and JSON/Prose/Markdown/plain reports ([topic](../docs/topics/repo/recent-commits.md)). `package` matches files a package owns; `package_area` matches any file inside the area directory, so a shared area file (a spec, a review, the area README) is attributed to its area with no package. A count counts matching commits, and each keeps its full file list

#### Git Detection

Uses the pure-Rust `gix` (gitoxide) crate for repository inspection. Every
production repository open rejects untrusted repositories (`bail_if_untrusted`),
and the existing out-of-process `git fetch --quiet --prune` is retained for
remote-tracking refresh.

**Key Types:**

- `GitInfo` - Complete git repository information
- `CommitInfo` - Commit SHA, author, message, remote sync status
- `RepoStatus` - Dirty files, staged/unstaged/untracked counts
- `RemoteInfo` - Remote name, URL, provider, branches (deep mode)
- `HostingProvider` - GitHub, GitLab, Bitbucket, etc.
- `BehindStatus` - Whether local branch is behind remote
- `WorktreeInfo` - Linked worktree information; facts that were not examined are `None`, so test `has_conflicts == Some(false)` for a clean merge
- `ComparisonContext::compare` - How far two commits have diverged and whether they would merge; see [Comparing Two Commits](../docs/sniff-library-architecture.md#comparing-two-commits)
- `WorktreeEntry` - Worktree name, branch, path, current flag, and detached-HEAD state
- `list_worktrees` - List all worktrees including the main worktree (sorted alphabetically)
- `get_current_worktree_name` / `current_worktree_name_with_repo` - Linked-worktree name only, without enumerating every worktree; `None` in the main checkout
- `RecentCommits::plain_blocks` - Each commit rendered as the plain block that `RecentCommits::to_plain` and `sniff repo recent-commits --plain` join with a blank line
- `merge_conflicts_at` - Actual unresolved paths from the live repository index
- `merge_conflicts_with_branch_at` - Read-only committed-tip prediction for merging a local branch into the current branch
- `GitRepo::observe_changed_paths` / `changed_paths` - Paths changed against a `ChangedBase` (`head`, `upstream`, `default`, or a ref), with the pinned base commit (`ResolvedChangedBase`) and byte-native `GitPath`s; see [Changed Paths](../docs/sniff-library-architecture.md#changed-paths)

**Detection Strategy:**

- **Standard Mode**: Local repository inspection (no network)
- **Deep Mode** (`--deep`): Queries remotes for branch lists and commit synchronization

**Example:**

```rust
use sniff::filesystem::git::detect_git;
use std::path::Path;

// Standard mode (no network)
let git = detect_git(Path::new("."), false, 10)?;
if let Some(info) = git {
    println!("Repository: {:?}", info.repo_root);
    println!("Branch: {:?}", info.current_branch);
    println!("Dirty: {}", info.status.as_ref().map_or(false, |s| s.is_dirty));
    println!("Commits ahead: {}", info.recent.len());

    for commit in info.recent.iter().take(5) {
        println!("  {} - {}", &commit.sha[..8], commit.message.lines().next().unwrap_or(""));
    }
}

// Deep mode (queries remotes)
let git_deep = detect_git(Path::new("."), true, 10)?;
if let Some(info) = git_deep {
    for remote in &info.remotes {
        println!("Remote {}: {:?}", remote.name, remote.provider);
        if let Some(ref branches) = remote.branches {
            println!("  Branches: {}", branches.len());
        }
    }

    // Check if behind
    if let Some(status) = &info.status {
        if let Some(behind) = &status.is_behind {
            match behind {
                sniff::filesystem::git::BehindStatus::NotBehind => {
                    println!("Up to date with remotes");
                }
                sniff::filesystem::git::BehindStatus::Behind(remotes) => {
                    println!("Behind: {}", remotes.join(", "));
                }
            }
        }
    }
}

// List all worktrees
if let Some(worktrees) = sniff::filesystem::git::list_worktrees(Path::new("."))? {
    for wt in &worktrees {
        let marker = if wt.is_current { "* " } else { "  " };
        let branch = wt.branch.as_deref().unwrap_or("detached HEAD");
        println!("{}{} (on {})", marker, wt.name, branch);
    }
}

// Actual conflict state from an in-progress merge/rebase/cherry-pick/revert.
let actual = sniff::filesystem::git::merge_conflicts_at(Path::new("."))?;

// Predicted conflicts from merging local `feature/api` into the current branch.
// This ignores the live index/worktree and never fetches or changes the repository.
let predicted = sniff::filesystem::git::merge_conflicts_with_branch_at(
    Path::new("."),
    "feature/api",
)?;
```

Conflict prediction captures both local commit tips before the merge, derives
attributes from the current (`ours`) commit tree, and has Git merge them in a
temporary repository (in memory when Git 2.38 or newer is missing). It rejects
applicable external merge drivers, filters, and renormalization rather than
executing or silently approximating them. Empty output means the requested observation or prediction completed and
found no conflict; missing prediction prerequisites remain errors.

#### Live Remote Observation and Focused Provider Queries

With the `remote` feature, `resolve_remote_at` is the shared configured-remote
authority used by live branch checks and provider queries. It selects `origin`,
then the alphabetically first URL-bearing non-`upstream` remote, then
`upstream`; an explicitly named remote is exact and case-sensitive. The
resolved remote retains the configured endpoint origin (scheme, host, and any
non-default port) so self-managed servers on `http://` or a custom port derive
a correct API base; SSH transports keep the canonical `https://{host}`
assumption.

`branch_exists_on_remote_at` reads an HTTP(S) Git ref advertisement without
fetching or changing local state. Supported SSH-only remotes use an
authoritative provider branch endpoint or the provider's canonical HTTPS Git
endpoint; Azure DevOps accepts `AZURE_DEVOPS_TOKEN`, SourceHut accepts
`SOURCEHUT_TOKEN`, and AWS CodeCommit HTTPS Git credentials are read from
`AWS_CODECOMMIT_GIT_USERNAME` plus `AWS_CODECOMMIT_GIT_PASSWORD`. Unsupported
transports return a capability error rather than a false absence.
`FocusedProviderClient` provides bounded,
paginated pull-request and CI/CD-job lookup for GitHub, GitLab, Gitea, Forgejo,
and Bitbucket while preserving repository/provider identity and focused policy,
credential, authorization, rate-limit, malformed-response, and transport
errors. `FocusedProviderClient::discover` is the production constructor for
ordinary self-managed servers: a neutral-hostname remote is identified through
the same allowlisted, bounded identity probe `remote_vendor_at` uses
(GitHub Enterprise, GitLab, Gitea/Forgejo, Bitbucket Data Center, and Azure
DevOps Server; exact-host consent before any request). Flavors supported by the
focused query model are then queried against the endpoint origin their remote
URL was configured with; recognized but unsupported flavors return a capability
error. Candidate signature
requests are anonymous, so global provider tokens are never disclosed to an
unidentified host. When an anonymous response establishes provider identity but
requires authentication, discovery retries only that route and reads only the
exact-host credential `SNIFF_{PROVIDER}_{ENCODED_HOST}_TOKEN`. The host encoding
uppercases ASCII letters and renders every non-alphanumeric byte as `_XX_`
(for example, `git.example` becomes `GIT_2E_EXAMPLE`). If anonymous probing
returns only unsigned authentication challenges, exactly one configured
exact-host provider credential identifies the sole route eligible for retry;
multiple configured candidates are rejected as ambiguous, and global tokens
are never considered. A client produced by
ambiguous-host discovery retains that exact-host credential scope for subsequent
provider queries; explicit known-provider clients keep the ordinary global-token
contract. The client retains a reported server version when the provider's
documented identity response supplies one and derives operation capabilities
conservatively from the concrete flavor/version pair. Gitea job lookup and
listing require stable 1.25.0
or newer; Forgejo releases through 14.0 do not expose the required job endpoint
pair. Unsupported job operations fail before provider I/O with the provider,
flavor, and detected version in the error. SSH and SCP remotes derive a
policy-checked `https://{host}` discovery origin and never reinterpret an SSH
port as an HTTP port. Exact-host policy is checked before credentials or
requests; redirects are disabled, with
only the official GitHub and Bitbucket API-host mappings accepted as cross-host
provider endpoints.

`remote::blocking::pull_request_for_branch(remote_url, source_repo, branch,
deadline)` answers "which PR came from this branch?" for callers without an
async runtime. It builds its own current-thread Tokio runtime, so it must not be
called from inside one. The deadline bounds the whole lookup. A PR counts
only if it is open or merged and its head is `branch` in `source_repo`, so a
fork's same-named branch never matches. An open PR outranks merged ones, and
the most recent merged PR wins among several. The result carries the source
head SHA exactly as the provider sent it (Bitbucket Cloud abbreviates it to 12
characters), and Gitea's is read from the list endpoint, which freezes it at
merge. Credentials failures, a 404 on the list, rate limits, timeouts, and
unsupported hosts are typed `PrUnavailable` errors, never `Ok(None)` (see the
classification below). Only hosts the URL identifies without a probe are supported;
`pull_request_for_branch_with` takes a client built after consented discovery.
`PullRequestInfo` also carries `source_repo`, `source_repo_is_target`, and
`source_head_sha`.

`remote::blocking::open_pull_requests(remote_url, deadline)` lists every open PR
against a repository as `OpenPullRequests { pull_requests, credentials }`: the
`PrSummary` records (number, URL, source repository, source branch, target
branch) and the credentials its requests were sent with (see below), on the
same runtime, deadline, host support,
and error contract as `pull_request_for_branch`; `open_pull_requests_with`
takes a prebuilt client. It follows pages up to the focused client's bound and
reports more than that as an error rather than a truncated list. A 401, 403,
or list 404 is a `PrUnavailable` error, never an empty list. Match a PR to a
local branch on both source repository and branch, since a fork can reuse a
branch name. A GitLab fork's project path costs one lookup per distinct fork;
a fork the caller cannot see keeps `source_repo: None`.

`remote::blocking::branch_head(remote_url, branch, deadline)` returns the
provider's `BranchHead { sha, credentials }` for one branch, on the same runtime, deadline,
host support, and error contract (`branch_head_with` takes a prebuilt client).
Pass the remote's *fetch* URL. The branch is sent as one percent-encoded path
segment (GitHub `git/ref/heads/{branch}`, Gitea/Forgejo `branches/{branch}`,
GitLab `repository/branches/{branch}`, Bitbucket `refs/branches/{branch}`), so
no branch name can change the repository path or the query. The SHA must be 40
or 64 lowercase hex digits, or the lookup fails as `PrUnavailable::Other`. A
404 is `NotFoundOrNotPermitted`, never proof that the branch is absent.

The blocking lookups classify provider failures as follows. `key` is always the
*name* of the variable whose token was sent, never its value, and no
`PrUnavailable` message contains a token.

| Response | `PrUnavailable` |
|---|---|
| 401 without a token | `CredentialsRequired { key: None }` |
| 401 with a token | `CredentialsRejected { key }` |
| 403 with a token whose body names a missing permission or scope | `CredentialsInsufficient { key }` |
| 429, or a 403 with `x-ratelimit-remaining: 0` or a rate-limit body | `RateLimited { authenticated, key }` |
| 404, or any other 403 | `NotFoundOrNotPermitted { key }` (`key: None` when sent without a token) |

A successful `branch_head` or `open_pull_requests` also says what its requests
were sent with, as `RequestCredentials`: `Anonymous` (every request went
without a token), `Keyed { variables }` (the variable names that supplied a
token, never the values), or `Unknown` (nothing is known to have been sent).
It is recorded by the client for each request as it sends it, so it covers
every page and auxiliary request of the lookup, includes a host-bound
`SNIFF_{PROVIDER}_{HOST}_TOKEN` override used by a discovered client, and costs
no extra request. A paginated answer is `Anonymous` only when every page was;
one keyed page makes it `Keyed`. A failure's `key` is the variable the failing
request sent, by the same record.

```rust,ignore
use sniff::remote::blocking::{branch_head, RequestCredentials};

let head = branch_head("https://github.com/acme/project.git", "main", deadline)?;
if head.credentials == RequestCredentials::Anonymous {
    // answered without a key: lower rate limits apply
}
```

A token comes from the first set, nonempty variable that
`remote::blocking::credential_env(remote_url)` lists: GitHub `GH_TOKEN`,
`GITHUB_TOKEN`; GitLab `GITLAB_TOKEN`, `GITLAB_PRIVATE_TOKEN`; Gitea and Forgejo
`GITEA_TOKEN`, `FORGEJO_TOKEN`, `CODEBERG_TOKEN`; Bitbucket `BITBUCKET_TOKEN`.
It returns `None` for a remote the blocking lookups do not support. A variable
set to the empty string counts as unset everywhere sniff reads a provider token
(host-bound overrides included): an empty token is never sent and does not
hide a later variable. A rejected or insufficient token is reported rather than
retried anonymously.

`filesystem::git::remote_identity(url)` returns a remote URL's raw
`RemoteIdentity { scheme, host, port, path }`: the host ASCII-lowercased
without userinfo, the port only as the URL spells it, and `path` as
`namespace/repository` without `.git`. It applies no port or scheme policy.

`FocusedProviderClient::from_pull_request_url` and
`job_reference_from_url` accept a canonical provider **web or API** URL. Route
grammars are matched per flavor rather than by scanning for a shared marker
segment, because several providers spell the same token at different positions —
GitHub's API `/repos/{owner}/{repo}/pulls/{n}` and Gitea's web
`/{owner}/{repo}/pulls/{n}` are otherwise indistinguishable. GitHub is
recognized by `api.github.com` or an `/api/v3/` prefix, GitLab by `/api/v4/`,
Gitea/Forgejo by `/api/v1/`, and Bitbucket Cloud by `/2.0/`; GitLab's encoded
API project path is decoded exactly once and split into namespace and
repository. A hostname that pins a provider (`github.com`, `gitlab.com`,
`bitbucket.org`, and their API hosts) accepts only that provider's routes, so a
route shape borrowed from another forge is rejected instead of resolving to the
wrong flavor. Official API hostnames resolve back to the repository's web host,
and the URL's own scheme and non-default port are retained so an enterprise or
self-managed reference derives the API base it was addressed by. Decoded
repository identities reject reserved URL delimiters, backslashes, controls,
and dot segments, while valid Unicode identities are retained. Provider request
paths independently percent-encode every repository and item segment, so an
identity cannot become a query, fragment, or path traversal during URL joining.

Link fields a provider *returns* pass the opposite direction of the same trust
boundary. A projected `web_url` (on pull requests, jobs, and parent runs) is
published only when it parses as an absolute `http(s)` URL, carries no
credentials, and sits on the repository's own host — the same relation the API
endpoint must satisfy. Look-alike, subdomain, and suffix hosts are refused, and
the surviving value is WHATWG-normalized, so whitespace and control characters
cannot reach a consumer. A link that fails any check is dropped rather than
raised as an error: an absent link is a supported projection shape, so one
unusable URL in a page costs the link and not the query.

#### Repository Detection

Detects monorepo standards, package structure, and acting binaries.

Use `detect_repo_structure_or_root_package` when standalone projects should also
produce a catalog. Check `package.name_source == PackageNameSource::Manifest`
before treating a display label as declared identity. Build
`PackageOwnershipLookup::new(&repo)` once for many `package_for_path` calls;
an unnamed nested package still owns its files, and paths outside the root have
no owner. Old serialized catalogs without name provenance read as `PathFallback`.
See [package identity and ownership](../docs/sniff-library-architecture.md#declared-names-and-repeated-ownership-lookups).


**Supported Standards:**

- Cargo workspaces (Rust)
- pnpm / npm / Yarn / Bun workspaces (JavaScript)
- uv workspaces (Python)
- Go workspaces
- Gradle multi-project builds and Maven multi-module builds (JVM)
- .NET solutions
- Bazel, Pants, Buck2 (polyglot build systems)
- Rush Stack
- Nx, Turborepo, Lerna (orchestrators layered on a membership authority)

**Key Types:**

- `RepoInfo` - Repository metadata and packages
- `PackageNameSource` - Distinguishes a declared manifest identity from a directory fallback label
- `PackageOwnershipLookup` - Borrows one catalog for repeated deepest-owner lookups of absolute native paths
- `MonorepoStandard` - Standard-based monorepo descriptor
- `MonorepoLayer` - One membership layer: authority + orchestrators + packages
- `LockfileObservation` - What a layer's lockfile says about its members (`LockfileStatus` + `LockfileReason`)
- `StandaloneLockfileObservation` - A Poetry, PDM, or Composer lockfile outside any workspace layer
- `DetectedStandard` - A matched standard with its resolved binary and confidence
- `Package` - Package path, languages, managers, dependencies
- `DependencyEntry` - Dependency with version requirements

**Example:**

```rust
use sniff::filesystem::repo::detect_repo;
use std::path::Path;

let repo = detect_repo(Path::new("."))?;
if let Some(info) = repo {
    if info.is_monorepo {
        // New topology model
        for layer in &info.monorepo_layers {
            println!("Authority: {:?}", layer.authority);
            println!("Orchestrators: {:?}", layer.orchestrators);
            println!("Packages: {}", layer.packages.len());
        }

        if let Some(packages) = info.packages {
            println!("Packages: {}", packages.len());
            for pkg in packages {
                println!("  {} at {}", pkg.name, pkg.path.display());
                println!("    Language: {:?}", pkg.primary_language);
                println!("    Managers: {:?}", pkg.package_managers);

                if let Some(deps) = pkg.dependencies {
                    println!("    Dependencies:");
                    for dep in deps.iter().take(5) {
                        println!("      - {} @ {}", dep.name, dep.targeted_version);
                    }
                }
            }
        }
    }
}
```

**Topology JSON:**

When `RepoInfo` is serialized, `monorepo_standards` and `monorepo_layers` appear only when populated; `standalone_lockfiles` is always present:

- `monorepo_standards` — array of detected standards with resolved binary metadata.
- `monorepo_layers` — array of layers, each with `authority`, `orchestrators`, `provenance`, `packages`, and a required `lockfile` object (`status`, `paths`, `reason`, `extra`, `missing`). **Breaking:** `lockfile` replaces the removed `lockfile_match`; result JSON without it no longer deserializes. See [Lockfile Corroboration](#lockfile-corroboration) below.
- `standalone_lockfiles` — always present (`[]` when empty). One entry per `poetry.lock`, `pdm.lock`, or `composer.lock` found at the repository root or a discovered package root, with `root` (repository-relative, `""` for the root), `tool` (`poetry`, `pdm`, `composer`), and the same five fields as a layer's `lockfile`. These files are never read: an entry is `not_requested` when corroboration is declined, `unverifiable` + `no_membership_data` otherwise, and `unreadable` + `metadata_failed` when the probe fails. An absent file produces no entry. A single-package project is reported through `detect_repo_with_request_or_root_package`, whose root package may be declared by `composer.json` alone: that PHP-only package has ecosystem `unknown`, no package managers, and the `composer.json` `name`, and never forms a layer.

#### Lockfile Corroboration

A workspace manifest says which packages *should* be members; the lockfile records which members the package manager last resolved. Comparing the two catches a stale lockfile, and an exact agreement is stronger evidence of membership than the manifest alone. The manifest stays the membership authority: reading a lockfile never adds or removes packages or changes which layer owns them. Sniff reads the lockfile as it exists in the working tree, uncommitted edits included, and never runs a package manager, reads Git blobs, or searches below the layer root for lockfiles.

> **Breaking change:** `MonorepoLayer::lockfile_match: Option<bool>` has been removed with no deprecation period. It was `None` both when Sniff never checked an ecosystem and when the lockfile was absent or unparseable, so a consumer could not tell "not supported" from "your lockfile is missing". The required `MonorepoLayer::lockfile: LockfileObservation` replaces it and is always serialized. `RepoInfo` JSON written before the change fails to deserialize by design; `RepoRequest` JSON is unaffected.

A pnpm lockfile that omits one current member reports:

```json
{
  "status": "mismatch",
  "paths": ["pnpm-lock.yaml"],
  "reason": null,
  "extra": [],
  "missing": ["packages/ui"]
}
```

| Field | Contract |
|---|---|
| `status` | One of the statuses below |
| `paths` | Sorted lockfile paths relative to the layer root; `[]` when none is known to exist. Only the selected file appears: `npm-shrinkwrap.json` beats `package-lock.json` and `bun.lock` beats `bun.lockb`. Legacy Gradle is the one multi-file group |
| `reason` | One of the reasons below; `null` for `match`, `mismatch`, and `absent` |
| `extra` | Sorted member paths only the lockfile records; `[]` unless `mismatch` |
| `missing` | Sorted member paths only the manifest declares; `[]` unless `mismatch` or `members_missing` |

The `status` and `reason` values are a frozen snake_case wire vocabulary:

| Status | Meaning |
|---|---|
| `match` | The lockfile's complete member set equals the manifest-derived set |
| `mismatch` | The lockfile's complete member set differs; `extra` and `missing` say how |
| `members_present` | Cargo only: every manifest member has a matching `Cargo.lock` entry; set equality is not claimed |
| `members_missing` | Cargo only: at least one manifest member has no matching `Cargo.lock` entry |
| `unverifiable` | The file or configuration cannot establish a complete member set |
| `unreadable` | A metadata probe, read, or supported-format parse failed |
| `absent` | Every applicable candidate was probed and is missing |
| `not_applicable` | The authority has no applicable lockfile source |
| `not_requested` | A candidate exists, but the request declined corroboration |

| Reason | Used with |
|---|---|
| `request_disabled` | `not_requested` |
| `no_lockfile_source` | `not_applicable`: the authority writes no membership lockfile |
| `unknown_standard` | `not_applicable`: no known membership authority |
| `unsupported_version` | `unverifiable`: a recognized lockfile version outside the accepted set |
| `unsupported_layout` | `unverifiable`: a configuration Sniff does not compare (for example, Rush with subspaces) |
| `no_membership_data` | `unverifiable`: the source records dependencies, not members (fallback formats, binary `bun.lockb`, and the uv and npm cases below) |
| `ambiguous_membership` | `unverifiable`: a member name maps to no local package path, or to more than one |
| `incomplete_manifest_discovery` | `unverifiable`: the manifest-derived member set is not known to be complete, for example because a declared member entry is not a string, or the member field itself is not a list |
| `invalid_member_path` | `unverifiable`: an absolute or unrepresentable member path |
| `metadata_failed` | `unreadable` |
| `read_failed` | `unreadable`, including a directory where a file is expected |
| `parse_failed` | `unreadable`: invalid syntax or invalid required membership fields |
| `subset_only` | `members_present` and `members_missing`, so neither reads as equality |

Each authority uses a fixed set of candidate files at its layer root:

| Authority | Lockfile | With corroboration on |
|---|---|---|
| pnpm, npm, Yarn, Bun, uv | `pnpm-lock.yaml`, `npm-shrinkwrap.json` / `package-lock.json`, `yarn.lock`, `bun.lock` / `bun.lockb`, `uv.lock` | Compared: `match` or `mismatch` for accepted versions. Other versions, including npm v1 and Yarn Classic, are `unverifiable` + `unsupported_version`; binary `bun.lockb` is `unverifiable` + `no_membership_data`, as is a `uv.lock` without `[manifest]` whose local packages are anything but the root alone, and an npm lockfile whose root record has no `workspaces` and that records no local package or link (with one, it is `ambiguous_membership`; an explicit `workspaces: null`, or `resolved: null` on a `link: true` record, is `unreadable` + `parse_failed`); a `[manifest]` without `members` is `unreadable` + `parse_failed` |
| Cargo | `Cargo.lock` | `members_present` or `members_missing` |
| Rush | Selected by `rush.json` | Compared only for the ordinary single pnpm workspace layout; every other layout is `unverifiable` + `unsupported_layout` |
| Go, Gradle, Bazel (Bzlmod) | `go.work.sum`, `gradle.lockfile` or `gradle/dependency-locks/*.lockfile`, `MODULE.bazel.lock` | `unverifiable` + `no_membership_data`, from metadata alone |
| Maven, .NET, Pants, Buck2 | None | `not_applicable` + `no_lockfile_source` |

Nx, Turborepo, and Lerna never own a layer, so the underlying membership authority supplies the observation.

**Comparison.** Member paths are compared relative to the layer root with `/` separators, and the root itself is excluded from both sets. A uv project whose root is also a package therefore compares only its other members; the root package stays in `RepoInfo.packages`. A declared root-only uv workspace (`[tool.uv.workspace] members = []`) still forms a layer, so its two empty sets can `match` and upgrade the root package to `lockfile` provenance; that one-package repository is not a monorepo. A `pyproject.toml` without a `members` array forms no layer. Paths are normalized lexically, never through the filesystem, so a stale member that no longer exists still shows up in `extra`.

**Cargo.** `Cargo.lock` records packages, not workspace paths, and local crates outside the workspace are also recorded without a `source`, so exact membership cannot be recovered. A member counts as present when a `[[package]]` entry has its name, its resolved manifest version (including `version.workspace = true`), and no `source`. `extra` is always `[]`: extra lockfile entries, whether stale members or unrelated local crates, are invisible. `missing` lists the members with no matching entry. A directory listed in `[workspace].exclude` is not a member, even when a `members` glob also matches it, so it is never reported as missing.

**Provenance.** Only an exact `match` upgrades the layer, and the packages that layer owns, to `lockfile` provenance. Every other status, including Cargo's `members_present`, keeps the manifest-derived provenance. A package owned by a different, nested layer keeps its own provenance.

**Request cost.** Corroboration runs only when the `RepoRequest` asks for it: `RepoRequest::full()` and `detect_repo` do; `RepoRequest::structure()`, `RepoRequest::focused(..)`, and `detect_repo_structure` do not. Opt in or out on any tier with `RepoRequest::with_lockfile_provenance(bool)`. Without corroboration, Sniff still probes whether each candidate exists but reads none, so a present lockfile reports `not_requested`. With it, each selected file is read and parsed at most once per request, even when several layers or dependency-version enrichment use it.

#### Language Analysis

File extension-based language detection.

**Key Types:**

- `LanguageBreakdown` - Complete language statistics
- `LanguageStats` - Per-language file count and percentage

**Example:**

```rust
use sniff::filesystem::languages::detect_languages;
use std::path::Path;

let langs = detect_languages(Path::new("."))?;
println!("Files analyzed: {}", langs.total_files);
println!("Primary language: {:?}", langs.primary);

for lang in langs.languages.iter().take(5) {
    println!("{}: {} files ({:.1}%)",
        lang.language,
        lang.file_count,
        lang.percentage
    );
}
```

### Package Module

Unified abstraction for operating system and language package managers.

**Key Types:**

- `OsPackageManager` - 40+ system package managers (apt, homebrew, pacman, etc.)
- `LanguagePackageManager` - 70+ language managers (cargo, npm, pip, etc.)
- `PackageManager` - Wrapper enum for both types
- `PackageManagerShape` - Trait for dyn-compatible package operations

**Network Support:**

When the `network` feature is enabled, provides async registry queries:

- `CargoNetwork` - crates.io API queries
- `NpmNetwork` - npm registry API queries
- `PnpmNetwork`, `YarnNetwork`, `BunNetwork` - Use npm registry
- `enrich_dependencies()` - Fetch latest versions for dependency lists

**Example:**

```rust
use sniff::package::{
    OsPackageManager, LanguagePackageManager, PackageManager,
    get_package_manager, is_registered,
};

// Unified type
let managers = vec![
    PackageManager::Os(OsPackageManager::Apt),
    PackageManager::Language(LanguagePackageManager::Npm),
];

for mgr in &managers {
    println!("{} (executable: {})", mgr, mgr.executable_name());
}

// Check if registered
if is_registered(LanguagePackageManager::Cargo.executable_name()) {
    let mgr = get_package_manager("cargo").unwrap();
    if mgr.is_available() {
        println!("Cargo is available");
    }
}
```

**Network Enrichment** (requires `network` feature):

```rust
use sniff::package::{enrich_dependencies, DependencyEntry, DependencyKind};

let mut deps = vec![
    DependencyEntry {
        name: "serde".to_string(),
        kind: DependencyKind::Normal,
        targeted_version: "1.0".to_string(),
        package_manager: Some("cargo".to_string()),
        latest_version: None,
        // ... other fields
    },
];

// Fetch latest versions from registries
let enriched = enrich_dependencies(deps).await;
for dep in &enriched {
    if let Some(ref latest) = dep.latest_version {
        println!("{}: {} (latest: {})", dep.name, dep.targeted_version, latest);
    }
}
```

### Programs Module

Detects installed programs across 10 categories with parallel execution, macOS app bundle support, and cwd-aware test-runner availability.

**Key Types:**

- `ProgramsInfo` - Aggregated detection results for all categories
- `ProgramMetadata` - Trait for program metadata (display name, description, website)
- `ExecutableSource` - How program was discovered (PATH, project-local bin, macOS bundle, or not found)
- `InstallOptions`, `InstallResult` - Installation infrastructure types
- `InstallCapturedResult` - Captured install run; `timed_out` marks a command killed at its deadline
- `SniffInstallationError::InstallationTimedOut { pkg, manager, timeout_secs }` - Returned by `execute_install` / `execute_versioned_install` on deadline kill, never conflated with `PackageManagerFailed`
- `InstallInterviewEvent::TimeoutWarning` - Emitted after the failure status and before any retry prompt
- `InstallInterviewOutcome::TimedOut` - Every attempt failed and the last was killed at its deadline

Installation timeout is a first-class outcome, not an ordinary failure. On Unix a
timed-out install may leave a **partial install** behind: process-tree
termination is best-effort there, so a descendant that forks and calls
`setsid()` between sniff's samples can survive and keep modifying the host.
On Windows the installer runs in a kill-on-close Job Object attached before it
starts, so nothing it starts escapes. See
[process trees](../docs/topics/process-trees.md) for the exact per-platform
guarantee.

**Categories:**

| Category | Examples | Detection |
|----------|----------|-----------|
| Editors | vim, VS Code, Cursor, IntelliJ | PATH + macOS bundles |
| Utilities | ripgrep, fzf, bat, jq, fd | PATH lookup |
| Language PMs | cargo, npm, pip, poetry | PATH lookup |
| OS PMs | homebrew, apt, dnf, pacman | PATH lookup |
| TTS Clients | say, espeak, piper | PATH + macOS bundles |
| Terminal Apps | alacritty, wezterm, kitty | PATH + macOS bundles |
| Headless Audio | afplay, pacat, aplay | PATH lookup |
| AI CLI | claude, aider, goose | PATH lookup |
| Notification Helpers | notify-send, terminal-notifier | PATH lookup |
| Test Runners | cargo test, vitest, pytest, go test | project-local bins + PATH + parent binaries |

**Performance notes:**

`ProgramsInfo::detect()` builds a single shared `ExecutableIndex` by scanning every `PATH` directory and macOS app bundle location once, then runs all 10 categories in parallel. Per-program lookups are O(1) HashMap hits rather than repeated filesystem traversals, so the total cost is dominated by the one-time index build. Test runners also consult project-local bin directories and parent binaries, reporting whether each runner is installed, local, available via a parent, or not found.

**Example:**

```rust
use sniff::programs::ProgramsInfo;

// Detect all installed programs (parallel, shared index)
let programs = ProgramsInfo::detect();

println!("Editors: {:?}", programs.editors);
println!("Utilities: {:?}", programs.utilities);
println!("AI CLI tools: {:?}", programs.ai_clients);
println!("Test runners: {:?}", programs.test_runners);

// Access metadata
for editor in &programs.editors {
    println!("{}: {}", editor.display_name(), editor.description());
}
```

**macOS App Bundle Detection:**

```rust
use sniff::programs::find_program_with_source;

// Returns (Option<PathBuf>, ExecutableSource)
let (path, source) = find_program_with_source("code");
match source {
    ExecutableSource::Path => println!("Found in PATH"),
    ExecutableSource::MacOsBundle(bundle) => println!("Found in {}", bundle),
    ExecutableSource::NotFound => println!("Not installed"),
}
```

**Windows Fallback Chain:**

On Windows the executable search expands beyond PATH to cover registry-installed
GUI apps and traditional installers:

1. **PATH** — `CreateProcess`-compatible, returns `ExecutableSource::Path`.
2. **App Paths registry** — `HKCU` then `HKLM`
   (`SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths`). HKCU wins ties to
   match `ShellExecuteEx`. Environment variables in the target path are
   expanded via `ExpandEnvironmentStringsW` and orphaned entries (whose target
   no longer exists) are dropped. Returns `ExecutableSource::WindowsAppPaths`.
3. **Install-root walk** — one directory deep under `%ProgramFiles%`,
   `%ProgramFiles(x86)%`, and `%LocalAppData%\Programs`. Returns
   `ExecutableSource::WindowsInstallRoot`. Catches VS Code-style
   user-scope installers that never register with App Paths.

The combined Windows scan costs 40–80 ms on a warm filesystem. It runs once
inside `ExecutableIndex::build()`, so the ten program-detection categories
amortize the cost.

### Services Module

Detects system services across multiple init systems.

**Key Types:**

- `ServicesInfo` - Init system detection result with service list
- `Service` - Individual service (name, running state, PID)
- `ServiceState` - Filter enum (All, Running, Stopped)
- `InitSystem` - Detected init system (systemd, launchd, OpenRC, etc.)

**Supported Init Systems:**

- systemd (Linux)
- launchd (macOS)
- OpenRC (Gentoo, Alpine)
- runit (Void Linux)
- S6 (s6-rc)
- Dinit
- Windows SCM

**Example:**

```rust
use sniff::services::{detect_services, ServiceState};

let services = detect_services();

if let Some(init) = &services.init_system {
    println!("Init system: {:?}", init);
}

// Filter by state
let running: Vec<_> = services.services
    .iter()
    .filter(|s| s.running)
    .collect();

println!("Running services: {}", running.len());
```

## Error Handling

The library uses `thiserror` for structured error types:

```rust
#[derive(Debug, thiserror::Error)]
pub enum SniffError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Git error during {operation}: {source}")]
    Git {
        operation: &'static str,
        source: Box<dyn std::error::Error + Send + Sync>,
    },

    #[error("Not a git repository: {0}")]
    NotARepository(PathBuf),

    #[error("System info error in {domain}: {message}")]
    SystemInfo {
        domain: &'static str,
        message: String,
    },

    #[error("Language detection failed: {0}")]
    LanguageDetection(String),
}

pub type Result<T> = std::result::Result<T, SniffError>;
```

**Error Handling Strategy:**

- Network errors in `--deep` mode return partial results (graceful degradation)
- Permission denied for network interfaces returns `NetworkInfo` with flag set
- Git operations fail fast with structured errors
- All public functions return `Result<T>`

## Feature Flags

```toml
[features]
default = []
network = ["dep:reqwest", "dep:tokio", "dep:futures", "reqwest/rustls"]
remote = ["network"]   # Enable remote repository inspection
```

**Network Feature:**

When enabled, provides:

- `CargoNetwork`, `NpmNetwork`, etc. implementations
- `enrich_dependencies()` async function
- Latest version resolution from package registries

**Remote Feature:**

When enabled, provides:

- `GitRemote::from_url()` for automatic provider detection
- Support for GitHub, GitLab, Gitea/Forgejo, and Bitbucket
- Remote repository metadata, pull requests, issues, tags, releases
- CI/CD detection for GitHub Actions, GitLab CI, Bitbucket Pipelines, etc.

### Remote Repository Inspection

The `remote` feature enables inspection of remote git repositories via hosting provider APIs.

**Automatic Provider Detection:**

```rust
use sniff::remote::{GitRemote, RemoteRepoProvider};

// Auto-detect provider from URL
let remote = GitRemote::from_url("https://github.com/rust-lang/cargo")?;
let parsed = GitRemote::parse_url("https://github.com/rust-lang/cargo")?;
let report = remote.fetch_report(&parsed.owner, &parsed.repo).await?;

println!("Stars: {:?}", report.metadata.stars);
println!("Open issues: {:?}", report.metadata.open_issues);
```

**Direct Provider Construction:**

```rust
use sniff::remote::{GitHubRemote, RemoteRepoProvider};

let provider = GitHubRemote::new()?;
let metadata = provider.get_repo_metadata("rust-lang", "cargo").await?;
```

**Supported Providers:**

| Provider | Public API | Self-Hosted | Auth Env Vars |
|----------|:----------:|:-----------:|---------------|
| GitHub | Yes | Yes (GHE) | `GITHUB_TOKEN`, `GH_TOKEN` |
| GitLab | Yes | Yes | `GITLAB_TOKEN`, `GITLAB_PRIVATE_TOKEN` |
| Gitea | - | Yes | `GITEA_TOKEN` |
| Bitbucket | Yes | Yes (DC) | `BITBUCKET_USERNAME` + `BITBUCKET_APP_PASSWORD` |

**URL Formats Supported:**

- HTTPS: `https://github.com/owner/repo`
- SSH: `git@github.com:owner/repo.git`
- GitLab nested groups: `https://gitlab.com/group/subgroup/repo`
- Self-hosted: `https://gitlab.example.com/team/project`

## Platform Support

| Platform | OS Detection | Hardware | Network | Git | GPU | Audio Devices |
|----------|:------------:|:--------:|:-------:|:---:|:---:|:-------------:|
| **Linux** | ✓ | ✓ | ✓ | ✓ | - | ✓ (PulseAudio/ALSA) |
| **macOS** | ✓ | ✓ | ✓ | ✓ | ✓ (Metal) | ✓ (Core Audio) |
| **Windows** | ✓ | ✓ | ✓ | ✓ | - | ✓ (PowerShell) |
| **BSD** | ✓ | ✓ | ✓ | ✓ | - | - |

**Notes:**

- GPU detection currently only supported on macOS (Metal API)
- Audio device detection uses platform-specific APIs (Core Audio, PulseAudio/ALSA, PowerShell)
- Network interface detection requires appropriate permissions
- Git operations require valid repository
- **WSL** is treated as the Linux compile and runtime path: under WSL, sniff
  uses the same `/proc`-backed detectors as native Linux, and `HostCapabilities`
  surfaces an `is_wsl` flag. No detector crosses into native Windows behavior
  when running inside WSL.

## Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| `sysinfo` | 0.38 | CPU, memory, storage detection |
| `gix` | =0.90.0 | Pure-Rust Git repository inspection (status, diff, history, refs, remotes, config, worktrees) |
| `biscuit-hash` | workspace | xxHash content hashing for document fingerprinting |
| `biscuit-file` | workspace | TOML/YAML file parsing |
| `jsonc-parser` | 0.33.2 | Strict JSON-with-comments parsing for `bun.lock` and Rush configuration |
| `getifaddrs` | 0.6 | Network interface enumeration |
| `hyperpolyglot` | 0.1 | Language detection |
| `rayon` | 1.11 | Parallel iteration for program detection |
| `which` | 8.0 | Executable discovery on PATH |
| `ec4rs` | 1 | EditorConfig resolution |
| `walkdir` | 2.5 | Recursive directory traversal |
| `reqwest` | 0.13 | HTTP client (network feature, optional) |
| `chrono` | 0.4 | Date/time handling |
| `strum` | 0.28 | Enum utilities and iteration |
| `thiserror` | 2.0 | Error type derivation |
| `serde` | 1.0 | Serialization support |
| `coreaudio-sys` | 0.2 | macOS audio device detection (target-specific) |
| `windows` | 0.62 | Windows service/audio detection (target-specific) |

## Testing

The library includes comprehensive unit tests for all modules:

```bash
# Run all tests
cargo test -p sniff

# Test specific modules
cargo test -p sniff os::
cargo test -p sniff hardware::
cargo test -p sniff network::
cargo test -p sniff filesystem::

# Test with network feature
cargo test -p sniff --features network
```

**Test Coverage:**

- OS detection: Distribution parsing, package manager detection
- Hardware: SIMD capabilities, serialization roundtrips
- Network: Interface detection, filtering, primary selection
- Filesystem: Git parsing, monorepo detection, language analysis
- Package: Manager detection, registry queries (network)

## Benchmarking and Profiling

The library ships with a Criterion benchmark harness under
`sniff/lib/benches/` and lightweight example binaries under
`sniff/lib/examples/` intended for flamegraph profiling.

```bash
# Run the full Criterion suite (HTML reports land in target/criterion)
just bench

# Run a single domain
just bench-system
just bench-hardware
just bench-filesystem
just bench-inventory

# End-to-end CLI benchmarks (requires `hyperfine` on PATH)
just bench-cli

# Generate a flamegraph from a profiling example
just profile profile_detect_full
just profile profile_filesystem
just profile profile_hardware

# Profile the sniff CLI directly
just profile-cli --json
```

Criterion output is written to `target/criterion/` with HTML reports at
`target/criterion/report/index.html`. Flamegraphs use a dedicated
`[profile.profiling]` Cargo profile (release + debuginfo, no stripping)
so sampled stacks resolve symbols without changing normal release
builds.

The `--perf` flag on the CLI exposes structured per-stage timings from
the library's `PerformanceCollector`; Criterion wall-clock numbers are
the primary regression surface, while `--perf` stage breakdowns are
useful for explaining *where* an observed regression lives.

**Platform notes:**

- Audio device and GPU/Metal benches are most meaningful on macOS.
  They still compile and run on Linux/Windows but mostly exercise
  stub paths.
- The `services_detect` bench depends on which init system is present
  (systemd, launchd, etc.) — variance between hosts is expected.

**Which benches track regressions:**

- `system::detect_summary` and `system::detect_full` are the headline
  regression signals.
- `filesystem_git::git_summary_monorepo`,
  `filesystem_repo::repo_structure_monorepo`, and
  `inventory::programs_detect` cover the highest-risk shared-walk and
  fan-out paths.
- `git_dirty_scaling::git_full/{N}` and
  `git_dirty_scaling::git_deep/{N}` measure how per-file diff cost
  scales with dirty file count (default `N` ∈ {10, 100}; set
  `SNIFF_BENCH_DEEP_DIRTY=1` to also run `N=1000`). Use these to
  validate the batched-diff aggregation work.
- `filesystem_docs::detect_docs_full` vs.
  `filesystem_docs::detect_blast_radius_only` quantify the win from
  the blast-radius-only frontmatter parser on a synthetic 200-doc
  fixture.
- `filesystem_repo::repo_full_monorepo` isolates the per-package
  language/framework refresh on a 90-package fixture.
- `programs::index_build_lazy` vs. `programs::index_build_eager_path`
  and `programs_bulk_lookup::lookup_lazy` vs.
  `programs_bulk_lookup::lookup_eager_path` measure the eager-PATH
  index trade-off used by `ProgramsInfo::detect`.
- Audio/GPU benches are informational and should not be used to gate
  merges across platforms.

### Phase 4 baseline measurements

Targeted profiling runs for ad-hoc baseline capture:

```bash
# Git dirty-file scaling (10/100/1000 dirty files; 1000 is opt-in)
SNIFF_BENCH_DEEP_DIRTY=1 cargo bench -p sniff --features network \
    --bench perf -- ^git_dirty_scaling

# Repo package-boundary refresh
cargo bench -p sniff --features network --bench perf -- ^filesystem_repo

# Docs full vs. blast-radius-only parser
cargo bench -p sniff --features network --bench perf -- ^filesystem_docs

# Eager vs. lazy PATH index, plus full ProgramsInfo fan-out
cargo bench -p sniff --features network --bench perf -- '^(programs|programs_bulk_lookup|programs_fanout)/'

# PATH-length scaling on the compiled CLI (requires hyperfine)
cargo build --release -p sniff-detection-cli
SNIFF_BIN="$(cargo metadata --format-version 1 --no-deps \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/release/sniff"
SHORT_PATH="/usr/bin:/bin"
LONG_PATH="${PATH}"
hyperfine --warmup 3 \
    -n short_path "PATH=${SHORT_PATH} ${SNIFF_BIN} software --json >/dev/null" \
    -n full_path  "PATH=${LONG_PATH}  ${SNIFF_BIN} software --json >/dev/null"

# Flamegraph the high-fan-out CLI commands
cargo flamegraph --profile profiling -p sniff-detection-cli -- repo git-status
cargo flamegraph --profile profiling -p sniff-detection-cli -- software --json

# Compile-time / symbol-cost baselines for Phase 5.3
cargo bloat -p sniff-detection-cli --release --bin sniff
cargo llvm-lines -p sniff-detection-cli --release
```

## Design Principles

1. **Zero-Cost Abstractions**: Detection is opt-in via configuration
2. **Graceful Degradation**: Network errors don't fail the entire detection
3. **Type Safety**: Strong typing with `thiserror` errors and `serde` serialization
4. **Cross-Platform**: Uniform API across Windows, macOS, Linux, BSD
5. **No Unwrap**: All production code uses proper error handling
6. **Async-Ready**: Network operations use `tokio` for concurrent queries

## Use Cases

### CI/CD Environment Detection

```rust
let result = detect()?;
let json = serde_json::to_string_pretty(&result)?;
std::fs::write("build-context.json", json)?;
```

### Dependency Auditing

```rust
use sniff::{filesystem::repo::detect_repo, package::enrich_dependencies};

let repo = detect_repo(Path::new("."))?;
if let Some(info) = repo {
    if let Some(packages) = info.packages {
        for pkg in packages {
            if let Some(deps) = pkg.dependencies {
                let enriched = enrich_dependencies(deps).await;
                for dep in enriched {
                    if let Some(latest) = dep.latest_version {
                        if latest != dep.targeted_version {
                            println!("{}: {} -> {}", dep.name, dep.targeted_version, latest);
                        }
                    }
                }
            }
        }
    }
}
```

### Hardware Capability Checks

```rust
let hw = detect_hardware()?;
if hw.cpu.simd.avx2 && hw.memory.total_bytes >= 16 * 1024 * 1024 * 1024 {
    println!("System meets requirements for ML workloads");
}
```

## Future Enhancements

Planned features:

- Expanded lockfile resolution for npm/pnpm/yarn and pip ecosystems
- Lockfile resolution for actual versions
- GPU detection for Windows (D3D12) and Linux (Vulkan)
- Runtime environment detection (Docker, VM, cloud providers)
- Performance profiling and benchmarking

## License

Part of the Rusty Biscuit monorepo. See top-level LICENSE file.
