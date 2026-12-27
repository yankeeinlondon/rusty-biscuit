//! `blast_radius::snapshot::analyze`: the tests a change reaches in one
//! package, from two in-memory committed views of it.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use tree_hugger::blast_radius::snapshot::{
    ChangeSubject, SnapshotChange, SnapshotError, SnapshotReport, SnapshotRequest, SnapshotTest, SnapshotView, Uncertainty,
    analyze,
};
use tree_hugger::change::ChangeKind;

const MANIFEST: &str = "[package]\nname = \"demo\"\nedition = \"2021\"\n";

#[derive(Clone, Default)]
struct View {
    files: BTreeMap<String, Vec<u8>>,
    unreadable: BTreeSet<String>,
}

impl View {
    fn new(files: &[(&str, &str)]) -> Self {
        let files = files.iter().map(|(path, text)| (path.to_string(), text.as_bytes().to_vec())).collect();
        Self { files, unreadable: BTreeSet::new() }
    }

    fn with(mut self, path: &str, text: &str) -> Self {
        self.files.insert(path.to_string(), text.as_bytes().to_vec());
        self
    }

    fn without(mut self, path: &str) -> Self {
        self.files.remove(path);
        self
    }

    fn unreadable(mut self, path: &str) -> Self {
        self.unreadable.insert(path.to_string());
        self
    }
}

impl SnapshotView for View {
    fn files_under(&self, directory: &str) -> Vec<String> {
        let under = |path: &&String| directory.is_empty() || path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'));
        self.files.keys().filter(under).cloned().collect()
    }

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, String> {
        if self.unreadable.contains(path) {
            return Err("the object is corrupt".to_string());
        }
        Ok(self.files.get(path).cloned())
    }
}

/// Every path whose bytes differ, analyzed in `directory` to depth 3.
fn run_in(directory: &str, base: &View, head: &View) -> SnapshotReport {
    let paths: BTreeSet<&String> = base.files.keys().chain(head.files.keys()).collect();
    let changed: Vec<String> = paths.into_iter().filter(|path| base.files.get(*path) != head.files.get(*path)).cloned().collect();
    analyze(SnapshotRequest { directory, base, head, changed: &changed, depth: NonZeroUsize::new(3).unwrap() }).unwrap()
}

fn run(base: &View, head: &View) -> SnapshotReport {
    run_in("", base, head)
}

fn test_line(test: &SnapshotTest) -> String {
    let target = test.target.as_ref().map_or("?".to_string(), |target| format!("{}:{}", target.kind.as_str(), target.name));
    let name = match (&test.name, test.unplaced) {
        (Some(name), None) => name.clone(),
        (None, Some(reason)) => format!("unplaced {reason:?}"),
        other => panic!("a test is named or unplaced: {other:?}"),
    };
    let condition = test.condition.as_ref().map(|condition| format!(" if {condition}")).unwrap_or_default();
    let ignored = if test.ignored { " ignored" } else { "" };
    let expands = if test.expands { " expands" } else { "" };
    format!("{target} {name}{condition}{ignored}{expands}")
}

fn lines(tests: &[SnapshotTest]) -> Vec<String> {
    tests.iter().map(test_line).collect()
}

fn declaration<'r>(report: &'r SnapshotReport, wanted: &str) -> &'r SnapshotChange {
    let names = |change: &&SnapshotChange| matches!(&change.subject, ChangeSubject::Declaration { name, .. } if name == wanted);
    let found: Vec<_> = report.changes.iter().filter(names).collect();
    assert_eq!(found.len(), 1, "one change of {wanted}: {report:#?}");
    found[0]
}

fn assert_clean(report: &SnapshotReport) {
    assert_eq!((&report.limits, &report.errors), (&vec![], &vec![]));
}

/// A package whose only integration test binary holds `source`.
fn one_binary(source: &str) -> View {
    View::new(&[("Cargo.toml", MANIFEST), ("src/lib.rs", "pub fn ship() {}\n"), ("tests/it.rs", source)])
}

#[test]
fn an_edited_assertion_selects_exactly_its_test() {
    let source = "#[test]\nfn one() { assert_eq!(1, 1); }\n\n#[test]\nfn two() { assert_eq!(2, 2); }\n";
    let base = one_binary(source);
    let head = one_binary(&source.replace("2, 2", "3, 3"));
    let report = run(&base, &head);
    assert_clean(&report);
    assert_eq!(report.changes.len(), 1, "{:#?}", report.changes);
    let change = &report.changes[0];
    assert_eq!((change.path.as_str(), change.line), ("tests/it.rs", 5));
    assert_eq!(
        change.subject,
        ChangeSubject::Declaration { name: "two".into(), kind: ChangeKind::Modified, runnable_test: true }
    );
    assert_eq!(lines(&change.tests), ["test:it two"]);
    assert_eq!(change.uncertainties, []);
    assert_eq!(lines(&report.tests), ["test:it one", "test:it two"]);
}

#[test]
fn a_reformatted_test_selects_itself_and_reformatted_file_level_code_is_reported() {
    let source = "use std::fmt;\n\n#[test]\nfn one() { assert_eq!(1, 1); }\n";
    let report = run(&one_binary(source), &one_binary(&source.replace("{ assert_eq!(1, 1); }", "{\n    assert_eq!(1, 1);\n}")));
    assert_eq!(lines(&declaration(&report, "one").tests), ["test:it one"]);

    let report = run(&one_binary(source), &one_binary(&source.replace("std::fmt", "std :: fmt")));
    assert_eq!(report.changes.iter().map(|change| change.subject.clone()).collect::<Vec<_>>(), [ChangeSubject::FileLevel]);
}

#[test]
fn a_helper_selects_every_test_that_uses_it() {
    let source = "fn made() -> u32 { 1 }\nfn between() -> u32 { made() }\n#[test]\nfn direct() { made(); }\n\
                  #[test]\nfn indirect() { between(); }\n#[test]\nfn unrelated() {}\n";
    let report = run(&one_binary(source), &one_binary(&source.replace("{ 1 }", "{ 2 }")));
    let change = declaration(&report, "made");
    assert_eq!(lines(&change.tests), ["test:it direct", "test:it indirect"]);
    assert_eq!(change.uncertainties, []);
}

#[test]
fn an_unresolved_change_stays_separate_from_a_successful_one() {
    let source = "#[test_log::test]\nfn logged() { assert!(true); }\n#[test]\nfn plain() { assert!(true); }\n";
    let report = run(&one_binary(source), &one_binary(&source.replace("true", "!false")));
    assert_eq!(report.changes.len(), 2);
    let logged = declaration(&report, "logged");
    assert_eq!(
        logged.subject,
        ChangeSubject::Declaration { name: "logged".into(), kind: ChangeKind::Modified, runnable_test: false }
    );
    assert_eq!(lines(&logged.tests), Vec::<String>::new());
    assert_eq!(lines(&declaration(&report, "plain").tests), ["test:it plain"]);
    assert_eq!(lines(&report.tests), ["test:it plain"]);
}

#[test]
fn a_deleted_test_is_a_removal_and_a_deleted_helper_reaches_its_users() {
    let source = "fn made() -> u32 { 1 }\n#[test]\nfn gone() {}\n#[test]\nfn stays() { made(); }\n";
    let report = run(&one_binary(source), &one_binary("#[test]\nfn stays() { made(); }\n"));
    let gone = declaration(&report, "gone");
    assert_eq!(gone.subject, ChangeSubject::Declaration { name: "gone".into(), kind: ChangeKind::Removed, runnable_test: true });
    assert_eq!((gone.path.as_str(), gone.line, lines(&gone.tests)), ("tests/it.rs", 3, vec![]));
    assert_eq!(lines(&declaration(&report, "made").tests), ["test:it stays"]);
    assert_eq!(lines(&report.tests), ["test:it stays"]);
}

#[test]
fn a_changed_import_is_file_level() {
    let source = "use std::fmt;\n#[test]\nfn one() {}\n";
    let report = run(&one_binary(source), &one_binary(&source.replace("fmt", "io")));
    assert_eq!(report.changes.len(), 1);
    let change = &report.changes[0];
    assert_eq!((&change.subject, change.line, change.tests.len()), (&ChangeSubject::FileLevel, 1, 0));
}

#[test]
fn an_exact_move_is_one_change() {
    let text = "pub fn made() {}\n#[test]\nfn inner() {}\n";
    let base = one_binary("mod a;\n").with("tests/a.rs", text);
    let head = one_binary("mod b;\n").with("tests/b.rs", text);
    let report = run(&base, &head);
    let moved: Vec<_> = report.changes.iter().filter(|change| change.path == "tests/b.rs").collect();
    assert_eq!(moved.len(), 1, "{:#?}", report.changes);
    assert_eq!((&moved[0].subject, moved[0].line), (&ChangeSubject::Moved { from: "tests/a.rs".into() }, 1));
}

#[test]
fn attributes_say_when_a_test_expands_or_is_ignored() {
    let source = "\
#[rstest]
#[case(1)]
fn family(#[case] n: u32) {}
#[test]
#[custom_macro]
fn wrapped() {}
#[test]
#[cfg_attr(unix, serial_test::serial)]
fn conditionally_wrapped() {}
#[test]
#[ignore]
fn ignored() {}
#[test]
#[cfg_attr(windows, ignore = \"slow\")]
fn sometimes_ignored() {}
/// Documented.
#[tokio::test(flavor = \"multi_thread\")]
#[allow(dead_code)]
#[should_panic(expected = \"x\")]
#[rustfmt::skip]
#[cfg_attr(unix, allow(unused))]
async fn ordinary() {}
";
    let report = run(&View::default(), &one_binary(source));
    assert_eq!(
        lines(&report.tests),
        [
            "test:it conditionally_wrapped expands",
            "test:it family expands",
            "test:it ignored ignored",
            "test:it ordinary",
            "test:it sometimes_ignored ignored",
            "test:it wrapped expands",
        ]
    );
    assert_eq!(lines(&declaration(&report, "family").tests), ["test:it family expands"]);
}

#[test]
fn conditions_come_from_the_test_and_every_step_of_its_route() {
    let lib = "\
#[cfg(test)]
mod tests {
    #[test]
    fn free() {}
    #[test]
    #[cfg(unix)]
    fn own() {}
    #[cfg_attr(unix, test)]
    fn marked() {}
    #[cfg_attr(test, test)]
    fn always() {}
    #[cfg(all(test, feature = \"net\"))]
    mod inner {
        #[test]
        fn deep() {}
    }
}
#[cfg(target_os = \"linux\")]
mod routed;
";
    let view = View::new(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", lib),
        ("src/routed.rs", "#![cfg(target_pointer_width = \"64\")]\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn far() {}\n}\n"),
        ("tests/win.rs", "#![cfg(windows)]\n#[test]\nfn native() {}\n#[test]\n#[cfg(windows)]\nfn twice() {}\n"),
    ]);
    let report = run(&view, &view);
    assert_eq!(
        lines(&report.tests),
        [
            "lib:demo routed::tests::far if all(target_os = \"linux\", target_pointer_width = \"64\")",
            "lib:demo tests::always",
            "lib:demo tests::free",
            "lib:demo tests::inner::deep if all(test, feature = \"net\")",
            "lib:demo tests::marked if cfg_attr(unix, test)",
            "lib:demo tests::own if unix",
            "test:win native if windows",
            "test:win twice if windows",
        ]
    );
    assert_eq!(report.changes, []);
}

#[test]
fn a_use_matched_by_name_alone_is_uncertain() {
    let source = "struct A;\nimpl A { fn go(&self) {} }\nstruct B;\nimpl B { fn go(&self) {} }\n\
                  fn pick() -> impl Fn() -> A { || A }\n#[test]\nfn uses() { let made = pick()(); made.go(); }\n";
    let report = run(&one_binary(source), &one_binary(&source.replacen("fn go(&self) {}", "fn go(&self) { let _ = 1; }", 1)));
    let change = declaration(&report, "A::go");
    assert_eq!(lines(&change.tests), ["test:it uses"]);
    assert!(change.uncertainties.contains(&Uncertainty::NameOnly), "{change:#?}");
}

#[test]
fn a_helper_at_the_depth_bound_is_uncertain() {
    let source = "fn a() { let _ = 1; }\nfn b() { a(); }\nfn c() { b(); }\nfn d() { c(); }\n#[test]\nfn far() { d(); }\n";
    let report = run(&one_binary(source), &one_binary(&source.replace("= 1", "= 2")));
    let change = declaration(&report, "a");
    assert_eq!((lines(&change.tests), change.uncertainties.as_slice()), (vec![], [Uncertainty::UnexpandedHelper].as_slice()));
}

/// The change of `helper` in a one-binary package holding `rest`, where the
/// ordinary test `plain` uses it too.
fn helper_change(rest: &str) -> SnapshotChange {
    let source = format!("fn helper(_: u32) {{ let _ = 1; }}\n#[test]\nfn plain() {{ helper(1); }}\n{rest}");
    let report = run(&one_binary(&source), &one_binary(&source.replacen("= 1;", "= 2;", 1)));
    declaration(&report, "helper").clone()
}

#[test]
fn a_helper_that_tests_written_by_a_macro_may_use_is_uncertain() {
    let sources = [
        "macro_rules! cases { ($($n:ident),*) => { $(#[test] fn $n() { helper(1); })* } }\ncases!(a, b);\n",
        "cases!(a => helper(1));\n",
        "proptest! { #[test] fn holds(x: u32) { helper(x); } }\n",
        "mod cases { use super::*; proptest! { #[test] fn holds(x: u32) { helper(x); } } }\n",
    ];
    for source in sources {
        let change = helper_change(source);
        assert_eq!((lines(&change.tests), change.uncertainties), (vec!["test:it plain".into()], vec![Uncertainty::FileFallback]), "{source}");
    }
}

#[test]
fn a_helper_with_callers_no_name_shows_is_uncertain() {
    let sources = [
        "#[test_log::test]\nfn logged() { helper(1); }\n",
        "#[fixture]\nfn made() -> u32 { helper(1); 1 }\n#[rstest]\nfn uses(made: u32) {}\n",
        "struct Guard;\nimpl Drop for Guard { fn drop(&mut self) { helper(1); } }\n#[test]\nfn guarded() { let _guard = Guard; }\n",
    ];
    for source in sources {
        let change = helper_change(source);
        assert!(change.uncertainties.contains(&Uncertainty::UncertainCaller), "{source}: {change:#?}");
    }
    assert_eq!(helper_change("#[track_caller]\nfn between() { helper(1); }\n#[test]\nfn far() { between(); }\n").uncertainties, []);
}

/// A changed declaration `wanted` of `tests/it.rs`, which the ordinary test
/// `plain` uses too, beside `extra` files. `§` marks the edit, and `@` the
/// line of the attribute or format string a report must name; neither is
/// part of the source.
#[track_caller]
fn assert_text_use(label: &str, wanted: &str, source: &str, extra: &[(&str, &str)]) {
    let all = [&[("tests/it.rs", source)], extra].concat();
    let marked: Vec<(&str, u32)> = all
        .iter()
        .flat_map(|(path, text)| text.lines().zip(1..).filter(|(line, _)| line.contains('@')).map(move |(_, at)| (*path, at)))
        .collect();
    let side = |edit: &str| {
        all.iter().fold(one_binary(""), |view, (path, text)| view.with(path, &text.replace('@', "").replace('§', edit)))
    };
    let report = run(&side("1"), &side("2"));
    let change = declaration(&report, wanted);
    let found: Vec<(&str, u32)> = change
        .uncertainties
        .iter()
        .map(|uncertainty| match uncertainty {
            Uncertainty::TextUse { path, line, .. } => (path.as_str(), *line),
            other => panic!("{label}: {other:?}"),
        })
        .collect();
    assert_eq!(found, marked, "{label}: {change:#?}");
    assert!(lines(&change.tests).contains(&"test:it plain".to_string()), "{label}: the direct caller is still named: {change:#?}");
}

/// `helper`, and a test that calls it by name.
const HELPER: &str = "fn helper(_: u32) -> u32 { § }\n#[test]\nfn plain() { helper(1); }\n";

#[test]
fn a_helper_an_attribute_names_is_uncertain() {
    for (label, rest) in [
        ("a default", "struct S { #[serde(default = \"helper\")]@ n: u32 }\n"),
        ("deserialize_with", "struct S { #[serde(deserialize_with = \"helper\")]@ n: u32 }\n"),
        ("serialize_with", "struct S { #[serde(serialize_with = \"helper\")]@ n: u32 }\n"),
        ("skip_serializing_if", "struct S { #[serde(skip_serializing_if = \"helper\")]@ n: u32 }\n"),
        ("the line of the name", "struct S {\n    #[serde(\n        rename = \"n\",\n        default = \"helper\", // @\n    )]\n    n: u32,\n}\n"),
        ("a path in a raw string", "struct S { #[serde(default = r#\"crate::helper\"#)]@ n: u32 }\n"),
        ("on a variant", "enum E { #[serde(deserialize_with = \"helper\")]@ A }\n"),
        ("in a struct inside a test", "#[test]\nfn far() {\n    struct S { #[serde(default = \"helper\")]@ n: u32 }\n}\n"),
        ("in the arguments of a macro", "#[test]\nfn far() {\n    wrap! { struct S { #[serde(default = \"helper\")]@ n: u32 } }\n}\n"),
        ("in cfg_attr", "struct S { #[cfg_attr(unix, derive(Debug), serde(default = \"helper\"))]@ n: u32 }\n"),
        ("in a nested cfg_attr", "struct S { #[cfg_attr(unix, cfg_attr(test, arg(value_parser = helper)))]@ n: u32 }\n"),
        ("an expression", "struct S { #[arg(long, default_value_t = helper(1))]@ n: u32 }\n"),
        ("a function without a call", "struct S { #[arg(value_parser = helper)]@ n: u32 }\n"),
        ("an option written as a call", "struct S { #[arg(value_parser(helper))]@ n: u32 }\n"),
        ("the value of a key that holds text as a string", "struct S { #[arg(help = helper(1))]@ n: u32 }\n"),
        ("a case", "#[rstest]\n#[case(helper(1))]@\nfn far(#[case] n: u32) {}\n"),
        ("a described case", "#[rstest]\n#[case::test(helper(1))]@\nfn far(#[case] n: u32) {}\n"),
        ("values of a parameter", "#[rstest]\nfn far(#[values(1, helper(1))]@ n: u32) {}\n"),
        ("test_case", "#[test_case(helper(1); \"named\")]@\nfn far(n: u32) {}\n"),
        ("an error's argument", "#[derive(Error)]\nenum E { #[error(\"{}\", helper(1))]@ A }\n"),
        ("a recorded field", "#[instrument(skip(n), fields(id = helper(1)))]@\nfn far(n: u32) {}\n"),
        ("code in the string of an unknown macro", "struct S { #[builder(default = \"helper(1) + 1\")]@ n: u32 }\n"),
        ("an unknown macro", "#[made::up(using = \"helper\")]@\nstruct S;\n"),
        ("the first of several", "struct S { #[serde(default = \"helper\")]@ n: u32,\n#[serde(default = \"helper\")] m: u32 }\n"),
    ] {
        assert_text_use(label, "helper", &format!("{HELPER}{rest}"), &[]);
    }
}

#[test]
fn text_in_an_attribute_that_names_no_code_leaves_the_search_exact() {
    for rest in [
        "struct S { #[serde(rename = \"helper\", alias = \"helper\")] n: u32 }\n",
        "struct S { #[serde(rename(serialize = \"helper\", deserialize = \"helper\"))] n: u32 }\n",
        "#[serde(tag = \"helper\", content = \"helper\", rename_all = \"helper\", expecting = \"helper\")]\nenum E { A }\n",
        "#[doc = \"helper\"]\n#[doc(alias = \"helper\")]\nstruct S;\n",
        "/// Calls [`helper`], as in `#[serde(default = \"helper\")]`.\nstruct S;\n",
        "enum E { #[error(\"helper failed: {0}\")] A(u32) }\n",
        "enum E { #[strum(serialize = \"helper\", to_string = \"helper\")] A }\n",
        "#[cfg(feature = \"helper\")]\nstruct S;\n",
        "#[cfg_attr(helper, serde(rename = \"helper\"))]\nstruct S;\n",
        "#[allow(helper)]\n#[deprecated(note = \"helper\")]\nstruct S;\n",
        "#[test]\n#[should_panic(expected = \"helper\")]\nfn other() {}\n",
        "#[test]\n#[ignore = \"helper\"]\nfn other() {}\n",
        "#[tokio::test(flavor = \"helper\")]\nasync fn other() {}\n",
        "#[serial(helper)]\nfn other() {}\n",
        "#[instrument(name = \"helper\", target = \"helper\")]\nfn other() {}\n",
        "struct S { #[arg(long, name = \"helper\", value_name = \"helper\", conflicts_with = \"helper\", env = \"helper\", help = \"helper\")] n: u32 }\n",
        "#[command(helper, about = \"helper\")]\nstruct S;\n",
        "#[rstest]\n#[case(\"helper\")]\nfn other(#[case] n: &str) {}\n",
        "#[made::up(text = \"calls helper twice\", helper = 1)]\nstruct S;\n",
        "#[made::up(helper::other, \"helper\")]\nstruct S;\n",
        "#[test]\nfn other() { println!(\"{helper}\"); }\n",
    ] {
        assert_text_use(rest, "helper", &format!("{HELPER}{rest}"), &[]);
    }
    assert_text_use("a module path", "helper", HELPER, &[("src/lib.rs", "#[path = \"helper.rs\"]\nmod other;\n"), ("src/helper.rs", "")]);
}

#[test]
fn an_attribute_names_a_helper_by_its_module_its_type_or_an_alias() {
    let codec = "mod codec { pub fn serialize(_: u32) { §; } }\n#[test]\nfn plain() { codec::serialize(1); }\n";
    let with = "struct S { #[serde(with = \"codec\")]@ n: u32 }\n";
    for (label, wanted, source) in [
        ("its module", "codec::serialize", format!("{codec}{with}")),
        ("its module, in a path", "codec::serialize", format!("{codec}struct S {{ #[serde(with = \"crate::codec\")]@ n: u32 }}\n")),
        ("its module, under an alias", "codec::serialize", format!("{codec}use codec as wire;\nstruct S {{ #[serde(with = \"wire\")]@ n: u32 }}\n")),
        ("a module that re-exports it", "codec::serialize", format!("{codec}mod outer {{ pub use super::codec::serialize; }}\nstruct S {{ #[serde(with = \"outer\")]@ n: u32 }}\n")),
        ("a module that re-exports all of its module", "codec::serialize", format!("{codec}mod outer {{ pub use super::codec::*; }}\nstruct S {{ #[serde(with = \"outer\")]@ n: u32 }}\n")),
        ("a module as an identifier", "codec::serialize", format!("{codec}#[made::up(with = codec)]@\nstruct S;\n")),
        ("its type", "T::serialize", "struct T;\nimpl T { fn serialize(_: u32) { §; } }\n#[test]\nfn plain() { T::serialize(1); }\nstruct S { #[serde(with = \"T\")]@ n: u32 }\n".into()),
        ("an alias of its type", "T::serialize", "struct T;\ntype Alias = T;\nimpl T { fn serialize(_: u32) { §; } }\n#[test]\nfn plain() { T::serialize(1); }\nstruct S { #[serde(with = \"Alias\")]@ n: u32 }\n".into()),
        ("an associated function", "T::made", "struct T;\nimpl T { fn made() -> u32 { § } }\n#[test]\nfn plain() { T::made(); }\nstruct S { #[serde(default = \"T::made\")]@ n: u32 }\n".into()),
        ("an associated function of Self", "T::made", "#[made::up(default = \"Self::made\")]@\nstruct T;\nimpl T { fn made() -> u32 { § } }\n#[test]\nfn plain() { T::made(); }\n".into()),
        ("an alias", "helper", format!("{HELPER}use helper as other;\nstruct S {{ #[serde(default = \"other\")]@ n: u32 }}\n")),
        ("another module, which names no such key", "codec::serialize", format!("{codec}struct S {{ #[serde(default = \"codec\")] n: u32 }}\n")),
        ("an unrelated module", "codec::serialize", format!("{codec}struct S {{ #[serde(with = \"other\")] n: u32 }}\n")),
    ] {
        assert_text_use(label, wanted, &source, &[]);
    }
    for key in ["from", "into", "remote", "try_from"] {
        let source = format!("struct Wire([u32; §]);\n#[test]\nfn plain() {{ let _: Wire; }}\n#[serde({key} = \"Wire\")]@\nstruct S;\n");
        assert_text_use(key, "Wire", &source, &[]);
    }
    for (label, wanted, source) in [
        ("a type before the last segment", "Mode", "#[allow(a§)]\nstruct Mode;\n#[test]\nfn plain() { let _: Mode; }\nstruct S { #[arg(default_value_t = Mode::Fast)]@ n: Mode }\n"),
        ("a field of a named type", "Wire::n", "struct Wire { n: [u32; §] }\n#[test]\nfn plain() { let _ = Wire { n: [0; 1] }; }\n#[serde(from = \"Wire\")]@\nstruct S;\n"),
        ("a variant of a named type", "Wire::A", "enum Wire { A = § }\n#[test]\nfn plain() { let _ = Wire::A; }\n#[serde(from = \"Wire\")]@\nstruct S;\n"),
        ("a type held by a field of a named type", "Inner", "struct Inner([u32; §]);\nstruct Wire { n: Inner }\n#[test]\nfn plain() { let _: Inner; }\n#[serde(from = \"Wire\")]@\nstruct S;\n"),
    ] {
        assert_text_use(label, wanted, source, &[]);
    }
}

#[test]
fn an_attribute_in_another_file_names_a_helper() {
    let user = "struct S { #[serde(with = \"crate::codec\", default = \"crate::codec::made\")]@ n: u32 }\n";
    let root = "mod codec;\nmod user;\n#[test]\nfn plain() { codec::made(); }\n";
    for path in ["tests/it/codec.rs", "tests/it/codec/mod.rs"] {
        let manifest = format!("{MANIFEST}[[test]]\nname = \"it\"\npath = \"tests/it/main.rs\"\n");
        let files = |edit: &str| {
            View::new(&[("Cargo.toml", &manifest), ("tests/it/main.rs", root), ("tests/it/user.rs", &user.replace('@', ""))])
                .with(path, &format!("pub fn made() -> u32 {{ {edit} }}\n"))
        };
        let report = run(&files("1"), &files("2"));
        let change = declaration(&report, "made");
        let expected = Uncertainty::TextUse { name: "made".into(), path: "tests/it/user.rs".into(), line: 1 };
        assert_eq!((lines(&change.tests), change.uncertainties.as_slice()), (vec!["test:it plain".into()], [expected].as_slice()), "{path}");
    }
    let moved = "#[path = \"it/other.rs\"]\nmod codec;\nstruct S { #[serde(with = \"codec\")]@ n: u32 }\n#[test]\nfn plain() { codec::serialize(); }\n";
    let base = one_binary(&moved.replace('@', "")).with("tests/it/other.rs", "pub fn serialize() { 1; }\n");
    let report = run(&base, &base.clone().with("tests/it/other.rs", "pub fn serialize() { 2; }\n"));
    assert!(matches!(declaration(&report, "serialize").uncertainties.as_slice(), [Uncertainty::TextUse { line: 3, .. }]), "{report:#?}");
}

#[test]
fn a_helper_reached_through_one_an_attribute_names_is_uncertain() {
    let source = "fn inner() -> u32 { § }\nfn outer() -> u32 { inner() }\n#[test]\nfn plain() { inner(); }\n\
                  struct S { #[serde(default = \"outer\")]@ n: u32 }\n";
    assert_text_use("through a caller", "inner", source, &[]);
    let report = run(&one_binary(&source.replace(['@'], "").replace('§', "1")), &one_binary(&source.replace(['@'], "").replace('§', "2")));
    let [uncertainty] = declaration(&report, "inner").uncertainties.as_slice() else { panic!("{report:#?}") };
    assert_eq!(uncertainty.to_string(), "the attribute or format string at tests/it.rs:5 may use `outer`");
}

#[test]
fn a_removed_or_renamed_helper_an_attribute_still_names_is_uncertain() {
    let rest = "struct S { #[serde(default = \"helper\")] n: u32 }\n";
    let base = one_binary(&format!("fn helper() -> u32 {{ 1 }}\n#[test]\nfn plain() {{ helper(); }}\n{rest}"));
    for (label, head) in [
        ("removed", format!("#[test]\nfn plain() {{ helper(); }}\n{rest}")),
        ("renamed", format!("fn fresh() -> u32 {{ 1 }}\n#[test]\nfn plain() {{ helper(); }}\n{rest}")),
    ] {
        let report = run(&base, &one_binary(&head));
        let found = &declaration(&report, "helper").uncertainties;
        assert!(found.iter().any(|one| matches!(one, Uncertainty::TextUse { name, .. } if name == "helper")), "{label}: {report:#?}");
    }
}

#[test]
fn a_use_in_another_form_is_followed_or_uncertain() {
    let source = |rest: &str| format!("mod tools {{ pub fn helper(_: u32) -> u32 {{ § }} }}\n#[test]\nfn plain() {{ tools::helper(1); }}\n{rest}");
    // Whether `far` is found, and whether the search claims to be complete.
    for (label, expected, rest) in [
        ("a glob import", (true, true), "mod far { use super::tools::*; #[test]\nfn far() { helper(1); } }\n"),
        ("a re-export", (true, true), "mod outer { pub use super::tools::helper; }\n#[test]\nfn far() { outer::helper(1); }\n"),
        ("an alias", (true, true), "use tools::helper as other;\n#[test]\nfn far() { other(1); }\n"),
        ("a function pointer", (true, true), "#[test]\nfn far() { let _: Vec<u32> = [1].into_iter().map(tools::helper).collect(); }\n"),
        ("a table of functions", (true, false), "const TABLE: &[fn(u32) -> u32] = &[tools::helper];\n#[test]\nfn far() { TABLE[0](1); }\n"),
        ("an attribute in the arguments of a macro", (true, false), "#[test]\nfn far() { wrap! { struct S { #[arg(default_value_t = tools::helper(1))] n: u32 } } }\n"),
        ("the body of a macro", (true, false), "macro_rules! call { () => { tools::helper(1) } }\n#[test]\nfn far() { call!(); }\n"),
        ("a trait used without its name", (false, false), "struct G;\nimpl Drop for G { fn drop(&mut self) { tools::helper(1); } }\n#[test]\nfn far() { let _g = G; }\n"),
        ("a fixture taken by its name", (false, false), "#[fixture]\nfn made() -> u32 { tools::helper(1) }\n#[rstest]\nfn far(made: u32) {}\n"),
    ] {
        let source = source(rest);
        let report = run(&one_binary(&source.replace('§', "1")), &one_binary(&source.replace('§', "2")));
        let change = declaration(&report, "tools::helper");
        let far = lines(&change.tests).iter().any(|line| line.contains("far"));
        assert_eq!((far, change.uncertainties.is_empty()), expected, "{label}: {change:#?}");
    }
}

#[test]
fn a_constant_a_format_string_captures_is_uncertain() {
    let source = |kind: &str, rest: &str| format!("{kind} LIMIT: usize = §;\n#[test]\nfn plain() {{ let _ = LIMIT; }}\n{rest}");
    for (kind, rest) in [
        ("const", "#[test]\nfn far() { println!(\"{LIMIT}\"); }@\n"),
        ("static", "#[test]\nfn far() { println!(\"{LIMIT:?}\"); }@\n"),
        ("const", "#[test]\nfn far() { println!(\"{:>LIMIT$}\", 1); }@\n"),
        ("const", "#[test]\nfn far() { assert!(true, r#\"{:.LIMIT$}\"#, 1.0); }@\n"),
        ("const", "enum E { #[error(\"over {LIMIT}\")]@ A }\n"),
        ("const", "#[test]\nfn far() { println!(\"{{LIMIT}} LIMIT\"); let _ = \"{LIMIT}\"; }\n"),
        ("const", "#[test]\nfn far() { println!(\"{limit}\"); }\n"),
    ] {
        assert_text_use(rest, "LIMIT", &source(kind, rest), &[]);
    }
}

#[test]
fn an_item_macro_elsewhere_does_not_unplace_a_placed_test() {
    let source = "#[test]\nfn one() { assert!(true); }\n";
    let base = one_binary(source).with("src/lib.rs", "generate_modules!();\n").with("src/lost.rs", "#[test]\nfn lost() {}\n");
    let head = base.clone().with("tests/it.rs", &source.replace("true", "!false"));
    let report = run(&base, &head);
    let change = declaration(&report, "one");
    assert_eq!((lines(&change.tests), change.uncertainties.as_slice()), (vec!["test:it one".to_string()], [].as_slice()));
    assert_eq!(lines(&report.tests), ["test:it one", "? unplaced IncompleteModuleGraph"]);
}

#[test]
fn a_recovered_file_is_a_limit_and_a_recovered_change_an_error() {
    let source = "#[test]\nfn one() { assert!(true); }\n";
    let broken = "fn broken( {\n";
    let base = one_binary(source).with("src/other.rs", broken);
    let head = one_binary(&source.replace("true", "!false")).with("src/other.rs", broken);
    let report = run(&base, &head);
    let limited: Vec<_> = report.limits.iter().map(|limit| limit.path.as_str()).collect();
    assert_eq!((limited, &report.errors), (vec!["src/other.rs"], &vec![]));
    assert_eq!(lines(&declaration(&report, "one").tests), ["test:it one"]);

    let report = run(&one_binary(source), &one_binary(broken));
    assert_eq!(report.errors.len(), 1);
    assert_eq!(report.errors[0].path, "tests/it.rs");
    assert!(report.errors[0].reason.starts_with("head: "), "{:?}", report.errors);
    assert_eq!(report.changes, []);
}

#[test]
fn an_unreadable_file_is_reported_and_never_absent() {
    let source = "fn made() {}\n#[test]\nfn one() { made(); }\n";
    let base = one_binary(source);
    let edited = one_binary(&source.replace("made() {}", "made() { let _ = 1; }"));

    let report = run(&base, &edited.clone().unreadable("tests/it.rs"));
    let expected = "head: the object is corrupt";
    assert_eq!(report.errors.iter().map(|error| (error.path.as_str(), error.reason.as_str())).collect::<Vec<_>>(), [("tests/it.rs", expected)]);
    assert_eq!(report.changes, []);

    let report = run(&base.clone().unreadable("tests/it.rs"), &edited);
    assert_eq!(report.errors[0].reason, "base: the object is corrupt");

    let report = run(&base, &edited.clone().unreadable("src/lib.rs"));
    assert_eq!(report.limits.iter().map(|limit| limit.path.as_str()).collect::<Vec<_>>(), ["src/lib.rs"]);

    let report = run(&base, &edited.unreadable("Cargo.toml"));
    assert_eq!(report.limits[0].path, "Cargo.toml");
    assert!(report.tests.iter().all(|test| test.unplaced.is_some()), "{report:#?}");

    // A removal is traced through the base package, whose gaps limit it.
    let removed = one_binary("#[test]\nfn one() { made(); }\n");
    let report = run(&base.unreadable("src/lib.rs"), &removed);
    assert_eq!(report.limits.iter().map(|limit| limit.reason.as_str()).collect::<Vec<_>>(), ["in the base: the object is corrupt"]);
}

#[test]
fn text_that_is_not_utf8_is_an_error_without_a_host_path() {
    let base = one_binary("");
    let mut head = base.clone();
    head.files.insert("tests/it.rs".into(), vec![0xff, 0xfe]);
    let report = run(&base, &head);
    assert_eq!(report.errors.len(), 1);
    assert!(report.errors[0].reason.contains("tests/it.rs"), "{:?}", report.errors);
    assert!(!report.errors[0].reason.contains("repository"), "{:?}", report.errors);
}

#[test]
fn nested_packages_and_other_paths_are_not_part_of_the_package() {
    let inner = "#[test]\nfn inner() { assert!(true); }\n";
    let base = View::new(&[
        ("a/Cargo.toml", MANIFEST),
        ("a/src/lib.rs", "#[test]\nfn outer() { assert!(true); }\n"),
        ("a/nested/Cargo.toml", "[package]\nname = \"nested\"\n"),
        ("a/nested/src/lib.rs", inner),
        ("a/notes.md", "old"),
        ("ab/src/lib.rs", inner),
    ]);
    let mut head = base.clone().with("a/notes.md", "new");
    for path in ["a/src/lib.rs", "a/nested/src/lib.rs", "ab/src/lib.rs"] {
        let text = String::from_utf8(base.files[path].clone()).unwrap().replace("true", "!false");
        head = head.with(path, &text);
    }
    let report = run_in("a", &base, &head);
    assert_clean(&report);
    assert_eq!(report.changes.iter().map(|change| change.path.as_str()).collect::<Vec<_>>(), ["a/src/lib.rs"]);
    assert_eq!(lines(&report.tests), ["lib:demo outer"]);
}

#[test]
fn a_shared_module_is_placed_in_every_binary_that_compiles_it() {
    let user = "mod common;\n#[test]\nfn uses() { common::made(); }\n";
    let shared = "pub fn made() {}\n#[test]\nfn shared() { assert!(true); }\n";
    let base = View::new(&[
        ("Cargo.toml", MANIFEST),
        ("tests/one.rs", user),
        ("tests/two.rs", user),
        ("tests/common/mod.rs", shared),
    ]);
    let head = base.clone().with("tests/common/mod.rs", &shared.replace("true", "!false").replace("made() {}", "made() { let _ = 1; }"));
    let report = run(&base, &head);
    assert_eq!(lines(&declaration(&report, "shared").tests), ["test:one common::shared", "test:two common::shared"]);
    assert_eq!(lines(&declaration(&report, "made").tests), ["test:one uses", "test:two uses"]);
}

#[test]
fn an_edition_inherited_from_the_workspace_is_read_from_the_view() {
    let member = "[package]\nname = \"demo\"\nedition.workspace = true\n";
    let source = "#[test]\nfn one() { assert!(true); }\n#[test]\nfn r#gen() {}\n";
    let base = View::new(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"demo\"]\n[workspace.package]\nedition = \"2024\"\n"),
        ("demo/Cargo.toml", member),
        ("demo/tests/it.rs", source),
    ]);
    let head = base.clone().with("demo/tests/it.rs", &source.replace("true", "!false"));
    let report = run_in("demo", &base, &head);
    assert_clean(&report);
    // `gen` is reserved from edition 2024 on, so its runtime name shows which
    // edition was read.
    assert_eq!(lines(&report.tests), ["test:it one", "test:it r#gen"]);

    let report = run_in("demo", &base, &head.clone().without("Cargo.toml"));
    assert_eq!(report.limits.iter().map(|limit| limit.path.as_str()).collect::<Vec<_>>(), ["demo/Cargo.toml"]);
    let report = run_in("demo", &base, &head.unreadable("Cargo.toml"));
    assert_eq!(report.limits.iter().map(|limit| limit.path.as_str()).collect::<Vec<_>>(), ["Cargo.toml"]);
}

#[test]
fn a_name_windows_cannot_spell_is_a_limit_on_every_host() {
    let base = one_binary("").with("src/a:b.rs", "fn one() {}\n");
    let head = base.clone().with("src/a:b.rs", "fn two() {}\n");
    let report = run(&base, &head);
    assert_eq!(report.errors.iter().map(|error| error.path.as_str()).collect::<Vec<_>>(), ["src/a:b.rs"]);
    assert_eq!(report.limits.iter().map(|limit| limit.path.as_str()).collect::<Vec<_>>(), ["src/a:b.rs"]);
}

#[test]
fn a_directory_that_is_not_repository_relative_is_refused() {
    let view = View::default();
    for directory in ["/a", "a/", "a/../b", "./a", "C:/a", "a\\b"] {
        let request = SnapshotRequest { directory, base: &view, head: &view, changed: &[], depth: NonZeroUsize::MIN };
        assert!(matches!(analyze(request), Err(SnapshotError::InvalidDirectory { .. })), "{directory}");
    }
}

/// Two views with a change of every kind, several files wide.
fn busy_views() -> (View, View) {
    let mut base = View::new(&[("Cargo.toml", MANIFEST), ("src/lib.rs", "pub fn ship() {}\n"), ("tests/common/mod.rs", "pub fn made() {}\n")]);
    let mut head = base.clone().with("tests/common/mod.rs", "pub fn made() { let _ = 1; }\n");
    for at in 0..12 {
        let source = format!("mod common;\nuse std::fmt;\nfn gone() {{}}\n#[test]\nfn t{at}() {{ common::made(); }}\n");
        base = base.with(&format!("tests/t{at}.rs"), &source);
        head = head.with(&format!("tests/t{at}.rs"), &source.replace("fn gone() {}\n", "").replace("fmt", "io"));
    }
    (base, head.with("src/broken.rs", "fn ("))
}

#[test]
fn a_report_does_not_depend_on_the_thread_count() {
    let (base, head) = busy_views();
    let with = |threads| rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap().install(|| run(&base, &head));
    let one = with(1);
    assert_eq!(declaration(&one, "made").tests.len(), 12);
    assert_eq!(one, with(8));
}

#[test]
fn a_report_does_not_depend_on_the_working_directory() {
    let (base, head) = busy_views();
    let before = run(&base, &head);
    let checkout = tempfile::tempdir().unwrap();
    let write = |path: &str, text: &str| {
        let path = checkout.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    git2::Repository::init(checkout.path()).unwrap();
    write("Cargo.toml", "[package]\nname = \"other\"\nautotests = false\n");
    write(".gitignore", "tests/\n");
    write(".ignore", "src/\n");
    write("tests/t0.rs", "#[test]\nfn different() {}\n");
    write("tests/untracked.rs", "#[test]\nfn untracked() { common::made(); }\n");
    // nextest gives this test its own process, so no other sees the change.
    std::env::set_current_dir(checkout.path()).unwrap();
    assert_eq!(run(&base, &head), before);
}
