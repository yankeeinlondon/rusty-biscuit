//! What an attempt used, observed where it ran and spelled the way an
//! attempt proof records it: the effective build settings, the runner tools
//! and capabilities the planned work needed, and the browser a browser cell
//! drove (`evidence-client/docs/recording.md#observing-the-execution`).
//!
//! Every producer (the hook, a rig leg through `capture observe`, a hosted
//! job) observes through this module, and the verifier reads the same table,
//! so a fact is never spelled one way by a producer and compared another way.
//! A setting that cannot be established is withheld with a reason, never
//! replaced by the planned value.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::canonical::Json;
use crate::contracts::ToolVersion;
use crate::keys::CellKey;
use crate::qualification::Plan;

use super::capture::{ActualBuild, cargo_config_identity};

/// The `version` a runner capability records: it is provided or absent,
/// and has no version to compare.
pub const CAPABILITY: &str = "provided";

/// The tool a browser cell records: the browser the repository's headless
/// recipe launched, as its `--version` prints it.
pub const BROWSER: &str = "browser";

/// The Cargo profile a lint or check command builds: `cargo clippy` and
/// `cargo check` select `dev` unless told otherwise, and no planned
/// `check_args` selects another.
pub const COMMAND_PROFILE: &str = "dev";

/// The flags the planned lint adds to the environment's own: the hosted lint
/// job's `RUSTFLAGS` (`.github/workflows/_package-ci.yml`), which holds the
/// package's workspace dependencies to clippy's warning bar.
pub const LINT_FLAGS: [&str; 2] = ["-D", "warnings"];

/// How a runner tool is proved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolKind {
    /// An executable whose recorded version must have `major` as its first
    /// number, or any version when `major` is `None`. `program` is what a
    /// producer runs with `--version`; `None` when only the provisioning
    /// step knows the version (a pinned download) and passes it on.
    Executable { program: Option<&'static str>, major: Option<u64> },
    /// Something the recipe or runner provides (stub programs, serial
    /// execution); recorded with the version [`CAPABILITY`].
    Capability,
}

/// One entry of the planner's closed `runner-tools` vocabulary
/// (`ci_planner::tables::KNOWN_RUNNER_TOOLS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunnerTool {
    pub name: &'static str,
    pub kind: ToolKind,
    /// The gates whose planned recipe uses it; another gate's attempt needs
    /// no proof of it.
    pub gates: &'static [&'static str],
    /// Used only where the environment provisions Node and pnpm
    /// (`capabilities.node_pnpm`), as the planner's `requires_node` is.
    pub node_pnpm: bool,
    /// The only environment that provisions it, where that is not all of them.
    pub only_on: Option<&'static str>,
}

const TEST_GATES: &[&str] = &["L1", "L2", "browser"];

/// Each tool's gates are where `_package-ci.yml` provisions it.
const RUNNER_TOOLS: &[RunnerTool] = &[
    RunnerTool { name: "ai-provider-stubs", kind: ToolKind::Capability, gates: TEST_GATES, node_pnpm: false, only_on: None },
    RunnerTool { name: "l2-serial", kind: ToolKind::Capability, gates: &["L2"], node_pnpm: false, only_on: None },
    RunnerTool {
        name: "neovim",
        kind: ToolKind::Executable { program: Some("nvim"), major: None },
        gates: &["L2"],
        node_pnpm: false,
        only_on: None,
    },
    RunnerTool {
        name: "node-22",
        kind: ToolKind::Executable { program: Some("node"), major: Some(22) },
        gates: &["L1", "L2", "browser", "lint"],
        node_pnpm: true,
        only_on: None,
    },
    RunnerTool {
        name: "pnpm-10",
        kind: ToolKind::Executable { program: Some("pnpm"), major: Some(10) },
        gates: &["L1", "L2", "browser", "lint"],
        node_pnpm: true,
        only_on: None,
    },
    RunnerTool {
        name: "zed-extension",
        kind: ToolKind::Executable { program: None, major: None },
        gates: &["lint"],
        node_pnpm: false,
        only_on: Some("ubuntu-latest"),
    },
];

/// The vocabulary entry for `name`, or `None` for a name this client
/// cannot prove.
pub fn runner_tool(name: &str) -> Option<&'static RunnerTool> {
    RUNNER_TOOLS.iter().find(|tool| tool.name == name)
}

/// The tools an attempt of `cell` must record, by name and sorted: the
/// plan's declared runner tools that the cell's gate uses on its
/// environment, and [`BROWSER`] for a browser cell. A declared name this
/// client does not know is kept, so the verifier refuses it by name.
///
/// A reporting plan states them in its requirement rows. For a lint, the
/// other generation that credits one ([`crate::qualification::PlanGeneration::credits_lint`])
/// states them on the package; any other attempt is asked for the browser
/// alone.
pub fn required_tools(plan: &Plan, cell: &CellKey, environment: &str) -> Vec<String> {
    let node_pnpm = plan.execution_contract(environment).is_ok_and(|contract| contract.node_pnpm);
    let mut names: BTreeSet<String> = plan
        .requirement(plan.satisfied_by(cell).map_or(cell, |planned| &planned.cell))
        .map(|row| row.coverage.runner_tools.as_slice())
        .or_else(|| (cell.gate == "lint" && plan.generation().credits_lint()).then(|| plan.runner_tools(&cell.package)))
        .unwrap_or_default()
        .iter()
        .filter(|name| {
            runner_tool(name).is_none_or(|tool| {
                tool.gates.contains(&cell.gate.as_str())
                    && (!tool.node_pnpm || node_pnpm)
                    && tool.only_on.is_none_or(|only| only == environment)
            })
        })
        .cloned()
        .collect();
    if cell.gate == "browser" {
        names.insert(BROWSER.to_owned());
    }
    names.into_iter().collect()
}

/// The browser families the repository's headless recipe drives
/// (`biscuit_browser_harness`, through `chromiumoxide`), as their
/// `--version` begins.
const BROWSER_FAMILIES: &[&str] = &["Google Chrome ", "Chromium "];

/// Why `version` does not prove the required tool `name`, or `None`.
pub fn tool_mismatch(name: &str, version: &str) -> Option<String> {
    if name == BROWSER {
        return (!BROWSER_FAMILIES.iter().any(|family| version.starts_with(family))).then(|| {
            format!("drove browser {version:?}, and the headless recipe drives Google Chrome or Chromium")
        });
    }
    let Some(tool) = runner_tool(name) else {
        return Some(format!("needs runner tool {name:?}, which this client cannot compare"));
    };
    match tool.kind {
        ToolKind::Capability if version == CAPABILITY => None,
        ToolKind::Capability => Some(format!("records capability {name} as {version:?}, not {CAPABILITY:?}")),
        ToolKind::Executable { .. } if version == CAPABILITY => {
            Some(format!("records executable {name} as a capability, without its version"))
        }
        ToolKind::Executable { major: Some(major), .. } => (leading_number(version) != Some(major))
            .then(|| format!("ran {name} {version:?}, and the plan requires major version {major}")),
        ToolKind::Executable { major: None, .. } => None,
    }
}

/// The first number in `version` (`v22.11.0` and `22.11.0` are both 22).
fn leading_number(version: &str) -> Option<u64> {
    let start = version.find(|character: char| character.is_ascii_digit())?;
    let digits: String = version[start..].chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The release in a recorded compiler identity: `1.98.1` from `1.98.1`,
/// `rustc 1.98.1 (… 2026-…)`, or `rustc 1.98.1`.
pub fn rust_release(recorded: &str) -> &str {
    let mut words = recorded.split_whitespace();
    match words.next() {
        Some("rustc") => words.next().unwrap_or_default(),
        Some(first) => first,
        None => "",
    }
}

/// The host facts an observation reads: the environment, programs'
/// version output, and files. Production uses [`HostProbe`].
pub trait Probe {
    /// Every environment variable, names as the host spells them.
    fn vars(&self) -> Vec<(String, String)>;
    /// The trimmed standard output of `program args…` run in `cwd`, or
    /// `None` when it cannot be run or fails.
    fn output(&self, program: &str, args: &[&str], cwd: &Path) -> Option<String>;
    /// The bytes of `path`, or `None` when no file is there.
    fn read(&self, path: &Path) -> Option<Vec<u8>>;
    /// The entries of directory `dir`, in the order the host lists them;
    /// none when it cannot be listed.
    fn list(&self, dir: &Path) -> Vec<PathBuf>;
}

/// This process's environment, programs, and filesystem.
pub struct HostProbe;

impl Probe for HostProbe {
    fn vars(&self) -> Vec<(String, String)> {
        std::env::vars_os()
            .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
            .collect()
    }

    fn output(&self, program: &str, args: &[&str], cwd: &Path) -> Option<String> {
        let output = std::process::Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        std::fs::read(path).ok().filter(|_| path.is_file())
    }

    fn list(&self, dir: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(dir).map(|entries| entries.flatten().map(|entry| entry.path()).collect()).unwrap_or_default()
    }
}

fn var(vars: &[(String, String)], name: &str) -> Option<String> {
    // Windows names are case-insensitive; Unix names are exact, and no two
    // variables Cargo reads differ only by case.
    vars.iter()
        .find(|(candidate, _)| if cfg!(windows) { candidate.eq_ignore_ascii_case(name) } else { candidate == name })
        .map(|(_, value)| value.clone())
}

/// The compiler `checkout`'s builds use, as `(release, host target)`:
/// `$RUSTC` or `rustc`, run in the checkout so its `rust-toolchain.toml`
/// and any `RUSTUP_TOOLCHAIN` override select it as they select Cargo's.
///
/// # Errors
///
/// Why the compiler could not be asked.
pub fn observe_rust(checkout: &Path, probe: &dyn Probe) -> Result<(String, String), String> {
    let vars = probe.vars();
    let rustc = var(&vars, "RUSTC").filter(|value| !value.is_empty()).unwrap_or_else(|| "rustc".to_owned());
    let text = probe
        .output(&rustc, &["-vV"], checkout)
        .ok_or_else(|| format!("`{rustc} -vV` could not be run in {}", checkout.display()))?;
    let field = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name))
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("`{rustc} -vV` reported no {}", name.trim_end_matches(": ")))
    };
    Ok((field("release: ")?, field("host: ")?))
}

/// Environment variables that change what Cargo builds or how its tests
/// run in a way a proof cannot spell, so their presence withholds the
/// build settings. Prefixes end in `_`.
const WITHHELD_VARIABLES: &[&str] = &[
    "CARGO_PROFILE_",
    "CARGO_UNSTABLE_",
    "CARGO_BUILD_TARGET",
    "CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER",
    "RUSTC_WORKSPACE_WRAPPER",
];

/// Cargo configuration outside the checkout that cannot change what is
/// compiled or how it runs: scheduling, output location, caching wrappers,
/// the network, the registry, and the terminal. Any other setting there
/// withholds the build settings. `build.rustc-wrapper` is admitted because
/// the repository's wrappers (`kache`, the CI work counter) only cache or
/// count a compilation they pass through unchanged.
const NEUTRAL_TABLES: &[&str] =
    &["alias", "cache", "cargo-new", "credential-alias", "future-incompat-report", "http", "install", "net", "registries", "registry", "term"];
const NEUTRAL_BUILD_KEYS: &[&str] = &["build-dir", "incremental", "jobs", "rustc-wrapper", "target-dir"];

/// Why the Cargo configuration file at `path` (outside the checkout) can
/// change the build, or `None` when every setting in it is neutral.
fn configuration_effect(path: &Path, bytes: &[u8]) -> Option<String> {
    let shown = path.display();
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Some(format!("Cargo configuration {shown} is not UTF-8, so its settings are unknown"));
    };
    let table: toml::Table = match text.parse() {
        Ok(table) => table,
        Err(error) => return Some(format!("Cargo configuration {shown} does not parse ({}), so its settings are unknown", error.message())),
    };
    for (key, value) in &table {
        if NEUTRAL_TABLES.contains(&key.as_str()) {
            continue;
        }
        if key == "build"
            && let Some(build) = value.as_table()
        {
            if let Some(setting) = build.keys().find(|setting| !NEUTRAL_BUILD_KEYS.contains(&setting.as_str())) {
                return Some(format!("Cargo configuration {shown} sets build.{setting}, which can change what is built"));
            }
            continue;
        }
        return Some(format!("Cargo configuration {shown} sets {key}, which can change what is built"));
    }
    None
}

/// The Cargo configuration files a build in `checkout` reads, in Cargo's
/// discovery order: `.cargo/config.toml` and `.cargo/config` in the
/// checkout and every ancestor, then the Cargo home's.
fn configuration_files(checkout: &Path, vars: &[(String, String)]) -> Vec<PathBuf> {
    let mut directories: Vec<PathBuf> = checkout.ancestors().map(|directory| directory.join(".cargo")).collect();
    let home = var(vars, "CARGO_HOME").filter(|home| !home.is_empty()).map(PathBuf::from).or_else(|| {
        var(vars, if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .filter(|home| !home.is_empty())
            .map(|home| PathBuf::from(home).join(".cargo"))
    });
    if let Some(home) = home
        && !directories.contains(&home)
    {
        directories.push(home);
    }
    directories
        .into_iter()
        .flat_map(|directory| [directory.join("config.toml"), directory.join("config")])
        .collect()
}

/// [`observe_build`]'s result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedBuild {
    pub build: ActualBuild,
    /// The checkout-relative Cargo configuration paths whose identity
    /// `build.config_sha256` is, sorted.
    pub cargo_config: Vec<String>,
}

/// The effective build settings of a native build of `target` with
/// `profile`, in `checkout`, as Cargo resolves them from the environment
/// and its configuration files.
///
/// Flags follow Cargo's precedence (`CARGO_ENCODED_RUSTFLAGS`, `RUSTFLAGS`,
/// `CARGO_TARGET_<TRIPLE>_RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`); the linker is
/// `CARGO_TARGET_<TRIPLE>_LINKER`, else the last `-C linker=` flag, else
/// rustc's default driver for the target (`link.exe` for MSVC, `cc`
/// elsewhere). The configuration identity is that of the sorted
/// checkout-relative paths of the configuration files inside the checkout,
/// the spelling of an environment's `build.cargo_config`; their contents are
/// the committed tree's.
///
/// # Errors
///
/// Why the settings cannot be established: a profile or target override,
/// a workspace wrapper, a test runner, a flag containing whitespace, or a
/// configuration file outside the checkout with a setting that can change
/// the build.
pub fn observe_build(checkout: &Path, target: &str, profile: &str, probe: &dyn Probe) -> Result<ObservedBuild, String> {
    let vars = probe.vars();
    let triple = target.to_ascii_uppercase().replace(['-', '.'], "_");
    let runner = format!("CARGO_TARGET_{triple}_RUNNER");
    if let Some((name, _)) = vars.iter().find(|(name, value)| {
        !value.is_empty()
            && (name.eq_ignore_ascii_case(&runner)
                || WITHHELD_VARIABLES.iter().any(|withheld| {
                    if withheld.ends_with('_') { name.starts_with(withheld) } else { name == withheld }
                }))
    }) {
        return Err(format!("{name} is set, which changes the build or its test runner in a way no proof records"));
    }
    let flags: Vec<String> = if let Some(encoded) = var(&vars, "CARGO_ENCODED_RUSTFLAGS") {
        encoded.split('\x1f').filter(|flag| !flag.is_empty()).map(str::to_owned).collect()
    } else {
        ["RUSTFLAGS", &format!("CARGO_TARGET_{triple}_RUSTFLAGS"), "CARGO_BUILD_RUSTFLAGS"]
            .iter()
            .find_map(|name| var(&vars, name))
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_owned)
            .collect()
    };
    if flags.iter().any(|flag| flag.chars().any(char::is_whitespace)) {
        return Err("an encoded compiler flag contains whitespace, which a proof's flag list cannot keep".to_owned());
    }
    // `-C linker=X`, `-Clinker=X`, `--codegen linker=X`, `--codegen=linker=X`;
    // the last one wins, as in rustc.
    let mut from_flags = None;
    for (index, flag) in flags.iter().enumerate() {
        let setting = match flag.as_str() {
            "-C" | "--codegen" => flags.get(index + 1).map(String::as_str),
            other => other.strip_prefix("-C").or_else(|| other.strip_prefix("--codegen=")),
        };
        if let Some(linker) = setting.and_then(|setting| setting.strip_prefix("linker=")) {
            from_flags = Some(linker.to_owned());
        }
    }
    let linker = var(&vars, &format!("CARGO_TARGET_{triple}_LINKER"))
        .filter(|linker| !linker.is_empty())
        .or(from_flags)
        .unwrap_or_else(|| if target.ends_with("-msvc") { "link.exe" } else { "cc" }.to_owned());

    let mut inside = Vec::new();
    for path in configuration_files(checkout, &vars) {
        let Some(bytes) = probe.read(&path) else { continue };
        match path.strip_prefix(checkout) {
            Ok(relative) => {
                let parts: Vec<String> = relative.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
                inside.push(parts.join("/"));
            }
            Err(_) => {
                if let Some(effect) = configuration_effect(&path, &bytes) {
                    return Err(effect);
                }
            }
        }
    }
    inside.sort();
    let config = Json::Array(inside.iter().map(|path| Json::string(path)).collect());
    let build = ActualBuild {
        target: target.to_owned(),
        profile: profile.to_owned(),
        flags,
        config_sha256: cargo_config_identity(&config).map_err(|error| error.to_string())?,
        linker,
    };
    Ok(ObservedBuild { build, cargo_config: inside })
}

/// The browser the repository's headless recipe would launch: `$CHROME`
/// when it names a file, else the first conventional install path present,
/// else the first `chromium-*` entry of Playwright's macOS cache
/// (`$HOME/Library/Caches/ms-playwright`), in listing order, that holds its
/// executable.
///
/// The same order and branches as `biscuit_browser_harness::find_chrome`,
/// which launches the browser; reproduced rather than called because that
/// function reads the process environment and filesystem, not `probe`'s.
fn browser_executable(probe: &dyn Probe, vars: &[(String, String)]) -> Option<String> {
    let exists = |path: &Path| probe.read(path).is_some();
    if let Some(chrome) = var(vars, "CHROME").filter(|chrome| exists(Path::new(chrome))) {
        return Some(chrome);
    }
    let conventional = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/usr/bin/google-chrome",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
    ]
    .into_iter()
    .find(|path| exists(Path::new(path)));
    if let Some(path) = conventional {
        return Some(path.to_owned());
    }
    let cache = PathBuf::from(var(vars, "HOME")?).join("Library/Caches/ms-playwright");
    probe
        .list(&cache)
        .into_iter()
        .filter(|entry| entry.file_name().is_some_and(|name| name.to_string_lossy().starts_with("chromium-")))
        .map(|entry| entry.join("chrome-mac/Chromium.app/Contents/MacOS/Chromium"))
        .find(|executable| exists(executable))
        .and_then(|executable| executable.into_os_string().into_string().ok())
}

/// The recorded versions of `required` tools: a capability when the
/// producer's recipe `provides` it, a version from `given` (what a
/// provisioning step knows), else the executable's own `--version` (its
/// first line). A tool none of these establishes is left out, so the
/// attempt proves no cell that needs it. Sorted by name.
pub fn observe_tools(
    required: &[String],
    provides: &[String],
    given: &[ToolVersion],
    checkout: &Path,
    probe: &dyn Probe,
) -> Vec<ToolVersion> {
    let vars = probe.vars();
    let mut tools: Vec<ToolVersion> = required
        .iter()
        .filter_map(|name| {
            if let Some(tool) = given.iter().find(|tool| &tool.name == name) {
                return Some(tool.clone());
            }
            let program = match (name.as_str(), runner_tool(name).map(|tool| tool.kind)) {
                (BROWSER, _) => browser_executable(probe, &vars)?,
                (_, Some(ToolKind::Capability)) => {
                    return provides.contains(name).then(|| ToolVersion { name: name.clone(), version: CAPABILITY.to_owned() });
                }
                (_, Some(ToolKind::Executable { program: Some(program), .. })) => program.to_owned(),
                _ => return None,
            };
            let output = probe.output(&program, &["--version"], checkout)?;
            let version = output.lines().next()?.trim().to_owned();
            (!version.is_empty()).then(|| ToolVersion { name: name.clone(), version })
        })
        .collect();
    tools.sort();
    tools.dedup_by(|a, b| a.name == b.name);
    tools
}

/// What `capture observe` prints and a rig leg carries back: the compiler
/// release and build settings (absent for an archive consumer, whose settings
/// are its verified manifest's) and the runner tools.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    /// `rustc -vV`'s release, with the build it made.
    pub native: Option<(String, ObservedBuild)>,
    pub tools: Vec<ToolVersion>,
}

impl Observation {
    /// One JSON object: `rust`, `target`, `profile`, `rustflags` (the flags
    /// joined by spaces), `cargo_config`, `linker`, and `tools`
    /// (`[{name, version}]`); only `tools` without a native build.
    pub fn to_json(&self) -> Json {
        let mut object = crate::canonical::Object::new();
        if let Some((rust, observed)) = &self.native {
            let build = &observed.build;
            object
                .insert("rust", Json::string(rust))
                .insert("target", Json::string(&build.target))
                .insert("profile", Json::string(&build.profile))
                .insert("rustflags", Json::string(&build.flags.join(" ")))
                .insert("cargo_config", Json::Array(observed.cargo_config.iter().map(|path| Json::string(path)).collect()))
                .insert("linker", Json::string(&build.linker));
        }
        let tools = self
            .tools
            .iter()
            .map(|tool| {
                let mut entry = crate::canonical::Object::new();
                entry.insert("name", Json::string(&tool.name)).insert("version", Json::string(&tool.version));
                Json::Object(entry)
            })
            .collect();
        object.insert("tools", Json::Array(tools));
        Json::Object(object)
    }

    /// Reads [`to_json`](Self::to_json)'s document back.
    ///
    /// # Errors
    ///
    /// Which field is missing or malformed.
    pub fn from_json(value: &Json) -> Result<Self, String> {
        let object = value.as_object().ok_or("the observation is not a JSON object")?;
        let text = |name: &str| {
            object
                .get(name)
                .and_then(Json::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("the observation has no string {name}"))
        };
        let tools = object
            .get("tools")
            .and_then(Json::as_array)
            .ok_or("the observation has no tools list")?
            .iter()
            .map(|tool| {
                let field = |name: &str| tool.as_object().and_then(|tool| tool.get(name)).and_then(Json::as_str).map(str::to_owned);
                match (field("name"), field("version")) {
                    (Some(name), Some(version)) if !name.is_empty() && !version.is_empty() => Ok(ToolVersion { name, version }),
                    _ => Err("an observed tool needs a name and a version".to_owned()),
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        let native = if object.get("rust").is_some() {
            let config = object.get("cargo_config").filter(|config| config.as_array().is_some()).ok_or("the observation has no cargo_config list")?;
            let cargo_config = config
                .as_array()
                .unwrap_or_default()
                .iter()
                .map(|path| path.as_str().map(str::to_owned).ok_or_else(|| "a cargo_config entry is not a string".to_owned()))
                .collect::<Result<Vec<_>, _>>()?;
            let build = ActualBuild {
                target: text("target")?,
                profile: text("profile")?,
                flags: text("rustflags")?.split_whitespace().map(str::to_owned).collect(),
                config_sha256: cargo_config_identity(config).map_err(|error| error.to_string())?,
                linker: text("linker")?,
            };
            Some((text("rust")?, ObservedBuild { build, cargo_config }))
        } else {
            None
        };
        Ok(Self { native, tools })
    }
}
