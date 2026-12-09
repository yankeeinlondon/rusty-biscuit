//! A `prep` made by a nested sequence, a group, or a looping document's gate
//! reaches its target with the calling scope's state as that scope's own
//! preparation recorded it: the invocation's setters (a `null` one included),
//! the supplier of every inherited value (so a relative file resolves beside
//! the document that wrote it), the fallback rank of a value the scope only
//! took from `default-values`, and the keys the scope's schemas isolate.
//!
//! Every folder holds a `spec.md` and a `notes.md` with distinct contents,
//! so a file resolved beside the wrong document names itself in the prompt.

use std::fs;

use crate::common::{CliProcessFixture, launch_recorder, strip_ansi};

/// A target that authors `topic` and declares a fallback for it.
const TARGET: &str = "---\ntopic: child\ndefault-values:\n  topic: fallback\n---\nTOPIC=[{{ topic }}]\n";

/// A target that declares only a fallback for `topic`.
const FALLBACK_TARGET: &str = "---\ndefault-values:\n  topic: fallback\n---\nTOPIC=[{{ topic }}]\n";

/// A target that reads the inherited `brief` as a file.
const LEAF: &str = "---\n$schema:\n  brief: file\n---\n::file {{ brief }}\n";

/// A target that declares the nearer fallback and preps a reader of `topic`.
const MIDDLE: &str = "---\ndefault-values:\n  topic: middle-default\ninitialize: [{ prep: ./reads.md }]\n---\nMiddle\n";

const READS: &str = "TOPIC=[{{ topic }}]\n";

/// Run `claudine <args> <entry> <setters>` over `files` (and the shared
/// `spec.md`/`notes.md` pairs) with a recording `claude` stub, returning the
/// exit code, the prompts it read in launch order, and stderr.
fn run(name: &str, files: &[(&str, &str)], args: &[&str], entry: &str, setters: &[&str]) -> (Option<i32>, Vec<String>, String) {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    // The nested fixtures' only shell commands; `--yolo` does not approve them.
    crate::common::write_shell_permissions(fixture.home(), "exact echo done\nexact exit 3\n");
    let shared = [
        ("spec.md", "ROOT-SPEC\n"),
        ("notes.md", "ROOT-NOTES\n"),
        ("sub/spec.md", "CHILD-SPEC\n"),
        ("sub/notes.md", "CHILD-NOTES\n"),
    ];
    for (file, text) in shared.iter().chain(files) {
        let path = fixture.cwd().join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let recordings = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
    let output = fixture.command().args(args).arg(fixture.cwd().join(entry)).args(setters).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let prompts = launch_recorder::prompts(&recordings).iter().map(|prompt| prompt.trim().to_string()).collect();
    (output.status.code(), prompts, stderr)
}

/// The prompts of a run that must succeed.
fn prompts(name: &str, files: &[(&str, &str)], args: &[&str], entry: &str, setters: &[&str]) -> Vec<String> {
    let (code, prompts, stderr) = run(name, files, args, entry, setters);
    assert_eq!(code, Some(0), "prompts: {prompts:?}\nstderr:\n{stderr}");
    prompts
}

/// Where in `sub/child.yaml` the `prep` is written.
#[derive(Clone, Copy)]
enum Site {
    /// On the nested sequence document itself, at `event`.
    Sequence(&'static str),
    /// On a group inside the nested sequence document, at `event`.
    Group(&'static str),
}

/// The lifecycle text that calls `target` at `event`: an event stack, or the
/// `loop` block's gate.
fn call(event: &str, target: &str, indent: &str) -> String {
    match event {
        "gate" => format!("{indent}loop:\n{indent}  until: \"true\"\n{indent}  gate: [{{ prep: {target} }}]\n"),
        event => format!("{indent}{event}: [{{ prep: {target} }}]\n"),
    }
}

/// `root.yaml` (writing `root`) calls `sub/child.yaml` (writing `child`),
/// whose `site` preps `target`. A `failure` site's only child fails.
fn nested(site: Site, root: &str, child: &str, target: &str) -> [(&'static str, String); 2] {
    let (event, group) = match site {
        Site::Sequence(event) => (event, false),
        Site::Group(event) => (event, true),
    };
    let command = if event == "failure" { "exit 3" } else { "echo done" };
    let child = if group {
        format!(
            "kind: sequence\n{child}sequence:\n  - name: g\n    group:\n      name: g\n{}      tasks:\n        - {{ name: leg, shell: \"{command}\" }}\n",
            call(event, target, "      "),
        )
    } else {
        format!("kind: sequence\n{child}{}sequence:\n  - {{ name: show, shell: \"{command}\" }}\n", call(event, target, ""))
    };
    [
        ("root.yaml", format!("kind: sequence\n{root}sequence:\n  - {{ name: nested, sequence: ./sub/child.yaml }}\n")),
        ("sub/child.yaml", child),
    ]
}

/// Run a nested fixture and return its prompts; a `failure` site's run fails.
fn run_nested(name: &str, site: Site, root: &str, child: &str, target: &str, files: &[(&str, &str)], setters: &[&str]) -> Vec<String> {
    let [root_file, child_file] = nested(site, root, child, target);
    let mut all: Vec<(&str, &str)> = vec![(root_file.0, &root_file.1), (child_file.0, &child_file.1)];
    all.extend_from_slice(files);
    let (code, prompts, stderr) = run(name, &all, &["sequence", "--claude", "--yolo"], "root.yaml", setters);
    let fails = matches!(site, Site::Sequence("failure") | Site::Group("failure"));
    assert_eq!(code == Some(0), !fails, "exit {code:?}; prompts: {prompts:?}\nstderr:\n{stderr}");
    prompts
}

/// R1-F4.27: the invocation's setter reaches a nested container's `prep`
/// target. `topic=null` clears the target's own `topic`, leaving its fallback.
mod setters {
    use super::*;

    macro_rules! setter_rows {
        ($($test:ident: $site:expr, $setter:literal => $expected:literal;)*) => {$(
            #[test]
            fn $test() {
                let seen = run_nested(
                    concat!("container-prep-setter-", stringify!($test)), $site, "", "", "./target.md",
                    &[("sub/target.md", TARGET)], &[$setter],
                );
                assert_eq!(seen, [$expected]);
            }
        )*};
    }

    setter_rows! {
        sequence_initialize_null: Site::Sequence("initialize"), "topic=null" => "TOPIC=[fallback]";
        sequence_start_null: Site::Sequence("start"), "topic=null" => "TOPIC=[fallback]";
        sequence_success_null: Site::Sequence("success"), "topic=null" => "TOPIC=[fallback]";
        sequence_finalize_null: Site::Sequence("finalize"), "topic=null" => "TOPIC=[fallback]";
        sequence_failure_null: Site::Sequence("failure"), "topic=null" => "TOPIC=[fallback]";
        sequence_gate_null: Site::Sequence("gate"), "topic=null" => "TOPIC=[fallback]";
        sequence_success_typed: Site::Sequence("success"), "topic=typed" => "TOPIC=[typed]";
        group_initialize_null: Site::Group("initialize"), "topic=null" => "TOPIC=[fallback]";
        group_start_null: Site::Group("start"), "topic=null" => "TOPIC=[fallback]";
        group_success_null: Site::Group("success"), "topic=null" => "TOPIC=[fallback]";
        group_finalize_null: Site::Group("finalize"), "topic=null" => "TOPIC=[fallback]";
        group_failure_null: Site::Group("failure"), "topic=null" => "TOPIC=[fallback]";
        group_gate_null: Site::Group("gate"), "topic=null" => "TOPIC=[fallback]";
        group_success_typed: Site::Group("success"), "topic=typed" => "TOPIC=[typed]";
    }
}

/// R2-F1.7–.20: a nested container's `prep` sends what its own scope
/// recorded: the root's `brief` resolves beside the root, a key the child's
/// schema isolates stays behind, and a value the root only took from its
/// fallback stays a fallback that the middle document's nearer one beats.
mod senders {
    use super::*;

    macro_rules! supplier_rows {
        ($($test:ident: $site:expr;)*) => {$(
            #[test]
            fn $test() {
                let seen = run_nested(
                    concat!("container-prep-supplier-", stringify!($test)), $site, "brief: ./spec.md\n", "", "./leaf.md",
                    &[("sub/leaf.md", LEAF)], &[],
                );
                assert_eq!(seen, ["ROOT-SPEC"]);
            }
        )*};
    }

    supplier_rows! {
        sequence_initialize_supplier: Site::Sequence("initialize");
        sequence_start_supplier: Site::Sequence("start");
        sequence_success_supplier: Site::Sequence("success");
        sequence_finalize_supplier: Site::Sequence("finalize");
        sequence_gate_supplier: Site::Sequence("gate");
        group_initialize_supplier: Site::Group("initialize");
        group_start_supplier: Site::Group("start");
        group_success_supplier: Site::Group("success");
        group_finalize_supplier: Site::Group("finalize");
        group_gate_supplier: Site::Group("gate");
    }

    macro_rules! isolation_rows {
        ($($test:ident: $site:expr;)*) => {$(
            #[test]
            fn $test() {
                let seen = run_nested(
                    concat!("container-prep-isolation-", stringify!($test)), $site, "",
                    "$schema:\n  topic: 'string(isolated)'\ntopic: private\n", "./target.md",
                    &[("sub/target.md", FALLBACK_TARGET)], &[],
                );
                assert_eq!(seen, ["TOPIC=[fallback]"]);
            }
        )*};
    }

    isolation_rows! {
        sequence_start_isolation: Site::Sequence("start");
        group_start_isolation: Site::Group("start");
    }

    macro_rules! fallback_rows {
        ($($test:ident: $site:expr;)*) => {$(
            #[test]
            fn $test() {
                let seen = run_nested(
                    concat!("container-prep-fallback-", stringify!($test)), $site,
                    "default-values:\n  topic: parent-default\n", "", "./middle.md",
                    &[("sub/middle.md", MIDDLE), ("sub/reads.md", READS)], &[],
                );
                assert_eq!(seen, ["TOPIC=[middle-default]", "Middle"]);
            }
        )*};
    }

    fallback_rows! {
        sequence_start_fallback_chain: Site::Sequence("start");
        group_start_fallback_chain: Site::Group("start");
    }
}

/// R2-F1.1–.6 and the R2-F1.21–.26 controls: a looping document's gate sends
/// the pass's prepared state, as its `start` and `success` do.
mod document_loop {
    use super::*;

    /// `router.md` (writing `router`) enters `sub/loop.md` (writing `looped`,
    /// calling `target` at `event`) through `entry`.
    fn route(router: &str, entry: &str, looped: &str, event: &str, target: &str) -> [(&'static str, String); 2] {
        let call = match event {
            "gate" => format!("loop:\n  until: \"true\"\n  gate: [{{ prep: {target} }}]\n"),
            event => format!("loop:\n  until: \"true\"\n{event}: [{{ prep: {target} }}]\n"),
        };
        [
            ("router.md", format!("---\n{router}{entry}\n---\nRouter\n")),
            ("sub/loop.md", format!("---\n{looped}{call}---\nLoop\n")),
        ]
    }

    fn composed(name: &str, files: &[(&str, String)], extra: &[(&str, &str)], setters: &[&str]) -> Vec<String> {
        let mut all: Vec<(&str, &str)> = files.iter().map(|(path, text)| (*path, text.as_str())).collect();
        all.extend_from_slice(extra);
        prompts(name, &all, &["compose", "--claude", "--yolo"], "router.md", setters)
    }

    const PROXY: &str = "initialize: [{ proxy: ./sub/loop.md }]";
    const PREP: &str = "initialize: [{ prep: ./sub/loop.md }]";

    /// The prompts the call made, in order: every launch but the router's
    /// and the loop document's own.
    fn after_loop(seen: Vec<String>) -> Vec<String> {
        assert!(seen.iter().any(|prompt| prompt == "Loop"), "no Loop launch: {seen:?}");
        seen.into_iter().filter(|prompt| prompt != "Loop" && prompt != "Router").collect()
    }

    macro_rules! leaf_rows {
        ($($test:ident: $router:expr, $entry:expr, $looped:expr, $event:literal, $setters:expr => $expected:literal;)*) => {$(
            #[test]
            fn $test() {
                let files = route($router, $entry, $looped, $event, "./leaf.md");
                let seen = composed(concat!("loop-prep-", stringify!($test)), &files, &[("sub/leaf.md", LEAF)], $setters);
                assert_eq!(after_loop(seen)[0], $expected);
            }
        )*};
    }

    leaf_rows! {
        gate_scalar: "brief: ./spec.md\n", PROXY, "", "gate", &[] => "ROOT-SPEC";
        gate_child_null: "brief: ./spec.md\n", PROXY, "brief: null\n", "gate", &[] => "ROOT-SPEC";
        gate_first_hop_with: "", "initialize: [{ proxy: { target: ./sub/loop.md, with: { brief: ./spec.md } } }]", "", "gate", &[] => "ROOT-SPEC";
        gate_inherited_fallback: "default-values:\n  brief: ./spec.md\n", PROXY, "", "gate", &[] => "ROOT-SPEC";
        start_control: "brief: ./spec.md\n", PROXY, "", "start", &[] => "ROOT-SPEC";
        success_control: "brief: ./spec.md\n", PROXY, "", "success", &[] => "ROOT-SPEC";
        gate_loop_authored_control: "brief: ./spec.md\n", PROXY, "brief: ./spec.md\n", "gate", &[] => "CHILD-SPEC";
        gate_invocation_control: "", PROXY, "", "gate", &["brief=./spec.md"] => "ROOT-SPEC";
    }

    /// R2-F1.5: entered by a returning `prep`, the gate still sends the
    /// root's `brief`, and the router launches after the loop returns.
    #[test]
    fn gate_entered_by_prep() {
        let files = route("brief: ./spec.md\n", PREP, "", "gate", "./leaf.md");
        let seen = composed("loop-prep-gate-entered-by-prep", &files, &[("sub/leaf.md", LEAF)], &[]);
        assert_eq!(seen, ["Loop", "ROOT-SPEC", "Router"]);
    }

    /// R2-F1.2: a mapping the root and the loop each wrote a leaf of keeps
    /// each leaf's supplier.
    #[test]
    fn gate_merged_mapping() {
        let files = route("inputs:\n  spec: ./spec.md\n", PROXY, "inputs:\n  notes: ./notes.md\n", "gate", "./leaf.md");
        let leaf = "---\n$schema:\n  inputs:\n    spec: file\n    notes: file\n---\n::file {{ inputs.spec }}\n\n::file {{ inputs.notes }}\n";
        let seen = composed("loop-prep-gate-merged-mapping", &files, &[("sub/leaf.md", leaf)], &[]);
        let leaf = &after_loop(seen)[0];
        assert!(leaf.contains("ROOT-SPEC") && leaf.contains("CHILD-NOTES"), "{leaf}");
    }

    /// R2-F1.23: a `brief` the loop writes while it runs is its own.
    #[test]
    fn gate_runtime_write_control() {
        let files = route("brief: ./spec.md\n", PROXY, "start: [{ set: { brief: ./spec.md } }]\n", "gate", "./leaf.md");
        let seen = composed("loop-prep-gate-runtime-write", &files, &[("sub/leaf.md", LEAF)], &[]);
        assert_eq!(after_loop(seen)[0], "CHILD-SPEC");
    }

    /// R2-F1.24: an explicit relative path in the gate's own `with:` resolves
    /// beside the loop document that wrote it.
    #[test]
    fn gate_explicit_with_control() {
        let files = route("", PROXY, "", "gate", "{ target: ./leaf.md, with: { brief: ../spec.md } }");
        let seen = composed("loop-prep-gate-explicit-with", &files, &[("sub/leaf.md", LEAF)], &[]);
        assert_eq!(after_loop(seen)[0], "ROOT-SPEC");
    }

    /// R2-F1.26: the target's own `topic` wins over the inherited one.
    #[test]
    fn gate_target_authored_control() {
        let files = route("topic: parent\n", PROXY, "", "gate", "./target.md");
        let seen = composed("loop-prep-gate-target-authored", &files, &[("sub/target.md", TARGET)], &[]);
        assert_eq!(after_loop(seen)[0], "TOPIC=[child]");
    }

    macro_rules! chain_rows {
        ($($test:ident: $event:literal;)*) => {$(
            /// R2-F1.4 / R2-F1.22: the middle document's fallback is nearer
            /// than the one the router's value came from.
            #[test]
            fn $test() {
                let files = route("default-values:\n  topic: parent-default\n", PROXY, "", $event, "./middle.md");
                let seen = composed(
                    concat!("loop-prep-", stringify!($test)), &files,
                    &[("sub/middle.md", MIDDLE), ("sub/reads.md", READS)], &[],
                );
                assert_eq!(after_loop(seen), ["TOPIC=[middle-default]", "Middle"]);
            }
        )*};
    }

    chain_rows! {
        gate_fallback_chain: "gate";
        start_fallback_chain_control: "start";
    }

    /// R2-F1.6: the gate preps a YAML sequence whose task calls the typed
    /// leaf; the root's `brief` still resolves beside the root.
    #[test]
    fn gate_preps_a_sequence() {
        let files = route("brief: ./spec.md\n", PROXY, "", "gate", "./steps.yaml");
        let steps = "kind: sequence\nsequence:\n  - { name: leaf, prompt: ./leaf.md }\n";
        let seen = composed("loop-prep-gate-sequence", &files, &[("sub/steps.yaml", steps), ("sub/leaf.md", LEAF)], &[]);
        assert_eq!(after_loop(seen)[0], "ROOT-SPEC");
    }
}

/// R1-F4.27.13: a sequence task's own stack makes no call. Its one authored
/// stack is `side_effect:`, which admits a side effect and never a directive,
/// so a `prep` there is refused and nothing launches.
#[test]
fn a_task_side_effect_cannot_prep() {
    let root = "kind: sequence\nsequence:\n  - { name: call, side_effect: { prep: ./target.md } }\n";
    let (code, prompts, stderr) = run(
        "container-prep-side-effect", &[("root.yaml", root), ("target.md", TARGET)],
        &["sequence", "--claude", "--yolo"], "root.yaml", &["topic=null"],
    );
    assert_ne!(code, Some(0), "stderr:\n{stderr}");
    assert!(prompts.is_empty(), "a side effect launched {prompts:?}\nstderr:\n{stderr}");
    assert!(stderr.contains("side_effect"), "stderr:\n{stderr}");
}
