//! `capture begin` and `capture finish`: the shell and hosted runners'
//! entry points to the library's capture (`recording::capture`). Their
//! protocol is in `evidence-client/docs/cli.md#capture-begin-and-capture-finish`.
//!
//! Neither command reads the evidence authority or the bucket: `begin`
//! writes only its new staging directory, and `finish` stages a pending
//! bundle locally for a later submission.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand, ValueEnum};
use evidence_client::canonical::{Json, Object, canonical, load_strict};
use evidence_client::contracts::{
    ArchiveProof, ArchiveVerdict, CheckoutChecks, ENVIRONMENTS, ExecutionMode, GATES, Isolation, ToolVersion, Tools,
};
use evidence_client::git_inputs::GixObjects;
use evidence_client::recording::TestOutcome;
use evidence_client::recording::observe;
use evidence_client::recording::capture::{
    self, ActualBuild, AttemptOutcome, BeginRequest, CommandCapture, CompanionOutcome, FinishRequest, GitCheckout,
    HostFacts, HostPlatform, ProofWrites,
};
use evidence_client::{CellKey, EvidenceError, RepositoryContext};

use crate::producers::{branch_of, failed, pending_store, recording_scope};

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Bind a run's selection and checkout before launch; print the session.
    Begin(BeginArgs),
    /// Record a finished run with its attempt proofs as a pending bundle.
    Finish(Box<FinishArgs>),
    /// Print the compiler, effective build settings, and runner tools this
    /// host's run of the cells uses, as `capture finish` takes them.
    Observe(ObserveArgs),
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum Mode {
    Native,
    Archive,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum IsolationArg {
    PrivateSnapshot,
    DisposableCheckout,
    Shared,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum OutcomeArg {
    Completed,
    Failed,
    Cancelled,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum VerdictArg {
    Verified,
    Rejected,
}

#[derive(ValueEnum, Clone, Copy, Debug, Default)]
pub enum WritesArg {
    #[default]
    Legacy,
    AttemptProof,
}

#[derive(Args, Debug)]
pub struct BeginArgs {
    /// The resolved plan the run executes.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// A selected cell as PACKAGE/ENVIRONMENT/GATE; repeat for each.
    #[arg(long = "cell", value_name = "CELL", required = true)]
    cells: Vec<String>,
    /// The environment the run executes on, when it is not the cells': one
    /// of `ubuntu-latest`, `macos-latest`, `windows-latest`, `wsl2-ubuntu`.
    /// Admits only a `test-input` cell, and only when the plan has no cell
    /// for its package and gate here.
    #[arg(long, value_name = "ENVIRONMENT", value_parser = clap::builder::PossibleValuesParser::new(ENVIRONMENTS))]
    native_environment: Option<String>,
    #[arg(long, value_enum)]
    mode: Mode,
    /// The absolute top level of the checkout the run reads.
    #[arg(long, value_name = "DIR")]
    checkout: PathBuf,
    #[arg(long, value_enum)]
    isolation: IsolationArg,
    /// An observation this attempt retries; repeat for each.
    #[arg(long = "retry-of", value_name = "ID")]
    retry_of: Vec<String>,
    /// The test filter the run applies to every selected cell.
    #[arg(long, allow_hyphen_values = true)]
    filter: Option<String>,
    /// Cargo feature arguments overriding the plan's.
    #[arg(long, allow_hyphen_values = true)]
    features: Option<String>,
    /// A checkout-relative directory of expected ignored build output;
    /// repeat for each.
    #[arg(long = "output", value_name = "PATH")]
    outputs: Vec<String>,
    /// A new, absolute staging directory outside the checkout.
    #[arg(long, value_name = "DIR")]
    staging: PathBuf,
}

#[derive(Args, Debug)]
pub struct ObserveArgs {
    /// The resolved plan the run executes.
    #[arg(long, value_name = "FILE")]
    plan: PathBuf,
    /// A cell the run executes as PACKAGE/ENVIRONMENT/GATE; repeat for each.
    #[arg(long = "cell", value_name = "CELL", required = true)]
    cells: Vec<String>,
    /// The checkout the run builds in.
    #[arg(long, value_name = "DIR")]
    checkout: PathBuf,
    /// The Cargo profile the run's command builds (`test` for nextest,
    /// `dev` for `cargo check` and `cargo clippy`).
    #[arg(long)]
    profile: String,
    /// A runner capability the caller's recipe provides; repeat for each.
    #[arg(long = "provides", value_name = "NAME")]
    provides: Vec<String>,
    /// A tool version only the caller knows (a pinned download) as
    /// NAME=VERSION; repeat for each.
    #[arg(long = "tool", value_name = "NAME=VERSION")]
    tools: Vec<String>,
    /// Print only the runner tools: the build settings come from a verified
    /// archive's manifest.
    #[arg(long)]
    tools_only: bool,
}

#[derive(Args, Debug)]
pub struct FinishArgs {
    #[arg(long, value_name = "DIR")]
    staging: PathBuf,
    /// The session identity `capture begin` printed.
    #[arg(long, value_name = "ID")]
    session: String,
    /// The directory the run's relative report references resolve in.
    #[arg(long, value_name = "DIR")]
    run_root: PathBuf,
    /// The version-3 collection the run wrote.
    #[arg(long, value_name = "FILE")]
    collection: Option<PathBuf>,
    /// A command observation; repeat for each, each with a --command-argv.
    #[arg(long = "command", value_name = "FILE")]
    commands: Vec<PathBuf>,
    /// The JSON argv list of the --command at the same position.
    #[arg(long = "command-argv", value_name = "JSON", allow_hyphen_values = true)]
    command_argv: Vec<String>,
    #[arg(long, value_enum)]
    outcome: OutcomeArg,
    /// The Rust toolchain version that built the run.
    #[arg(long)]
    rust: String,
    /// The nextest version that ran the tests.
    #[arg(long)]
    nextest: Option<String>,
    /// Another runner tool as NAME=VERSION; repeat for each.
    #[arg(long = "tool", value_name = "NAME=VERSION")]
    tools: Vec<String>,
    /// The target triple of the binaries that ran.
    #[arg(long)]
    target: String,
    #[arg(long)]
    profile: String,
    /// The effective compiler flags, whitespace-separated.
    #[arg(long, default_value = "", allow_hyphen_values = true)]
    rustflags: String,
    /// The effective Cargo configuration as a JSON list.
    #[arg(long, default_value = "[]")]
    cargo_config: String,
    #[arg(long)]
    linker: String,
    #[arg(long, requires_all = ["archive_sha256", "archive_verdict"])]
    archive_build_key: Option<String>,
    #[arg(long, requires_all = ["archive_build_key", "archive_verdict"])]
    archive_sha256: Option<String>,
    #[arg(long, value_enum, requires_all = ["archive_build_key", "archive_sha256"])]
    archive_verdict: Option<VerdictArg>,
    /// A companion activity as PACKAGE/GATE/NAME=OUTCOME:REPORT[,REPORT].
    #[arg(long = "companion", value_name = "SPEC")]
    companions: Vec<String>,
    /// Record under this same-repository pull request, verified on GitHub.
    #[arg(long, value_name = "N", conflicts_with = "branch", required_unless_present = "branch")]
    pull_request: Option<u64>,
    /// Record under this branch of this repository (`refs/heads/<name>`).
    #[arg(long, value_name = "REF")]
    branch: Option<String>,
    /// Which cell-record generation to stage.
    #[arg(long, value_enum, default_value_t = WritesArg::Legacy)]
    proof_writes: WritesArg,
    /// The repository whose objects the plan's inputs resolve in.
    #[arg(long, default_value = ".")]
    repo: PathBuf,
}

/// The host's facts, read with `sniff`.
struct SniffHost;

impl HostFacts for SniffHost {
    fn platform(&self) -> Result<HostPlatform, EvidenceError> {
        use sniff::os::{OsType, RuntimeEnvironment};
        let os = match sniff::os::detect_os_type() {
            OsType::Linux => "linux",
            OsType::MacOS => "macos",
            OsType::Windows => "windows",
            other => return Err(EvidenceError::Unavailable(format!("a capture cannot describe a {other:?} host"))),
        };
        let wsl2 = sniff::os::detect_runtime_environment() == RuntimeEnvironment::Wsl2;
        let request = sniff::request::HardwareRequest::summary().include_memory(false);
        let hardware = sniff::hardware::detect_hardware_with_request(&request)
            .map_err(|error| EvidenceError::Unavailable(format!("the host's architecture: {error}")))?;
        HostPlatform::new(os, wsl2, &hardware.cpu.arch)
    }
}

pub fn dispatch(command: &Command) -> ExitCode {
    match command {
        Command::Begin(args) => match begin(args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => failed(&error),
        },
        Command::Observe(args) => match observe(args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => failed(&error),
        },
        Command::Finish(args) => {
            let runtime = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => return failed(&EvidenceError::Unavailable(format!("the async runtime: {error}"))),
            };
            match runtime.block_on(finish(args)) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => failed(&error),
            }
        }
    }
}

fn invalid(message: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(message.into())
}

fn read(path: &Path) -> Result<Vec<u8>, EvidenceError> {
    std::fs::read(path).map_err(|error| invalid(format!("{}: {error}", path.display())))
}

fn cell_of(text: &str) -> Result<CellKey, EvidenceError> {
    let parts: Vec<&str> = text.split('/').collect();
    match parts.as_slice() {
        [package, environment, gate]
            if !package.is_empty() && ENVIRONMENTS.contains(environment) && GATES.contains(gate) =>
        {
            Ok(CellKey { package: (*package).to_owned(), environment: (*environment).to_owned(), gate: (*gate).to_owned() })
        }
        _ => Err(invalid(format!("--cell {text:?} is not PACKAGE/ENVIRONMENT/GATE with a known environment and gate"))),
    }
}

/// `<package>/<environment>/<gate>`, as `--cell` takes it.
pub(crate) fn spelled(cell: &CellKey) -> String {
    format!("{}/{}/{}", cell.package, cell.environment, cell.gate)
}

fn strings(items: impl IntoIterator<Item = String>) -> Json {
    Json::Array(items.into_iter().map(|item| Json::string(&item)).collect())
}

/// One JSON object on stdout: `rust`, `target`, `profile`, `rustflags`,
/// `cargo_config`, `linker`, and `tools` (`[{name, version}]`), or `tools`
/// alone with `--tools-only`. A setting that cannot be established fails the
/// command, so the caller records no proof rather than an assumed value.
fn observe(args: &ObserveArgs) -> Result<(), EvidenceError> {
    let cells = args.cells.iter().map(|cell| cell_of(cell)).collect::<Result<Vec<_>, _>>()?;
    let plan = evidence_client::qualification::Plan::from_bytes(&read(&args.plan)?, &args.plan.display().to_string())?;
    let given = args.tools.iter().map(|tool| tool_of(tool)).collect::<Result<Vec<_>, _>>()?;
    let probe = observe::HostProbe;
    let mut required: Vec<String> = cells
        .iter()
        .flat_map(|cell| observe::required_tools(&plan, cell, &cell.environment))
        .collect();
    required.sort();
    required.dedup();
    let tools = observe::observe_tools(&required, &args.provides, &given, &args.checkout, &probe);
    let native = if args.tools_only {
        None
    } else {
        let unavailable = |reason: String| EvidenceError::Unavailable(format!("the build settings are withheld: {reason}"));
        let (rust, host) = observe::observe_rust(&args.checkout, &probe).map_err(unavailable)?;
        Some((rust, observe::observe_build(&args.checkout, &host, &args.profile, &probe).map_err(unavailable)?))
    };
    println!("{}", canonical(&observe::Observation { native, tools }.to_json()));
    Ok(())
}

fn begin(args: &BeginArgs) -> Result<(), EvidenceError> {
    let cells = args.cells.iter().map(|cell| cell_of(cell)).collect::<Result<Vec<_>, _>>()?;
    let filters = args.filter.iter().flat_map(|filter| cells.iter().map(|cell| (cell.clone(), filter.clone()))).collect();
    let request = BeginRequest {
        plan: read(&args.plan)?,
        cells,
        native_environment: args.native_environment.clone(),
        mode: match args.mode {
            Mode::Native => ExecutionMode::Native,
            Mode::Archive => ExecutionMode::Archive,
        },
        checkout: args.checkout.clone(),
        isolation: match args.isolation {
            IsolationArg::PrivateSnapshot => Isolation::PrivateSnapshot,
            IsolationArg::DisposableCheckout => Isolation::DisposableCheckout,
            IsolationArg::Shared => Isolation::Shared,
        },
        predecessors: args.retry_of.clone(),
        filters,
        features: args.features.clone(),
        outputs: args.outputs.clone(),
        staging: args.staging.clone(),
    };
    let session = capture::begin(&request, &GitCheckout, &SniffHost)?;
    for line in session.preflight() {
        eprintln!("{line}");
    }
    let document = session.document();
    let mut output = Object::new();
    output
        .insert("session", Json::string(session.id()))
        .insert("mode", document.mode.as_str())
        .insert("cells", strings(document.cells.iter().map(|cell| format!("{}/{}/{}", cell.package, cell.environment, cell.gate))))
        .insert("reusable", Json::Bool(session.reusable()))
        .insert("smoke", strings(document.smoke.iter().map(ToString::to_string)));
    println!("{}", canonical(&Json::Object(output)));
    Ok(())
}

fn tool_of(text: &str) -> Result<ToolVersion, EvidenceError> {
    match text.split_once('=') {
        Some((name, version)) if !name.is_empty() && !version.is_empty() => {
            Ok(ToolVersion { name: name.to_owned(), version: version.to_owned() })
        }
        _ => Err(invalid(format!("--tool {text:?} is not NAME=VERSION"))),
    }
}

fn companion_of(text: &str) -> Result<CompanionOutcome, EvidenceError> {
    let refused = || invalid(format!("--companion {text:?} is not PACKAGE/GATE/NAME=OUTCOME:REPORT[,REPORT]"));
    let (cell, activity) = text.split_once('=').ok_or_else(refused)?;
    let (outcome, reports) = activity.split_once(':').ok_or_else(refused)?;
    let parts: Vec<&str> = cell.split('/').collect();
    let [package, gate, name] = parts.as_slice() else {
        return Err(refused());
    };
    Ok(CompanionOutcome {
        package: (*package).to_owned(),
        gate: (*gate).to_owned(),
        name: (*name).to_owned(),
        outcome: outcome.to_owned(),
        reports: reports.split(',').filter(|report| !report.is_empty()).map(str::to_owned).collect(),
    })
}

fn argv_of(text: &str) -> Result<Vec<String>, EvidenceError> {
    let value = load_strict(text.as_bytes(), 64 * 1024).map_err(|problem| invalid(format!("--command-argv: {problem}")))?;
    value
        .as_array()
        .and_then(|items| items.iter().map(|item| item.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>())
        .ok_or_else(|| invalid("--command-argv must be a JSON list of strings"))
}

fn checks_json(checks: &CheckoutChecks) -> Json {
    let mut object = Object::new();
    object
        .insert("head", checks.head.as_str())
        .insert("tree", checks.tree.as_str())
        .insert("index", checks.index.as_str())
        .insert("tracked", checks.tracked.as_str())
        .insert("untracked", checks.untracked.as_str())
        .insert("ignored", checks.ignored.as_str());
    Json::Object(object)
}

async fn finish(args: &FinishArgs) -> Result<(), EvidenceError> {
    if args.commands.len() != args.command_argv.len() {
        return Err(invalid("each --command needs exactly one --command-argv, in the same order"));
    }
    let branch = branch_of(args.branch.as_deref())?;
    let tools = Tools {
        rust: Some(args.rust.clone()),
        nextest: args.nextest.clone(),
        others: {
            let mut others = args.tools.iter().map(|tool| tool_of(tool)).collect::<Result<Vec<_>, _>>()?;
            others.sort();
            others
        },
    };
    let config = load_strict(args.cargo_config.as_bytes(), 1024 * 1024)
        .map_err(|problem| invalid(format!("--cargo-config: {problem}")))?;
    let build = ActualBuild {
        target: args.target.clone(),
        profile: args.profile.clone(),
        flags: args.rustflags.split_whitespace().map(str::to_owned).collect(),
        config_sha256: capture::cargo_config_identity(&config)?,
        linker: args.linker.clone(),
    };
    let archive = match (&args.archive_build_key, &args.archive_sha256, args.archive_verdict) {
        (Some(build_key), Some(archive_sha256), Some(verdict)) => Some(ArchiveProof {
            verdict: match verdict {
                VerdictArg::Verified => ArchiveVerdict::Verified,
                VerdictArg::Rejected => ArchiveVerdict::Rejected,
            },
            build_key: build_key.clone(),
            archive_sha256: archive_sha256.clone(),
        }),
        _ => None,
    };
    let companions = args.companions.iter().map(|companion| companion_of(companion)).collect::<Result<Vec<_>, _>>()?;
    let mut commands = Vec::new();
    for (path, argv) in args.commands.iter().zip(&args.command_argv) {
        commands.push(CommandCapture { observation: read(path)?, argv: argv_of(argv)?, build: None });
    }
    let collection = args.collection.as_deref().map(read).transpose()?;
    let run_root = std::path::absolute(&args.run_root).map_err(|error| invalid(format!("--run-root: {error}")))?;

    let context = RepositoryContext::rusty_biscuit();
    let (scope, reference) = recording_scope(&context, branch, args.pull_request).await?;
    let git = GixObjects::open(&args.repo)?;
    let request = FinishRequest {
        staging: args.staging.clone(),
        session: args.session.clone(),
        context: context.clone(),
        scope,
        reference,
        collection,
        commands,
        run_root,
        outcome: match args.outcome {
            OutcomeArg::Completed => AttemptOutcome::Completed,
            OutcomeArg::Failed => AttemptOutcome::Failed,
            OutcomeArg::Cancelled => AttemptOutcome::Cancelled,
        },
        tools,
        build,
        archive,
        companions,
        writes: match args.proof_writes {
            WritesArg::Legacy => ProofWrites::Legacy,
            WritesArg::AttemptProof => ProofWrites::AttemptProof,
        },
        retried: Vec::new(),
    };
    let finished = capture::finish(&request, &GitCheckout, &git, &evidence_client::recording::NativeFiles, &pending_store(&context)?).await?;
    for line in &finished.after_failures {
        eprintln!("capture: after: {line}");
    }
    for line in &finished.unproved {
        eprintln!("capture: unproved: {line}");
    }
    let outside_plan: Vec<String> = finished.outside_plan.iter().map(spelled).collect();
    for cell in &outside_plan {
        eprintln!("capture: not recorded: {cell} is evidence of no cell of the plan");
    }
    let mut output = Object::new();
    output
        .insert("bundle", Json::string(finished.bundle.id()))
        .insert(
            "test",
            match finished.test {
                TestOutcome::Passed => "passed",
                TestOutcome::Failed => "failed",
                TestOutcome::Incomplete => "incomplete",
            },
        )
        .insert("reusable", Json::Bool(finished.reusable))
        .insert(
            "proof_writes",
            match finished.writes {
                ProofWrites::Legacy => "legacy",
                ProofWrites::AttemptProof => "attempt-proof",
            },
        )
        .insert("outside_plan", strings(outside_plan))
        .insert("proofs", strings(finished.proofs.keys().cloned()))
        .insert("after", checks_json(&finished.after))
        .insert("smoke", strings(finished.smoke.iter().map(ToString::to_string)));
    println!("{}", canonical(&Json::Object(output)));
    Ok(())
}
