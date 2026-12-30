//! The passive check and preview behind `--dry-run` for `compose`,
//! `inline-compose`, and `sequence`.
//!
//! A dry run reports every problem it can observe without mutating anything
//! (see `claudine/docs/cli/sequence.md#dry-run`): it reads documents and the
//! read-only `PATH` snapshot, prepares each prompt through the canonical
//! preparer in its passive mode (no command runs, nothing is cached, nothing
//! asks; what needs one of those is left as written and reported as not
//! checked), and records each failure as a finding in one [`FindingSink`]
//! instead of stopping. Nothing here reaches the
//! standard error report: the human report goes to stderr, previews to stdout,
//! and `--json` replaces both with one envelope on stdout.
//!
//! It is dispatched from `main.rs` before Darkmatter's configuration load, the
//! wrapper, and `ensure_config_exists`, so it creates, migrates, and refreshes
//! nothing.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use biscuit_file::yaml::YamlPathSegment;
use biscuit_file::{FileReference, FileResolutionContext, to_forward_slash_string};
use claudine::composition::{self, CompositionError, ExecutableField, ResolvedCompositionSource};
use claudine::composition::sequence::preflight::TaskIdentity;
use claudine::invocation_context::InvocationContext;
use claudine::provider::{Provider, provider_info};
use darkmatter::findings::reference::{DocumentCheck, DocumentConstruct, ListingMemo, check_document};
use darkmatter::findings::{
    Diagnostic, DiagnosticSource, EMPTY_BODY_CODE, FindingId, FindingReport, FindingSink, HumanLayout,
    NOT_CHECKED_CODE, Severity, Subject, SubjectId, Trail,
};
use darkmatter::markdown::compose::ContextRequirements;
use darkmatter::markdown::compose::passive::{DeferralReason, PassiveSession};
use serde_json::{Map, Value};

use super::compose::SharedComposeArgs;
use crate::args::Commands;

mod choice;
mod initialized;
mod inputs;
mod keys;
mod launch;
mod outcome;
mod positions;
mod preview;
mod selection;
mod tasks;

use outcome::{Outcome, shown};

/// A step-level `agent:` or `model:` that a task reads as data, not as its
/// provider or model.
pub(crate) const SELECTION_KEY_AS_DATA: &str = "composition.selection_key_as_data";
/// A task with no executable over a document with no body.
pub(crate) const NO_EXECUTABLE: &str = "composition.no_executable";
/// A task naming more than one executable.
pub(crate) const MULTIPLE_EXECUTABLES: &str = "composition.multiple_executables";
/// No provider is chosen by any link of the selection chain.
pub(crate) const PROVIDER_UNRESOLVED: &str = "composition.provider_unresolved";
/// A provider name no provider answers to.
pub(crate) const PROVIDER_UNKNOWN: &str = "composition.provider_unknown";
/// A chosen provider whose binary is not on `PATH`.
pub(crate) const PROVIDER_NOT_INSTALLED: &str = "composition.provider_not_installed";
/// The command-line positionals do not parse.
pub(crate) const INVALID_ARGUMENTS: &str = "composition.invalid_arguments";
/// A file reference that names no file but matches files a real run on
/// this terminal would ask the caller to choose from.
pub(crate) const FILE_CHOICE_PENDING: &str = "composition.file_choice_pending";
/// An error no projector classifies is a defect in Claudine.
pub(crate) use claudine::composition::report_diagnostics::{BUG_HINT, INTERNAL_BUG};
#[cfg(test)]
pub(crate) use claudine::composition::report_diagnostics::OPTIONAL_DROPPED;

fn classified(mut finding: Diagnostic, code: &str, mut detail: Value) -> Diagnostic {
    detail.as_object_mut().expect("typed check detail").entry("reason").or_insert_with(|| finding.message.clone().into());
    darkmatter::user_events::document::attach(&mut finding, code, detail, false);
    finding
}

/// Which report the passive check writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Format {
    /// The human report on stderr and the previews on stdout.
    Human,
    /// One JSON envelope on stdout and nothing else.
    Json,
}

/// The usage error for `--dry-run-shell` under the passive check, which runs
/// no command.
pub(crate) const DRY_RUN_SHELL_REMOVED: &str = "error: `--dry-run-shell` was removed. Dry runs skip commands.\n  hint: use `--dry-run` to check and preview, or run the command without it";

/// Whether `command` is a document command spelling the removed
/// `--dry-run-shell`, with or without `--dry-run`.
pub(crate) fn asks_for_dry_run_shell(command: &Commands) -> bool {
    match command {
        Commands::Compose(args) => args.shared.dry_run_shell,
        Commands::InlineCompose(args) => args.shared.dry_run_shell,
        Commands::Sequence(args) => args.shared.dry_run_shell,
        _ => false,
    }
}

/// Which document command is being rehearsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Compose,
    InlineCompose,
    Sequence,
}

/// The dry-run invocation `command` asks for, if it is one.
pub(crate) fn dry_run_request(command: &Commands) -> Option<(Mode, &SharedComposeArgs, &[String])> {
    let (mode, shared, args) = match command {
        Commands::Compose(args) => (Mode::Compose, &args.shared, args.args.as_slice()),
        Commands::InlineCompose(args) => (Mode::InlineCompose, &args.shared, args.args.as_slice()),
        Commands::Sequence(args) => (Mode::Sequence, &args.shared, args.args.as_slice()),
        _ => return None,
    };
    shared.dry_run.then_some((mode, shared, args))
}

/// Runs the dry run and writes its output; returns the exit status: `2` when
/// any finding is an error, `1` for warnings alone, and `0` otherwise.
pub(crate) fn run(mode: Mode, shared: &SharedComposeArgs, args: &[String]) -> i32 {
    let format = if shared.json { Format::Json } else { Format::Human };
    let stderr_is_tty = std::io::stderr().is_terminal();
    let mut check = Check::new(mode, shared.clone(), stderr_is_tty);
    #[cfg(feature = "test-fixtures")]
    check.observe_scripted_terminal();
    // Every local source the check reads on this thread (the root, a
    // prompt, an inclusion, a `$schema` file, a referenced sequence file)
    // comes from the invocation's one observation of local files, which
    // each pass's session shares.
    let _shared_reads = simplified_schema::resolve::buffers::enter_shared_reads(
        check.observations.observations().local_reads().clone(),
    );
    check.run(args);
    check.report_trigger_findings();
    emit(check, format, stderr_is_tty)
}

/// The dry run of a request that could not be captured (the launch
/// directory cannot be read): `error` is its one finding.
pub(crate) fn run_unprepared(mode: Mode, shared: &SharedComposeArgs, error: &(dyn std::error::Error + 'static)) -> i32 {
    let format = if shared.json { Format::Json } else { Format::Human };
    let stderr_is_tty = std::io::stderr().is_terminal();
    let mut check = Check::new(mode, shared.clone(), stderr_is_tty);
    let subject = check.root_subject();
    check.sink.push(
        subject,
        classified(Diagnostic::actionable(
            "io.read_failed",
            Severity::Error,
            error.to_string(),
            "run the command from a directory that exists and can be read",
        ), "system/file/not-readable", serde_json::json!({"reason":"launch_directory_unreadable", "operation":"capture launch directory"})),
    );
    emit(check, format, stderr_is_tty)
}

/// Writes `check`'s report (and, for a person, its previews) and returns
/// the dry run's exit code.
fn emit(check: Check, format: Format, stderr_is_tty: bool) -> i32 {
    let launch_dir = check.launch_dir.clone();
    let outcome = check.finish();

    if format == Format::Json {
        let envelope = outcome.envelope();
        let mut stdout = std::io::stdout().lock();
        let _ = writeln!(stdout, "{}", serde_json::to_string_pretty(&envelope).unwrap_or_default());
    } else {
        let human = outcome.human(stderr_is_tty, launch_dir.as_deref());
        let _ = std::io::stderr().lock().write_all(human.as_bytes());
        let mut stdout = std::io::stdout().lock();
        for preview in &outcome.previews {
            let _ = stdout.write_all(preview.as_bytes());
            if !preview.ends_with('\n') {
                let _ = stdout.write_all(b"\n");
            }
        }
    }
    let counts = outcome.report.counts();
    if counts.errors > 0 {
        crate::args::EXIT_USAGE
    } else {
        i32::from(counts.warnings > 0)
    }
}

/// A prompt task the check composes: its document and the values it is
/// composed with.
struct PromptTask<'a> {
    subject: SubjectId,
    trail: Trail,
    prompt: &'a ResolvedCompositionSource,
    /// The routing decision stays fixed while passive preparation projects
    /// which contributions are known at the read.
    mode: composition::CompositionMode,
    /// The `with:` values known before the run, evaluated as the task's turn
    /// will see them.
    with_evaluated: Map<String, Value>,
    /// The mapping supplying `with:`, which may come from a row or template.
    with_source: Option<(&'a Path, Vec<YamlPathSegment>)>,
    /// The `with:` keys known only at the task's turn.
    with_late: Vec<String>,
    /// Defined values and fallbacks admitted by the sequence walk.
    caller_inputs: Option<&'a composition::sequence::preflight::PromptCallInputs>,
    /// The task's step-level `agent:` as written, which it reads as data.
    step_agent: Option<&'a Value>,
    /// The file owning the prompt task when this occurrence uses `task:`.
    referenced_prompt: Option<&'a Path>,
    /// Where its provider hints come from.
    selection: selection::TaskHints,
    /// The label provider errors name the task by.
    label: String,
    /// The document that wrote the task.
    task_path: PathBuf,
    /// The `seq` binding a sequence step's document reads at its turn.
    seq: Option<Value>,
    /// Top-level values the document reads that have no value in this dry
    /// run (an input its sequence is missing, a value only the run writes),
    /// with why; the preview keeps what reads them as written.
    absent: Vec<(String, DeferralReason)>,
    /// Values the run writes before the task composes (a key a lifecycle
    /// `set` writes, a launch-time `seq` member such as `seq.outputs`):
    /// whatever they hold now, a read of one is known only at launch, and a
    /// schema problem with one is not judged.
    written: Vec<String>,
    /// Keys the prompt's own `initialize` rewrites in its file
    /// ([`initialized::own_rewrites`]). Its schema inputs, composition, and
    /// completion read the reread after that event, so each is known only at
    /// launch there; its launch controls keep what the task loaded, so they
    /// do not read these.
    own_rewritten: Vec<String>,
    /// Whether the task runs inside a looping container, whose `loop`
    /// values only its pass knows.
    in_loop: bool,
    /// Whether the task runs inside a group, whose `group` values are bound
    /// only at the group's start (so `group` is also in [`Self::written`]).
    in_group: bool,
    /// Whether the real route judges the prompt's schema as a direct
    /// composition does, dropping an invalid optional value with a warning
    /// (`compose`, `inline-compose`, a root step composing the root), rather
    /// than refusing it at a prompt task's pre-launch barrier.
    drops_invalid_optionals: bool,
    /// The pass that composes this prompt in a real run before any task
    /// starts, against the state the run has then.
    earlier: EarlierCheck<'a>,
    /// The invocation's observations with the files tasks that run before
    /// this one write declared too ([`CheckedTask::turn_writes`]), which
    /// the checks made at the task's turn read ([`Check::turn_session`]);
    /// `None` when no earlier task writes a file.
    turn_writes: Option<PassiveSession>,
    /// Whether a body that composes to nothing is accepted: Phase 1c's
    /// probe of the invocation document for a step that names another
    /// executable.
    allow_empty_body: bool,
    /// The live stage whose launch identity the task's later passes
    /// compose under.
    launch: LaunchStage,
    /// A `prompt:` task's `operation`, which its document reads as
    /// `env.OPERATION` when it runs its own `loop:`.
    operation: TaskOperation,
    /// Where the occurrence's completion analysis reads its facts.
    completion: CompletionRead<'a>,
}

/// Where a prompt occurrence's completion analysis
/// ([`Check::completion_rows`]) reads the facts of its invocation besides
/// the schema its preview prepared.
#[derive(Clone, Copy)]
enum CompletionRead<'a> {
    /// No provider completion is judged here (a probe of the invocation
    /// document, or a prompt the walk could not analyze).
    None,
    /// `compose` or `inline-compose`: the preview's own values and
    /// lifecycle.
    Direct,
    /// A sequence occurrence the walk analyzed in run order.
    Checked(&'a composition::CheckedCompletion),
    /// A nested body step: the preview's values with the document's events
    /// masked, which its container runs around the step.
    MaskedBody,
}

/// A `prompt:` task's effective `operation`.
#[derive(Clone)]
enum TaskOperation {
    /// None: the stage installs no `OPERATION`.
    None,
    /// The task's own.
    Known(String),
    /// A group leg's default, from its group: not read by the check.
    FromGroup,
}

/// The live stage a prompt task's passes rehearse, which decides the launch
/// environment (`AGENT`, `MODEL`, `YOLO`, and through them `ctx.agent` and
/// `ctx.model`) those passes compose under. Only a stage with a selected
/// target installs one; a pass made before any target is selected (a
/// sequence's pre-flight reference walk, a `prompt:` document's approval
/// discovery) composes with the environment as it is.
#[derive(Clone)]
enum LaunchStage {
    /// `compose` or `inline-compose` (`compose/prep.rs`): the chosen
    /// target.
    Direct,
    /// A root step composing the invocation document, at its turn and at
    /// Phase 1c's probe of its position (`wrap/sequence::root_step_env`):
    /// its own target.
    RootStep,
    /// A `prompt:` task, or a nested body step, at its turn
    /// (`wrap/sequence::task_env`): its own target.
    Task,
    /// Phase 1c's probe at a root step naming another executable: that
    /// step's planned target.
    ///
    /// Every stage also binds `YOLO` to the bypass the launch requests: the
    /// `--yolo` flag or the document's effective `yolo:` under its caller's
    /// layers (`preview.rs::launch_env`).
    Probe(LaunchIdentity),
}

/// What a task's selection decided, as its launch environment reads it.
#[derive(Clone)]
enum LaunchIdentity {
    /// No provider site: the stage installs no `AGENT` or `MODEL`.
    None,
    /// The target the stage launches.
    Known(claudine::composition::ResolvedExecutionTarget),
    /// Chosen only when the task launches (decided at launch, a picker or
    /// review, a selection that fails): what reads it is not checked.
    AtLaunch,
}

/// Phase 1c's probe of the invocation document, which a real run makes at
/// every root step's position, in order, before any task starts, and stops
/// at the first position it refuses. A root step composing the root's own
/// body makes that probe in its preview ([`EarlierCheck::Probe`]), under
/// the step's subject; the probe at a step naming another executable is
/// made by [`Check::probe_root`], under the root's. The check probes every
/// position, past one that refuses, since each position's failure is its
/// own. A cause that fails every position alike (a missing `::file`, a
/// constant division by zero) is one row: what a body step's preview
/// reported is not reported again by the probe, nor (an error or warning)
/// by a later body step's preview, and the probe's own row is held once,
/// naming the first position that met it.
#[derive(Default)]
struct RootPositions {
    /// The subject of the root body step whose preview is running.
    recording: Option<SubjectId>,
    /// The rows the root body steps' previews reported.
    reported: Vec<FindingId>,
    /// The root's subject while the probe at another step's position runs.
    probing: Option<SubjectId>,
    /// The step whose position the probe is at, which its error and
    /// warning rows name, when the plan has more than one position.
    position: Option<darkmatter::findings::DiagnosticRelated>,
}

impl RootPositions {
    fn note(&mut self, subject: SubjectId, id: FindingId) {
        if self.recording == Some(subject) && !self.reported.contains(&id) {
            self.reported.push(id);
        }
    }
}

/// A retired global read established at an authored property or body span.
struct RetiredReadRow {
    subject: SubjectId,
    site: claudine::composition::SequenceSite,
    removed: String,
    id: FindingId,
}

impl RetiredReadRow {
    fn matches(&self, site: &claudine::composition::SequenceSite, removed: &str) -> bool {
        self.removed == removed
            && self.site.file.as_deref().zip(site.file.as_deref()).is_some_and(|(first, second)| {
                biscuit_file::PathIdentity::new(first) == biscuit_file::PathIdentity::new(second)
            })
            && match (&self.site.property, &site.property) {
                (Some(first), Some(second)) => first == second,
                (None, None) => self.site.position.is_some() && self.site.position == site.position,
                _ => false,
            }
    }
}

/// A real sequence's pass over a task's prompt before any task starts. A
/// run reaching the task only after it, its preview's state is a later one:
/// a value the run writes first (`seq.outputs`, a key a lifecycle `set`
/// writes) is known only at launch there, but holds its value before the
/// run here, so what this pass refuses with it stops the run first.
enum EarlierCheck<'a> {
    /// No such pass: a task whose prompt first composes at its turn.
    None,
    /// `compose` or `inline-compose`: the approval discovery of the
    /// document ([`composition::discover_document_shell`]) before it
    /// composes, with the caller's values.
    Approval,
    /// A `prompt:` task: the approval discovery of its document
    /// ([`composition::prompt_discovery_failure`]), with no `seq`, `loop`,
    /// or `group` bound.
    Discovery(&'a claudine::composition::PromptReference),
    /// A root step composing the root: Phase 1c's probe, with the step's
    /// position, no outputs yet, and the root `initialize` writes, which
    /// a dry run does not make, so each key of `written` is known only at
    /// launch; and, before it, the root's approval discovery, as for
    /// [`EarlierCheck::Approval`].
    Probe { written: Vec<String> },
}

impl PromptTask<'_> {
    /// A nested body is first walked at its task's turn. The invocation
    /// and explicitly referenced prompts also have preflight readers.
    fn references_at_turn(&self) -> bool {
        matches!(self.launch, LaunchStage::Task) && matches!(self.earlier, EarlierCheck::None)
    }
}

/// What a [`Check`] is run for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// `--dry-run`: every check, and the previews.
    DryRun,
    /// A real sequence stopped at preflight: every check, no preview kept.
    Failure,
    /// A real sequence passed preflight: only the checks no prompt or
    /// review answers (the authored keys and the walk), so no finding
    /// depends on an answer the run has already collected.
    Advisory,
}

struct Check {
    mode: Mode,
    purpose: Purpose,
    /// The command's options, with the caller tail owned once the root is
    /// read.
    shared: SharedComposeArgs,
    stderr_is_tty: bool,
    /// Whether stdin is a terminal, which the real run's input collection
    /// also needs.
    stdin_is_tty: bool,
    launch_dir: Option<PathBuf>,
    sink: FindingSink,
    memo: ListingMemo,
    root_subject: Option<SubjectId>,
    root: Option<ResolvedCompositionSource>,
    root_yaml: Option<std::sync::Arc<biscuit_file::serde_yaml_ng::Value>>,
    /// The invocation's own prompt declaration refused before composition.
    prompt_declaration: Option<FindingId>,
    /// The mode a sequence invocation reaches after optional cleanup.
    sequence_prompt_mode: composition::CompositionMode,
    locations: positions::Locations,
    setters: Map<String, Value>,
    /// The keys of `setters` a real run's lifecycle `set` wrote
    /// ([`RunState::assigned`]); empty in a dry run.
    assigned_at_run: Vec<String>,
    /// The setters as the command captured them, before a runtime write
    /// replaced one ([`RunState::caller`]); in a dry run, `setters`.
    caller_setters: Map<String, Value>,
    invocation: Option<InvocationContext>,
    /// The user configuration, read passively; `None` when it is invalid
    /// (the finding is recorded) or not yet read.
    config: Option<claudine::config::claudine_config::ClaudineConfig>,
    selection_env: Option<selection::SelectionEnv>,
    previews: Vec<String>,
    tasks: usize,
    /// Each walked task's subject, by its identity.
    task_subjects: std::collections::HashMap<String, SubjectId>,
    /// What each prompt task's selection decided, by its subject.
    identities: std::collections::HashMap<SubjectId, LaunchIdentity>,
    /// The target each prompt task's selection chose, by its subject, kept
    /// for the launch checks made after its preview ([`Check::check_launch`]).
    selected: std::collections::HashMap<SubjectId, claudine::composition::ResolvedExecutionTarget>,
    /// Each previewed prompt task's launch values, by its subject, read
    /// from its preview's preparation ([`Check::launch_values`]).
    prepared_launch: std::collections::HashMap<SubjectId, launch::LaunchValues>,
    /// Whether the root's own failed verdict waits for Phase 1c, since only
    /// a launch identity decides it ([`Check::root_verdict_awaits_launch`]).
    root_verdict_deferred: bool,
    /// Each `sequence:` task's sequence document and frontmatter, by its
    /// identity.
    sequence_documents: std::collections::HashMap<String, (PathBuf, Map<String, Value>)>,
    /// The `(file, property)` of each prompt task whose owner is missing an
    /// input, with the names of the inputs it misses.
    waiting_prompts: std::collections::HashMap<(PathBuf, String), Vec<String>>,
    /// The root's missing inputs, which a body task of the root reads.
    root_absent: Vec<(String, DeferralReason)>,
    /// Every key the sequence graph's lifecycle may write before a task
    /// launches ([`SequenceCheck::runtime_written`]).
    runtime_written: Vec<String>,
    /// [`SequenceCheck::written_beyond_root_entry`].
    written_beyond_root_entry: Vec<String>,
    /// The identity of each task that runs inside a looping container.
    looping: std::collections::HashSet<String>,
    /// The missing inputs of each referenced sequence document, by its
    /// path, which a body task composing that document reads.
    owner_missing: std::collections::HashMap<PathBuf, Vec<String>>,
    /// The tasks whose `agent` value provider selection already reported
    /// as unusable; their document's schema verdict on that same `agent`
    /// is not reported again.
    agent_reported: std::collections::HashSet<SubjectId>,
    /// Controls whose value already has a refusal under this subject, so
    /// subsequent preview and launch checks do not repeat it.
    hint_refused: std::collections::HashSet<(SubjectId, &'static str)>,
    /// Each task occurrence's trail, which its `not checked` rows carry so
    /// occurrences sharing a file stay apart in data output.
    subject_trails: std::collections::HashMap<SubjectId, Trail>,
    /// The rows reported for each removed or unknown key, by `(file, key)`,
    /// with the subject and owning object's pointer, so a second verdict
    /// on the same authored key can reuse the finding.
    keyed: std::collections::HashMap<(PathBuf, String), Vec<keys::KeyedRow>>,
    /// The authored keys with a shared verdict scheduled for publication.
    covered_keys: std::collections::HashMap<keys::AuthoredKey, Vec<Option<TaskIdentity>>>,
    /// Each sequence document whose own preparation failed, by the identity
    /// of the `sequence:` task that reached it (`None` for the root), with
    /// its finding: the tasks it owns are not input-checked or previewed.
    owner_blocks: Vec<(Option<String>, FindingId, PathBuf)>,
    /// The owner failure the task being checked waits on.
    owner_blocked: Option<(FindingId, PathBuf)>,
    /// Authored grammar failures at each occurrence, with the cause each states.
    grammar_rows: std::collections::HashMap<(SubjectId, PathBuf, Vec<String>), (FindingId, tasks::ChildShapeKind)>,
    /// State violations already reported by a projection of the same source.
    state_rows: Vec<(composition::SequenceStateFinding, FindingId)>,
    /// The schema properties an owner's reported verdict already refused.
    owner_schema_fields: std::collections::HashMap<FindingId, Vec<String>>,
    /// Owner schema problems already reported by the grammar or key check.
    covered_owner_schemas: Vec<tasks::CoveredOwnerSchema>,
    /// Which covered schema the current body preview or root probe would validate again.
    covered_body_owner: Option<usize>,
    /// Retired reads already reported at each authored site and occurrence.
    retired_read_rows: Vec<RetiredReadRow>,
    /// Phase 1c's probe of the invocation document, which a real run makes
    /// at every root step's position ([`RootPositions`]).
    root_positions: RootPositions,
    /// Each `(document, property)` a dropped-optional row was reported for:
    /// a sequence drops the root's at its start and again at every root
    /// step, which is one row.
    dropped_reported: std::collections::HashSet<(PathBuf, String)>,
    /// Each `(subject, document)` whose `$schema` the input check could not
    /// prepare and reported: the preview's preparation meets the same
    /// failure, which is not a second row.
    schema_reported: std::collections::HashSet<(SubjectId, PathBuf)>,
    /// The Claudine configuration's load error, read before the root (whose
    /// file choice reads the configuration) and reported under it.
    config_error: Option<claudine::error::ClaudineError>,
    /// The invocation's configuration findings (the Claudine load, the
    /// Darkmatter load or its permission verdict), each once under the root:
    /// a check that meets the same cause again, at the same location, is
    /// that finding, never a second row.
    config_rows: Vec<(ConfigLocation, FindingId)>,
    /// The files the Claudine configuration load reported: a Darkmatter
    /// problem in one of them (a `permissions` reference to Claudine's file)
    /// is the Claudine finding's cause, judged by the same schema.
    claudine_config_files: std::collections::HashSet<biscuit_file::PathIdentity>,
    /// The invalid permission verdict's finding: a refusal that verdict
    /// caused relates to it.
    permission_error: Option<FindingId>,
    /// The invocation's observations of external sources: every pass's
    /// session ([`Self::session`]) shares them, so a file or URL the input
    /// check, the reference walk, the preview, its retry, and every task
    /// occurrence read is read once.
    observations: PassiveSession,
    /// Each document [`Self::load_document`] read, by path.
    loaded: std::collections::HashMap<PathBuf, ResolvedCompositionSource>,
    /// What the root's own `initialize` leaves known only at launch: the one
    /// derivation every later check reads ([`initialized::RootInitialize`]).
    root_initialize: initialized::RootInitialize,
}

/// Where a configuration finding is located: its file, line, and column.
type ConfigLocation = (Option<PathBuf>, Option<usize>, Option<usize>);

impl Check {
    fn new(mode: Mode, shared: SharedComposeArgs, stderr_is_tty: bool) -> Self {
        Self {
            mode,
            purpose: Purpose::DryRun,
            shared,
            stderr_is_tty,
            stdin_is_tty: std::io::stdin().is_terminal(),
            launch_dir: None,
            sink: FindingSink::new(),
            memo: ListingMemo::new(),
            root_subject: None,
            root: None,
            root_yaml: None,
            prompt_declaration: None,
            sequence_prompt_mode: composition::CompositionMode::ChainedDocument,
            locations: positions::Locations::default(),
            setters: Map::new(),
            assigned_at_run: Vec::new(),
            caller_setters: Map::new(),
            invocation: None,
            config: None,
            selection_env: None,
            previews: Vec::new(),
            tasks: 0,
            task_subjects: std::collections::HashMap::new(),
            identities: std::collections::HashMap::new(),
            selected: std::collections::HashMap::new(),
            prepared_launch: std::collections::HashMap::new(),
            root_verdict_deferred: false,
            sequence_documents: std::collections::HashMap::new(),
            waiting_prompts: std::collections::HashMap::new(),
            root_absent: Vec::new(),
            runtime_written: Vec::new(),
            written_beyond_root_entry: Vec::new(),
            looping: std::collections::HashSet::new(),
            owner_missing: std::collections::HashMap::new(),
            root_positions: RootPositions::default(),
            agent_reported: std::collections::HashSet::new(),
            hint_refused: std::collections::HashSet::new(),
            subject_trails: std::collections::HashMap::new(),
            keyed: std::collections::HashMap::new(),
            covered_keys: std::collections::HashMap::new(),
            schema_reported: std::collections::HashSet::new(),
            owner_blocks: Vec::new(),
            owner_blocked: None,
            grammar_rows: std::collections::HashMap::new(),
            state_rows: Vec::new(),
            owner_schema_fields: std::collections::HashMap::new(),
            covered_owner_schemas: Vec::new(),
            covered_body_owner: None,
            retired_read_rows: Vec::new(),
            dropped_reported: std::collections::HashSet::new(),
            config_error: None,
            config_rows: Vec::new(),
            claudine_config_files: std::collections::HashSet::new(),
            permission_error: None,
            observations: PassiveSession::new(),
            loaded: std::collections::HashMap::new(),
            root_initialize: initialized::RootInitialize::default(),
        }
    }

    /// A new passive session for one pass, reading through the
    /// invocation's shared observations, in the state the root's
    /// `initialize` leaves ([`Self::after_root_initialize`]).
    fn session(&self) -> PassiveSession {
        self.after_root_initialize(self.observations.sharing_observations(), None)
    }

    /// [`Self::session`] for a pass that composes `task`'s prompt: a key the
    /// root's `initialize` assigns stays known now when that document's
    /// values decide it ([`Self::root_write_reaches`]).
    fn task_session(&self, task: &PromptTask<'_>) -> PassiveSession {
        self.after_root_initialize(self.observations.sharing_observations(), Some(task))
    }

    /// `session` reading what the root's `initialize` leaves: in a sequence,
    /// whose every pass (the pre-flight walk of the invocation's
    /// inclusions, approval discovery, Phase 1c's probe, each task) runs
    /// after that stack, a key it assigns is known only at launch. A
    /// `compose` or `inline-compose` declares its root's rewrites, and a
    /// looping root's assigned keys, on the shared observations instead
    /// ([`initialized::RootInitialize::composed_with_run_state`]); without a
    /// loop its `set` writes never reach its composition.
    ///
    /// A pass composing `task`'s prompt defers only the keys whose write
    /// reaches that document ([`Self::root_write_reaches`]).
    fn after_root_initialize(&self, session: PassiveSession, task: Option<&PromptTask<'_>>) -> PassiveSession {
        if self.mode == Mode::Sequence {
            for name in self.root_initialize.assigned() {
                if task.is_none_or(|task| self.root_write_reaches(task, name)) {
                    session.defer_written(name, DeferralReason::WrittenAtLaunch { name: name.clone() });
                }
            }
        }
        session
    }

    /// Whether the value the root's `initialize` (or `start`) writes to
    /// `key` is the one `task`'s prompt document reads. The root reads its writes over its
    /// own values. Every document it calls receives them as inherited state,
    /// beneath the invocation's setters, the call's `with:`, its own
    /// frontmatter, and the values of each document between it and the
    /// root, so one of those that holds `key` decides it at check time.
    fn root_write_reaches(&self, task: &PromptTask<'_>, key: &str) -> bool {
        self.root_write_reaches_call(task.prompt, &task.with_evaluated, &task.with_late, task.caller_inputs, key)
    }

    /// [`Self::root_write_reaches`] for a call of `prompt` with these
    /// `with:` values and `call` inputs.
    fn root_write_reaches_call(
        &self, prompt: &ResolvedCompositionSource, with_evaluated: &Map<String, Value>, with_late: &[String],
        call: Option<&composition::sequence::preflight::PromptCallInputs>, key: &str,
    ) -> bool {
        let Some(root) = self.root.as_ref() else { return true };
        // A supplier records the spelling it read the root by, which is not
        // the root's resolved one where the temp directory is a symlink
        // (`/var` for `/private/var` on macOS).
        let canonical = |path: &Path| biscuit_file::canonicalize_simplified(path).unwrap_or_else(|_| path.to_path_buf());
        let root_path = canonical(&root.resolved_path);
        if canonical(&prompt.resolved_path) == root_path {
            return true;
        }
        // An authored mapping is still filled by the written one.
        let decides = |value: &Value| !value.is_null() && !value.is_object();
        if self.setters.contains_key(key) {
            return false;
        }
        if with_late.iter().any(|late| late == key) {
            return true;
        }
        if with_evaluated.contains_key(key) || prompt.markdown.frontmatter().as_map().get(key).is_some_and(decides) {
            return false;
        }
        // An inherited value another document wrote is that document's own,
        // which outranks the root's write it inherited in turn.
        !call.and_then(|call| call.inherited.as_ref()).is_some_and(|inherited| {
            inherited.values.get(key).is_some_and(decides)
                && inherited.sources.source_of(key).and_then(|source| source.context().source_path())
                    .is_some_and(|writer| canonical(writer) != root_path)
        })
    }

    /// The observation at the prompt's reread, including earlier task
    /// writes and the sequence root's own initializer when it is the
    /// prompt document.
    fn turn_session(&self, task: &PromptTask<'_>) -> PassiveSession {
        self.prompt_turn_session(&task.prompt.resolved_path, task.turn_writes.as_ref(), Some(task))
    }

    fn prompt_turn_session(&self, path: &Path, turn_writes: Option<&PassiveSession>, task: Option<&PromptTask<'_>>) -> PassiveSession {
        let session = turn_writes.map_or_else(
            || self.after_root_initialize(self.observations.sharing_observations(), task),
            |writes| self.after_root_initialize(writes.sharing_observations(), task),
        );
        if self.mode == Mode::Sequence && !self.root_initialize.rewrites().is_empty()
            && self.root.as_ref().is_some_and(|root| root.resolved_path == path)
        {
            let session = session.forking_declarations();
            self.declare_root_rewrites(&session, path, self.root_initialize.rewrites());
            return session;
        }
        session
    }

    fn declare_root_rewrites(
        &self, session: &PassiveSession, path: &Path, rewrites: &claudine::composition::initializer_writes::DocumentWrites,
    ) {
        for key in &rewrites.keys {
            session.declare_rewritten_field(path, Some(key), DeferralReason::WrittenAtLaunch { name: key.clone() });
        }
        if rewrites.unknown_keys {
            let label = shown(path, self.launch_dir.as_deref());
            session.declare_rewritten_field(path, None, DeferralReason::ChangedAtLaunch { path: label });
        }
    }

    /// Declares to every pass ([`Self::observations`]) each file the root's
    /// own `initialize` writes ([`darkmatter::lifecycle::created_files`]),
    /// resolved as the action resolves it when it runs, with the kind of
    /// change its effect makes (`ensure_file` creates an absent file,
    /// `append_line`/`append_jsonl` also change an existing one). A real
    /// `compose`, `inline-compose`, or `sequence` runs that stack before it
    /// reads any inclusion, prompt, sequence file, schema, or data file, so
    /// a verdict that depends on what one of those files holds, or whether
    /// it exists, is not checked instead of judged on the file as it is now.
    ///
    /// A templated destination (`ensure_file: ["{{ target }}", …]`) is
    /// resolved from the root's own values under the caller's setters when
    /// it reads nothing only the event knows
    /// ([`claudine::composition::lifecycle::prewarm::resolve_initializer_template`]);
    /// otherwise no particular file is claimed, and the locations its fixed
    /// text allows ([`darkmatter::lifecycle::CreatedFile::pattern`]) are
    /// treated as possibly written, so no missing-file error is reported
    /// for a file the run may create. An action under a `when:` counts: the
    /// dry run cannot tell whether its branch runs, so it cannot prove the
    /// file absent or unchanged. A target the effect refuses (outside the
    /// mutation root) is not written, so a read of it is checked as it is.
    /// A prompt's own `initialize` and any task run after the sequence
    /// pre-flight, so their files are not declared here (a later task's
    /// turn reads an earlier task's, [`PromptTask::turn_writes`]).
    ///
    /// A frontmatter verb whose destination is the root itself
    /// (`set_frontmatter: [doc.md, dest, …]`) also changes the root's own
    /// values, which the live executor mirrors into what the stack's later
    /// actions read and a `compose` or `inline-compose` rereads before it
    /// composes: its keys ([`Self::root_initialize`]) are written for a
    /// templated destination as a `set` key is, and one whose keys are
    /// known only when it runs leaves every templated destination
    /// unresolved. For a `compose` or `inline-compose`, the same keys (or,
    /// for unknown keys, every key) are declared rewritten in the root
    /// ([`PassiveSession::declare_rewritten_field`]), so a pass that selects
    /// a structural field by name from the loaded root (`prologue`,
    /// `epilogue`, an inline `prompt`, `ignore_invalid`) leaves it to launch.
    fn declare_initialized_files(&mut self) {
        let Some(root) = &self.root else { return };
        self.root_initialize = initialized::RootInitialize::pending(root);
        let Some(invocation) = &self.invocation else { return };
        let Ok(source) = invocation.derive_composition_source(root) else { return };
        let mut frontmatter: Map<String, Value> =
            root.markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect();
        let Ok(config) = composition::parse_lifecycle_config(&Value::Object(frontmatter.clone()), &root.resolved_path) else { return };
        let mut written: std::collections::HashSet<String> = self.root_initialize.assigned().cloned().collect();
        frontmatter.extend(self.setters.iter().map(|(key, value)| (key.clone(), value.clone())));
        let frontmatter = Value::Object(frontmatter);
        // A launch whose mutation root is unknown fails before `initialize`
        // (its own root row), so it creates nothing.
        let context = source.file_resolution_context();
        let Ok(mutation_root) = claudine::invocation_context::lifecycle_mutation_root(Some(invocation), context) else { return };
        let created = darkmatter::lifecycle::created_files(config.stack(composition::LifecycleSignal::Initialize));
        let rewrites = claudine::composition::initializer_writes::writes_to_document(&created, &root.resolved_path, context, mutation_root);
        written.extend(rewrites.keys.iter().cloned());
        let unknown_rewrites = rewrites.unknown_keys;
        // The destination's `ctx` reads are left unresolved, but the
        // evaluation still needs a context: the invocation's own launch
        // capture, taken once and only for a templated destination.
        let mut launch_context = None;
        for created in created {
            let change = created.change();
            if !created.template {
                if let Some(target) = created.target(&root.resolved_path, context, mutation_root) {
                    self.observations.declare_initializer_write(&target, change, DeferralReason::CreatedAtLaunch { path: created.reference });
                }
                continue;
            }
            let resolved = (!unknown_rewrites).then(|| {
                claudine::composition::lifecycle::prewarm::resolve_initializer_template(
                    &created.reference,
                    &frontmatter,
                    &written,
                    launch_context
                        .get_or_insert_with(|| invocation.capture_launch_context(&ContextRequirements::for_document(&root.markdown)))
                        .clone(),
                )
            }).flatten();
            match resolved {
                Some(resolved) => {
                    if let Some(target) = created.target_as(&resolved, &root.resolved_path, context, mutation_root) {
                        self.observations.declare_initializer_write(&target, change, DeferralReason::CreatedAtLaunch { path: resolved });
                    }
                }
                None => {
                    if let Some(pattern) = created.pattern(&root.resolved_path, context, mutation_root) {
                        self.observations.declare_unresolved_write(pattern, change, DeferralReason::CreatedAtLaunch { path: created.reference });
                    }
                }
            }
        }
        // A `compose` or `inline-compose` rereads the document after its
        // `initialize`, so a structural field it selects by name from the
        // document (`prologue`, `epilogue`, an inline `prompt`) is the
        // rewritten one; the passes that read the loaded copy ask the
        // session. The sequence's root checks its loaded copy before any
        // task runs, then its body tasks reread through `turn_session`.
        self.root_initialize = std::mem::take(&mut self.root_initialize).with_rewrites(rewrites);
        if self.mode != Mode::Sequence {
            self.root_initialize = std::mem::take(&mut self.root_initialize).composed_with_run_state(root);
            self.declare_root_rewrites(&self.observations, &root.resolved_path, self.root_initialize.rewrites());
        }
    }

    /// Test seam, compiled only with the `test-fixtures` feature (never into
    /// a default or installed build): `CLAUDINE_TEST_DRY_RUN_TERMINAL` lists
    /// the streams (`stdin`, `stderr`, comma-separated; empty for neither)
    /// the check grades as terminals, so a spawned test proves the
    /// interactive grading without a terminal. The report's rendering still
    /// follows the real stderr.
    #[cfg(feature = "test-fixtures")]
    fn observe_scripted_terminal(&mut self) {
        let Some(streams) = crate::request::snapshot().env().get("CLAUDINE_TEST_DRY_RUN_TERMINAL").cloned() else {
            return;
        };
        let streams: Vec<&str> = streams.split(',').map(str::trim).collect();
        self.stdin_is_tty = streams.contains(&"stdin");
        self.stderr_is_tty = streams.contains(&"stderr");
    }

    /// [`FindingSink::not_checked`] carrying `subject`'s occurrence trail.
    fn not_checked(&mut self, subject: SubjectId, check: &str, reason: &str, blocked_by: Option<FindingId>) -> FindingId {
        let row = Diagnostic::projected(NOT_CHECKED_CODE, Severity::Info, format!("not checked: {check} ({reason})"), None);
        if let Some(held) = self.reported_at_another_position(subject, &row) {
            return held;
        }
        let trail = self.subject_trails.get(&subject).cloned().unwrap_or_default();
        let id = self.sink.not_checked_within(subject, check, reason, blocked_by, trail);
        self.root_positions.note(subject, id);
        id
    }

    /// Records `finding` for `subject`: [`FindingSink::push`], except that
    /// the probe of the invocation document at one root step's position
    /// does not report again a cause a root body step's preview reported
    /// ([`RootPositions`]), whose row it returns, and an error or warning
    /// it does report names the step at whose position it was met.
    fn push_row(&mut self, subject: SubjectId, mut finding: Diagnostic) -> FindingId {
        if let Some(held) = self.reported_at_another_position(subject, &finding) {
            return held;
        }
        if self.root_positions.probing == Some(subject)
            && finding.severity != Severity::Info
            && let Some(position) = &self.root_positions.position
        {
            finding.related.push(position.clone());
        }
        let id = self.sink.push(subject, finding);
        self.root_positions.note(subject, id);
        id
    }

    /// Publishes each reference the traversal reached, numbered as one
    /// traversal's findings. A root step probe reports no occurrence an
    /// earlier position's walk reported: the same identity is that row.
    fn push_reference_occurrences(&mut self, subject: SubjectId, findings: impl IntoIterator<Item = Diagnostic>) {
        let previous = self.root_positions.reported.len();
        let shared = self.root_positions.probing == Some(subject) || self.root_positions.recording == Some(subject);
        for mut finding in findings {
            if shared
                && let Some(key) = finding.identity.key()
                && self.root_positions.reported[..previous]
                    .iter()
                    .any(|id| self.sink.get(*id).is_some_and(|held| held.identity.key() == Some(key)))
            {
                continue;
            }
            if self.root_positions.probing == Some(subject) && let Some(position) = &self.root_positions.position {
                finding.related.push(position.clone());
            }
            let id = self.sink.push(subject, finding);
            self.root_positions.note(subject, id);
        }
    }

    /// The row a root body step's preview reported for the cause of
    /// `finding`, when the probe of the invocation document at another
    /// position is reporting it for `subject`: the probe at a step naming
    /// another executable, or another root body step's preview, for an
    /// error or warning (a `not checked` row of a body step is about its
    /// own checks).
    fn reported_at_another_position(&self, subject: SubjectId, finding: &Diagnostic) -> Option<FindingId> {
        let positions = &self.root_positions;
        let shared = positions.probing == Some(subject)
            || (positions.recording == Some(subject) && finding.severity != Severity::Info);
        if !shared {
            return None;
        }
        positions.reported.iter().copied().find(|id| {
            self.sink.get(*id).is_some_and(|held| {
                held.code == finding.code
                    && held.severity == finding.severity
                    && held.source == finding.source
                    && held.span == finding.span
                    && held.message == finding.message
            })
        })
    }

    fn finish(self) -> Outcome {
        let locations = &self.locations;
        let report = self.sink.finish().filling_excerpts(|finding| locations.proven_excerpt(finding));
        let models = self.identities.into_iter().collect::<std::collections::BTreeMap<_, _>>()
            .into_iter().filter_map(|(subject, identity)| {
                let LaunchIdentity::Known(target) = identity else { return None };
                Some(outcome::ModelPreview {
                    task: report.subject(subject)?.label.clone(),
                    provider: target.provider,
                    model: target.model.unwrap_or_else(|| "default".into()),
                    source: target.model_reason.provenance(),
                })
            }).collect();
        Outcome {
            file: self.root.as_ref().map(|root| root.resolved_path.clone()),
            report,
            models,
            previews: self.previews,
            tasks: self.tasks,
        }
    }

    fn root_subject(&mut self) -> SubjectId {
        if let Some(id) = self.root_subject {
            return id;
        }
        let (label, file) = match &self.root {
            Some(root) => (shown(&root.resolved_path, self.launch_dir.as_deref()), Some(root.resolved_path.clone())),
            None => ("command line".to_string(), None),
        };
        let id = self.sink.register_subject(Subject::document(label, file));
        self.root_subject = Some(id);
        id
    }

    /// Records the caller's arguments as unreadable and every document
    /// check as `not checked`, since each one reads the caller's values.
    fn invalid_arguments(&mut self, error: &color_eyre::eyre::Report, hint: &str) {
        let mut finding = Diagnostic::actionable(INVALID_ARGUMENTS, Severity::Error, error.to_string(), hint);
        let typed = error.downcast_ref::<super::compose::CallerSetterError>().map(super::compose::CallerSetterError::event_detail)
            .or_else(|| error.downcast_ref::<claudine::composition::OwnershipError>()
                .map(|error| ("command/invalid-value", crate::output::error_walker::ownership_detail(error))));
        if let Some((code, detail)) = typed {
            // The template gives both readers the same remedy.
            finding.hint = None;
            darkmatter::user_events::document::attach_with_origin(&mut finding, code, detail, true,
                Some(darkmatter::user_events::EventOrigin::Caller));
        } else if let Some(occurrence) = claudine::diagnostics::user_events::selected(error.as_ref()) {
            finding.event = occurrence.into();
            darkmatter::user_events::document::refresh(&mut finding);
        }
        self.refuse_arguments(finding);
    }

    /// Reports `finding`, which its producer has classified, as the blocker
    /// of every document check.
    fn refuse_arguments(&mut self, finding: Diagnostic) {
        let subject = self.root_subject();
        let blocker = self.sink.push(subject, finding);
        self.not_checked(subject, "document", "the caller's arguments could not be read", Some(blocker));
    }

    fn run(&mut self, args: &[String]) {
        let parsed = match super::compose::parse_composition_positionals(args) {
            Ok(parsed) => parsed,
            Err(error) => {
                self.invalid_arguments(&error, "write each setter as `key=value` after the file");
                return;
            }
        };
        let Some(file) = parsed.file_ref else {
            let subject = self.root_subject();
            self.sink.push(
                subject,
                classified(Diagnostic::actionable(
                    INVALID_ARGUMENTS,
                    Severity::Error,
                    "no file reference was given",
                    "name the document to check, such as `claudine sequence plan.md --dry-run`",
                ), "command/invalid-value", serde_json::json!({"reason":"missing_file"})),
            );
            return;
        };
        let invocation = match InvocationContext::capture(crate::request::snapshot()) {
            Ok(invocation) => invocation,
            Err(error) => {
                let subject = self.root_subject();
                self.push_error(subject, &error, Trail::default());
                return;
            }
        };
        let context = invocation.launch_file_resolution_context().clone();
        self.launch_dir = Some(invocation.launch_cwd().to_path_buf());
        self.read_config(&invocation);
        self.invocation = Some(invocation);
        let Some(mut root) = self.load_root(&file, &context) else {
            self.report_configuration();
            return;
        };
        // Arguments after the file are owned against the document as
        // authored, exactly as the real command owns them.
        let owned = match self.invocation.as_ref().map(|invocation| invocation.derive_composition_source(&root)) {
            Some(Ok(source)) => super::compose::ownership::own_caller_arguments(
                &mut self.shared,
                &root,
                source.file_resolution_context(),
                self.launch_dir.as_deref(),
            ),
            Some(Err(error)) => Err(error.into()),
            None => Ok(Vec::new()),
        };
        self.root = Some(root.clone());
        self.report_configuration();
        let parsed = match owned
            .and_then(|owned| super::compose::parse_composition_positionals(&[args, owned.as_slice()].concat()))
        {
            Ok(parsed) => parsed,
            Err(error) => {
                self.invalid_arguments(&error, "write each setter as `key=value`");
                return;
            }
        };
        match super::compose::project_caller_flags(&self.shared, parsed, &root, self.mode == Mode::Sequence) {
            Ok(projection) => {
                projection.apply_to_root(&mut root);
                if let Some(Value::Object(values)) = projection.setters {
                    self.setters = values;
                }
            }
            Err(error) => {
                if let Some(conflict) = error.downcast_ref::<claudine::diagnostics::RestoredDiagnostic>() {
                    let snapshot = conflict.snapshot();
                    let mut finding = Diagnostic::actionable(
                        "usage.invalid_argument", Severity::Error, snapshot.message.clone(),
                        "choose a flag or a setter for each selection input",
                    );
                    finding.detail = Some(snapshot.detail.clone());
                    if let Some(occurrence) = conflict.occurrence() {
                        finding.event = occurrence.clone().into();
                    }
                    self.refuse_arguments(finding);
                } else {
                    self.invalid_arguments(&error, "pass a JSON object to --set and write setters as key=value");
                }
                return;
            }
        }
        self.root = Some(root);
        // Templated destinations read the caller's setters too.
        self.declare_initialized_files();
        match self.mode {
            Mode::Sequence => self.check_sequence(),
            Mode::Compose | Mode::InlineCompose => self.check_single(),
        }
    }

    /// Reads the root document, recording why it could not be read.
    fn load_root(&mut self, file: &str, context: &FileResolutionContext) -> Option<ResolvedCompositionSource> {
        if let Ok(reference) = FileReference::new(file) {
            let construct = DocumentConstruct {
                host: darkmatter::findings::HostConstruct { property: "file", noun: "document" },
                launch_dir: self.launch_dir.as_deref(),
            };
            // The root argument is the user's own request: no read permission
            // governs it, so every location is admitted.
            let admit_all = |_: &std::path::Path| Ok::<(), std::convert::Infallible>(());
            match check_document(&reference, context, construct, &mut self.memo, admit_all) {
                DocumentCheck::Missing(finding) => {
                    // A bare name the real command's picker takes is a
                    // choice it asks for, not a miss.
                    let subject = self.root_subject();
                    let blocker = self.root_choice(file, context, finding.as_ref())
                        .unwrap_or_else(|| self.sink.push(subject, finding.identified_by_reference()));
                    if self.mode == Mode::Sequence {
                        self.not_checked(subject, "tasks", "the sequence document could not be loaded", Some(blocker));
                    }
                    return None;
                }
                DocumentCheck::Refused(never) => match never {},
                DocumentCheck::Found(_) | DocumentCheck::Failed(_) => {}
            }
        }
        let loaded = match self.mode {
            Mode::Sequence => super::sequence::resolve_sequence_source(file, context).map(|source| {
                self.root_yaml = source.yaml;
                source.document
            }),
            Mode::Compose | Mode::InlineCompose => composition::resolve_composition_source_in_context(file, context),
        };
        match loaded {
            Ok(root) => Some(root),
            Err(error) => {
                let subject = self.root_subject();
                let blocker = self.push_error(subject, &error, Trail::default());
                if self.mode == Mode::Sequence {
                    self.not_checked(subject, "tasks", "the sequence document could not be loaded", blocker);
                }
                None
            }
        }
    }

    /// Records `error` as findings for `subject`: through Darkmatter's
    /// projection, then Claudine's diagnostic code, else as `internal.bug`.
    /// Darkmatter's catch-all `dm.compose.failure` record means it classified
    /// nothing, so it is never reported. A file-reference
    /// failure carries its class (`failure`), as a real run's `failure:` row,
    /// and an error its block's hint ([`CompositionError::remedy`]) at its
    /// site's file. A schema
    /// verdict only on an `agent` value selection already reported for the
    /// subject is not reported (`None`).
    fn push_error(
        &mut self,
        subject: SubjectId,
        error: &(dyn std::error::Error + 'static),
        trail: Trail,
    ) -> Option<FindingId> {
        self.push_error_in(subject, error, trail, None)
    }

    /// [`Self::push_error`] for an error raised composing `document`: a
    /// record that names no file names it, so the sink can tell it from (or
    /// match it with) another producer's located copy.
    fn push_error_in(
        &mut self,
        subject: SubjectId,
        error: &(dyn std::error::Error + 'static),
        trail: Trail,
        document: Option<&std::path::Path>,
    ) -> Option<FindingId> {
        self.push_error_context(subject, error, trail, document, None)
    }

    fn push_error_context(
        &mut self, subject: SubjectId, error: &(dyn std::error::Error + 'static), trail: Trail,
        document: Option<&Path>, task: Option<&composition::CheckedTask>,
    ) -> Option<FindingId> {
        use claudine::composition::report_diagnostics;
        // A lifecycle call failure the walk located in the file that wrote it
        // carries its position only in that wrapper's excerpt, so it is
        // published from the wrapper.
        if let Some(composition) = error.downcast_ref::<CompositionError>()
            && composition.frontmatter_excerpt().is_some()
            && matches!(composition.presented(), CompositionError::LifecycleCall(_))
        {
            let mut first = None;
            for diagnostic in report_diagnostics::failure_diagnostics(composition, &report_diagnostics::ReportContext::default()) {
                let diagnostic = if trail.is_empty() { diagnostic } else { diagnostic.with_trail(trail.clone()) };
                first.get_or_insert(self.push_row(subject, diagnostic));
            }
            return first;
        }
        // A display wrapper changes how an error is shown, not what it is:
        // its class, code, and site are the error's it presents.
        if let Some(composition) = error.downcast_ref::<CompositionError>()
            && !std::ptr::eq(composition.presented(), composition)
        {
            return self.push_error_context(subject, composition.presented(), trail, document, task);
        }
        if let Some(error) = error.downcast_ref::<CompositionError>()
            && let Some(document) = document
            && let Some(id) = {
                // The preparation judged the effective value, which a setter
                // or the task's `with:` may have supplied.
                let supplied = self.supplied_value_source(document, "prompt", None).or_else(|| {
                    task.filter(|task| task.with_evaluated.contains_key("prompt"))
                        .map(|task| DiagnosticSource::file_only(Some(task.site.authored().0.to_path_buf())))
                });
                self.push_prompt_property_error(subject, error, document, supplied, trail.clone())
            }
        {
            return Some(id);
        }
        if let Some(CompositionError::RemovedGrammar { site: Some(site), removed, .. }) = error.downcast_ref::<CompositionError>() {
            let root_pass = self.root_positions.recording == Some(subject) || self.root_positions.probing == Some(subject);
            if let Some(row) = self.retired_read_rows.iter().find(|row| {
                (row.subject == subject || (root_pass && self.root_subject == Some(row.subject)))
                    && row.matches(site, removed)
            }) {
                return Some(row.id);
            }
            let code = claudine::diagnostics::as_diagnostic(error).map_or(INTERNAL_BUG, |known| known.code());
            let source = self.authored_read_source(site);
            let hint = error.downcast_ref::<CompositionError>().and_then(CompositionError::remedy);
            let mut row = Diagnostic::projected(code, Severity::Error, error.to_string(), hint)
                .with_source(source).with_trail(trail);
            error.downcast_ref::<CompositionError>().expect("the removed grammar error was matched").attach_user_event(&mut row);
            let id = self.push_row(subject, row);
            self.retired_read_rows.push(RetiredReadRow { subject, site: *site.clone(), removed: removed.clone(), id });
            return Some(id);
        }
        if let Some(key) = error.downcast_ref::<CompositionError>().and_then(selection::hint_key)
            && (self.hint_refused.contains(&(subject, key)) || (key == "agent" && self.agent_reported.contains(&subject)))
        {
            // The run stops at the first refusal of the key, already a row.
            return None;
        }
        if self.agent_reported.contains(&subject)
            && let Some(CompositionError::SchemaValidation { problems, .. }) = error.downcast_ref::<CompositionError>()
            && !problems.is_empty()
            && problems.iter().all(|problem| problem.trim_start_matches('/') == "agent")
        {
            // Selection's row names the `agent` value and its fix; the
            // schema's verdict on the same value says less.
            return None;
        }
        if let Some(CompositionError::ShellApprovalUnavailable {
            command,
            source_file,
            line,
            property,
            authored,
            failure: claudine::composition::ShellApprovalFailure::Blacklisted(reason),
            ..
        }) = error.downcast_ref::<CompositionError>()
        {
            // The live message names the document by its absolute path; the
            // row's source already says where, so the record says what.
            let source = match (authored, property) {
                (Some(at), _) if *line > 0 => DiagnosticSource::at(Some(source_file.clone()), at.line(), at.column()),
                // The refusal proves the command's line and no column.
                (None, _) if *line > 0 => DiagnosticSource { line: Some(*line), ..DiagnosticSource::file_only(Some(source_file.clone())) },
                // A supplied value has no line in the document.
                (_, Some(property)) if self.supplied_value_source(source_file, property, None).is_some() => {
                    DiagnosticSource::file_only(Some(source_file.clone()))
                }
                (_, Some(property)) => {
                    let (file, field) = tasks::authored_task_path(source_file, property, task);
                    if field.is_empty() {
                        DiagnosticSource::file_only(Some(file.to_path_buf()))
                    } else {
                        self.locate_path(file, &field, true)
                    }
                }
                (_, None) => DiagnosticSource::file_only(Some(source_file.clone())),
            };
            // The refusal cut the command's line from the text it scanned.
            let excerpt = authored.as_ref().filter(|_| *line > 0).and_then(|at| at.excerpt(Some(source_file.clone())));
            let mut diagnostic = report_diagnostics::blacklisted_shell_diagnostic(command, reason, source).with_excerpt(excerpt);
            error.downcast_ref::<CompositionError>().expect("typed shell refusal").attach_user_event(&mut diagnostic);
            let diagnostic = if trail.is_empty() { diagnostic } else { diagnostic.with_trail(trail) };
            return Some(self.push_row(subject, diagnostic));
        }
        // Darkmatter's records speak for a failure it types (a slot refusal
        // by each slot's own); its catch-all never does: Claudine's own code
        // speaks for an error it types, and an error neither crate types is
        // `internal.bug`.
        // The invalid permission verdict is already this invocation's own
        // row, so a read it refused stays that read's refusal and relates
        // to it; otherwise the refusal is the configuration finding.
        let refused = {
            use darkmatter::markdown::compose::report_diagnostics::document_events::RefusedRead;
            if self.permission_error.is_some() { RefusedRead::Refusal } else { RefusedRead::ConfigurationFinding }
        };
        if let Some(projected) = report_diagnostics::darkmatter_diagnostics_as(error, document, refused) {
            let authored = error.downcast_ref::<CompositionError>().and_then(|error| self.task_error_source(error, task));
            let mut first = None;
            for mut diagnostic in projected {
                if let Some(source) = authored.as_ref().filter(|source| source.line.is_some())
                    && diagnostic.source.as_ref().is_none_or(|inner| inner.line.is_none() && (inner.file.is_none() || inner.file == source.file))
                {
                    diagnostic.source = Some(source.clone());
                    darkmatter::user_events::document::refresh(&mut diagnostic);
                }
                // The invocation's configuration is reported once, under the
                // root; a task meeting it again is that finding.
                if let Some(held) = self.held_config_row(&diagnostic) {
                    first.get_or_insert(held);
                    continue;
                }
                let diagnostic = self.relate_to_permissions(diagnostic);
                let diagnostic = if trail.is_empty() { diagnostic } else { diagnostic.with_trail(trail.clone()) };
                let id = self.push_row(subject, diagnostic);
                first.get_or_insert(id);
            }
            return first;
        }
        let composition = error.downcast_ref::<CompositionError>();
        let state_identity = composition.and_then(CompositionError::sequence_state_finding);
        if let Some(identity) = &state_identity
            && let Some((_, id)) = self.state_rows.iter().find(|(known, _)| known == identity)
        {
            return Some(*id);
        }
        // The typed cause supplies the meaning and hint; the check supplies
        // the authored address it located.
        let related = composition.and_then(CompositionError::sequence_related_site).and_then(|related| {
            let file = related.file.as_ref()?;
            Some(if let Some((line, column)) = related.position {
                DiagnosticSource::at(Some(file.clone()), line, column)
            } else if let Some(property) = &related.property {
                self.locate_path(file, &tasks::authored_task_path(file, property, None).1, false)
            } else {
                DiagnosticSource::file_only(Some(file.clone()))
            })
        });
        let context = report_diagnostics::ReportContext {
            source: composition.and_then(|composition| self.task_error_source(composition, task)),
            related,
            selected_task: task.is_some_and(|task| task.site.row.is_some() || task.template_source.is_some()),
            ..report_diagnostics::ReportContext::default()
        };
        let mut diagnostic = report_diagnostics::typed_failure_diagnostic(error, &context);
        // A selected task's guard carries its effective path, which the author
        // never wrote; the message names the trail's authored address instead.
        if context.selected_task
            && matches!(composition.map(CompositionError::presented), Some(CompositionError::TaskWhenInvalid { .. }))
            && let Some(darkmatter::findings::TrailFrame::Host { property, .. }) = trail.frames().last()
            && let Some(occurrence) = diagnostic.event.occurrence()
        {
            let authored = Map::from_iter([("property".to_string(), Value::from(property.clone()))]);
            diagnostic.event = occurrence.with_detail_fields(authored).into();
        }
        let diagnostic = if trail.is_empty() { diagnostic } else { diagnostic.with_trail(trail) };
        let id = self.push_row(subject, diagnostic);
        if let Some(identity) = state_identity {
            self.state_rows.push((identity, id));
        }
        Some(id)
    }

    fn root_ref(&self) -> &ResolvedCompositionSource {
        self.root.as_ref().expect("the root is loaded before it is checked")
    }

    /// The authored position of the key (or, with `value`, the value) at
    /// `path` in the root's frontmatter; file-only when not proven.
    fn locate(&self, path: &[YamlPathSegment], value: bool) -> DiagnosticSource {
        self.locate_path(&self.root_ref().resolved_path, path, value)
    }

    /// Resolve a typed grammar field once for both its trail and its token
    /// position. A selected row or template can supply the effective field.
    fn task_error_address<'a>(
        error: &'a CompositionError, task: Option<&'a composition::CheckedTask>,
    ) -> Option<(&'a Path, Vec<YamlPathSegment>, bool)> {
        let address = |file, property, value| {
            let (file, path) = tasks::authored_task_path(file, property, task);
            (file, path, value)
        };
        if let Some(site) = error.sequence_site() {
            let file = site.file.as_deref()?;
            let property = site.property.as_deref()?;
            let reserved_key = match error.presented() {
                CompositionError::SequenceTaskWithReserved { key, .. }
                | CompositionError::SequenceDefaultValuesInvalid { key: Some(key), .. } => Some(key),
                _ => None,
            };
            if let Some(key) = reserved_key
                && let Some(owner) = property.strip_suffix(key).and_then(|prefix| prefix.strip_suffix('.'))
            {
                let (file, mut path) = tasks::authored_task_path(file, owner, task);
                path.push(YamlPathSegment::Key(key.clone()));
                return Some((file, path, false));
            }
            if matches!(error.presented(), CompositionError::SequenceOffsetNotAList { .. } | CompositionError::SequenceOffsetMissing { .. }) {
                let offset = property;
                let path: Vec<_> = offset.split('.').map(|key| YamlPathSegment::Key(key.into())).collect();
                return Some((file, path, true));
            }
            let value = !matches!(error.presented(),
                CompositionError::MarkdownRowAction { .. } | CompositionError::MarkdownSequenceWithoutAction { .. }
                    | CompositionError::ListNotRunnable { .. });
            return Some(address(file, property, value));
        }
        match error.presented() {
            CompositionError::ShellApprovalUnavailable { source_file, line: 0, property: Some(property), .. } => {
                Some(address(source_file, property, true))
            }
            CompositionError::LifecycleStackInvalidShape { source_path, property, .. }
            | CompositionError::LoopInvalid { source_path, property, .. }
            | CompositionError::TaskWhenInvalid { source_path, property, .. } => {
                Some(address(source_path, property, true))
            }
            CompositionError::LifecycleWithNotMapping { source_path, property, path, .. }
            | CompositionError::LifecycleWithWholeMapping { source_path, property, path, .. }
            | CompositionError::LifecycleWithDynamicKey { source_path, property, path, .. }
            | CompositionError::LifecycleWithEvaluationFailed { source_path, property, path, .. } => {
                let property = if property.is_empty() { path.clone() } else { format!("{property}.{path}") };
                let (file, path) = tasks::authored_task_path(source_path, &property, task);
                Some((file, path, !matches!(error.presented(), CompositionError::LifecycleWithDynamicKey { .. })))
            }
            CompositionError::WhenMisplaced { source_path, property, .. }
            | CompositionError::SequenceDeclarationMisplaced { source_path, property, .. } => {
                Some(address(source_path, property, false))
            }
            CompositionError::SequenceDeclarationShape { source_path, property, .. }
            | CompositionError::SequenceDeclarationLoad { source_path, property, .. } => {
                Some(address(source_path, property, true))
            }
            _ => None,
        }
    }

    /// Whether `error` refuses the mapping at `path` for a key it does not
    /// write (a group with no `tasks`, a `loop` with no condition). The
    /// mapping's own position is its first key, which is not at fault.
    fn lacks_required_key(error: &CompositionError, path: &[YamlPathSegment]) -> bool {
        use claudine::composition::{LoopRule, SequenceRule};
        match error.presented() {
            CompositionError::SequenceGroupInvalid { fault, .. } => {
                fault.rule == SequenceRule::GroupTasksEmpty
                    && !matches!(path.last(), Some(YamlPathSegment::Key(key)) if key == "tasks")
            }
            CompositionError::LoopInvalid { fault, .. } => fault.rule == LoopRule::ConditionMissing,
            _ => false,
        }
    }

    /// A parser's proven position, the authored field's token, or the file
    /// alone when neither position can be established. A mapping refused for
    /// a key it lacks is published at the property that holds it.
    fn task_error_source(&self, error: &CompositionError, task: Option<&composition::CheckedTask>) -> Option<DiagnosticSource> {
        if let Some(source) = error.sequence_site().and_then(|site| self.carried_position(site)) {
            return Some(source);
        }
        if let Some((file, path, value)) = Self::task_error_address(error, task) {
            if path.is_empty() {
                return Some(DiagnosticSource::file_only(Some(file.to_path_buf())));
            }
            if Self::lacks_required_key(error, &path) {
                return Some(self.locate_path(file, &path, false));
            }
            let located = self.locate_path(file, &path, value);
            if located.line.is_none() && matches!(error.presented(), CompositionError::SequenceSourceShape { .. }) {
                return Some(self.locate_path(file, &path, false));
            }
            return Some(located);
        }
        if let Some(site) = error.sequence_site() {
            return site.file.clone().map(|file| DiagnosticSource::file_only(Some(file)));
        }
        match error.presented() {
            // At the `$schema` the document wrote, when it wrote one.
            CompositionError::SchemaLoad { source_path, .. } => {
                return Some(self.supplied_value_source(source_path, "$schema", None)
                    .unwrap_or_else(|| self.locate_in(source_path, "$schema", None, true)));
            }
            CompositionError::SchemaParse { source_path, property, .. } => {
                return Some(self.supplied_value_source(source_path, "$schema", None)
                    .unwrap_or_else(|| self.locate_in(source_path, "$schema", property.as_deref(), true)));
            }
            _ => {}
        }
        let CompositionError::MarkdownLoad { path, source } = error.presented() else { return None };
        let located = match source {
            // Darkmatter places a frontmatter failure in its file's frame.
            claudine::composition::MarkdownLoadCause::Parse(markdown) => {
                darkmatter::markdown::compose::report_diagnostics::error_diagnostics(markdown.as_ref())
                    .into_iter()
                    .find_map(|diagnostic| diagnostic.source.filter(|source| source.line.is_some()))
            }
            // A YAML file is its own frame; libyaml counts characters, as a
            // diagnostic column does.
            claudine::composition::MarkdownLoadCause::Yaml(biscuit_file::YamlError::Parse(yaml))
                if composition::is_yaml_source(path) =>
            {
                yaml.location().and_then(|at| self.carried_position(&claudine::composition::SequenceSite::file(path).at_position(at.line(), at.column())))
            }
            _ => None,
        };
        Some(located.unwrap_or_else(|| DiagnosticSource::file_only(Some(path.clone()))))
    }

    fn authored_read_source(&self, site: &claudine::composition::SequenceSite) -> DiagnosticSource {
        if let Some(source) = self.carried_position(site) {
            return source;
        }
        if let (Some(file), Some(property)) = (&site.file, &site.property)
            && let Some((line, column)) = self.locate_read_path(file, &tasks::property_segments(property))
        {
            return DiagnosticSource::at(site.file.clone(), line, column);
        }
        DiagnosticSource::file_only(site.file.clone())
    }

    fn root_label(&self) -> String {
        shown(&self.root_ref().resolved_path, self.launch_dir.as_deref())
    }

    /// The check's caller values as preparation layers: the setters, and, in
    /// a real run's report, each key a lifecycle `set` wrote as data that
    /// `set` supplied, so a finding about it names the write, not the caller.
    fn caller_layers(&self, launch: &biscuit_file::FileResolutionContext) -> composition::CallerInputLayers {
        let mut layers = composition::CallerInputLayers::from_caller_overrides(
            Some(Value::Object(self.setters.clone())),
            launch.clone(),
        );
        // A write replaces a setter in the root's own view only; every
        // document the root calls takes the setters as captured and inherits
        // the writes beneath its own values (`phase1c::RootPlanRequest`).
        if !self.assigned_at_run.is_empty() {
            let captured = composition::CallerInputLayers::from_caller_overrides(
                Some(Value::Object(self.caller_setters.clone())),
                launch.clone(),
            );
            layers.invocation = Some(composition::InvocationInputLayers::from_layers(&captured));
        }
        for key in &self.assigned_at_run {
            layers.caller_input_records.remove(key);
            layers.data_override_keys.insert(key.clone());
            layers.value_suppliers.insert(key.clone(), composition::runtime_set_supplier());
        }
        layers
    }

    /// `supplied` is where the judged value came from when the run supplied
    /// it; `None` judges the value `file` wrote.
    fn push_prompt_property_error(
        &mut self, subject: SubjectId, error: &CompositionError, file: &Path,
        supplied: Option<DiagnosticSource>, trail: Trail,
    ) -> Option<FindingId> {
        let source = match error {
            CompositionError::PromptPropertyWrongType(_) => supplied.unwrap_or_else(|| {
                let value = self.locate_in(file, "prompt", None, true);
                if value.line.is_some() { value } else { self.locate_in(file, "prompt", None, false) }
            }),
            CompositionError::PromptPropertyMissing => DiagnosticSource::file_only(Some(file.to_path_buf())),
            CompositionError::InlineComposeSequenceMismatch { .. } => self.locate_in(file, "sequence", None, true),
            _ => return None,
        };
        let row = claudine::composition::report_diagnostics::prompt_property_diagnostic(error, source)?;
        if !matches!(error, CompositionError::PromptPropertyMissing) {
            self.hint_refused.insert((subject, "prompt"));
        }
        Some(self.push_row(subject, row.with_trail(trail)))
    }

    /// Only the invocation's own input and body checks depend on its mode.
    fn prompt_declaration_for(&self, task: &PromptTask<'_>) -> Option<FindingId> {
        let blocker = self.prompt_declaration?;
        (!matches!(task.launch, LaunchStage::Task) && task.prompt.resolved_path == self.root_ref().resolved_path)
            .then_some(blocker)
    }

    fn check_single(&mut self) {
        self.tasks = 1;
        let subject = self.root_subject();
        let chosen = self.supplied_file_choices();
        let root = self.root_ref().clone();
        if self.mode == Mode::InlineCompose
            && let Err(error) = super::compose::inline_prompt_declaration(&root)
        {
            self.prompt_declaration = self.push_prompt_property_error(subject, &error, &root.resolved_path, None, Trail::default());
        }
        let task = PromptTask {
            subject,
            trail: Trail::default(),
            prompt: &root,
            mode: if self.mode == Mode::InlineCompose {
                composition::CompositionMode::InlineFrontmatterPrompt
            } else {
                composition::CompositionMode::ChainedDocument
            },
            with_evaluated: Map::new(),
            with_source: None,
            with_late: Vec::new(),
            caller_inputs: None,
            step_agent: None,
            referenced_prompt: None,
            selection: selection::TaskHints::Document,
            label: self.root_label(),
            task_path: root.resolved_path.clone(),
            seq: None,
            // A value the caller is still to choose reads as absent.
            absent: chosen.into_iter().map(|name| (name.clone(), DeferralReason::MissingInput { name })).collect(),
            // The document's own `initialize` runs first: a frontmatter verb
            // rewriting the document changes the values the composition
            // rereads, and a looping document composes its `set` values too.
            written: self.root_initialize.rewrites().keys.iter().cloned().collect(),
            own_rewritten: Vec::new(),
            in_loop: false,
            in_group: false,
            drops_invalid_optionals: true,
            earlier: EarlierCheck::Approval,
            turn_writes: None,
            allow_empty_body: false,
            launch: LaunchStage::Direct,
            operation: TaskOperation::None,
            completion: CompletionRead::Direct,
        };
        let mut rows = Vec::new();
        self.check_task_prompt(&task, &mut rows);
        self.push_missing_rows(rows);
    }

    /// The provider, preview, and launch checks of one prompt task.
    fn check_prompt_task(&mut self, task: &PromptTask<'_>) {
        self.check_selection(task);
        self.check_prompt_preview(task);
        self.check_launch(task);
    }

    /// The preview of one prompt task, unless its owner's verdict failed.
    fn check_prompt_preview(&mut self, task: &PromptTask<'_>) {
        // A body step composes the document whose own verdict already
        // failed, and the real run stops at that verdict: the preview would
        // meet the same failure again. Its inclusions are walked whatever
        // that verdict, as the real run's pre-flight walks them before it.
        if let Some((blocker, document)) = self.owner_blocked.clone()
            && document == task.prompt.resolved_path
        {
            if self.purpose != Purpose::Advisory && !self.configuration_blocks(blocker) {
                self.reference_only_rows(task, &[]);
            }
            let reason = self.blocked_reason(blocker, &document);
            self.not_checked(task.subject, "preview", &reason, Some(blocker));
            return;
        }
        self.preview(task, &[]);
    }

    /// The provider and model checks of one prompt task.
    fn check_selection(&mut self, task: &PromptTask<'_>) {
        if self.purpose == Purpose::Advisory {
            return;
        }
        self.check_provider_and_model(task);
    }

    /// Reads the user configuration passively (nothing is created,
    /// converted, or backed up), keeping a load error for
    /// [`Self::report_configuration`]. Its notes (a missing file read as its
    /// defaults, a legacy file read as its conversion) are context, not
    /// findings.
    fn read_config(&mut self, invocation: &InvocationContext) {
        let repository = invocation.launch_repository();
        match claudine::dispatch::loader::load_claudine_config_passive(None, repository.repo_root()) {
            Ok(loaded) => {
                self.config = Some(loaded.config);
                // Before a provider launches, the runaway guards read the
                // user file alone (`wrap/runaway_guard.rs::resolve_guard_inputs`),
                // so a user setting the repository's replaces is still
                // refused when it is invalid.
                if repository.repo_root().is_some()
                    && let Err(error) = claudine::dispatch::loader::load_claudine_config_passive(None, None)
                {
                    self.config_error = Some(error);
                }
            }
            Err(error) => self.config_error = Some(error),
        }
    }

    /// Reports the invocation-wide prerequisites once, under the root (read
    /// by then, so the subject names it): the Claudine configuration's load
    /// error, the Darkmatter configuration's load error or, in a dry run,
    /// its captured permission verdict when that is invalid (a real run
    /// refuses only what asks for the invalid permission, so a local prompt
    /// still runs, but the setting is wrong whatever the prompt reads), and
    /// a failed launch-repository discovery, which a real run refuses before
    /// any lifecycle runs.
    fn report_configuration(&mut self) {
        let Some(invocation) = self.invocation.clone() else { return };
        if let Some(error) = self.config_error.take() {
            let subject = self.root_subject();
            let source = config_source(&error);
            let mut finding = match claudine::diagnostics::as_diagnostic(&error) {
                Some(known) => Diagnostic::actionable(
                    known.code(),
                    Severity::Error,
                    error.to_string(),
                    "fix the configuration file; a real run refuses it before it starts",
                ),
                None => Diagnostic::actionable(INTERNAL_BUG, Severity::Error, error.to_string(), BUG_HINT),
            };
            if let claudine::error::ClaudineError::ConfigInvalid { problems }
            | claudine::error::ClaudineError::ConfigConversion { problems } = &error
            {
                self.claudine_config_files
                    .extend(problems.iter().filter_map(|problem| problem.file.as_deref().map(biscuit_file::PathIdentity::new)));
            }
            finding.event = claudine::diagnostics::user_events::from_claudine_error(&error).into();
            let id = self.sink.push(subject, finding.with_source(source.clone()));
            self.config_rows.push(((source.file, source.line, source.column), id));
        }
        let derived = self.root.as_ref().and_then(|root| invocation.derive_composition_source(root).ok());
        let context = derived
            .as_ref()
            .map_or_else(|| invocation.launch_file_resolution_context(), |source| source.file_resolution_context());
        let (error, verdict) = match invocation.darkmatter_config_for(context) {
            Err(error) => (Some(error), false),
            Ok(snapshot) if self.purpose == Purpose::DryRun => (snapshot.policy().err(), true),
            Ok(_) => (None, false),
        };
        if let Some(error) = error {
            let subject = self.root_subject();
            let mut first = None;
            let hint = if verdict {
                "fix the setting; a real run refuses every read and command that needs the permission"
            } else {
                "fix the configuration file; a real run refuses it before it starts"
            };
            let diagnostics = darkmatter::markdown::compose::report_diagnostics::config_error_diagnostics(&error);
            for (problem, mut diagnostic) in error.problems().iter().zip(diagnostics) {
                diagnostic.hint.get_or_insert_with(|| hint.to_string());
                // The template writes the remedy from this token; a code
                // whose template does not declare it says nothing more.
                if let Some(event) = diagnostic.event.occurrence()
                    && darkmatter::user_events::document::declares_detail(event.facts().classification.as_str(), "real_run")
                {
                    let fields = serde_json::json!({"real_run": if verdict { "refuses_permission" } else { "refuses_file" }});
                    diagnostic.event = event.with_detail_fields(fields.as_object().expect("typed configuration remedy").clone()).into();
                }
                // A problem in Claudine's own file, or a reference to it,
                // is what Claudine's load, judging that file by the same
                // schema, already reported.
                let in_claudine = self.is_claudine_config(&problem.file)
                    || problem.reference_target.as_deref().is_some_and(|target| self.is_claudine_config(target));
                let id = if in_claudine {
                    self.config_rows.first().map(|(_, id)| *id)
                } else {
                    let location = diagnostic
                        .source
                        .as_ref()
                        .map_or((None, None, None), |source| (source.file.clone(), source.line, source.column));
                    let id = self.sink.push(subject, diagnostic);
                    self.config_rows.push((location, id));
                    Some(id)
                };
                first = first.or(id);
            }
            if verdict && let Some(id) = first {
                self.permission_error = Some(id);
            }
        }
        if self.purpose == Purpose::DryRun
            && let Err(error) =
                claudine::invocation_context::lifecycle_mutation_root(Some(&invocation), invocation.launch_file_resolution_context())
        {
            let subject = self.root_subject();
            self.push_error(subject, &error, Trail::default());
        }
        // A real run refuses a duration flag before it reads the document.
        if self.purpose == Purpose::DryRun
            && let Some(error) = self.shared.invalid_duration_flag()
        {
            let subject = self.root_subject();
            let mut row = Diagnostic::projected("composition.lifecycle_invalid", Severity::Error, error.to_string(), None);
            row.event = crate::output::error_walker::selected_occurrence(&error).expect("a typed caller duration refusal").into();
            self.sink.push(subject, row);
        }
    }

    /// Reports each schema trigger the invocation's discovery skipped as
    /// invalid, once, under the root, as the real run warns once per
    /// invocation; each preview leaves them out of its own rows.
    fn report_trigger_findings(&mut self) {
        let Some(invocation) = self.invocation.clone() else { return };
        for warning in invocation.trigger_findings().warnings() {
            let subject = self.root_subject();
            let finding = claudine::composition::report_diagnostics::trigger_warning_diagnostic(&warning);
            self.sink.push(subject, finding);
        }
    }

    /// Whether `file` is a Claudine configuration file its load reported.
    fn is_claudine_config(&self, file: &Path) -> bool {
        self.claudine_config_files.contains(&biscuit_file::PathIdentity::new(file))
    }

    /// The configuration finding `diagnostic` restates: a configuration
    /// record at the location of one already reported for the invocation,
    /// or in a file the Claudine load reported.
    fn held_config_row(&self, diagnostic: &Diagnostic) -> Option<FindingId> {
        if !diagnostic.code.starts_with("dm.config.") {
            return None;
        }
        let source = diagnostic.source.as_ref()?;
        self.config_row_at(source.file.as_deref()?, source.line, source.column)
    }

    /// The configuration finding reported at this location, or the first
    /// one when `file` is a Claudine configuration file its load reported.
    fn config_row_at(&self, file: &Path, line: Option<usize>, column: Option<usize>) -> Option<FindingId> {
        if self.is_claudine_config(file) {
            return self.config_rows.first().map(|(_, id)| *id);
        }
        self.config_rows
            .iter()
            .find(|((held, held_line, held_column), _)| held.as_deref() == Some(file) && (*held_line, *held_column) == (line, column))
            .map(|(_, id)| *id)
    }

    /// `diagnostic`, related to the configuration finding that refused it.
    /// A read is such a refusal by its typed `remote_failure` token, never
    /// its message; it relates to the finding at its cause's location, or to
    /// the invalid verdict's first finding when that location holds none
    /// (a problem Claudine's own load already reported elsewhere).
    fn relate_to_permissions(&self, mut diagnostic: Diagnostic) -> Diagnostic {
        let Some(verdict) = self.permission_error else { return diagnostic };
        let Some(event) = diagnostic.event.occurrence() else { return diagnostic };
        let refused = darkmatter::markdown::compose::expression::RemoteCause::InvalidConfiguration.token();
        if event.facts().detail().get("remote_failure").and_then(Value::as_str) != refused {
            return diagnostic;
        }
        let cause = event.cause().and_then(|cause| cause.facts().location.as_ref()).and_then(|location| {
            let position = |value: Option<std::num::NonZeroUsize>| value.map(std::num::NonZeroUsize::get);
            self.config_row_at(Path::new(&location.file), position(location.line), position(location.column))
        });
        if let Some(held) = self.sink.get(cause.unwrap_or(verdict))
            && let Some(source) = held.source.clone()
            && !diagnostic.related.iter().any(|related| related.source == source)
        {
            diagnostic.related.push(darkmatter::findings::DiagnosticRelated { message: held.message.clone(), source });
        }
        diagnostic
    }

    /// Whether `blocker` is the invocation's configuration failing to load,
    /// which every check that reads a file (`network`, the permissions)
    /// reads too.
    pub(super) fn configuration_blocks(&self, blocker: FindingId) -> bool {
        self.config_rows.iter().any(|(_, id)| *id == blocker)
    }

    /// Why a check of a task owned by a document whose own preparation
    /// failed (`blocker`) did not run.
    pub(super) fn blocked_reason(&self, blocker: FindingId, document: &Path) -> String {
        if self.configuration_blocks(blocker) {
            return "the configuration does not load".to_string();
        }
        format!("{} failed its own checks", shown(document, self.launch_dir.as_deref()))
    }

}

/// The declaration gate already accounts for this stored-value schema
/// refusal. Keep constraints on the string and evidence from other fields.
fn prompt_shape_problem(problem: &simplified_schema::ValidationProblem) -> bool {
    use simplified_schema::{ValidationEvidence, ValidationProblemCode};
    problem.default.is_none() && problem.caller_file.is_none()
        && ((matches!(problem.instance_path.segments(), [key] if key == "prompt")
            && (problem.code == ValidationProblemCode::TypeMismatch || problem.evidence == Some(ValidationEvidence::UnionTypeMismatch)))
            || (problem.instance_path.is_empty() && problem.code == ValidationProblemCode::MissingRequired
                && problem.property.as_deref() == Some("prompt")))
}

/// The state a real sequence run is in where its passive report is taken.
pub(crate) struct RunState<'a> {
    /// The plan's authored document, including its sequence declarations.
    pub(crate) authored_root: &'a ResolvedCompositionSource,
    pub(crate) root_yaml: Option<&'a std::sync::Arc<biscuit_file::serde_yaml_ng::Value>>,
    pub(crate) invocation: &'a InvocationContext,
    pub(crate) shared: &'a SharedComposeArgs,
    /// The caller's values (and those collected for it), as every document
    /// the root calls receives them.
    pub(crate) caller: Map<String, Value>,
    /// The caller's values, then every runtime write so far (the root's
    /// `initialize` included), as the run's next preparation reads them.
    pub(crate) values: Map<String, Value>,
    /// The keys of [`Self::values`] a lifecycle `set` wrote, which a finding
    /// about one names as its supplier rather than the caller.
    pub(crate) assigned: Vec<String>,
}

/// The passive check of a real sequence that stopped at preflight, taken
/// where it stopped: its errors and warnings, or `None` when it observed
/// neither. No preview is composed into the report and nothing runs.
pub(crate) fn preflight_failure_report(state: &RunState<'_>) -> Option<FindingReport> {
    let report = run_for(Purpose::Failure, state);
    let report = report.retaining_severities(&[Severity::Error, Severity::Warning]);
    report.has_problems().then_some(report)
}

/// The warnings a real sequence that passed preflight has not shown: the
/// key advice and step-data warnings of every file its walk read. `None`
/// when there are none.
pub(crate) fn preflight_advisories(state: &RunState<'_>) -> Option<FindingReport> {
    let report = run_for(Purpose::Advisory, state);
    let report = report.retaining_severities(&[Severity::Warning]);
    report.has_problems().then_some(report)
}

fn run_for(purpose: Purpose, state: &RunState<'_>) -> FindingReport {
    let mut check = Check::new(Mode::Sequence, state.shared.clone(), std::io::stderr().is_terminal());
    check.purpose = purpose;
    check.launch_dir = Some(state.invocation.launch_cwd().to_path_buf());
    check.read_config(state.invocation);
    check.invocation = Some(state.invocation.clone());
    check.root = Some(state.authored_root.clone());
    check.root_yaml = state.root_yaml.cloned();
    check.report_configuration();
    check.setters = state.values.clone();
    check.caller_setters = state.caller.clone();
    check.assigned_at_run = state.assigned.clone();
    // The run stopped after the root's `initialize`: what it assigned is
    // among `values` and what it wrote is on disk.
    check.root_initialize = initialized::RootInitialize::ran();
    check.check_sequence();
    let locations = &check.locations;
    check.sink.finish().filling_excerpts(|finding| locations.proven_excerpt(finding))
}


/// A real run's preflight report for a person: a heading, the findings,
/// and the failure that stopped the run (`stopped`; `None` for advisories
/// on a run that goes on) when no finding already states it. Ends in a
/// newline.
pub(crate) fn render_preflight_report(
    report: &FindingReport,
    stopped: Option<&CompositionError>,
    term: &biscuit_terminal::terminal::Terminal,
    launch_dir: Option<&Path>,
) -> String {
    let layout = HumanLayout { width: Some(term.width()), launch_dir: launch_dir.map(Path::to_path_buf) };
    let counts = report.counts();
    let found = format!("{} and {}", outcome::plural(counts.errors, "error"), outcome::plural(counts.warnings, "warning"));
    let title = match stopped {
        Some(_) => format!("Sequence preflight found {found}; no task ran"),
        None => format!("Sequence preflight found {found}; the sequence runs"),
    };
    let mut out = format!("{title}\n\n");
    let body = report.render_human_with_timestamps(term, &layout, true);
    if !body.is_empty() {
        out.push_str(&body);
        out.push('\n');
    }
    // The failure is named only when no row already says it (the failure's
    // text, or its text under a wrapper's `…: ` prefix): the first row can
    // belong to another task than the one the run stopped at.
    if let Some(cause) = stopped {
        let stopped = claudine::harness::concise_message(&cause.to_string());
        let words = |text: &str| text.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        let failure = words(&stopped);
        let said = report.diagnostics().iter().any(|diagnostic| {
            let row = words(&diagnostic.message);
            !row.is_empty() && failure.ends_with(&row) && (row.len() == failure.len() || failure[failure.len() - row.len() - 1].ends_with(':'))
        });
        if !said {
            let shown = claudine::harness::concise_message(&stopped_text(cause));
            out.push_str(&format!("\nThe run stopped at: {shown}\n"));
        }
    }
    out
}

/// `cause`'s message without the line and column numbers it was built with.
/// The message joins a parser's words with the author's text, so an authored
/// value the failure's event names stays as written, even one that reads like
/// a position.
fn stopped_text(cause: &CompositionError) -> String {
    let message = cause.to_string();
    let event = cause.user_event_occurrence();
    let mut authored = Vec::new();
    if let Some(event) = &event {
        authored_values(event.facts().detail(), &mut authored);
    }
    let mut shown = String::new();
    let mut rest = message.as_str();
    while let Some((at, value)) = authored.iter().filter_map(|value| Some((rest.find(value)?, *value))).min_by_key(|(at, value)| (*at, std::cmp::Reverse(value.len()))) {
        shown.push_str(&darkmatter::findings::without_positions(&rest[..at]));
        shown.push_str(value);
        rest = &rest[at + value.len()..];
    }
    shown.push_str(&darkmatter::findings::without_positions(rest));
    let shown = without_prompt_lines(&shown);
    match event.as_ref().and_then(|event| event.facts().location.as_ref()) {
        Some(location) => without_path_positions(&shown, &location.file),
        None => shown,
    }
}

/// `text` without the ` (line 3 of the inline prompt)` an empty inline
/// prompt's message writes after each excluded block's condition.
fn without_prompt_lines(text: &str) -> String {
    let mut parts = text.split(" (line ");
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        match part.trim_start_matches(|ch: char| ch.is_ascii_digit()).strip_prefix(" of the inline prompt)") {
            Some(after) => out.push_str(after),
            None => {
                out.push_str(" (line ");
                out.push_str(part);
            }
        }
    }
    out
}

/// The event facts [`stopped_text`] would otherwise change.
fn authored_values<'a>(detail: &'a Value, found: &mut Vec<&'a str>) {
    match detail {
        Value::Object(fields) => {
            fields.iter().filter(|(name, _)| !matches!(name.as_str(), "parser_message" | "parser_error")).for_each(|(_, value)| authored_values(value, found));
        }
        Value::Array(items) => items.iter().for_each(|item| authored_values(item, found)),
        Value::String(text) if *darkmatter::findings::without_positions(text) != **text => found.push(text),
        _ => {}
    }
}

/// `text` without the `:12` or `:12:3` written after a path to `file`.
fn without_path_positions(text: &str, file: &str) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    if name.is_empty() {
        return text.to_string();
    }
    let mut parts = text.split(name);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        out.push_str(name);
        let mut after = part;
        for _ in 0..2 {
            let Some(place) = after.strip_prefix(':') else { break };
            let unnumbered = place.trim_start_matches(|ch: char| ch.is_ascii_digit());
            if unnumbered.len() == place.len() {
                break;
            }
            after = unnumbered;
        }
        out.push_str(after);
    }
    out
}

/// The first located problem of a configuration error, else its file.
fn config_source(error: &claudine::error::ClaudineError) -> DiagnosticSource {
    use claudine::error::ClaudineError;
    match error {
        ClaudineError::ConfigInvalid { problems } | ClaudineError::ConfigConversion { problems } => {
            match problems.first() {
                Some(problem) => match (problem.line, problem.column) {
                    (Some(line), Some(column)) => DiagnosticSource::at(problem.file.clone(), line, column),
                    (line, _) => DiagnosticSource { line, ..DiagnosticSource::file_only(problem.file.clone()) },
                },
                None => DiagnosticSource::file_only(None),
            }
        }
        _ => DiagnosticSource::file_only(None),
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(|| to_forward_slash_string(path), |name| name.to_string_lossy().into_owned())
}

/// A display value for a diagnostic. This is not an authored YAML token.
fn scalar_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests;
