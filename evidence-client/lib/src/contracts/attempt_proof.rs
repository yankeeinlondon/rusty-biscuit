//! Attempt proofs (`attempt_proof` version 1): what one attempt established
//! beyond its original observation — the checkout it ran in, how and where
//! it executed, and what it covered.
//!
//! A proof is stored only in a version-2 [`CellRecord`](super::CellRecord)'s
//! `attempt_proofs`, keyed by the original observation ID it supplements;
//! the observation itself is never rewritten. Its [`ProofBinding`] repeats
//! that observation's original context, cell, head, and tree, and never a
//! storage scope, so promotion moves a proof between scopes byte for byte.
//! Bytes a proof cites (an expected test listing, companion reports) are
//! [`SupplementalRef`]s; the record binds each one through exactly one
//! `attempt-proof-member` attachment of the same observation, so blob
//! retention, release pinning, and availability work as for any other
//! reference. Field rules are in `evidence-client/docs/contracts.md`.
//!
//! A proof is either Rust-bearing or toolchain-free. A Rust-bearing proof
//! records the compiler (`tools.rust`), the target (`platform.target`), and
//! the build settings (`build`). A toolchain-free proof records none of the
//! three: the attempt built and ran no Rust, as when a companion-only cell's
//! Bash suites are its whole work. Which one a cell needs is the plan's
//! decision, never the proof's: the verifier admits a toolchain-free proof
//! only for a companion-only cell (`qualification::execution`).

use crate::canonical::{Json, Object, Problem, child_pointer};
use crate::keys::CellKey;

use super::DocumentError;
use super::command::CommandRun;
use super::document::{
    array, count, git_object, header, nested, one_of, positive, problem, sha256,
    sorted_strings, string, string_array,
};
use super::original::{ENVIRONMENTS, FILTER_KINDS, GATES, OUTCOMES};
use super::test_filter::{FilterKind, TestFilter};

/// The `kind` of an attempt proof.
pub const ATTEMPT_PROOF_KIND: &str = "attempt_proof";

/// The original context of the observation a proof supplements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OriginalContext {
    /// A test observation's original collection ID.
    Collection(String),
    /// A command observation's original run.
    Run(CommandRun),
}

/// Whose attempt this is. Deliberately carries no storage scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofBinding {
    pub cell: CellKey,
    pub head: String,
    pub tree: String,
    pub original: OriginalContext,
}

/// How the checkout under test was kept apart from other writers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Isolation {
    PrivateSnapshot,
    DisposableCheckout,
    /// A checkout others can write; never isolation, whatever its checks say.
    Shared,
}

const ISOLATIONS: &[&str] = &["private-snapshot", "disposable-checkout", "shared"];

impl Isolation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PrivateSnapshot => "private-snapshot",
            Self::DisposableCheckout => "disposable-checkout",
            Self::Shared => "shared",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "private-snapshot" => Self::PrivateSnapshot,
            "disposable-checkout" => Self::DisposableCheckout,
            "shared" => Self::Shared,
            _ => return None,
        })
    }
}

/// The result of one checkout check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckOutcome {
    Pass,
    Fail,
    /// The runner could not perform the check.
    Unchecked,
}

const CHECK_OUTCOMES: &[&str] = &["pass", "fail", "unchecked"];

impl CheckOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Unchecked => "unchecked",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "pass" => Self::Pass,
            "fail" => Self::Fail,
            "unchecked" => Self::Unchecked,
            _ => return None,
        })
    }
}

/// One pass of checkout checks, taken before or after the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckoutChecks {
    pub head: CheckOutcome,
    pub tree: CheckOutcome,
    pub index: CheckOutcome,
    pub tracked: CheckOutcome,
    pub untracked: CheckOutcome,
    pub ignored: CheckOutcome,
}

const CHECKS: [&str; 6] = ["head", "tree", "index", "tracked", "untracked", "ignored"];

impl CheckoutChecks {
    fn outcomes(&self) -> [CheckOutcome; 6] {
        [
            self.head,
            self.tree,
            self.index,
            self.tracked,
            self.untracked,
            self.ignored,
        ]
    }

    pub fn all_pass(&self) -> bool {
        self.outcomes().iter().all(|outcome| *outcome == CheckOutcome::Pass)
    }
}

/// The checkout an attempt ran in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckoutProof {
    pub isolation: Isolation,
    pub before: CheckoutChecks,
    pub after: CheckoutChecks,
}

impl CheckoutProof {
    /// Whether the checkout facts permit this attempt to prove a pass: an
    /// isolated checkout whose every check passed before and after. A proof
    /// that fails this is still valid, retained metadata.
    pub fn admits_pass(&self) -> bool {
        self.isolation != Isolation::Shared && self.before.all_pass() && self.after.all_pass()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionMode {
    /// Built and run on the executing host.
    Native,
    /// Prebuilt test binaries run away from the builder's paths.
    Archive,
}

const MODES: &[&str] = &["native", "archive"];

impl ExecutionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Native => "native",
            Self::Archive => "archive",
        }
    }
}

/// The operating systems a platform can report; WSL2 is Linux with `wsl2`.
pub const OPERATING_SYSTEMS: &[&str] = &["linux", "macos", "windows"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Platform {
    /// One of [`OPERATING_SYSTEMS`].
    pub os: String,
    /// Only `linux` can be WSL2.
    pub wsl2: bool,
    pub architecture: String,
    /// The target triple of the binaries that ran; `None` exactly on a
    /// toolchain-free proof.
    pub target: Option<String>,
}

/// A tool other than the Rust toolchain and nextest.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ToolVersion {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    /// The compiler release; `None` exactly on a toolchain-free proof.
    pub rust: Option<String>,
    /// Required on a test proof; absent when the attempt ran no nextest.
    pub nextest: Option<String>,
    /// Sorted by name, unique, never `rust` or `nextest`.
    pub others: Vec<ToolVersion>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildSettings {
    pub profile: String,
    /// Sorted, unique; empty for default features.
    pub features: Vec<String>,
    /// Effective compiler flags in the order passed; may be empty.
    pub flags: Vec<String>,
    /// SHA-256 identity of the effective Cargo configuration.
    pub config_sha256: String,
    pub linker: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArchiveVerdict {
    Verified,
    Rejected,
}

const VERDICTS: &[&str] = &["verified", "rejected"];

impl ArchiveVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Rejected => "rejected",
        }
    }
}

/// The archive an archive-mode attempt consumed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveProof {
    pub verdict: ArchiveVerdict,
    pub build_key: String,
    pub archive_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionProof {
    pub mode: ExecutionMode,
    pub platform: Platform,
    pub tools: Tools,
    /// `None` exactly on a toolchain-free proof.
    pub build: Option<BuildSettings>,
    /// Present exactly in [`ExecutionMode::Archive`].
    pub archive: Option<ArchiveProof>,
}

impl ExecutionProof {
    /// Whether the proof records no compiler, target, or build: the attempt
    /// built and ran no Rust. [`AttemptProof::problems`] refuses a proof
    /// that records only some of the three.
    pub fn toolchain_free(&self) -> bool {
        self.tools.rust.is_none() && self.platform.target.is_none() && self.build.is_none()
    }
}

/// What the attempt was asked to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// A test attempt. `listing` names the coverage reference holding the
    /// expected test listing.
    Tests {
        filter: Option<TestFilter>,
        listing: String,
    },
    /// A command attempt: the exact, non-empty argv and the target kinds of
    /// the command observation's invocation (empty for a lint). A command
    /// never carries a test listing.
    Command {
        argv: Vec<String>,
        target_kinds: Vec<String>,
    },
}

/// A companion activity the attempt ran, and the references proving it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompanionActivity {
    pub name: String,
    /// `pass` or `fail`.
    pub outcome: String,
    /// Names of coverage references; sorted, unique, non-empty.
    pub references: Vec<String>,
}

/// Bytes a proof cites, bound by an `attempt-proof-member` attachment whose
/// `original_reference` is `name` and `original_digest` is `sha256`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupplementalRef {
    pub name: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageProof {
    pub selection: Selection,
    /// Sorted, unique; empty asserts no backend was exercised.
    pub backends: Vec<String>,
    /// Sorted by name, unique; empty asserts no companion ran.
    pub companions: Vec<CompanionActivity>,
    /// Sorted by name, unique.
    pub references: Vec<SupplementalRef>,
}

/// One attempt's supplemental proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptProof {
    pub binding: ProofBinding,
    pub checkout: CheckoutProof,
    pub execution: ExecutionProof,
    pub coverage: CoverageProof,
}

impl AttemptProof {
    /// Rules a proof holds on its own, wherever it is stored; the record
    /// adds those that need its observations.
    pub(crate) fn problems(&self, pointer: &str) -> Vec<Problem> {
        let at = |path: &[&str]| path.iter().fold(pointer.to_owned(), |at, name| child_pointer(&at, name));
        let mut problems = Vec::new();
        let mut push = |path: &[&str], detail: &str| problems.push(problem("invalid-field", &at(path), detail));
        let binding = &self.binding;
        if binding.cell.package.is_empty()
            || !ENVIRONMENTS.contains(&binding.cell.environment.as_str())
            || !GATES.contains(&binding.cell.gate.as_str())
        {
            push(&["binding", "cell"], "needs a package, a known environment, and a known gate");
        }
        if !super::original::is_git_sha(&binding.head) || !super::original::is_git_sha(&binding.tree) {
            push(&["binding"], "needs a full Git head and tree");
        }
        match &binding.original {
            OriginalContext::Collection(id) if !super::original::is_sha256(id) => {
                push(&["binding", "original", "collection_id"], "must be a SHA-256 digest");
            }
            OriginalContext::Run(run) if run.workflow.is_empty() || run.run_id.is_empty() || run.attempt == 0 => {
                push(&["binding", "original", "run"], "needs a workflow, a run ID, and an attempt of at least 1");
            }
            _ => {}
        }
        let execution = &self.execution;
        let platform = &execution.platform;
        if !OPERATING_SYSTEMS.contains(&platform.os.as_str()) {
            push(&["execution", "platform", "os"], "is not a known operating system");
        }
        if platform.wsl2 && platform.os != "linux" {
            push(&["execution", "platform", "wsl2"], "is true only on linux");
        }
        let identities = [
            (&["execution", "platform", "architecture"][..], Some(&platform.architecture)),
            (&["execution", "platform", "target"], platform.target.as_ref()),
            (&["execution", "tools", "rust"], execution.tools.rust.as_ref()),
            (&["execution", "build", "profile"], execution.build.as_ref().map(|build| &build.profile)),
            (&["execution", "build", "linker"], execution.build.as_ref().map(|build| &build.linker)),
        ];
        for (path, value) in identities {
            if value.is_some_and(String::is_empty) {
                push(path, "must be a non-empty string");
            }
        }
        let recorded = [platform.target.is_some(), execution.tools.rust.is_some(), execution.build.is_some()];
        if recorded.contains(&true) && recorded.contains(&false) {
            push(
                &["execution"],
                "records platform.target, tools.rust, and build together or not at all: a toolchain-free attempt has none of them",
            );
        } else if execution.toolchain_free() {
            if execution.mode != ExecutionMode::Native {
                push(&["execution", "mode"], "is native on a toolchain-free proof: an attempt that built nothing consumed no archive");
            }
            if execution.tools.nextest.is_some() {
                push(&["execution", "tools", "nextest"], "is absent on a toolchain-free proof: it ran no nextest");
            }
        }
        if execution.tools.nextest.as_deref() == Some("") {
            push(&["execution", "tools", "nextest"], "must be a non-empty string");
        }
        let others = &execution.tools.others;
        if others.windows(2).any(|pair| pair[0].name >= pair[1].name)
            || others.iter().any(|tool| {
                tool.name.is_empty() || tool.version.is_empty() || tool.name == "rust" || tool.name == "nextest"
            })
        {
            push(
                &["execution", "tools", "others"],
                "must be sorted by name without duplicates, name and version every tool, and leave rust and nextest to their own fields",
            );
        }
        if let Some(build) = &execution.build {
            if !strictly_sorted(&build.features) || build.flags.iter().any(String::is_empty) {
                push(&["execution", "build"], "needs sorted, unique features and non-empty flags");
            }
            if !super::original::is_sha256(&build.config_sha256) {
                push(&["execution", "build", "config_sha256"], "must be a SHA-256 digest");
            }
        }
        match (execution.mode, &execution.archive) {
            (ExecutionMode::Archive, None) => problems.push(problem(
                "missing-field",
                &at(&["execution", "archive"]),
                "is required in archive mode",
            )),
            (ExecutionMode::Native, Some(_)) => problems.push(problem(
                "invalid-field",
                &at(&["execution", "archive"]),
                "is forbidden in native mode: no archive was consumed",
            )),
            (_, Some(archive))
                if archive.build_key.is_empty() || !super::original::is_sha256(&archive.archive_sha256) =>
            {
                problems.push(problem(
                    "invalid-field",
                    &at(&["execution", "archive"]),
                    "needs a build key and a SHA-256 archive digest",
                ));
            }
            _ => {}
        }
        let coverage = &self.coverage;
        let names: Vec<&str> = coverage.references.iter().map(|reference| reference.name.as_str()).collect();
        let mut push = |path: &[&str], detail: &str| problems.push(problem("invalid-field", &at(path), detail));
        if names.windows(2).any(|pair| pair[0] >= pair[1])
            || coverage
                .references
                .iter()
                .any(|reference| reference.name.is_empty() || !super::original::is_sha256(&reference.sha256))
        {
            push(
                &["coverage", "references"],
                "must be sorted by name without duplicates, each with a name and a SHA-256 digest",
            );
        }
        match &coverage.selection {
            Selection::Tests { filter, listing } => {
                if filter.as_ref().is_some_and(|filter| filter.expression.is_empty()) {
                    push(&["coverage", "selection", "filter"], "must be a non-empty string");
                }
                if !names.contains(&listing.as_str()) {
                    push(&["coverage", "selection", "listing"], "must name one of the coverage references");
                }
            }
            Selection::Command { argv, target_kinds } => {
                if argv.is_empty() || argv.iter().any(String::is_empty) {
                    push(&["coverage", "selection", "argv"], "must be a non-empty list of non-empty arguments");
                }
                if !strictly_sorted(target_kinds) {
                    push(&["coverage", "selection", "target_kinds"], "must be sorted and free of duplicates");
                }
            }
        }
        if !strictly_sorted(&coverage.backends) {
            push(&["coverage", "backends"], "must be sorted and free of duplicates");
        }
        let companions = &coverage.companions;
        if companions.windows(2).any(|pair| pair[0].name >= pair[1].name)
            || companions.iter().any(|companion| {
                companion.name.is_empty()
                    || !OUTCOMES.contains(&companion.outcome.as_str())
                    || companion.references.is_empty()
                    || !strictly_sorted(&companion.references)
                    || companion.references.iter().any(|name| !names.contains(&name.as_str()))
            })
        {
            push(
                &["coverage", "companions"],
                "must be sorted by name without duplicates, each with an outcome and sorted references naming coverage references",
            );
        }
        problems
    }

    /// Reads a proof nested at `pointer`, `kind` and `schema_version` first.
    pub(crate) fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        let mut fields = header(value, ATTEMPT_PROOF_KIND, pointer).map_err(|error| match error {
            DocumentError::Incompatible { found, supported, .. } => vec![problem(
                "incompatible-version",
                &child_pointer(pointer, "schema_version"),
                format_args!("is {found}; this client reads {ATTEMPT_PROOF_KIND} version {supported}"),
            )],
            DocumentError::Invalid(problems) => problems,
        })?;
        let binding = fields.required("binding", read_binding);
        let checkout = fields.required("checkout", read_checkout);
        let execution = fields.required("execution", read_execution);
        let coverage = fields.required("coverage", read_coverage);
        fields.finish_nested()?;
        let proof = Self {
            binding: binding.ok_or_else(Vec::new)?,
            checkout: checkout.ok_or_else(Vec::new)?,
            execution: execution.ok_or_else(Vec::new)?,
            coverage: coverage.ok_or_else(Vec::new)?,
        };
        let problems = proof.problems(pointer);
        if problems.is_empty() { Ok(proof) } else { Err(problems) }
    }

    pub(crate) fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("kind", ATTEMPT_PROOF_KIND)
            .insert("schema_version", Json::uint(1))
            .insert("binding", binding_json(&self.binding))
            .insert("checkout", checkout_json(&self.checkout))
            .insert("execution", execution_json(&self.execution))
            .insert("coverage", coverage_json(&self.coverage));
        Json::Object(object)
    }
}

fn strictly_sorted(items: &[String]) -> bool {
    items.windows(2).all(|pair| pair[0] < pair[1])
}

fn boolean(value: &Json, pointer: &str) -> Result<bool, Vec<Problem>> {
    value
        .as_bool()
        .ok_or_else(|| vec![problem("invalid-field", pointer, "must be true or false")])
}

/// A list of non-empty strings whose order is meaningful.
fn strings(value: &Json, pointer: &str) -> Result<Vec<String>, Vec<Problem>> {
    array(value, pointer, string)
}

fn read_cell(value: &Json, pointer: &str) -> Result<CellKey, Vec<Problem>> {
    nested(value, pointer, "cell", |fields| {
        let package = fields.required("package", string);
        let environment = fields.required("environment", one_of(ENVIRONMENTS));
        let gate = fields.required("gate", one_of(GATES));
        Some(CellKey {
            package: package?,
            environment: environment?,
            gate: gate?,
        })
    })
}

fn read_run(value: &Json, pointer: &str) -> Result<CommandRun, Vec<Problem>> {
    nested(value, pointer, "run", |fields| {
        let workflow = fields.required("workflow", string);
        let run_id = fields.required("run_id", string);
        let attempt = fields.required("attempt", positive);
        Some(CommandRun {
            workflow: workflow?,
            run_id: run_id?,
            attempt: attempt?,
        })
    })
}

fn read_binding(value: &Json, pointer: &str) -> Result<ProofBinding, Vec<Problem>> {
    nested(value, pointer, "binding", |fields| {
        let cell = fields.required("cell", read_cell);
        let head = fields.required("head", git_object);
        let tree = fields.required("tree", git_object);
        let original = fields.required("original", |value, pointer| {
            nested(value, pointer, "original context", |fields| {
                let collection = fields.optional("collection_id", sha256);
                let run = fields.optional("run", read_run);
                match (collection?, run?) {
                    (Some(id), None) => Some(OriginalContext::Collection(id)),
                    (None, Some(run)) => Some(OriginalContext::Run(run)),
                    _ => {
                        fields.problem(
                            "collection_id",
                            "invalid-field",
                            "or `run`, exactly one, names the original context",
                        );
                        None
                    }
                }
            })
        });
        Some(ProofBinding {
            cell: cell?,
            head: head?,
            tree: tree?,
            original: original?,
        })
    })
}

fn read_checks(value: &Json, pointer: &str) -> Result<CheckoutChecks, Vec<Problem>> {
    nested(value, pointer, "checkout checks", |fields| {
        let mut outcomes = [CheckOutcome::Unchecked; 6];
        let mut complete = true;
        for (slot, name) in outcomes.iter_mut().zip(CHECKS) {
            match fields.required(name, one_of(CHECK_OUTCOMES)) {
                Some(text) => *slot = CheckOutcome::parse(&text)?,
                None => complete = false,
            }
        }
        if !complete {
            return None;
        }
        let [head, tree, index, tracked, untracked, ignored] = outcomes;
        Some(CheckoutChecks {
            head,
            tree,
            index,
            tracked,
            untracked,
            ignored,
        })
    })
}

fn read_checkout(value: &Json, pointer: &str) -> Result<CheckoutProof, Vec<Problem>> {
    nested(value, pointer, "checkout", |fields| {
        let isolation = fields.required("isolation", one_of(ISOLATIONS));
        let before = fields.required("before", read_checks);
        let after = fields.required("after", read_checks);
        Some(CheckoutProof {
            isolation: Isolation::parse(&isolation?)?,
            before: before?,
            after: after?,
        })
    })
}

fn read_execution(value: &Json, pointer: &str) -> Result<ExecutionProof, Vec<Problem>> {
    nested(value, pointer, "execution", |fields| {
        let mode = fields.required("mode", one_of(MODES));
        let platform = fields.required("platform", |value, pointer| {
            nested(value, pointer, "platform", |fields| {
                let os = fields.required("os", one_of(OPERATING_SYSTEMS));
                let wsl2 = fields.required("wsl2", boolean);
                let architecture = fields.required("architecture", string);
                let target = fields.optional("target", string);
                Some(Platform {
                    os: os?,
                    wsl2: wsl2?,
                    architecture: architecture?,
                    target: target?,
                })
            })
        });
        let tools = fields.required("tools", |value, pointer| {
            nested(value, pointer, "tools", |fields| {
                let rust = fields.optional("rust", string);
                let nextest = fields.optional("nextest", string);
                let others = fields.required("others", |value, pointer| {
                    array(value, pointer, |value, pointer| {
                        nested(value, pointer, "tool", |fields| {
                            let name = fields.required("name", string);
                            let version = fields.required("version", string);
                            Some(ToolVersion {
                                name: name?,
                                version: version?,
                            })
                        })
                    })
                });
                Some(Tools {
                    rust: rust?,
                    nextest: nextest?,
                    others: others?,
                })
            })
        });
        let build = fields.optional("build", |value, pointer| {
            nested(value, pointer, "build", |fields| {
                let profile = fields.required("profile", string);
                let features = fields.required("features", sorted_strings);
                let flags = fields.required("flags", strings);
                let config_sha256 = fields.required("config_sha256", sha256);
                let linker = fields.required("linker", string);
                Some(BuildSettings {
                    profile: profile?,
                    features: features?,
                    flags: flags?,
                    config_sha256: config_sha256?,
                    linker: linker?,
                })
            })
        });
        let archive = fields.optional("archive", |value, pointer| {
            nested(value, pointer, "archive", |fields| {
                let verdict = fields.required("verdict", one_of(VERDICTS));
                let build_key = fields.required("build_key", string);
                let archive_sha256 = fields.required("archive_sha256", sha256);
                Some(ArchiveProof {
                    verdict: if verdict? == "verified" { ArchiveVerdict::Verified } else { ArchiveVerdict::Rejected },
                    build_key: build_key?,
                    archive_sha256: archive_sha256?,
                })
            })
        });
        Some(ExecutionProof {
            mode: if mode? == "archive" { ExecutionMode::Archive } else { ExecutionMode::Native },
            platform: platform?,
            tools: tools?,
            build: build?,
            archive: archive?,
        })
    })
}

fn read_selection(value: &Json, pointer: &str) -> Result<Selection, Vec<Problem>> {
    nested(value, pointer, "selection", |fields| {
        let kind = fields.required("kind", one_of(&["tests", "command"]))?;
        if kind == "tests" {
            let filter = fields.optional("filter", string);
            let kind = fields.optional("filter_kind", one_of(FILTER_KINDS));
            let listing = fields.required("listing", string);
            let filter = match (filter?, kind?) {
                // A proof written before the kind existed ran a test-input cell.
                (Some(filter), kind) => {
                    let kind = kind.and_then(|kind| FilterKind::parse(&kind)).unwrap_or(FilterKind::TestInput);
                    Some(TestFilter::new(kind, filter))
                }
                (None, None) => None,
                (None, Some(_)) => {
                    fields.problem("filter_kind", "invalid-field", "is present only beside a filter");
                    return None;
                }
            };
            return Some(Selection::Tests {
                filter,
                listing: listing?,
            });
        }
        for name in ["listing", "filter", "filter_kind"] {
            // Read only to locate the refusal: a command has no test listing.
            if fields.optional(name, |_, _| Ok(()))?.is_some() {
                fields.problem(name, "invalid-field", "is not part of a command selection: a command carries no test listing");
            }
        }
        let argv = fields.required("argv", strings);
        let target_kinds = fields.required("target_kinds", sorted_strings);
        Some(Selection::Command {
            argv: argv?,
            target_kinds: target_kinds?,
        })
    })
}

fn read_coverage(value: &Json, pointer: &str) -> Result<CoverageProof, Vec<Problem>> {
    nested(value, pointer, "coverage", |fields| {
        let selection = fields.required("selection", read_selection);
        let backends = fields.required("backends", sorted_strings);
        let companions = fields.required("companions", |value, pointer| {
            array(value, pointer, |value, pointer| {
                nested(value, pointer, "companion", |fields| {
                    let name = fields.required("name", string);
                    let outcome = fields.required("outcome", one_of(OUTCOMES));
                    let references = fields.required("references", sorted_strings);
                    Some(CompanionActivity {
                        name: name?,
                        outcome: outcome?,
                        references: references?,
                    })
                })
            })
        });
        let references = fields.required("references", |value, pointer| {
            array(value, pointer, |value, pointer| {
                nested(value, pointer, "reference", |fields| {
                    let name = fields.required("name", string);
                    let sha256 = fields.required("sha256", sha256);
                    let bytes = fields.required("bytes", count);
                    Some(SupplementalRef {
                        name: name?,
                        sha256: sha256?,
                        bytes: bytes?,
                    })
                })
            })
        });
        Some(CoverageProof {
            selection: selection?,
            backends: backends?,
            companions: companions?,
            references: references?,
        })
    })
}

fn cell_json(cell: &CellKey) -> Json {
    let mut object = Object::new();
    object
        .insert("package", Json::string(&cell.package))
        .insert("environment", Json::string(&cell.environment))
        .insert("gate", Json::string(&cell.gate));
    Json::Object(object)
}

fn binding_json(binding: &ProofBinding) -> Json {
    let mut original = Object::new();
    match &binding.original {
        OriginalContext::Collection(id) => {
            original.insert("collection_id", Json::string(id));
        }
        OriginalContext::Run(run) => {
            let mut object = Object::new();
            object
                .insert("workflow", Json::string(&run.workflow))
                .insert("run_id", Json::string(&run.run_id))
                .insert("attempt", Json::uint(run.attempt));
            original.insert("run", object);
        }
    }
    let mut object = Object::new();
    object
        .insert("cell", cell_json(&binding.cell))
        .insert("head", Json::string(&binding.head))
        .insert("tree", Json::string(&binding.tree))
        .insert("original", original);
    Json::Object(object)
}

fn checks_json(checks: &CheckoutChecks) -> Json {
    let mut object = Object::new();
    for (name, outcome) in CHECKS.iter().zip(checks.outcomes()) {
        object.insert(name, outcome.as_str());
    }
    Json::Object(object)
}

fn checkout_json(checkout: &CheckoutProof) -> Json {
    let mut object = Object::new();
    object
        .insert("isolation", checkout.isolation.as_str())
        .insert("before", checks_json(&checkout.before))
        .insert("after", checks_json(&checkout.after));
    Json::Object(object)
}

fn execution_json(execution: &ExecutionProof) -> Json {
    let platform = &execution.platform;
    let mut platform_object = Object::new();
    platform_object
        .insert("os", Json::string(&platform.os))
        .insert("wsl2", Json::Bool(platform.wsl2))
        .insert("architecture", Json::string(&platform.architecture));
    if let Some(target) = &platform.target {
        platform_object.insert("target", Json::string(target));
    }
    let tools = &execution.tools;
    let mut tools_object = Object::new();
    if let Some(rust) = &tools.rust {
        tools_object.insert("rust", Json::string(rust));
    }
    if let Some(nextest) = &tools.nextest {
        tools_object.insert("nextest", Json::string(nextest));
    }
    tools_object.insert(
        "others",
        Json::Array(
            tools
                .others
                .iter()
                .map(|tool| {
                    let mut object = Object::new();
                    object
                        .insert("name", Json::string(&tool.name))
                        .insert("version", Json::string(&tool.version));
                    Json::Object(object)
                })
                .collect(),
        ),
    );
    let mut object = Object::new();
    object
        .insert("mode", execution.mode.as_str())
        .insert("platform", platform_object)
        .insert("tools", tools_object);
    if let Some(build) = &execution.build {
        let mut build_object = Object::new();
        build_object
            .insert("profile", Json::string(&build.profile))
            .insert("features", string_array(&build.features))
            .insert("flags", string_array(&build.flags))
            .insert("config_sha256", Json::string(&build.config_sha256))
            .insert("linker", Json::string(&build.linker));
        object.insert("build", build_object);
    }
    if let Some(archive) = &execution.archive {
        let mut archive_object = Object::new();
        archive_object
            .insert("verdict", archive.verdict.as_str())
            .insert("build_key", Json::string(&archive.build_key))
            .insert("archive_sha256", Json::string(&archive.archive_sha256));
        object.insert("archive", archive_object);
    }
    Json::Object(object)
}

fn coverage_json(coverage: &CoverageProof) -> Json {
    let mut selection = Object::new();
    match &coverage.selection {
        Selection::Tests { filter, listing } => {
            selection.insert("kind", "tests").insert("listing", Json::string(listing));
            if let Some(filter) = filter {
                selection.insert("filter", Json::string(&filter.expression));
                if let Some(kind) = filter.written_kind() {
                    selection.insert("filter_kind", kind);
                }
            }
        }
        Selection::Command { argv, target_kinds } => {
            selection
                .insert("kind", "command")
                .insert("argv", string_array(argv))
                .insert("target_kinds", string_array(target_kinds));
        }
    }
    let companions = coverage
        .companions
        .iter()
        .map(|companion| {
            let mut object = Object::new();
            object
                .insert("name", Json::string(&companion.name))
                .insert("outcome", Json::string(&companion.outcome))
                .insert("references", string_array(&companion.references));
            Json::Object(object)
        })
        .collect();
    let references = coverage
        .references
        .iter()
        .map(|reference| {
            let mut object = Object::new();
            object
                .insert("name", Json::string(&reference.name))
                .insert("sha256", Json::string(&reference.sha256))
                .insert("bytes", Json::uint(reference.bytes));
            Json::Object(object)
        })
        .collect();
    let mut object = Object::new();
    object
        .insert("selection", selection)
        .insert("backends", string_array(&coverage.backends))
        .insert("companions", Json::Array(companions))
        .insert("references", Json::Array(references));
    Json::Object(object)
}
