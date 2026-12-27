//! Typed planner requests and results, and the argument parser that builds
//! them.
//!
//! [`SelectRequest`] carries what the retired Python planner's argument parser
//! produced, already expanded (an `--arguments-file` tail is split into
//! `files`, `deleted`, and `renamed_from`) and already checked for the flag
//! combinations it refuses ([`SelectRequest::validate`]). Files the request
//! names (anchors, release lists, carried plans, evidence) are passed as
//! bytes, so the library never resolves a caller's path; the readers in
//! [`crate::selection::readers`] validate them.
//!
//! [`parse_legacy_argv`] is the one parser from an argument vector to a
//! request. The `ci-planner` CLI and the corpus replay both use it: the
//! corpus records the retired Python planner's flag surface ([`Surface::Legacy`]),
//! and the CLI's `select` and `apply` subcommands are restrictions of it
//! ([`Surface::Select`], [`Surface::Apply`]).

use evidence_client::plan_contract::{PolicyDate, READABLE_PLAN_SCHEMA_VERSIONS};

use crate::doc::{Json, Object};
use crate::error::{PlanError, Result};
use crate::selection::readers::{self, RequestFlags, os_error, release_packages_unreadable, repr_str};
use crate::tables::ENVIRONMENTS;

/// The GitHub events a plan may be for (`EVENT_NAMES`).
pub const EVENT_NAMES: &[&str] = &["pull_request", "push", "schedule", "workflow_dispatch"];

/// One selection request.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SelectRequest {
    /// The policy date approvals are judged against (`date.today()`).
    pub today: Option<PolicyDate>,
    /// `--all`: select the full workspace.
    pub all: bool,
    /// `--resolved-plan`: print the resolved plan, not the legacy projection.
    pub resolved_plan: bool,
    /// `--plan-generation`; `None` writes [`evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION`].
    pub plan_generation: Option<u32>,
    /// `--constraints DIR`, already loaded (`read_prohibitions`): each
    /// forbidden environment's `{owner, reason, expiry, source}`; empty
    /// without the flag.
    pub prohibitions: crate::doc::Object,
    /// `--constraints DIR` as given. Only the combination checks read it: a
    /// store that binds nothing still excludes `--apply-to` and
    /// `--release-packages-file`.
    pub constraints: Option<String>,
    /// `--anchors FILE`, as bytes.
    pub anchors: Option<Vec<u8>>,
    /// `--full-recovery-anchors REASON`.
    pub full_recovery_anchors: Option<String>,
    /// `--release-comparison FILE`, as bytes, with `--release-guard`
    /// ([`readers::read_release_comparison`]).
    pub release_comparison: Option<Vec<u8>>,
    /// `--release-guard`: the trusted release-guard executable.
    pub release_guard: Option<String>,
    /// `--base`, default [`crate::NULL_OID`].
    pub base: String,
    /// `--head`, default [`crate::NULL_OID`].
    pub head: String,
    /// `--event`.
    pub event: Option<String>,
    /// `--all-environments` (the `ci:all-os` label).
    pub all_environments: bool,
    /// `--proven-event`.
    pub proven_event: Option<String>,
    /// `--environment`, repeatable, in argument order.
    pub environments: Vec<String>,
    /// Changed repository-relative paths, in argument order.
    pub files: Vec<String>,
    /// `--deleted`, in argument order.
    pub deleted: Vec<String>,
    /// `--renamed-from`, in argument order.
    pub renamed_from: Vec<String>,
    /// `--release-packages-file FILE`, as bytes
    /// ([`readers::read_release_packages`]).
    pub release_packages: Option<Vec<u8>>,
    /// The path `release_packages` was read from, which its messages name.
    pub release_packages_source: Option<String>,
    /// `--accepted-cells FILE`, as bytes (selection-time evidence; test-only
    /// in the reference; [`readers::read_accepted_cells`]).
    pub accepted_cells: Option<Vec<u8>>,
    /// `--accepted-environment`, repeatable.
    pub accepted_environments: Vec<String>,
    /// `--evidence-rejections FILE`, as bytes
    /// ([`readers::read_evidence_rejections`]).
    pub evidence_rejections: Option<Vec<u8>>,
    /// `--artifact-repo OWNER/NAME`.
    pub artifact_repo: Option<String>,
    /// `--reduced-packages-file FILE`, as bytes
    /// ([`readers::read_package_list`]). Only the adapter's commands
    /// offer it, because only a planning context binds the proof it is from.
    pub reduced_packages: Option<Vec<u8>>,
    /// `--lint-packages-file FILE`, as bytes, offered and read likewise.
    pub lint_packages: Option<Vec<u8>>,
}

/// One evidence application to a carried plan (`--apply-to`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ApplyRequest {
    pub today: Option<PolicyDate>,
    /// The carried plan's exact bytes.
    pub plan: Vec<u8>,
    pub accepted_cells: Option<Vec<u8>>,
    pub evidence_rejections: Option<Vec<u8>>,
    pub accepted_environments: Vec<String>,
    /// `--failure-decision FILE`, as bytes ([`readers::read_known_failures`]).
    pub failure_decision: Option<Vec<u8>>,
    /// The path `failure_decision` was read from, which its messages name.
    pub failure_decision_source: Option<String>,
    /// `--blocking-evidence FILE`, as bytes
    /// ([`readers::read_blocking_evidence`]).
    pub blocking_evidence: Option<Vec<u8>>,
    /// The path `blocking_evidence` was read from, which its messages name.
    pub blocking_evidence_source: Option<String>,
    pub plan_generation: Option<u32>,
    pub resolved_plan: bool,
}

/// A resolved plan and the document the CLI prints.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The resolved plan; its canonical text is what `--plan-out` writes.
    pub plan: Json,
    /// The stdout document: the plan itself, or the legacy scope projection.
    pub stdout: Json,
    /// Diagnostics the reference prints to stderr, in order.
    pub diagnostics: Vec<String>,
    /// Every workspace member's time-bounded exclusion, selected or not,
    /// sorted by package: the snapshot a selection claim carries. Only
    /// [`crate::select`] fills it; it is in neither the plan nor stdout.
    pub exclusion_expiries: Vec<evidence_client::plan_contract::transport::ExclusionExpiry>,
    /// Why this selection may not be shared although its request may be:
    /// something the request does not bind decided it.
    pub withheld: Option<crate::context::Unpublishable>,
}

impl SelectRequest {
    /// Refuses the flag combinations the retired Python planner's `parse_args`
    /// refuses, with its messages, as usage errors.
    ///
    /// # Errors
    ///
    /// [`PlanError::Usage`].
    pub fn validate(&self) -> Result<()> {
        crate::selection::validate_request(self)
    }

    /// The policy date, or a runtime error when the caller supplied none.
    pub fn policy_date(&self) -> Result<PolicyDate> {
        self.today
            .ok_or_else(|| PlanError::runtime("the planner needs a policy date"))
    }
}

impl ApplyRequest {
    /// Refuses the flag combinations `parse_args` refuses for `--apply-to`.
    ///
    /// # Errors
    ///
    /// [`PlanError::Usage`].
    pub fn validate(&self) -> Result<()> {
        readers::validate_apply(self)
    }

    /// The policy date, or a runtime error when the caller supplied none.
    pub fn policy_date(&self) -> Result<PolicyDate> {
        self.today
            .ok_or_else(|| PlanError::runtime("the planner needs a policy date"))
    }
}

// ---------------------------------------------------------------------------
// The argument parser
// ---------------------------------------------------------------------------

/// Which flags an argument vector may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// The retired Python planner's whole flag surface, which the corpus
    /// records.
    Legacy,
    /// `ci-planner select`: selection flags and changed paths; no evidence
    /// interchange (`--apply-to`, `--accepted-cells`, `--accepted-environment`,
    /// `--evidence-rejections`, `--failure-decision`, `--blocking-evidence`,
    /// `--artifact-repo`).
    Select,
    /// `ci-planner apply`: `--selection FILE` (the predecessor's
    /// `--apply-to`), an optional `--context FILE`, and the evidence flags.
    Apply,
}

/// What a parsed argument vector asks for.
#[derive(Debug, Clone, PartialEq)]
// One value per process: boxing would only add an indirection to every match.
#[allow(clippy::large_enum_variant)]
pub enum Request {
    Select(SelectRequest),
    Apply(ApplyRequest),
}

/// A parsed argument vector: the request and the paths only the caller acts
/// on.
#[derive(Debug, Clone, PartialEq)]
pub struct Invocation {
    /// `--repo`, as given; `None` plans the caller's default checkout.
    pub repo: Option<String>,
    /// `--plan-out`; `None` (or an empty value) writes no plan.
    pub plan_out: Option<String>,
    /// `apply --context FILE`: the `ci_planning_context` the carried
    /// selection must not contradict ([`crate::admission::check_plan_against_context`]).
    pub context: Option<String>,
    pub request: Request,
}

/// The files and stores an argument vector names, as the parser reads them.
pub trait ArgumentInputs {
    /// The bytes of the file at `path`, as the argument spelled it.
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>>;

    /// Standard input, for `--accepted-cells -`.
    fn read_stdin(&self) -> std::io::Result<Vec<u8>>;

    /// `--constraints DIR`, loaded ([`readers::read_prohibitions`]).
    ///
    /// # Errors
    ///
    /// A runtime error when the store exists but cannot be read.
    fn prohibitions(&self, directory: &str, today: PolicyDate) -> Result<Object>;
}

/// [`ArgumentInputs`] over the process's filesystem and standard input.
#[derive(Debug, Clone, Copy, Default)]
pub struct FsInputs;

impl ArgumentInputs for FsInputs {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        std::fs::read(path)
    }

    fn read_stdin(&self) -> std::io::Result<Vec<u8>> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::io::stdin().read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    fn prohibitions(&self, directory: &str, today: PolicyDate) -> Result<Object> {
        readers::read_prohibitions(std::path::Path::new(directory), today)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arity {
    /// `store_true`.
    Flag,
    /// One value; the last occurrence wins.
    Value,
    /// One value per occurrence, collected in order.
    Append,
}

struct OptionSpec {
    name: &'static str,
    arity: Arity,
    legacy: bool,
    select: bool,
    apply: bool,
}

const fn spec(name: &'static str, arity: Arity, legacy: bool, select: bool, apply: bool) -> OptionSpec {
    OptionSpec { name, arity, legacy, select, apply }
}

/// `parse_args`' options, and which surface offers each. `--selection` and
/// `--context` are `apply`'s; `--selection` stands for `--apply-to`.
const OPTIONS: &[OptionSpec] = &[
    spec("--all", Arity::Flag, true, true, false),
    spec("--apply-to", Arity::Value, true, false, false),
    spec("--selection", Arity::Value, false, false, true),
    spec("--context", Arity::Value, false, false, true),
    spec("--failure-decision", Arity::Value, true, false, true),
    spec("--blocking-evidence", Arity::Value, true, false, true),
    spec("--accepted-cells", Arity::Value, true, false, true),
    spec("--accepted-environment", Arity::Append, true, false, true),
    spec("--resolved-plan", Arity::Flag, true, true, true),
    spec("--plan-generation", Arity::Value, true, true, true),
    spec("--plan-out", Arity::Value, true, true, true),
    spec("--constraints", Arity::Value, true, true, false),
    spec("--evidence-rejections", Arity::Value, true, false, true),
    spec("--anchors", Arity::Value, true, true, false),
    spec("--full-recovery-anchors", Arity::Value, true, true, false),
    spec("--artifact-repo", Arity::Value, true, false, false),
    spec("--repo", Arity::Value, true, true, false),
    spec("--release-comparison", Arity::Value, true, true, false),
    spec("--release-guard", Arity::Value, true, true, false),
    spec("--base", Arity::Value, true, true, false),
    spec("--head", Arity::Value, true, true, false),
    spec("--event", Arity::Value, true, true, false),
    spec("--all-environments", Arity::Flag, true, true, false),
    spec("--proven-event", Arity::Value, true, true, false),
    spec("--environment", Arity::Append, true, true, false),
    spec("--deleted", Arity::Append, true, true, false),
    spec("--renamed-from", Arity::Append, true, true, false),
    spec("--arguments-file", Arity::Value, true, true, false),
    spec("--release-packages-file", Arity::Value, true, true, false),
];

impl OptionSpec {
    fn offered(&self, surface: Surface) -> bool {
        match surface {
            Surface::Legacy => self.legacy,
            Surface::Select => self.select,
            Surface::Apply => self.apply,
        }
    }
}

/// The parsed namespace, before any file is read.
#[derive(Default)]
struct Namespace {
    flags: Vec<&'static str>,
    values: Vec<(&'static str, String)>,
    lists: Vec<(&'static str, Vec<String>)>,
    files: Vec<String>,
}

impl Namespace {
    fn flag(&self, name: &str) -> bool {
        self.flags.contains(&name)
    }

    /// The last value given, as argparse's `store` keeps.
    fn value(&self, name: &str) -> Option<&str> {
        self.values
            .iter()
            .rev()
            .find(|(option, _)| *option == name)
            .map(|(_, value)| value.as_str())
    }

    /// The value when it is truthy (given and non-empty), which is how the
    /// reference tests most file flags.
    fn truthy(&self, name: &str) -> Option<&str> {
        self.value(name).filter(|value| !value.is_empty())
    }

    fn list(&self, name: &str) -> &[String] {
        self.lists
            .iter()
            .find(|(option, _)| *option == name)
            .map_or(&[], |(_, values)| values.as_slice())
    }
}

/// Parses an argument vector (without the program name) into a request,
/// reading every file it names.
///
/// Byte-compatible with the retired Python planner's `expand_arguments_file`,
/// `parse_args`, and the reads at the top of `main`:
///
/// 1. `--arguments-file FILE` (the exact token) is replaced by FILE's
///    NUL-delimited tokens, appended after every other argument.
/// 2. Options are parsed as argparse parses them: `--flag value` or
///    `--flag=value`, `--` ends options, the first run of positional
///    arguments is the file list and any later run is unrecognized, and a
///    `--event`, `--proven-event`, `--accepted-environment`, or
///    `--plan-generation` outside its choices is refused at once.
/// 3. The combination checks run ([`readers::check_flags`]) in the
///    reference's order.
/// 4. Files are read, and the ones `main` validates before any planning
///    are validated, in `main`'s order: release packages, accepted cells,
///    and evidence rejections; then the carried plan, failure decision, and
///    blocking evidence, or the anchors, release comparison, and constraint
///    store. The request still carries every file's bytes; the anchors and
///    the release comparison are validated by the selection, which needs the
///    checkout to do it.
///
/// Departure: the reference reads the anchors, the release comparison, and
/// the constraint store only after loading Cargo metadata, so with two bad
/// inputs it can report a different one first; an unreadable file among
/// them is reported here, before any checkout read.
///
/// # Errors
///
/// [`PlanError::Usage`] with argparse's message (without its `usage:`
/// banner) for steps 2 and 3, and [`PlanError::Runtime`] for step 1 and for
/// a file that cannot be read or that a step 4 reader refuses.
pub fn parse_legacy_argv(
    argv: &[String],
    surface: Surface,
    today: PolicyDate,
    inputs: &dyn ArgumentInputs,
) -> Result<Invocation> {
    let argv = if surface == Surface::Apply {
        argv.to_vec()
    } else {
        expand_arguments_file(argv, inputs)?
    };
    let namespace = parse_options(&argv, surface)?;
    let apply_to = match surface {
        Surface::Apply => {
            let Some(selection) = namespace.value("--selection") else {
                return Err(PlanError::usage("the following arguments are required: --selection"));
            };
            Some(selection)
        }
        _ => namespace.truthy("--apply-to"),
    };
    let flags = RequestFlags {
        all: namespace.flag("--all"),
        apply_to: apply_to.is_some_and(|path| !path.is_empty()),
        failure_decision: namespace.truthy("--failure-decision").is_some(),
        blocking_evidence: namespace.truthy("--blocking-evidence").is_some(),
        accepted_cells: namespace.truthy("--accepted-cells").is_some(),
        accepted_environment: !namespace.list("--accepted-environment").is_empty(),
        resolved_plan: namespace.flag("--resolved-plan"),
        constraints: namespace.truthy("--constraints").is_some(),
        evidence_rejections: namespace.truthy("--evidence-rejections").is_some(),
        anchors: namespace.truthy("--anchors").is_some(),
        full_recovery_anchors: namespace.value("--full-recovery-anchors"),
        artifact_repo: namespace.truthy("--artifact-repo").is_some(),
        release_comparison: namespace.truthy("--release-comparison").is_some(),
        release_guard: namespace.truthy("--release-guard").is_some(),
        event: namespace.truthy("--event").is_some(),
        all_environments: namespace.flag("--all-environments"),
        proven_event: namespace.truthy("--proven-event").is_some(),
        environment: namespace.list("--environment"),
        deleted: !namespace.list("--deleted").is_empty(),
        renamed_from: !namespace.list("--renamed-from").is_empty(),
        release_packages_file: namespace.truthy("--release-packages-file").is_some(),
        files: !namespace.files.is_empty(),
    };
    readers::check_flags(&flags)?;
    let plan_generation = namespace
        .value("--plan-generation")
        .map(|text| parse_python_int(text).and_then(|value| u32::try_from(value).ok()).unwrap_or_default());

    let read = |path: &str| inputs.read(path).map_err(|error| PlanError::Runtime(os_error(&error, path)));
    let release_packages_source = namespace.truthy("--release-packages-file").map(str::to_owned);
    let release_packages = match &release_packages_source {
        Some(path) => {
            let bytes = inputs.read(path).map_err(|error| release_packages_unreadable(path, &error))?;
            readers::read_release_packages(path, &bytes)?;
            Some(bytes)
        }
        None => None,
    };
    let accepted_cells = match namespace.truthy("--accepted-cells") {
        Some("-") => Some(inputs.read_stdin().map_err(|error| PlanError::Runtime(error.to_string()))?),
        Some(path) => Some(read(path)?),
        None => None,
    };
    let accepted_entries = accepted_cells.as_deref().map(readers::read_accepted_cells).transpose()?;
    let evidence_rejections = namespace.truthy("--evidence-rejections").map(read).transpose()?;
    if let Some(bytes) = &evidence_rejections {
        readers::read_evidence_rejections(bytes)?;
    }
    let accepted_environments = namespace.list("--accepted-environment").to_vec();
    let plan_out = namespace.truthy("--plan-out").map(str::to_owned);
    let repo = namespace.value("--repo").map(str::to_owned);

    if let Some(carried) = apply_to.filter(|path| !path.is_empty()) {
        let plan = read(carried)?;
        let carried_plan = readers::load_input(&plan)?;
        let plan_text = std::str::from_utf8(&plan).expect("load_input refuses invalid UTF-8");
        let failure_decision_source = namespace.value("--failure-decision").map(str::to_owned);
        let failure_decision = failure_decision_source.as_deref().map(read).transpose()?;
        if let (Some(source), Some(bytes)) = (&failure_decision_source, &failure_decision) {
            readers::read_known_failures(source, bytes, plan_text, &carried_plan)?;
        }
        let blocking_evidence_source = namespace.value("--blocking-evidence").map(str::to_owned);
        let blocking_evidence = blocking_evidence_source.as_deref().map(read).transpose()?;
        if let (Some(source), Some(bytes)) = (&blocking_evidence_source, &blocking_evidence) {
            let accepted = accepted_entries.as_deref().unwrap_or_default();
            readers::read_blocking_evidence(source, bytes, &carried_plan, accepted, today)?;
        }
        return Ok(Invocation {
            repo,
            plan_out,
            context: namespace.value("--context").map(str::to_owned),
            request: Request::Apply(ApplyRequest {
                today: Some(today),
                plan,
                accepted_cells,
                evidence_rejections,
                accepted_environments,
                failure_decision,
                failure_decision_source,
                blocking_evidence,
                blocking_evidence_source,
                plan_generation,
                resolved_plan: flags.resolved_plan,
            }),
        });
    }

    let anchors = namespace.truthy("--anchors").map(read).transpose()?;
    let release_comparison = namespace.truthy("--release-comparison").map(read).transpose()?;
    let constraints = namespace.value("--constraints").map(str::to_owned);
    let prohibitions = match namespace.truthy("--constraints") {
        Some(directory) => inputs.prohibitions(directory, today)?,
        None => Object::new(),
    };
    let text = |name: &str| namespace.value(name).map(str::to_owned);
    Ok(Invocation {
        repo,
        plan_out,
        context: None,
        request: Request::Select(SelectRequest {
            today: Some(today),
            all: flags.all,
            resolved_plan: flags.resolved_plan,
            plan_generation,
            prohibitions,
            constraints,
            anchors,
            full_recovery_anchors: text("--full-recovery-anchors"),
            release_comparison,
            release_guard: namespace.truthy("--release-guard").map(str::to_owned),
            base: namespace.value("--base").unwrap_or(crate::NULL_OID).to_owned(),
            head: namespace.value("--head").unwrap_or(crate::NULL_OID).to_owned(),
            event: text("--event"),
            all_environments: flags.all_environments,
            proven_event: text("--proven-event"),
            environments: namespace.list("--environment").to_vec(),
            files: namespace.files.clone(),
            deleted: namespace.list("--deleted").to_vec(),
            renamed_from: namespace.list("--renamed-from").to_vec(),
            release_packages,
            release_packages_source,
            accepted_cells,
            accepted_environments,
            evidence_rejections,
            artifact_repo: text("--artifact-repo"),
            reduced_packages: None,
            lint_packages: None,
        }),
    })
}

/// `expand_arguments_file`: `argv` with `--arguments-file FILE` (the exact
/// token, first occurrence) replaced by FILE's NUL-delimited tokens
/// ([`crate::diff::split_argument_tail`]), appended after every other
/// argument.
///
/// A missing operand is a runtime error: the reference raises
/// `SystemExit("affected_scope: --arguments-file needs a path")`, and a
/// string exit code makes Python exit 1. An unreadable file reports
/// `str(OSError)`, as the reference's uncaught `read_bytes` failure does.
fn expand_arguments_file(argv: &[String], inputs: &dyn ArgumentInputs) -> Result<Vec<String>> {
    let Some(index) = argv.iter().position(|argument| argument == "--arguments-file") else {
        return Ok(argv.to_vec());
    };
    let Some(path) = argv.get(index + 1) else {
        return Err(PlanError::runtime("affected_scope: --arguments-file needs a path"));
    };
    let bytes = inputs
        .read(path)
        .map_err(|error| PlanError::Runtime(os_error(&error, path)))?;
    let mut expanded: Vec<String> = argv[..index].iter().chain(&argv[index + 2..]).cloned().collect();
    expanded.extend(crate::diff::split_argument_tail(&bytes)?);
    Ok(expanded)
}

/// What argparse makes of one argument string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token {
    /// An option string (known or not).
    Option,
    /// A positional argument or option value.
    Argument,
    /// The first `--`.
    Terminator,
}

fn classify(argument: &str, surface: Surface) -> Token {
    if !argument.starts_with('-') || argument == "-" {
        return Token::Argument;
    }
    if lookup(argument, surface).is_some() {
        return Token::Option;
    }
    if let Some((name, _)) = argument.split_once('=')
        && lookup(name, surface).is_some()
    {
        return Token::Option;
    }
    // argparse reads a negative number, or anything with a space, as a
    // positional when no option looks like one.
    if is_negative_number(argument) || argument.contains(' ') {
        return Token::Argument;
    }
    Token::Option
}

fn lookup(name: &str, surface: Surface) -> Option<&'static OptionSpec> {
    OPTIONS
        .iter()
        .find(|option| option.name == name && option.offered(surface))
}

fn is_negative_number(argument: &str) -> bool {
    let Some(rest) = argument.strip_prefix('-') else {
        return false;
    };
    let (whole, fraction) = rest.split_once('.').map_or((rest, None), |(whole, fraction)| (whole, Some(fraction)));
    match fraction {
        None => !whole.is_empty() && whole.bytes().all(|byte| byte.is_ascii_digit()),
        Some(fraction) => {
            whole.bytes().all(|byte| byte.is_ascii_digit())
                && !fraction.is_empty()
                && fraction.bytes().all(|byte| byte.is_ascii_digit())
        }
    }
}

fn parse_options(argv: &[String], surface: Surface) -> Result<Namespace> {
    let mut kinds = Vec::with_capacity(argv.len());
    let mut terminated = false;
    for argument in argv {
        if terminated {
            kinds.push(Token::Argument);
        } else if argument == "--" {
            terminated = true;
            kinds.push(Token::Terminator);
        } else {
            kinds.push(classify(argument, surface));
        }
    }
    let mut namespace = Namespace::default();
    let mut extras: Vec<&str> = Vec::new();
    let mut files_taken = false;
    let mut index = 0;
    while index < argv.len() {
        if kinds[index] != Token::Option {
            // One run of positionals; `--` inside it is dropped, as
            // argparse drops the first one.
            let start = index;
            while index < argv.len() && kinds[index] != Token::Option {
                index += 1;
            }
            let run = (start..index)
                .filter(|position| kinds[*position] != Token::Terminator)
                .map(|position| argv[position].as_str());
            if files_taken {
                extras.extend(run);
            } else {
                namespace.files.extend(run.map(str::to_owned));
                files_taken = true;
            }
            continue;
        }
        let argument = argv[index].as_str();
        let (name, inline) = match lookup(argument, surface) {
            Some(_) => (argument, None),
            None => match argument.split_once('=') {
                Some((name, value)) if lookup(name, surface).is_some() => (name, Some(value)),
                _ => {
                    extras.push(argument);
                    index += 1;
                    continue;
                }
            },
        };
        let option = lookup(name, surface).expect("classified as a known option");
        index += 1;
        if option.arity == Arity::Flag {
            if let Some(value) = inline {
                return Err(PlanError::Usage(format!(
                    "argument {}: ignored explicit argument {}",
                    option.name,
                    repr_str(value)
                )));
            }
            namespace.flags.push(option.name);
            continue;
        }
        let value = match inline {
            Some(value) => value.to_owned(),
            None if index < argv.len() && kinds[index] == Token::Argument => {
                index += 1;
                argv[index - 1].clone()
            }
            None => {
                return Err(PlanError::Usage(format!("argument {}: expected one argument", option.name)));
            }
        };
        check_choice(option.name, &value)?;
        match option.arity {
            Arity::Append => match namespace.lists.iter_mut().find(|(name, _)| *name == option.name) {
                Some((_, values)) => values.push(value),
                None => namespace.lists.push((option.name, vec![value])),
            },
            _ => namespace.values.push((option.name, value)),
        }
    }
    if !extras.is_empty() {
        return Err(PlanError::Usage(format!("unrecognized arguments: {}", extras.join(" "))));
    }
    Ok(namespace)
}

/// argparse's `choices` (and `type=int`) refusals, raised as the option is
/// consumed.
fn check_choice(option: &str, value: &str) -> Result<()> {
    let listed = |choices: &[&str]| choices.iter().map(|choice| repr_str(choice)).collect::<Vec<_>>().join(", ");
    let invalid = |choices: String| {
        Err(PlanError::Usage(format!(
            "argument {option}: invalid choice: {} (choose from {choices})",
            repr_str(value)
        )))
    };
    match option {
        "--event" | "--proven-event" if !EVENT_NAMES.contains(&value) => invalid(listed(EVENT_NAMES)),
        "--accepted-environment" if !ENVIRONMENTS.contains(&value) => invalid(listed(ENVIRONMENTS)),
        "--plan-generation" => {
            let Some(number) = parse_python_int(value) else {
                return Err(PlanError::Usage(format!(
                    "argument --plan-generation: invalid int value: {}",
                    repr_str(value)
                )));
            };
            if READABLE_PLAN_SCHEMA_VERSIONS.iter().any(|version| i64::from(*version) == number) {
                return Ok(());
            }
            let versions: Vec<String> = READABLE_PLAN_SCHEMA_VERSIONS.iter().map(u32::to_string).collect();
            Err(PlanError::Usage(format!(
                "argument --plan-generation: invalid choice: {number} (choose from {})",
                versions.join(", ")
            )))
        }
        _ => Ok(()),
    }
}

/// Python's `int(text)` for the decimal spellings a version takes: optional
/// surrounding whitespace, an optional sign, and digits with single `_`
/// separators.
fn parse_python_int(text: &str) -> Option<i64> {
    let text = text.trim();
    let (negative, digits) = match text.as_bytes().first() {
        Some(b'-') => (true, &text[1..]),
        Some(b'+') => (false, &text[1..]),
        _ => (false, text),
    };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
        || !digits.bytes().all(|byte| byte.is_ascii_digit() || byte == b'_')
    {
        return None;
    }
    let value: i64 = digits.replace('_', "").parse().ok()?;
    Some(if negative { -value } else { value })
}

/// Whether an argument vector asks for help (`-h` or `--help` before any
/// `--`), which a caller answers before parsing.
pub fn wants_help(argv: &[String]) -> bool {
    argv.iter()
        .take_while(|argument| *argument != "--")
        .any(|argument| argument == "-h" || argument == "--help")
}
