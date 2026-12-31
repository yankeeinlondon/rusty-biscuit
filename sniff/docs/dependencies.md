# Sniff Dependencies

Notable dependency edges and the constraints behind them. This is not a full
inventory — `sniff/lib/Cargo.toml` is the source of truth. It records the edges
whose *reason* is not obvious from the manifest.

## Stable User Identity (`os::user`)

`sniff::os::current_user_id()` returns the security principal the current process
runs as. Its consumer is the Rendezvous local control plane, which uses it to
qualify the per-user endpoint and to check ownership of the daemon's private
directories. See
[`claudine/docs/rendezvous/local-ipc.md`](../../claudine/docs/rendezvous/local-ipc.md).

- **Unix — `libc`.** `geteuid()` only. The *effective* UID is the identity the
  kernel actually authorizes filesystem and socket access with. Deliberately no
  subprocess (`id`), no NSS username lookup, and no `$UID`/`$USER`/`$LOGNAME`:
  environment variables are caller-controlled and usernames are mutable, so
  neither is a security principal. WSL compiles and runs this branch.
- **Windows — `windows` 0.62.** Reads `TokenUser` from the current process
  token. No PowerShell, `whoami`, WMI, registry, or `%USERNAME%`.

### Windows feature set

`windows` is a target-specific dependency (`cfg(target_os = "windows")`). Its
features are enumerated rather than broad, because the crate's generated API
surface is large and each family costs build time. Those the identity detector
added, and what each supplies:

| Feature | Supplies |
|---|---|
| `Win32_Security` | `TOKEN_USER`, `TokenUser`, `IsValidSid` |
| `Win32_Security_Authorization` | `ConvertSidToStringSidW` — canonical `S-1-...` form |
| `Win32_System_Threading` | `GetCurrentProcess`, `OpenProcessToken` |

`Win32_Foundation`, `Win32_System_Services`, and `Win32_System_Environment`
predate this work and serve other detectors. `Win32_System_Console` supplies
`GetStdHandle` for `process::configure_detached_child`, which clears
`HANDLE_FLAG_INHERIT` on the caller's stdio (moved from `playa`, which had
used `windows-sys`). `Win32_Storage_FileSystem` supplies `CreateFileW` and
`GetFileInformationByHandleEx(FileIdInfo)`, which give the filesystem usage
query (`filesystem::query`) the volume serial and 128-bit file ID it matches
the root and tree entries on.
`Win32_System_ProcessStatus` supplies `EnumProcesses`,
`EnumProcessModulesEx`, and `GetModuleFileNameExW` for the query's Windows
loaded-module backend; with `Win32_System_Threading` (`OpenProcess`,
`GetProcessTimes`, `QueryFullProcessImageNameW`, `GetExitCodeProcess`) it
reads each process's creation time, image, and modules, and the
`Win32_Security` token calls above read the account of a process holding
something in the queried tree. `Wdk_System_Threading`
(`NtQueryInformationProcess`), `Win32_System_Diagnostics_Debug`
(`ReadProcessMemory`), `Win32_System_Kernel`, and
`Win32_System_WindowsProgramming` (the `winternl.h` `PEB`, `PEB_LDR_DATA`,
and `LDR_DATA_TABLE_ENTRY` layouts) let the backend read a process's whole
loader list once instead of calling `GetModuleFileNameExW` per module.

Note that the Rendezvous daemon declares its **own** `windows` features for the
DACL work (`Win32_Storage_FileSystem`, and `Win32_Security_Authorization` for
`GetNamedSecurityInfoW`). Sniff's boundary stops at discovery: returning a SID
does not make Sniff responsible for building a security descriptor. See
[`claudine/docs/dependencies.md`](../../claudine/docs/dependencies.md).

## Network Primitives (`network::{address, gateway, icmp}`)

Scoped interface addresses, default gateways, and ICMP echo probes, consumed by
Darkmatter's `ctx.tailnet`/`ctx.gateway*` values and `ping()` functions (see
`darkmatter/features/2026-09-09-more-context/spec.md`).

- **`ipnet` 2.** CIDR values for address-bit membership
  (`ScopedIpAddr::is_within`, the `100.64.0.0/10` CGNAT predicate). Darkmatter's
  `ipv4()`/`ipv6()` filters use the same crate, so both sides agree on prefix
  parsing. It was already in the lockfile through `reqwest`.
- **`socket2` 0.6 (`cfg(unix)` only).** Unprivileged `SOCK_DGRAM` ICMP and
  ICMPv6 sockets on macOS, Linux, and WSL2 — no raw socket, `setuid` binary, or
  `ping` subprocess. Linux admits them only for groups inside
  `net.ipv4.ping_group_range`; outside it the probe returns
  `IcmpError::NotPermitted` rather than degrading to "no reply".
- **No routing crate.** Gateways are parsed from `/proc/net/route` and
  `/proc/net/ipv6_route` (Linux), the `PF_ROUTE` `NET_RT_DUMP` sysctl through
  `libc` (macOS), and `route print` through the supervised subprocess boundary
  (Windows). Each parser is a pure function so fixtures run on every host.

### Windows feature set (network)

| Feature | Supplies |
|---|---|
| `Win32_NetworkManagement_IpHelper` | `IcmpCreateFile`, `Icmp6CreateFile`, `IcmpSendEcho2`, `Icmp6SendEcho2`, `Icmp6ParseReplies`, reply structures and `IP_*` status codes |
| `Win32_Networking_WinSock` | `SOCKADDR_IN6` for the IPv6 source and scoped destination |
| `Win32_System_IO` | `PIO_APC_ROUTINE`, required by the `Icmp*SendEcho2` signatures |

## Git Access

- **`gix` (pinned `=0.90.0`).** Production git access is pure-Rust gix, with two
  exceptions that run the installed `git`: fetching for `--refresh-remotes`, and
  predicting merges and reading altered history for branch comparisons
  ([Comparing Two Commits](./sniff-library-architecture.md#comparing-two-commits)).
  The `git` program is optional: without it, ordinary comparisons still work.
  The exact-version pin is deliberate — gix's API moves between minor releases.
  Feature selection is explicit (`default-features = false`) and each entry backs
  a specific probe; `merge` in particular exists only for conflict
  prediction on hosts without Git 2.38 or newer, which merges in memory and never
  writes to the repository.
- **`git2` (dev-dependency only).** Retained *only* for fixture operations gix
  has no write API for — worktree-snapshot commits, checkout, linked-worktree
  creation — plus a libgit2 differential-parity oracle. It must never become a
  production dependency; anything gix can do uses gix.

`tree-hugger-cli` consumes `GitRepo::changed_paths` with sniff's default
features disabled and no optional features enabled. Path-only status, direct
tip comparison and the `upstream`/`default` merge-base search reuse the existing `revision`, `status`, `blob-diff`,
`dirwalk`, and `excludes` gix features; no new backend dependency or feature
is needed. Deleted paths remain in the API result so callers can decide
whether a recreated file should be analyzed.

## Executable Lookup

- **`which` (pinned to major `8`, `default-features = false`, `real-sys`).**
  Pinned to the same major as `claudine` and `claudine-cli` so provider and tool
  discovery behave consistently across the workspace.
- **`tempfile` 3 (regular dependency).** `programs::windows_shells::probe`
  gives each PowerShell probe a private, self-deleting temporary folder as
  its profile, so PowerShell's startup cache never lands in the user's
  profile. It was already in the graph through `gix-odb`, and was a
  dev-dependency before. Branch comparisons use it for the temporary
  repository and object storage that Git works in.

## Lockfile and Configuration Parsing (`filesystem::repo::{jsonc, lockfile}`)

- **`jsonc-parser` 0.33.2 (`serde` feature only).** `bun.lock`, `rush.json`,
  and Rush's `pnpm-config.json` and `subspaces.json` are JSON with comments
  and trailing commas, which strict `serde_json` rejects. The crate
  deserializes typed partial structs straight from its scanner (no value
  tree) and rejects trailing content. Its defaults are lenient (single
  quotes, unquoted keys, missing commas), so `repo::jsonc` spells out strict
  options and nothing else may call it with `Default::default()`.
  `json-five`, already in the graph through `biscuit-file`, was rejected: it
  builds a full AST (about 9x the input at peak) and cannot turn off JSON5
  extensions. Chosen in spike S2 of `2026-09-26-lockfile-corroboration`.

## Portable Path Text

- **`biscuit-file` (default features off).** The CLI uses the workspace path-text
  policy when filesystem paths cross into terminal text, JSON snapshots, and
  file hyperlinks. This removes safely reducible Windows verbatim-disk prefixes
  without changing the native `PathBuf` values used for filesystem access.

## Optional Features

- `network` (`reqwest` + `tokio` + `futures`, rustls) gates remote lookups;
  `remote` implies `network` and adds the `remote` module with its
  `schematic-schema` clients. `metrics` gates instrumentation. All are off by default,
  so a consumer that only needs local detection — such as `rendezvous-core`,
  which depends on Sniff with `default-features = false` — compiles none of
  Sniff's own network or remote code and links no HTTP stack (`reqwest`,
  `hyper`, `tokio`). `remote` additionally enables `schematic-schema` (below).
- On Windows, `network` also enables `rustls` 0.23 with `ring` and
  `rustls-platform-verifier` 0.7. The WAN IP client selects `ring` explicitly
  because AWS-LC's jitter initialization can abort under load. Windows still
  verifies the certificate chain. Other clients keep their own TLS settings.

## Generated REST Clients (`remote::{github, gitlab, gitea, bitbucket}`)

- **`schematic-schema`.** The remote providers call its generated clients,
  which send through `schematic-runtime` (re-exported as
  `schematic_schema::schematic_runtime`), so Sniff declares no runtime
  dependency of its own. It is optional and enabled only by the `remote`
  feature, the only feature whose code uses it, because the runtime carries
  `reqwest`, `hyper`, and `tokio`: a local-only consumer such as
  `simplified-schema` must not compile that stack.
- **`wiremock` (dev-dependency).** Local HTTP mocks for the provider and other
  remote-lookup tests, so none of them reaches a real forge.
- The CLI's `test-fixtures` feature carries `biscuit-test-harness` into the
  non-test build and enables two helper binaries, exclusively for L2 styling
  tests. Their test targets declare `required-features`, so ordinary local L1
  does not build empty L2 binaries. CI enables the feature for its reusable
  all-tier archive; `just test-l2` enables it explicitly.
- `biscuit-test-harness` is additionally an unconditional `[dev-dependencies]`
  entry of both packages, independent of that feature: L1 tests call its
  `manifest_dir!()` so fixture lookups resolve against the run-time manifest
  directory, which is what makes a nextest archive built elsewhere find its
  fixtures in the executing checkout.

## Filesystem Usage Queries

The focused query adds one runtime crate, macOS-only `plist`, to read an app
bundle's `Info.plist` (XML or binary) for a process's app name; it was
already in the workspace through `biscuit-terminal`. Linux/WSL2 read `/proc`
with `std` and existing `libc`; macOS uses direct `libproc` FFI through the
system library,
without a bindgen/libclang build requirement. Windows uses existing `windows`
bindings plus the system `ntdll` file-side query (class 47); no helper program,
Restart Manager, elevation, or `filelocksmith` dependency is required.

| Crate | Version / license | Native requirements and usage |
| --- | --- | --- |
| `walkdir` | 2.5 / MIT OR Unlicense | No native build; one tree walk on every OS |
| `ignore` | 0.4 / MIT OR Unlicense | No native build; in-tree Git ignore rules prioritize Windows paths, without excluding them |
| `sysinfo` | 0.38 / MIT | Existing platform bindings; candidate-only identity enrichment where the backend does not supply it |
| `libc` | 0.2 / MIT OR Apache-2.0 | System ABI on Unix; Linux device encoding and macOS process inspection |
| `windows` | 0.62 / MIT OR Apache-2.0 | Windows SDK/system libraries; native Windows process, file identity, and module inspection |
| `plist` | 1 / MIT | macOS only, no native build; `CFBundleName`/`CFBundleDisplayName` of the bundle enclosing a process's executable |

Live Linux watch fixtures use existing `libc::inotify_init1` and
`inotify_add_watch`; there is no `inotify` crate dependency.

WSL2 exercises the Linux backend and never inventories native Windows processes.

## CLI Dependency Graph (`sniff-cli`)

- `biscuit-visualized` with the `terminal` feature supplies the
  `GraphExpression` component that draws `sniff repo deps --ui`. It moved out
  of `biscuit-terminal`, which no longer depends on it; no crate was added to
  the build.
