//! A shell command's early binding reads the *prepared* values of the
//! document that declares its row: a schema default fills an absent or
//! `null` value and a value is converted as its `$schema` declares, as in the
//! composed state the command runs in. The declaring document is the owner
//! the row is read inside (the invoked document, or a whole referenced
//! document, however it is reached). A calling document's values lie beneath
//! the declaring document's own, less the keys the caller's schema isolates;
//! where the caller supplies none, every route must agree with running the
//! declaring document directly.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use tempfile::TempDir;

use super::*;

fn write(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, text).unwrap();
    biscuit_file::canonicalize_simplified(&path).unwrap()
}

fn load(path: &Path) -> ResolvedCompositionSource {
    ResolvedCompositionSource {
        original_ref: path.display().to_string(),
        resolved_path: path.to_path_buf(),
        original_text: fs::read_to_string(path).unwrap(),
        markdown: crate::composition::resolve::load_yaml_document(path).unwrap(),
    }
}

/// How the declaring document `child` (a whole `kind: sequence` document) is
/// reached.
#[derive(Clone, Copy, Debug)]
enum Route {
    /// Run directly: the control every other route must match.
    Direct,
    /// Through the root's own `sequence: sub/child.yaml`.
    RootReference,
    /// As a nested task of the root.
    Nested,
    /// As a leg of a group.
    GroupLeg,
}

const ROUTES: [Route; 4] = [Route::Direct, Route::RootReference, Route::Nested, Route::GroupLeg];

impl Route {
    /// Write the files for `child` with the invoking document's extra root
    /// keys `root`, and return the invoked document.
    fn write(self, dir: &Path, child: &str, root: &str) -> PathBuf {
        match self {
            Self::Direct => write(dir, "sub/child.yaml", child),
            Self::RootReference => {
                write(dir, "sub/child.yaml", child);
                write(dir, "root.yaml", &format!("kind: sequence\n{root}sequence: ./sub/child.yaml\n"))
            }
            Self::Nested => {
                write(dir, "sub/child.yaml", child);
                write(dir, "root.yaml", &format!("kind: sequence\n{root}sequence:\n  - name: outer\n    sequence: ./sub/child.yaml\n"))
            }
            Self::GroupLeg => {
                write(dir, "sub/child.yaml", child);
                write(dir, "root.yaml", &format!(
                    "kind: sequence\n{root}sequence:\n  - name: fan\n    group:\n      name: G\n      tasks:\n        - name: leg\n          sequence: ./sub/child.yaml\n"
                ))
            }
        }
    }
}

/// How the graph is built.
#[derive(Clone, Copy, Debug)]
enum Build {
    /// As the CLI does: input discovery, then the graph reusing its owners.
    AfterDiscovery,
    /// Through an invocation, with no discovery: owners prepared on use.
    WithInvocation,
    /// With neither discovery nor an invocation.
    Plain,
}

const BUILDS: [Build; 3] = [Build::AfterDiscovery, Build::WithInvocation, Build::Plain];

fn graph(path: &Path, dir: &Path, build: Build) -> Result<PreflightGraph, CompositionError> {
    let source = load(path);
    let invocation =
        crate::invocation_context::InvocationContext::capture_at(&crate::test_support::snapshot(), dir).unwrap();
    let source_context = invocation.derive_source(&source.resolved_path).unwrap();
    let context = ComposeContext::capture_for_content(dir, "");
    let resolution = source_context.file_resolution_context().clone();
    let plan = crate::composition::sequence::resolve_sequence_plan_with(
        &source,
        crate::composition::SequenceSourceOptions::new(&resolution)
            .with_compose_context(&context)
            .with_invocation(&invocation),
    )?
    .expect("a sequence");
    match build {
        Build::AfterDiscovery => {
            let inventory = discover_sequence_inputs(
                &source,
                InputDiscoveryOptions::new(&resolution, &context).with_invocation(&invocation, &source_context),
            )?;
            build_preflight_graph_after_discovery(&plan, &source, context, &invocation, &source_context, None, &inventory)
        }
        Build::WithInvocation => build_preflight_graph_with_invocation(&plan, &source, context, &invocation, &source_context, None),
        Build::Plain => build_preflight_graph_with_context(&plan, &source, context, &resolution),
    }
}

/// The exact commands `child` approves, or the walk's error, on every route
/// and build, each tagged with its case.
fn every_case(child: &str, root: &str) -> Vec<(String, Result<Vec<String>, String>)> {
    let mut cases = Vec::new();
    for route in ROUTES {
        for build in BUILDS {
            let dir = TempDir::new().unwrap();
            let path = route.write(dir.path(), child, root);
            let result = graph(&path, dir.path(), build)
                .map(|graph| graph.shell_commands.iter().map(|command| command.command.clone()).collect())
                .map_err(|error| error.to_string());
            cases.push((format!("{route:?} / {build:?}"), result));
        }
    }
    cases
}

fn assert_every_case_approves(child: &str, root: &str, expected: &str) {
    let failures: Vec<String> = every_case(child, root).into_iter()
        .filter(|(_, result)| !result.as_ref().is_ok_and(|commands| commands.iter().any(|command| command == expected)))
        .map(|(case, result)| format!("{case}: {result:?}"))
        .collect();
    assert!(failures.is_empty(), "{} case(s) did not approve `{expected}`:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_shell_row_reads_a_schema_default_for_an_absent_value_on_every_route() {
    let child = "kind: sequence\n$schema:\n  who: string(default(ada))\nsequence:\n  - name: show\n    shell: \"echo {{ who }}\"\n";
    assert_every_case_approves(child, "", "echo ada");
}

#[test]
fn a_shell_row_reads_a_schema_default_for_a_null_value_on_every_route() {
    let child = "kind: sequence\n$schema:\n  who: string(default(ada))\nwho: null\nsequence:\n  - name: show\n    shell: \"echo {{ who }}\"\n";
    assert_every_case_approves(child, "", "echo ada");
}

#[test]
fn a_shell_row_reads_an_authored_value_on_every_route() {
    let child = "kind: sequence\nwho: ada\nsequence:\n  - name: show\n    shell: \"echo {{ who }}\"\n";
    assert_every_case_approves(child, "", "echo ada");
}

/// The target's own value outranks the one its caller holds, on any
/// sequence call.
#[test]
fn an_isolated_value_binds_in_its_own_document_on_every_route() {
    let child = "kind: sequence\n$schema: {rank: \"number(isolated)\"}\nrank: 1\nsequence:\n  - name: show\n    shell: \"echo {{ rank }}\"\n";
    assert_every_case_approves(child, "rank: 9\n", "echo 1");
}

const READS_ONLY: &str = "kind: sequence\n$schema: {only: \"string(isolated)\"}\nsequence:\n  - name: show\n    shell: \"echo {{ only }}\"\n";

fn leaves_only_missing(result: &Result<Vec<String>, String>) -> bool {
    result.as_ref().is_err_and(|message| message.contains("`only`") && message.contains("missing"))
}

/// Only the sender isolates: the target's own `isolated` marker does not
/// block a value its caller sends, so each call binds it. Run directly, the
/// target has no caller and the value stays missing.
#[test]
fn a_targets_isolation_marker_admits_the_value_its_caller_defines() {
    let failures: Vec<String> = every_case(READS_ONLY, "only: leaked\n").into_iter()
        .filter(|(case, result)| match case.starts_with("Direct") {
            true => !leaves_only_missing(result),
            false => !result.as_ref().is_ok_and(|commands| commands.iter().any(|command| command == "echo leaked")),
        })
        .map(|(case, result)| format!("{case}: {result:?}"))
        .collect();
    assert!(failures.is_empty(), "{} case(s) did not follow the sender's isolation:\n{}", failures.len(), failures.join("\n"));
}

/// The invoking document's schema keeps its isolated key out of the target.
#[test]
fn an_isolated_value_only_the_invoking_document_defines_stays_missing() {
    let root = "$schema: {only: \"string(isolated)\"}\nonly: leaked\n";
    let failures: Vec<String> = every_case(READS_ONLY, root).into_iter()
        .filter(|(_, result)| !leaves_only_missing(result))
        .map(|(case, result)| format!("{case}: {result:?}"))
        .collect();
    assert!(failures.is_empty(), "{} case(s) bound `only`:\n{}", failures.len(), failures.join("\n"));
}

/// A caller setter is above the default.
#[test]
fn a_setter_is_above_the_default() {
    let dir = TempDir::new().unwrap();
    let path = Route::RootReference.write(
        dir.path(), "kind: sequence\n$schema:\n  who: string(default(ada))\nsequence:\n  - name: show\n    shell: \"echo {{ who }}\"\n", "",
    );
    let source = load(&path);
    let invocation =
        crate::invocation_context::InvocationContext::capture_at(&crate::test_support::snapshot(), dir.path()).unwrap();
    let source_context = invocation.derive_source(&source.resolved_path).unwrap();
    let context = ComposeContext::capture_for_content(dir.path(), "");
    let resolution = source_context.file_resolution_context().clone();
    let plan = crate::composition::sequence::resolve_sequence_plan_with(
        &source, crate::composition::SequenceSourceOptions::new(&resolution).with_compose_context(&context).with_invocation(&invocation),
    ).unwrap().unwrap();
    let graph = build_preflight_graph_with_invocation(
        &plan, &source, context, &invocation, &source_context, Some(&json!({ "who": "grace" })),
    ).unwrap();
    let commands: Vec<&str> = graph.shell_commands.iter().map(|command| command.command.as_str()).collect();
    assert_eq!(commands, ["echo grace"]);
}

/// A value derived from another document value binds as the document
/// prepares it, not as its authored expression text.
#[test]
fn a_shell_row_reads_a_derived_value_as_prepared_on_every_route() {
    let child = "kind: sequence\nname: ada\ngreeting: \"hi {{ name }}\"\nsequence:\n  - name: show\n    shell: \"echo {{ greeting }}\"\n";
    assert_every_case_approves(child, "", "echo hi ada");
}

/// One case's approved exact commands and template authored texts.
type SplitCommands = Result<(Vec<String>, Vec<String>), String>;

/// Every route's approved exact commands and template authored texts.
fn every_case_split(child: &str, root: &str) -> Vec<(String, SplitCommands)> {
    let mut cases = Vec::new();
    for route in ROUTES {
        for build in BUILDS {
            let dir = TempDir::new().unwrap();
            let path = route.write(dir.path(), child, root);
            let result = graph(&path, dir.path(), build)
                .map(|graph| (
                    graph.shell_commands.iter().map(|command| command.command.clone()).collect(),
                    graph.template_candidates.iter().map(|candidate| candidate.authored_command.clone()).collect(),
                ))
                .map_err(|error| error.to_string());
            cases.push((format!("{route:?} / {build:?}"), result));
        }
    }
    cases
}

/// A derived value whose launch-time value may not be the one the command
/// runs with is never frozen into exact bytes: the command is approved as
/// its template and filled when it runs.
fn assert_every_case_stays_late(child: &str, root: &str) {
    let failures: Vec<String> = every_case_split(child, root).into_iter()
        .filter(|(_, result)| !result.as_ref().is_ok_and(|(exact, templates)| {
            !exact.iter().any(|command| command.starts_with("echo hi"))
                && templates.iter().any(|command| command == "echo {{ greeting }}")
        }))
        .map(|(case, result)| format!("{case}: {result:?}"))
        .collect();
    assert!(failures.is_empty(), "{} case(s) bound `greeting` at launch:\n{}", failures.len(), failures.join("\n"));
}

#[test]
fn a_derived_value_reading_a_late_root_stays_late_on_every_route() {
    let child = "kind: sequence\ngreeting: \"hi {{ seq.name }}\"\nsequence:\n  - name: show\n    shell: \"echo {{ greeting }}\"\n";
    assert_every_case_stays_late(child, "");
}

#[test]
fn a_derived_value_reading_a_runtime_written_key_stays_late_on_every_route() {
    let child = "kind: sequence\nname: ada\ngreeting: \"hi {{ name }}\"\nstart:\n  - set:\n      name: bob\nsequence:\n  - name: show\n    shell: \"echo {{ greeting }}\"\n";
    assert_every_case_stays_late(child, "");
}

#[test]
fn a_derived_value_reading_the_environment_stays_late_on_every_route() {
    let child = "kind: sequence\ngreeting: \"hi {{ env.HOME }}\"\nsequence:\n  - name: show\n    shell: \"echo {{ greeting }}\"\n";
    assert_every_case_stays_late(child, "");
}

/// A literal value is unaffected by the derived-value rule.
#[test]
fn a_literal_value_still_binds_exactly_on_every_route() {
    let child = "kind: sequence\ngreeting: hi-ada\nsequence:\n  - name: show\n    shell: \"echo {{ greeting }}\"\n";
    assert_every_case_approves(child, "", "echo hi-ada");
}

/// A value derived from a `$( … )` value is never bound to its launch-time
/// preparation: no exact command carries the substitution's text.
#[test]
fn a_derived_value_reading_a_shell_substitution_is_not_bound_on_every_route() {
    let child = "kind: sequence\nwho: \"$(echo ada)\"\ngreeting: \"hi {{ who }}\"\nsequence:\n  - name: show\n    shell: \"echo {{ greeting }}\"\n";
    let failures: Vec<String> = every_case_split(child, "").into_iter()
        .filter(|(_, result)| !result.as_ref().is_ok_and(|(exact, _)| !exact.iter().any(|command| command.starts_with("echo hi "))))
        .map(|(case, result)| format!("{case}: {result:?}"))
        .collect();
    assert!(failures.is_empty(), "{} case(s) bound `greeting` at launch:\n{}", failures.len(), failures.join("\n"));
}

/// A shell placeholder is typed by the sequence document that owns its
/// command, however the walk reached that document: the launch walk from the
/// invoked file, the reread of the task that references the owner, and the
/// reread of an inline container inside the owner must record one shape, or
/// the reread refuses a command nothing changed. See
/// `claudine/docs/topics/pre-flight-checks.md` (*Sequence Execution*).
mod shell_schema_owner {
    use darkmatter::markdown::compose::shell_expansion::template::{ModeRequirement, ShellCandidate, ShellPreApprovals};

    use super::*;
    use crate::composition::error::ShellApprovalFailure;
    use crate::composition::preflight::resolve_graph_shell_approvals;
    use crate::harness::shell::ShellApprovalOptions;
    use crate::harness::shell::test_support::{user_permissions, write_shell_rules};
    use crate::invocation_context::InvocationContext;

    pub(super) const INNER: &str = "echo inner {{ input }}";

    /// Where the owner (`sub/nested.yaml`, or the file it hands the task to)
    /// authors the later command.
    #[derive(Clone, Copy, Debug)]
    pub(super) enum Site {
        /// In an inline `sequence:` list.
        InlineList,
        /// In the `success` event of an inline container with no tasks.
        SuccessEvent,
        /// As a leg of an inline `group:`.
        GroupLeg,
        /// In a whole sequence file that declares the owner's schema itself.
        Extracted,
        /// In rows selected as data from a file whose own `$schema` says
        /// `string`; the enclosing owner still types them.
        SelectedRows,
        /// In a `kind: task` file, which belongs to no sequence document.
        TaskFile,
        /// As a leg of a `kind: group` file, which belongs to none either.
        GroupFile,
        /// In the `success` event of a whole Markdown sequence document that
        /// declares the owner's schema in its frontmatter. Its rows are data
        /// for its body, so an event is where it authors a command.
        ExtractedMarkdown,
    }

    #[derive(Clone, Copy, Debug)]
    pub(super) struct Layout {
        pub site: Site,
        /// The owner names `./files.schema.yaml` instead of an inline mapping.
        pub schema_file: bool,
        /// The root's first task is guarded off instead of running.
        pub skipped_first: bool,
        /// The shell leaf carries `when: input`.
        pub guarded: bool,
    }

    impl Layout {
        pub(super) const fn at(site: Site) -> Self {
            Self { site, schema_file: false, skipped_first: false, guarded: false }
        }

        fn owner_schema(self) -> &'static str {
            if self.schema_file { "$schema: ./files.schema.yaml\n" } else { "$schema:\n  input: file(required)\n" }
        }

        fn write(self, dir: &Path, input: &Path) -> PathBuf {
            let schema = self.owner_schema();
            let guard = if self.guarded { "        when: input\n" } else { "" };
            let tasks = match self.site {
                Site::InlineList => format!("  - name: inline\n    sequence:\n      - name: inner\n        shell: \"{INNER}\"\n{guard}"),
                Site::SuccessEvent => format!("  - name: inline\n    sequence: []\n    success:\n      - shell: \"{INNER}\"\n"),
                Site::GroupLeg => format!("  - name: inline\n    group:\n      name: G\n      tasks:\n        - name: inner\n          shell: \"{INNER}\"\n"),
                Site::Extracted => {
                    write(dir, "sub/inline.yaml", &format!("kind: sequence\n{schema}sequence:\n  - name: inner\n    shell: \"{INNER}\"\n"));
                    "  - name: inline\n    sequence: ./inline.yaml\n".to_string()
                }
                Site::SelectedRows => {
                    write(dir, "sub/rows.yaml", &format!("$schema: {{input: 'string(required)'}}\nrows:\n  - name: inner\n    shell: \"{INNER}\"\n"));
                    "  - name: inline\n    sequence: './rows.yaml -> rows'\n".to_string()
                }
                Site::GroupFile => {
                    write(dir, "sub/legs.group.yaml", &format!("kind: group\nname: G\ntasks:\n  - name: inner\n    shell: \"{INNER}\"\n"));
                    "  - name: inline\n    group: ./legs.group.yaml\n".to_string()
                }
                Site::ExtractedMarkdown => {
                    write(dir, "sub/inline.md", &format!("---\nkind: sequence\n{schema}sequence:\n  - name: row\nsuccess:\n  - shell: \"{INNER}\"\n---\n\nSummarize the run.\n"));
                    "  - name: inline\n    sequence: ./inline.md\n".to_string()
                }
                Site::TaskFile => {
                    write(dir, "sub/inner.task.yaml", &format!("kind: task\nshell: \"{INNER}\"\n"));
                    "  - name: inline\n    task: ./inner.task.yaml\n".to_string()
                }
            };
            if self.schema_file {
                write(dir, "sub/files.schema.yaml", "kind: schema\n$schema:\n  input: file(required)\n");
                // A reference resolved beside the invoked file would read this one.
                write(dir, "files.schema.yaml", "kind: schema\n$schema:\n  input: string(required)\n");
            }
            write(dir, "sub/nested.yaml", &format!("kind: sequence\n{schema}sequence:\n{tasks}"));
            let first_guard = if self.skipped_first { "    when: \"false\"\n" } else { "" };
            let input = input.display().to_string().replace('\'', "''");
            write(dir, "root.yaml", &format!(
                "kind: sequence\n$schema:\n  input: string(required)\ninput: '{input}'\nsequence:\n  - name: first\n    shell: \"echo first\"\n{first_guard}  - name: nested\n    sequence: ./sub/nested.yaml\n"
            ))
        }
    }

    /// One launch of a layout: its live graph and what a container start
    /// needs to reread a nested source.
    pub(super) struct Launch {
        _dir: TempDir,
        pub input: PathBuf,
        pub graph: PreflightGraph,
        invocation: InvocationContext,
        context: ComposeContext,
    }

    /// The authored command's candidate at each point approval reads it.
    pub(super) struct Stages {
        pub initial: ShellCandidate,
        /// The reread when the root's `nested` task starts.
        pub outer: ShellCandidate,
        /// The reread when the owner's `inline` container starts; `None`
        /// where `inline` is not a container.
        pub inner: Option<ShellCandidate>,
    }

    impl Stages {
        pub(super) fn all(&self) -> Vec<(&'static str, &ShellCandidate)> {
            let mut all = vec![("the launch walk", &self.initial), ("the reread of `nested`", &self.outer)];
            if let Some(inner) = &self.inner {
                all.push(("the reread of `inline`", inner));
            }
            all
        }
    }

    pub(super) fn hole(candidate: &ShellCandidate) -> String {
        let template = candidate.template.as_ref().expect("the command is a valid template");
        template.placeholders().next().expect("the command has a placeholder").typing.approval.text().to_string()
    }

    fn authored(graph: &PreflightGraph, stage: &str) -> ShellCandidate {
        let found: Vec<&ShellCandidate> =
            graph.template_candidates.iter().filter(|candidate| candidate.authored_command == INNER).collect();
        let [candidate] = found.as_slice() else {
            panic!("{stage} must find `{INNER}` once, found {}: {:?}", found.len(), graph.template_candidates);
        };
        (*candidate).clone()
    }

    impl Launch {
        pub(super) fn of(layout: Layout) -> Self {
            let dir = TempDir::new().unwrap();
            let input = write(dir.path(), "input.md", "# input\n");
            let root = layout.write(dir.path(), &input);
            let graph = graph(&root, dir.path(), Build::AfterDiscovery)
                .unwrap_or_else(|error| panic!("{layout:?} must build its launch graph: {error}"));
            let invocation = InvocationContext::capture_at(&crate::test_support::snapshot(), dir.path()).unwrap();
            let context = ComposeContext::capture_for_content(dir.path(), "");
            Self { _dir: dir, input, graph, invocation, context }
        }

        /// The caller view a container start folds into its child: the
        /// root's values, with the supplied absolute input.
        fn state(&self) -> EffectiveState {
            let values = json!({ "input": self.input.display().to_string() });
            let Value::Object(values) = values else { unreachable!() };
            reapproval::early_binding_state(&SharedFrontmatter::from(values), self.context.clone()).unwrap()
        }

        fn resolution(&self, task: &PreflightTask) -> biscuit_file::FileResolutionContext {
            self.invocation.derive_source(&task.origin_path).unwrap().file_resolution_context().clone()
        }

        /// Reread `task`'s container as its start does, at its recorded
        /// position.
        fn reread(&self, task: &PreflightTask, stage: &str) -> (Option<PreflightSequence>, PreflightGraph) {
            let (state, resolution) = (self.state(), self.resolution(task));
            let result = match &task.action {
                PreflightAction::Sequence(frozen) => prepare_nested_sequence(
                    task, frozen, &state, Map::new(), self.context.clone(), &resolution, false,
                    self.graph.nested_sources(), Some(&self.invocation),
                ).map(|(fresh, graph)| (Some(fresh), graph)),
                PreflightAction::Group(frozen) => prepare_nested_group(
                    task, frozen, &state, self.context.clone(), &resolution, self.graph.nested_sources(), Some(&self.invocation),
                ).map(|(_, graph)| (None, graph)),
                other => panic!("{stage} needs a container, got {other:?}"),
            };
            result.unwrap_or_else(|error| panic!("{stage} must prepare: {error}"))
        }

        pub(super) fn stages(&self) -> Stages {
            let initial = authored(&self.graph, "the launch walk");
            let nested = self.graph.steps[1].task.as_ref().expect("the root's second step is a task");
            let (outer, reread) = self.reread(nested, "the reread of `nested`");
            let outer = outer.expect("`nested` is a sequence");
            let inline = outer.steps[0].task.as_ref().expect("the owner's first step is a task");
            let inner = matches!(inline.action, PreflightAction::Sequence(_) | PreflightAction::Group(_))
                .then(|| authored(&self.reread(inline, "the reread of `inline`").1, "the reread of `inline`"));
            Stages { initial, outer: authored(&reread, "the reread of `nested`"), inner }
        }

        /// An approval of everything the launch walk found: each resolved
        /// command, and each template as the shape that walk typed.
        pub(super) fn approved_at_launch(&self) -> ShellPreApprovals {
            let mut approved = ShellPreApprovals::new();
            for command in &self.graph.shell_commands {
                approved.insert_exact(command.command.clone());
            }
            for candidate in &self.graph.template_candidates {
                if let Some(shape) = candidate.shape() {
                    approved.insert_template(shape);
                }
            }
            approved
        }

        /// Approve the launch graph against saved `rules`, with no handler.
        pub(super) fn approve(&self, rules: &str) -> Result<ShellPreApprovals, CompositionError> {
            let policy = TempDir::new().unwrap();
            write_shell_rules(policy.path(), rules);
            let options = ShellApprovalOptions { permissions: user_permissions(policy.path(), &[]), ..Default::default() };
            resolve_graph_shell_approvals(&self.graph, &options, &|reference| {
                panic!("the layout has no prompt task, but one referenced {}", reference.path.display())
            }, None)
            .map(|result| result.approved_commands)
        }
    }

    /// Every stage types `input` as `expected`, records one shape, and is
    /// covered by what the launch approved.
    pub(super) fn assert_typed(layout: Layout, expected: &str) -> (Launch, Stages) {
        let launch = Launch::of(layout);
        let stages = launch.stages();
        for (stage, candidate) in stages.all() {
            assert_eq!(candidate.requirement, ModeRequirement::TemplateRequired, "{layout:?}: {stage} must require a template");
            assert_eq!(
                hole(candidate), expected,
                "{layout:?}: {stage} must type `input` as `{expected}` in `{INNER}`"
            );
        }
        let shape = stages.initial.shape().expect("a placeholder command has a shape");
        let approved = launch.approved_at_launch();
        for (stage, candidate) in stages.all() {
            assert_eq!(candidate.shape().as_ref(), Some(&shape), "{layout:?}: {stage} must record the launch walk's shape");
            assert!(candidate.authorized_by(&approved), "{layout:?}: {stage} must be covered by the launch approval {approved:?}");
        }
        (launch, stages)
    }

    pub(super) fn unavailable_command(error: CompositionError) -> String {
        match error {
            CompositionError::ShellApprovalUnavailable { command, failure: ShellApprovalFailure::NoHandler, .. } => command,
            other => panic!("expected a no-handler approval failure, got {other:?}"),
        }
    }
}

use shell_schema_owner::{INNER, Launch, Layout, Site, assert_typed, unavailable_command};

#[test]
fn shell_schema_owner_initial_and_reread_agree() {
    assert_typed(Layout::at(Site::InlineList), "file");
}

/// The owner's `$schema` reference resolves beside the owner, and the leaf's
/// own guard reads the same declaration.
#[test]
fn shell_schema_owner_schema_file_resolves_beside_the_owner() {
    assert_typed(Layout { schema_file: true, guarded: true, ..Layout::at(Site::InlineList) }, "file");
}

/// A task's position is static: a predecessor that will not run changes
/// neither the template requirement nor the type.
#[test]
fn shell_schema_owner_skipped_predecessor_keeps_the_declared_type() {
    assert_typed(Layout { skipped_first: true, ..Layout::at(Site::InlineList) }, "file");
}

#[test]
fn shell_schema_owner_types_an_empty_containers_success_shell() {
    assert_typed(Layout::at(Site::SuccessEvent), "file");
}

/// The group's own reread, which its start skips while its sources are
/// unchanged, must agree with the launch walk when it does run.
#[test]
fn shell_schema_owner_types_an_inline_group_leg() {
    assert_typed(Layout::at(Site::GroupLeg), "file");
}

/// Moving an inline list into a whole sequence file with the same governing
/// schema changes nothing about its approval.
#[test]
fn shell_schema_owner_inline_and_extracted_lists_agree() {
    let (extracted_launch, extracted) = assert_typed(Layout::at(Site::Extracted), "file");
    let (inline_launch, inline) = assert_typed(Layout::at(Site::InlineList), "file");

    assert_eq!(extracted.initial.shape(), inline.initial.shape());
    for (stage, candidate) in extracted.all() {
        assert!(candidate.authorized_by(&inline_launch.approved_at_launch()), "extracted, {stage}: covered by the inline list's approval");
    }
    for (stage, candidate) in inline.all() {
        assert!(candidate.authorized_by(&extracted_launch.approved_at_launch()), "inline, {stage}: covered by the extracted list's approval");
    }
}

/// Rows selected as data are typed by the sequence document that selects
/// them; the `$schema` beside the rows belongs to list admission.
#[test]
fn shell_schema_owner_selected_rows_take_the_owners_type() {
    assert_typed(Layout::at(Site::SelectedRows), "file");
}

/// A `kind: task` file enters no sequence document, so the referencing
/// owner's declaration does not type its command.
#[test]
fn shell_schema_owner_standalone_task_file_falls_back_to_string() {
    let (_, stages) = assert_typed(Layout::at(Site::TaskFile), "string");
    assert!(stages.inner.is_none(), "a task file's shell leaf is not a container");
}

/// A group file is reusable outside any sequence document, as a task file
/// is: its legs are untyped on the launch walk and on both rereads.
#[test]
fn shell_schema_owner_group_file_falls_back_to_string() {
    let (_, stages) = assert_typed(Layout::at(Site::GroupFile), "string");
    assert!(stages.inner.is_some(), "the group's own reread is one of the stages");
}

/// A Markdown sequence document types its own commands as a data document
/// does.
#[test]
fn shell_schema_owner_markdown_document_types_its_event_shell() {
    let (_, stages) = assert_typed(Layout::at(Site::ExtractedMarkdown), "file");
    assert!(stages.inner.is_some(), "the document's own reread is one of the stages");
}

/// A root `sequence:` reference enters the referenced document, whose own
/// declaration types its rows; the invoking document's does not.
#[test]
fn shell_schema_owner_root_reference_types_rows_by_the_referenced_document() {
    let dir = TempDir::new().unwrap();
    let input = write(dir.path(), "input.md", "# input\n").display().to_string().replace('\'', "''");
    write(dir.path(), "sub/nested.yaml", &format!(
        "kind: sequence\n$schema:\n  input: file(required)\ninput: '{input}'\nsequence:\n  - name: first\n    shell: \"echo first\"\n  - name: inner\n    shell: \"{INNER}\"\n"
    ));
    let root = write(dir.path(), "root.yaml", &format!(
        "kind: sequence\n$schema:\n  input: string(required)\ninput: '{input}'\nsequence: ./sub/nested.yaml\n"
    ));

    let graph = graph(&root, dir.path(), Build::AfterDiscovery).unwrap();

    let typed = |command: &str| {
        let found: Vec<_> = graph.template_candidates.iter().filter(|candidate| candidate.authored_command == command).collect();
        let [candidate] = found.as_slice() else { panic!("`{command}` once in {:?}", graph.template_candidates) };
        shell_schema_owner::hole(candidate)
    };
    assert_eq!(typed(INNER), "file", "the referenced document types its own rows");
}

/// A saved broad rule covers the typed command, and the run records the
/// declared shape, which is what each reread is then checked against.
#[test]
fn shell_schema_owner_broad_string_rule_records_the_file_shape() {
    let launch = Launch::of(Layout::at(Site::InlineList));

    let approved = launch.approve("exact echo first\ntemplate echo inner {{ string }}\n")
        .expect("the broad rule covers the later template");

    let recorded: Vec<String> = approved.templates().map(|shape| shape.canonical_text()).collect();
    assert_eq!(recorded, ["echo inner {{ file }}"], "the approval must record the declared shape of `{INNER}`");
    for (stage, candidate) in launch.stages().all() {
        assert!(candidate.authorized_by(&approved), "{stage} must be covered by the recorded approval {approved:?}");
    }
}

/// A later task is never approved as resolved bytes: exact rules for the
/// first command and the inner command's current text leave the template
/// unapproved at the gate that precedes every task.
#[test]
fn shell_schema_owner_exact_rules_never_cover_the_later_template() {
    let launch = Launch::of(Layout::at(Site::InlineList));

    let error = launch.approve(&format!("exact echo first\nexact echo inner {}\n", launch.input.display()))
        .expect_err("an exact rule must not cover a later template");

    assert_eq!(unavailable_command(error), INNER);
    assert!(launch.graph.approved_shell_commands().is_none_or(|approved| approved.is_empty()), "nothing is approved for the run");
}

/// The layers a root's plan is filled under once its `initialize` wrote
/// `writes` (as the CLI's `RootPlanRequest::layers` builds them): the
/// writes share the setters' overrides, as runtime data.
fn layers_with_root_writes(
    launch: &biscuit_file::FileResolutionContext, setters: serde_json::Value, writes: serde_json::Value,
) -> crate::composition::CallerInputLayers {
    use darkmatter::markdown::compose::SourceTier;
    let mut layers = crate::composition::CallerInputLayers::from_caller_overrides(Some(setters.clone()), launch.clone());
    layers.invocation = Some(crate::composition::InvocationInputLayers::from_layers(&layers));
    let mut values = setters.as_object().cloned().unwrap_or_default();
    layers.value_tiers.extend(values.keys().map(|key| (key.clone(), SourceTier::Invocation)));
    for (key, value) in writes.as_object().unwrap() {
        values.insert(key.clone(), value.clone());
        layers.caller_input_records.remove(key);
        layers.value_tiers.insert(key.clone(), SourceTier::Runtime);
        layers.data_override_keys.insert(key.clone());
        layers.value_suppliers.insert(key.clone(), crate::composition::runtime_set_supplier());
    }
    layers.set_overrides = Some(serde_json::Value::Object(values));
    layers
}

/// The exact commands a root `sequence: child.yaml` approves when the root
/// reaches pre-flight having written `writes`, with `setters` on the command.
fn root_reference_commands(child: &str, setters: serde_json::Value, writes: serde_json::Value) -> Vec<String> {
    let dir = TempDir::new().unwrap();
    let path = Route::RootReference.write(dir.path(), child, "rank: 9\ninitialize: [{ set: { rank: 8, colour: red } }]\n");
    let source = load(&path);
    let invocation =
        crate::invocation_context::InvocationContext::capture_at(&crate::test_support::snapshot(), dir.path()).unwrap();
    let source_context = invocation.derive_source(&source.resolved_path).unwrap();
    let context = ComposeContext::capture_for_content(dir.path(), "");
    let resolution = source_context.file_resolution_context().clone();
    let layers = layers_with_root_writes(&resolution, setters, writes);
    let plan = crate::composition::sequence::resolve_sequence_plan_with(
        &source, crate::composition::SequenceSourceOptions::new(&resolution).with_compose_context(&context).with_invocation(&invocation),
    ).unwrap().unwrap();
    let inventory = discover_sequence_inputs(
        &source,
        InputDiscoveryOptions::new(&resolution, &context).with_caller_layers(&layers).with_invocation(&invocation, &source_context),
    ).unwrap();
    let graph = build_preflight_graph_after_discovery(&plan, &source, context, &invocation, &source_context, Some(&layers), &inventory).unwrap();
    graph.shell_commands.iter().map(|command| command.command.clone()).collect()
}

const RANKED_ROWS: &str = "kind: sequence\nrank: 1\nsequence:\n  - name: show\n    shell: \"echo {{ rank }} {{ colour }}\"\n";

/// The root's `initialize` writes are the state a root-referenced document
/// inherits: its own `rank` outranks the root's, and the `colour` it leaves
/// unset is the root's.
#[test]
fn a_root_reference_binds_its_own_value_over_a_root_initialize_write() {
    assert_eq!(root_reference_commands(RANKED_ROWS, json!({}), json!({ "rank": 8, "colour": "red" })), ["echo 1 red"]);
}

/// A command-line setter still outranks the referenced document's value.
#[test]
fn a_root_reference_binds_a_setter_over_its_own_value() {
    assert_eq!(root_reference_commands(RANKED_ROWS, json!({ "rank": 3 }), json!({ "colour": "red" })), ["echo 3 red"]);
}
