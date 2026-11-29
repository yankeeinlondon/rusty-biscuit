//! Captured Rust forwarding edits and relationships through the public report.

use change_detection::report::{Confidence, LimitCode, Origin, Relationship, Report, Side, SideOrBoth, UnassignedRegion};

use crate::declaration_spans::{analyzed, outside, unassigned};

const ENGINE: &str = "pub mod engine { pub fn run() {} pub fn stop() {} }\n";

fn forwards(report: &Report) -> Vec<&Relationship> {
    report.relationships.iter().filter(|effect| {
        effect.evidence.as_ref().is_some_and(|evidence| evidence.reexport == Some(true))
    }).collect()
}

fn names(report: &Report) -> Vec<(Side, &str, &str, Confidence)> {
    let mut names: Vec<_> = forwards(report).iter().map(|effect| (
        effect.side,
        effect.from.name.as_deref().expect("written source or bound declaration"),
        effect.to.name.as_deref().expect("exported name"),
        effect.evidence.as_ref().and_then(|evidence| evidence.confidence).expect("confidence"),
    )).collect();
    names.sort_unstable();
    names
}

fn occurrence<'a>(effect: &Relationship, old: &'a str, new: &'a str) -> &'a str {
    let span = effect.evidence.as_ref().unwrap().occurrence.as_ref().unwrap();
    let source = match effect.side { Side::Old => old, Side::New => new };
    let start = usize::try_from(span.start.byte).unwrap();
    let end = usize::try_from(span.end.as_ref().unwrap().byte).unwrap();
    &source[start..end]
}

#[test]
fn reexport_named_edits_keep_both_leaves_and_unassigned_ranges() {
    let old = format!("{ENGINE}pub use engine::run;\n");
    let new = format!("{ENGINE}pub use engine::stop;\n");
    let (report, json) = analyzed(&old, &new);
    assert_eq!(names(&report), [
        (Side::Old, "engine::run", "run", Confidence::Scoped),
        (Side::New, "engine::stop", "stop", Confidence::Scoped),
    ], "{json}");
    let observed: Vec<_> = forwards(&report).into_iter().map(|effect| occurrence(effect, &old, &new)).collect();
    assert_eq!(observed, ["engine::run", "engine::stop"], "{json}");
    assert_eq!(unassigned(&report), [outside(Side::Old, 2), outside(Side::New, 2)], "{json}");
}

#[test]
fn reexport_alias_scope_and_visibility_are_preserved() {
    let old = format!("{ENGINE}pub use engine::run as start;\npub mod api {{ pub(crate) use super::engine::stop as halt; }}\n");
    let new = old.replace("as start", "as launch").replace("pub(crate)", "pub(in crate)").replace("::stop as halt", "::run as end");
    let (report, json) = analyzed(&old, &new);
    assert_eq!(names(&report), [
        (Side::Old, "engine::run", "start", Confidence::Scoped),
        (Side::Old, "super::engine::stop", "api::halt", Confidence::Scoped),
        (Side::New, "engine::run", "launch", Confidence::Scoped),
        (Side::New, "super::engine::run", "api::end", Confidence::Scoped),
    ], "{json}");
    let kinds: Vec<_> = forwards(&report).into_iter().filter(|effect| effect.to.name.as_deref().unwrap().starts_with("api::"))
        .map(|effect| (effect.side, effect.to.kind.as_deref().unwrap())).collect();
    assert_eq!(kinds, [(Side::Old, "pub(crate) use"), (Side::New, "pub(in crate) use")], "{json}");
}

#[test]
fn reexport_grouped_and_self_edits_keep_only_changed_leaves() {
    let old = format!("{ENGINE}pub use engine::{{run as start, stop, self as api}};\n");
    let new = old.replace("as start", "as launch").replace("as api", "as api2");
    let (report, json) = analyzed(&old, &new);
    assert_eq!(names(&report), [
        (Side::Old, "engine", "api", Confidence::Scoped),
        (Side::Old, "engine::run", "start", Confidence::Scoped),
        (Side::New, "engine", "api2", Confidence::Scoped),
        (Side::New, "engine::run", "launch", Confidence::Scoped),
    ], "{json}");
    let observed: Vec<_> = forwards(&report).into_iter().map(|effect| occurrence(effect, &old, &new)).collect();
    assert_eq!(observed, ["self as api", "run as start", "self as api2", "run as launch"], "{json}");
}

#[test]
fn reexport_wildcard_and_extern_crate_stay_advisory() {
    let old = format!("{ENGINE}pub use engine::*;\npub extern crate dependency as first;\n");
    let new = old.replace("engine::*", "engine::run").replace("as first", "as second");
    let (report, json) = analyzed(&old, &new);
    assert_eq!(names(&report), [
        (Side::Old, "dependency", "first", Confidence::Unresolved),
        (Side::Old, "engine::*", "*", Confidence::Unresolved),
        (Side::New, "dependency", "second", Confidence::Unresolved),
        (Side::New, "engine::run", "run", Confidence::Scoped),
    ], "{json}");
    let unresolved: Vec<_> = report.limits.iter().filter(|limit| limit.code == LimitCode::UnresolvedReference)
        .filter_map(|limit| limit.origin.as_ref()?.name.as_deref()).collect();
    assert_eq!(unresolved, ["*", "first", "second"], "{json}");
}

#[test]
fn reexport_direct_and_enclosing_gates_affect_only_their_leaves() {
    for (old, new) in [
        ("#[cfg(unix)]\npub use engine::run as start;\npub use engine::stop;\n",
         "#[cfg(windows)]\npub use engine::run as start;\npub use engine::stop;\n"),
        ("#[cfg(unix)]\nmod api { pub use dependency::run as start; }\npub use engine::stop;\n",
         "#[cfg(windows)]\nmod api { pub use dependency::run as start; }\npub use engine::stop;\n"),
        ("mod api {\n#![cfg(unix)]\npub use dependency::run as start;\n}\npub use engine::stop;\n",
         "mod api {\n#![cfg(windows)]\npub use dependency::run as start;\n}\npub use engine::stop;\n"),
        ("#[/* note */ r#cfg(unix)]\npub use engine::run as start;\n",
         "#[/* note */ r#cfg(windows)]\npub use engine::run as start;\n"),
        ("#![r#cfg(unix)]\npub use engine::run as start;\n",
         "#![r#cfg(windows)]\npub use engine::run as start;\n"),
    ] {
        let (report, json) = analyzed(old, new);
        let effects = forwards(&report);
        assert_eq!(effects.len(), 2, "{json}");
        assert!(effects.iter().all(|effect| effect.to.name.as_deref().unwrap().ends_with("start")), "{json}");
        for effect in effects {
            assert!(report.limits.iter().any(|limit| limit.code == LimitCode::ConditionalCompilation
                && limit.origin.as_ref() == Some(&effect.to)
                && limit.side.is_some_and(|limit_side| limit_side == SideOrBoth::Both || limit_side == SideOrBoth::from(effect.side))),
                "{json}");
        }
    }
}

#[test]
fn reexport_unchanged_alias_reaches_only_the_bound_changed_declaration() {
    let old = "pub mod engine { pub fn run() {} pub fn call() { run(); } }\npub use engine::run as start;\npub use missing::run as unknown;\n";
    let new = old.replace("pub fn run() {}", "pub fn run() { let _ = 42; }");
    let (report, json) = analyzed(old, &new);
    assert_eq!(names(&report), [
        (Side::Old, "engine::run", "start", Confidence::Scoped),
        (Side::New, "engine::run", "start", Confidence::Scoped),
    ], "{json}");
    assert!(forwards(&report).iter().all(|effect| effect.origin == Origin::FileLocal), "{json}");
    let calls: Vec<_> = report.relationships.iter().filter(|effect| effect.origin == Origin::FileLocal
        && effect.from.name.as_deref() == Some("engine::run") && effect.to.name.as_deref() == Some("engine::call"))
        .map(|effect| effect.side).collect();
    assert_eq!(calls, [Side::Old, Side::New], "{json}");
}

#[test]
fn reexport_private_local_macro_and_malformed_controls() {
    let old = "use dep::private as before;\npub(self) use dep::scoped as before;\npub(in self) use dep::explicit as before;\nfn body() { pub use dep::local as before; }\nmacro_rules! f { () => { pub use dep::macroed as before; } }\npub use ;\n";
    let new = old.replace("as before", "as after").replace("pub use ;", "pub use ::;");
    let (report, json) = analyzed(old, &new);
    assert!(forwards(&report).is_empty(), "{json}");
    assert!(report.limits.iter().any(|limit| limit.code == LimitCode::MacroExpansion), "{json}");
    assert!(unassigned(&report).iter().any(|range| range.region == UnassignedRegion::RecoveredSyntax), "{json}");
}

#[test]
fn reexport_path_comments_and_absolute_lookalikes_are_kept_safe() {
    let old = "mod engine { pub fn run() {} }\nmod api {\npub(in crate /* SENTINEL */ ::api) use super::engine /* SENTINEL */ ::run as first;\n}\npub use ::engine::run as external;\npub use ::engine as outside;\n";
    let new = old.replace("as first", "as second").replace("as external", "as other").replace("as outside", "as distant");
    let (report, json) = analyzed(old, &new);
    assert_eq!(names(&report), [
        (Side::Old, "::engine", "outside", Confidence::Unresolved),
        (Side::Old, "::engine::run", "external", Confidence::Unresolved),
        (Side::Old, "super::engine::run", "api::first", Confidence::Scoped),
        (Side::New, "::engine", "distant", Confidence::Unresolved),
        (Side::New, "::engine::run", "other", Confidence::Unresolved),
        (Side::New, "super::engine::run", "api::second", Confidence::Scoped),
    ], "{json}");
    assert!(!json.contains("SENTINEL"), "{json}");
}

#[test]
fn reexport_repeated_anonymous_alias_points_to_the_removed_leaf() {
    let old = "pub use dep::Trait as _;\nfn distinct() {}\npub use dep::Trait as _;\n";
    let new = "fn distinct() {}\npub use dep::Trait as _;\n";
    let (report, json) = analyzed(old, new);
    let effects = forwards(&report);
    assert_eq!(effects.len(), 1, "{json}");
    assert_eq!(effects[0].side, Side::Old);
    assert_eq!(effects[0].to.location.as_ref().unwrap().start.line, 1, "{json}");
}

#[test]
fn reexport_non_root_implicit_lookup_remains_advisory_in_rust_2015() {
    use change_detection::Comparison;
    use crate::common::Repo;

    let repo = Repo::new();
    repo.write("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2015\"\n");
    repo.write("src/lib.rs", "pub mod support; pub mod engine { pub fn run() {} }\n");
    let old = "pub mod engine { pub fn run() {} }\npub use engine::run as before;\npub use self::engine::run as local;\n";
    repo.write("src/support.rs", old);
    let base = repo.commit_all("base");
    let new = old.replace("as before", "as after").replace("run() {}", "run() { let _ = 2; }");
    repo.write("src/support.rs", &new);
    let head = repo.commit_all("head");
    let report = repo.analyze(Comparison::Commits { base, head });
    assert_eq!(names(&report), [
        (Side::Old, "engine::run", "before", Confidence::Unresolved),
        (Side::Old, "engine::run", "local", Confidence::Scoped),
        (Side::New, "engine::run", "after", Confidence::Unresolved),
        (Side::New, "engine::run", "local", Confidence::Scoped),
    ], "{report:#?}");
    assert!(forwards(&report).iter().all(|effect| {
        effect.from.path.as_ref().unwrap().as_bytes() == b"src/support.rs"
            && (effect.origin != Origin::FileLocal || effect.to.name.as_deref() == Some("local"))
    }), "{report:#?}");
}

#[test]
fn reexport_changed_target_keeps_an_enclosing_module_gate() {
    for gate in ["#[cfg(unix)]\npub mod engine {", "pub mod engine {\n#![cfg(unix)]"] {
        let old = format!("{gate}\npub fn run() {{}}\n}}\npub use crate::engine::run as start;\n");
        let new = old.replace("run() {}", "run() { let _ = 2; }");
        let (report, json) = analyzed(&old, &new);
        assert_eq!(names(&report), [
            (Side::Old, "engine::run", "start", Confidence::Scoped),
            (Side::New, "engine::run", "start", Confidence::Scoped),
        ], "{json}");
        assert!(forwards(&report).iter().all(|effect| {
            report.limits.iter().any(|limit| {
                limit.code == LimitCode::ConditionalCompilation && limit.origin.as_ref() == Some(&effect.to)
            })
        }), "{json}");
    }
}

#[test]
fn reexport_qualified_groups_and_wildcards_keep_the_root() {
    let old = format!("{ENGINE}pub use ::{{engine::run as start}};\nmod scope {{ pub use ::*; }}\n");
    let new = old.replace("as start", "as launch").replace("use ::*", "use ::{engine}");
    let (report, json) = analyzed(&old, &new);
    assert_eq!(names(&report), [
        (Side::Old, "::*", "scope::*", Confidence::Unresolved),
        (Side::Old, "::engine::run", "start", Confidence::Unresolved),
        (Side::New, "::engine", "scope::engine", Confidence::Unresolved),
        (Side::New, "::engine::run", "launch", Confidence::Unresolved),
    ], "{json}");
}

#[test]
fn reexport_damaged_statement_does_not_hide_a_valid_sibling() {
    let old = "pub use dependency::Broken as ;\npub use dependency::Valid as before;\n";
    let new = "pub use dependency::Other as ;\npub use dependency::Valid as after;\n";
    let (report, json) = analyzed(old, new);
    assert_eq!(names(&report), [
        (Side::Old, "dependency::Valid", "before", Confidence::Unresolved),
        (Side::New, "dependency::Valid", "after", Confidence::Unresolved),
    ], "{json}");
    let recovered: Vec<_> = unassigned(&report).into_iter().filter(|range| range.region == UnassignedRegion::RecoveredSyntax)
        .map(|range| (range.side, range.start_line)).collect();
    assert_eq!(recovered, [(Side::Old, 1), (Side::New, 1)], "{json}");
}

#[test]
fn reexport_changed_enum_variant_reaches_its_named_forward() {
    let old = "pub enum Mode { First = 1, Second = 2 }\npub use Mode::First as DefaultMode;\n";
    let new = old.replace("First = 1", "First = 3");
    let (report, json) = analyzed(old, &new);
    assert_eq!(names(&report), [
        (Side::Old, "Mode::First", "DefaultMode", Confidence::Scoped),
        (Side::New, "Mode::First", "DefaultMode", Confidence::Scoped),
    ], "{json}");
    assert!(forwards(&report).iter().all(|effect| effect.origin == Origin::FileLocal), "{json}");
}

#[test]
fn raw_identifier_forwarding_scope_edit_preserves_the_binding_and_written_evidence() {
    let old = "pub mod outer { pub fn r#run() { 1; } pub use self::run as r#start; }\n";
    let renamed_scope = old.replace("mod outer", "mod r#outer");
    let (report, json) = analyzed(old, &renamed_scope);
    assert!(forwards(&report).is_empty(), "{json}");

    let edited = renamed_scope.replace("{ 1; }", "{ 2; }");
    let (report, json) = analyzed(old, &edited);
    assert_eq!(names(&report), [
        (Side::Old, "outer::r#run", "outer::r#start", Confidence::Scoped),
        (Side::New, "r#outer::r#run", "r#outer::r#start", Confidence::Scoped),
    ], "{json}");
    assert!(forwards(&report).iter().all(|effect| effect.origin == Origin::FileLocal), "{json}");
}
