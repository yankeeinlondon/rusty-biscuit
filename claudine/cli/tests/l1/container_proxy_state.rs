//! A `proxy` made by a nested sequence or a group hands its target the
//! calling container's state as that container's own scope recorded it,
//! exactly as a `prep` from the same event does: every inherited value keeps
//! its supplier (so a relative file resolves beside the document that wrote
//! it), a value the container authored keeps its live-state rank over a
//! received fallback, and an explicit relative path in the action's `with:`
//! resolves beside the file holding the `proxy`, never beside the target.
//! This holds for both targets (a prompt document and an approved sequence)
//! and wherever the container is declared: a referenced sequence, an inline
//! group, a group file, a catalog group, or a `kind: task` file.
//!
//! Every folder holds a `spec.md` (and the root and `sub/` a `notes.md`)
//! with distinct contents, so a file resolved beside the wrong document
//! names itself in the prompt.

use std::fs;

use crate::common::{CliProcessFixture, launch_recorder, strip_ansi};

/// A prompt that reads the inherited `brief` as a file.
const LEAF: &str = "---\n$schema:\n  brief: file\n---\n::file {{ brief }}\n";

/// A prompt that reads each leaf of `inputs` as a file.
const MAPPING_LEAF: &str = "---\n$schema:\n  inputs:\n    spec: file\n    notes: file\n---\n::file {{ inputs.spec }}\n\n::file {{ inputs.notes }}\n";

/// A prompt that authors `topic` and declares a fallback for it.
const TOPIC_TARGET: &str = "---\ntopic: child\ndefault-values:\n  topic: fallback\n---\nTOPIC=[{{ topic }}]\n";

/// A prompt that declares only a fallback for `topic`.
const FALLBACK_TARGET: &str = "---\ndefault-values:\n  topic: fallback\n---\nTOPIC=[{{ topic }}]\n";

/// A prompt declaring the nearer fallback that preps a reader of `topic`.
const MIDDLE: &str = "---\ndefault-values:\n  topic: middle-default\ninitialize: [{ prep: ./reads.md }]\n---\nMiddle\n";

const READS: &str = "TOPIC=[{{ topic }}]\n";

/// Where the container whose lifecycle makes the call is declared. Every
/// declaration but [`Shape::Root`] lives under `sub/`.
#[derive(Clone, Copy)]
enum Shape {
    /// The root sequence itself.
    Root,
    /// `sub/child.yaml`, a sequence the root references.
    Nested,
    /// A group inline in `sub/child.yaml`.
    InlineGroup,
    /// `sub/group.yaml`, a `kind: group` file the root references.
    GroupFile,
    /// Group `g` of `sub/groups.yaml`, a catalog the root selects from.
    CatalogGroup,
    /// An inline sequence in `sub/task.yaml`, a `kind: task` file.
    TaskSequence,
    /// An inline group in `sub/task.yaml`, a `kind: task` file.
    TaskGroup,
}

/// What the call reaches: a prompt document, or the approved sequence
/// `deep/target.yaml`, whose one task composes that prompt.
#[derive(Clone, Copy)]
enum Target {
    Prompt(&'static str, &'static str),
    Sequence(&'static str, &'static str),
}

struct Case {
    shape: Shape,
    target: Target,
    verb: &'static str,
    event: &'static str,
    with: Option<&'static str>,
    root: &'static str,
    child: &'static str,
    stack: Option<&'static str>,
    files: Vec<(&'static str, &'static str)>,
    setters: Vec<&'static str>,
}

impl Case {
    fn new(shape: Shape, target: Target) -> Self {
        Self {
            shape, target, verb: "proxy", event: "initialize", with: None, root: "", child: "",
            stack: None, files: Vec::new(), setters: Vec::new(),
        }
    }

    fn event(mut self, event: &'static str) -> Self { self.event = event; self }
    fn prep(mut self) -> Self { self.verb = "prep"; self }
    fn with(mut self, with: &'static str) -> Self { self.with = Some(with); self }
    fn root(mut self, root: &'static str) -> Self { self.root = root; self }
    fn child(mut self, child: &'static str) -> Self { self.child = child; self }
    /// Replace the generated event stack: `{call}` stands for the call.
    fn stack(mut self, stack: &'static str) -> Self { self.stack = Some(stack); self }
    fn file(mut self, path: &'static str, text: &'static str) -> Self { self.files.push((path, text)); self }
    fn setter(mut self, setter: &'static str) -> Self { self.setters.push(setter); self }

    fn dir(&self) -> &'static str {
        match self.shape { Shape::Root => "", _ => "sub/" }
    }

    /// The approval row that makes the target known to pre-flight without
    /// running it, and the call's target reference.
    fn approval_and_target(&self) -> (String, &'static str) {
        match self.target {
            Target::Prompt(name, _) => (format!("{{ name: approved, when: 'false', compose: ./{name} }}"), name),
            Target::Sequence(..) => ("{ name: approved, when: 'false', sequence: ./deep/target.yaml }".into(), "deep/target.yaml"),
        }
    }

    /// The lifecycle lines, indented by `indent`.
    fn lifecycle(&self, target: &str, indent: &str) -> String {
        let call = match self.with {
            Some(with) => format!("{{ {}: {{ target: ./{target}, with: {with} }} }}", self.verb),
            None => format!("{{ {}: ./{target} }}", self.verb),
        };
        let stack = match self.stack {
            Some(stack) => stack.replace("{call}", &call),
            None => format!("{}: [{call}]\n", self.event),
        };
        stack.lines().map(|line| format!("{indent}{line}\n")).collect()
    }

    fn documents(&self) -> Vec<(String, String)> {
        let (approval, target) = self.approval_and_target();
        let root = |rows: &str| format!("kind: sequence\n{}sequence:\n  - {rows}\n", self.root);
        let mut documents = match self.shape {
            Shape::Root => vec![(
                "root.yaml".into(),
                format!("kind: sequence\n{}{}sequence:\n  - {approval}\n", self.root, self.lifecycle(target, "")),
            )],
            Shape::Nested => vec![
                ("root.yaml".into(), root("{ name: nested, sequence: ./sub/child.yaml }")),
                ("sub/child.yaml".into(), format!("kind: sequence\n{}{}sequence:\n  - {approval}\n", self.child, self.lifecycle(target, ""))),
            ],
            Shape::InlineGroup => vec![
                ("root.yaml".into(), root("{ name: nested, sequence: ./sub/child.yaml }")),
                ("sub/child.yaml".into(), format!(
                    "kind: sequence\n{}sequence:\n  - name: g\n    group:\n      name: g\n{}      tasks:\n        - {approval}\n",
                    self.child, self.lifecycle(target, "      "),
                )),
            ],
            Shape::GroupFile => vec![
                ("root.yaml".into(), root("{ name: g, group: ./sub/group.yaml }")),
                ("sub/group.yaml".into(), format!("kind: group\nname: g\n{}tasks:\n  - {approval}\n", self.lifecycle(target, ""))),
            ],
            Shape::CatalogGroup => vec![
                ("root.yaml".into(), root("{ name: g, group: g@./sub/groups.yaml }")),
                ("sub/groups.yaml".into(), format!(
                    "kind: group-catalog\ngroups:\n  - name: g\n{}    tasks:\n      - {approval}\n", self.lifecycle(target, "    "),
                )),
            ],
            Shape::TaskSequence => vec![
                ("root.yaml".into(), root("{ name: t, task: ./sub/task.yaml }")),
                ("sub/task.yaml".into(), format!("kind: task\n{}sequence:\n  - {approval}\n", self.lifecycle(target, ""))),
            ],
            Shape::TaskGroup => vec![
                ("root.yaml".into(), root("{ name: t, task: ./sub/task.yaml }")),
                ("sub/task.yaml".into(), format!("kind: task\ngroup:\n{}  tasks:\n    - {approval}\n", self.lifecycle(target, "  "))),
            ],
        };
        let dir = self.dir();
        let (name, text) = match self.target {
            Target::Prompt(name, text) => (name, text),
            Target::Sequence(name, text) => {
                documents.push((
                    format!("{dir}deep/target.yaml"),
                    format!("kind: sequence\nsequence:\n  - {{ name: leaf, compose: ../{name} }}\n"),
                ));
                (name, text)
            }
        };
        documents.push((format!("{dir}{name}"), text.into()));
        documents.extend(self.files.iter().map(|(path, text)| (format!("{dir}{path}"), (*text).to_string())));
        documents
    }

    /// Run `claudine sequence --claude --yolo root.yaml` with a recording
    /// `claude` stub; the run must succeed. Returns the prompts in launch
    /// order.
    fn run(&self, name: &str) -> Vec<String> {
        let fixture = CliProcessFixture::named(&format!("container-proxy-{name}"));
        fixture.seed_user_config();
        let shared = [
            ("spec.md", "ROOT-SPEC\n"),
            ("notes.md", "ROOT-NOTES\n"),
            ("deep/spec.md", "TARGET-SPEC\n"),
            ("sub/spec.md", "CHILD-SPEC\n"),
            ("sub/notes.md", "CHILD-NOTES\n"),
            ("sub/deep/spec.md", "TARGET-SPEC\n"),
        ];
        let documents = self.documents();
        let all = shared.iter().map(|(path, text)| (*path, *text))
            .chain(documents.iter().map(|(path, text)| (path.as_str(), text.as_str())));
        for (file, text) in all {
            let path = fixture.cwd().join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let recordings = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
        let output = fixture.command().args(["sequence", "--claude", "--yolo"])
            .arg(fixture.cwd().join("root.yaml")).args(&self.setters).output().unwrap();
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        let prompts: Vec<String> = launch_recorder::prompts(&recordings).iter().map(|prompt| prompt.trim().to_string()).collect();
        assert_eq!(output.status.code(), Some(0), "prompts: {prompts:?}\nstderr:\n{stderr}");
        prompts
    }
}

const PROMPT: Target = Target::Prompt("leaf.md", LEAF);
const SEQUENCE: Target = Target::Sequence("leaf.md", LEAF);
const ROOT_BRIEF: &str = "brief: ./spec.md\n";
const EXPLICIT: &str = "{ brief: ./spec.md }";

macro_rules! cases {
    ($($(#[$meta:meta])* $test:ident: $case:expr => $expected:expr;)*) => {$(
        $(#[$meta])*
        #[test]
        fn $test() {
            let seen = $case.run(stringify!($test));
            assert_eq!(seen, $expected);
        }
    )*};
}

/// Inherited file values keep their supplier: the root's `brief` resolves
/// beside the root wherever the container is declared.
mod suppliers {
    use super::*;

    cases! {
        /// R3-F1.1
        nested_prompt_initialize: Case::new(Shape::Nested, PROMPT).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.1
        nested_prompt_start: Case::new(Shape::Nested, PROMPT).root(ROOT_BRIEF).event("start") => ["ROOT-SPEC"];
        /// R3-F1.1
        nested_prompt_success: Case::new(Shape::Nested, PROMPT).root(ROOT_BRIEF).event("success") => ["ROOT-SPEC"];
        /// R3-F1.2
        nested_sequence: Case::new(Shape::Nested, SEQUENCE).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.8
        inline_group_prompt: Case::new(Shape::InlineGroup, PROMPT).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.9
        inline_group_sequence: Case::new(Shape::InlineGroup, SEQUENCE).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.11
        root_prompt_omitted: Case::new(Shape::Root, PROMPT).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.11
        root_prompt_explicit: Case::new(Shape::Root, PROMPT).with(EXPLICIT) => ["ROOT-SPEC"];
        /// R3-F1.12
        nested_child_authors_same_string: Case::new(Shape::Nested, PROMPT).root(ROOT_BRIEF).child(ROOT_BRIEF) => ["CHILD-SPEC"];
        /// R3-F1.12
        nested_child_authors_alone: Case::new(Shape::Nested, PROMPT).child(ROOT_BRIEF) => ["CHILD-SPEC"];
        /// R3-F1.13
        nested_child_runtime_write: Case::new(Shape::Nested, PROMPT).root(ROOT_BRIEF)
            .stack("start:\n  - set: { brief: ./spec.md }\n  - {call}\n") => ["CHILD-SPEC"];
        /// R3-F1.21
        group_file_prompt: Case::new(Shape::GroupFile, PROMPT).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.21
        group_file_sequence: Case::new(Shape::GroupFile, SEQUENCE).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.21
        catalog_group_prompt: Case::new(Shape::CatalogGroup, PROMPT).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.21
        catalog_group_sequence: Case::new(Shape::CatalogGroup, SEQUENCE).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.23
        task_sequence_prompt: Case::new(Shape::TaskSequence, PROMPT).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.23
        task_sequence_sequence: Case::new(Shape::TaskSequence, SEQUENCE).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.23
        task_group_prompt: Case::new(Shape::TaskGroup, PROMPT).root(ROOT_BRIEF) => ["ROOT-SPEC"];
        /// R3-F1.23
        task_group_sequence: Case::new(Shape::TaskGroup, SEQUENCE).root(ROOT_BRIEF) => ["ROOT-SPEC"];
    }

    /// R3-F1.3: a mapping the root and the child each wrote a leaf of keeps
    /// each leaf's supplier.
    #[test]
    fn nested_prompt_mapping() {
        let case = Case::new(Shape::Nested, Target::Prompt("leaf.md", MAPPING_LEAF))
            .root("inputs:\n  spec: ./spec.md\n").child("inputs:\n  notes: ./notes.md\n");
        let seen = case.run("nested_prompt_mapping");
        assert_eq!(seen.len(), 1, "{seen:?}");
        assert!(seen[0].contains("ROOT-SPEC") && seen[0].contains("CHILD-NOTES"), "{seen:?}");
    }
}

/// An explicit relative path in the call's own `with:` resolves beside the
/// file holding the call, whichever target it reaches.
mod explicit_inputs {
    use super::*;

    cases! {
        /// R3-F1.5
        nested_sequence: Case::new(Shape::Nested, SEQUENCE).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.6
        inline_group_sequence: Case::new(Shape::InlineGroup, SEQUENCE).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.7
        nested_prompt_beside: Case::new(Shape::Nested, PROMPT).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.7
        nested_prompt_parent: Case::new(Shape::Nested, PROMPT).with("{ brief: ../spec.md }") => ["ROOT-SPEC"];
        /// R3-F1.10
        inline_group_prompt: Case::new(Shape::InlineGroup, PROMPT).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.22
        group_file_sequence: Case::new(Shape::GroupFile, SEQUENCE).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.22
        catalog_group_sequence: Case::new(Shape::CatalogGroup, SEQUENCE).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.24
        task_sequence_sequence: Case::new(Shape::TaskSequence, SEQUENCE).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.24
        task_group_sequence: Case::new(Shape::TaskGroup, SEQUENCE).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.26
        group_file_prompt: Case::new(Shape::GroupFile, PROMPT).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.26
        catalog_group_prompt: Case::new(Shape::CatalogGroup, PROMPT).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.26
        task_sequence_prompt: Case::new(Shape::TaskSequence, PROMPT).with(EXPLICIT) => ["CHILD-SPEC"];
        /// R3-F1.26
        task_group_prompt: Case::new(Shape::TaskGroup, PROMPT).with(EXPLICIT) => ["CHILD-SPEC"];
    }
}

/// R3-F1.25: a `prep` to a sequence from the same external declarations
/// sends the same state a `proxy` does.
mod prep_controls {
    use super::*;

    cases! {
        group_file_inherited: Case::new(Shape::GroupFile, SEQUENCE).prep().root(ROOT_BRIEF) => ["ROOT-SPEC"];
        group_file_explicit: Case::new(Shape::GroupFile, SEQUENCE).prep().with(EXPLICIT) => ["CHILD-SPEC"];
        catalog_group_inherited: Case::new(Shape::CatalogGroup, SEQUENCE).prep().root(ROOT_BRIEF) => ["ROOT-SPEC"];
        catalog_group_explicit: Case::new(Shape::CatalogGroup, SEQUENCE).prep().with(EXPLICIT) => ["CHILD-SPEC"];
        task_sequence_inherited: Case::new(Shape::TaskSequence, SEQUENCE).prep().root(ROOT_BRIEF) => ["ROOT-SPEC"];
        task_sequence_explicit: Case::new(Shape::TaskSequence, SEQUENCE).prep().with(EXPLICIT) => ["CHILD-SPEC"];
        task_group_inherited: Case::new(Shape::TaskGroup, SEQUENCE).prep().root(ROOT_BRIEF) => ["ROOT-SPEC"];
        task_group_explicit: Case::new(Shape::TaskGroup, SEQUENCE).prep().with(EXPLICIT) => ["CHILD-SPEC"];
    }
}

/// A value the container authored keeps its live-state rank over a received
/// fallback; one it only took from a fallback stays a fallback.
mod fallbacks {
    use super::*;

    const PARENT_DEFAULT: &str = "default-values:\n  topic: parent-default\n";
    const MIDDLE_TARGET: Target = Target::Prompt("middle.md", MIDDLE);

    cases! {
        /// R3-F1.4
        nested_authored_differs: Case::new(Shape::Nested, MIDDLE_TARGET).file("reads.md", READS)
            .root(PARENT_DEFAULT).child("topic: child-authored\n") => ["TOPIC=[child-authored]", "Middle"];
        /// R3-F1.4
        nested_authored_equals: Case::new(Shape::Nested, MIDDLE_TARGET).file("reads.md", READS)
            .root(PARENT_DEFAULT).child("topic: parent-default\n") => ["TOPIC=[parent-default]", "Middle"];
        /// R3-F1.14
        nested_fallback_only: Case::new(Shape::Nested, MIDDLE_TARGET).file("reads.md", READS)
            .root(PARENT_DEFAULT) => ["TOPIC=[middle-default]", "Middle"];
        /// R3-F1.15
        inline_group_declaring_child_authors: Case::new(Shape::InlineGroup, MIDDLE_TARGET).file("reads.md", READS)
            .root(PARENT_DEFAULT).child("topic: parent-default\n") => ["TOPIC=[parent-default]", "Middle"];
        /// R3-F1.16
        nested_isolated: Case::new(Shape::Nested, Target::Prompt("target.md", FALLBACK_TARGET))
            .child("$schema:\n  topic: 'string(isolated)'\ntopic: private\n") => ["TOPIC=[fallback]"];
        /// A task of the proxied sequence is an ordinary task call: its own
        /// `default-values` is the nearest fallback, ahead of the root's.
        nested_sequence_task_defaults: Case::new(Shape::Nested, Target::Sequence("reads.md", READS))
            .root(PARENT_DEFAULT)
            .file("deep/target.yaml", "kind: sequence\nsequence:\n  - { name: leaf, compose: ../reads.md, default-values: { topic: row-default } }\n")
            => ["TOPIC=[row-default]"];
    }
}

/// Invocation setters outrank every other layer at the target, and an
/// action's own `with:` reaches only the document it calls.
mod invocation {
    use super::*;

    const TOPIC_PROMPT: Target = Target::Prompt("target.md", TOPIC_TARGET);
    const TOPIC_SEQUENCE: Target = Target::Sequence("target.md", TOPIC_TARGET);

    cases! {
        /// R3-F1.17
        nested_prompt_null_setter: Case::new(Shape::Nested, TOPIC_PROMPT).setter("topic=null") => ["TOPIC=[fallback]"];
        /// R3-F1.17
        nested_prompt_typed_setter: Case::new(Shape::Nested, TOPIC_PROMPT).setter("topic=typed") => ["TOPIC=[typed]"];
        /// R3-F1.18
        inline_group_sequence_null_setter: Case::new(Shape::InlineGroup, TOPIC_SEQUENCE).setter("topic=null") => ["TOPIC=[fallback]"];
        /// R3-F1.19
        nested_sequence_null_with: Case::new(Shape::Nested, TOPIC_SEQUENCE).root("topic: parent\n")
            .with("{ topic: null }") => ["TOPIC=[child]"];
    }
}
