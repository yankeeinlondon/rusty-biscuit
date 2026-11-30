//! Perl package resolution through `blast_radius`: subs a file names by
//! package or imports with `use Module LIST` through `Exporter`.

use crate::resolution_support::*;

const BAR: &str = "package Foo::Bar;\nuse strict;\nuse Exporter 'import';\nour @EXPORT_OK = qw(f g);\nour %EXPORT_TAGS = (all => [qw(f g)]);\n\nsub f {\n    return 1;\n}\n\nsub g {\n    return f();\n}\n\n1;\n";
const USE: &str = "use strict;\nuse Foo::Bar qw(f);\n\nsub run {\n    return f();\n}\n";

fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![("lib/Foo/Bar.pm", BAR)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_f(repo: &Repo) {
    repo.edit("lib/Foo/Bar.pm", "return 1", "return 2");
}

#[test]
fn perl_explicit_import_and_qualified_name_resolve() {
    let repo = package(&[
        ("use.pl", "use strict;\nuse Foo::Bar qw(f);\n\nsub run {\n    return f() + &f;\n}\n\nsub qualified {\n    return Foo::Bar::f();\n}\n"),
        ("tag.pl", "use Foo::Bar qw(:all);\n\nsub run {\n    return f();\n}\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "Resolved tag.pl#run — Call f@4:12",
        "Resolved use.pl#run — Call f@5:12, Call f@5:19",
        "Resolved use.pl#qualified — Call Foo::Bar::f@9:22",
    ]);
    assert_eq!(route(&report, "f", "use.pl", "run"), ["Import use.pl:2"]);
    assert_eq!(route(&report, "f", "use.pl", "qualified"), ["Module lib/Foo/Bar.pm:1"]);
}

#[test]
fn perl_scope_relative_module_and_default_exports() {
    let repo = Repo::committed(&[
        ("Baz/Qux.pm", "package Baz::Qux;\nuse parent 'Exporter';\nour @EXPORT = qw(h);\n\nsub h {\n    return 1;\n}\n\n1;\n"),
        ("use.pl", "use Baz::Qux;\n\nsub run {\n    return h();\n}\n"),
    ]);
    repo.edit("Baz/Qux.pm", "return 1", "return 2");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "h"), ["Resolved use.pl#run — Call h@4:12"]);
    assert_eq!(route(&report, "h", "use.pl", "run"), ["Import use.pl:1"]);
}

#[test]
fn perl_exported_forwarding_reaches_the_originating_sub() {
    let repo = package(&[
        ("lib/Foo/Api.pm", "package Foo::Api;\nuse parent 'Exporter';\nuse Foo::Bar qw(f);\nour @EXPORT = qw(f);\n\n1;\n"),
        ("use.pl", "use Foo::Api;\n\nsub run {\n    return f();\n}\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "Resolved use.pl#run — Call f@4:12",
    ]);
    assert_eq!(route(&report, "f", "use.pl", "run"), ["Import use.pl:1", "Reexport lib/Foo/Api.pm:4"]);
}

#[test]
fn perl_import_binds_only_its_package_and_local_subs_shadow() {
    let repo = package(&[
        ("other.pl", "use Foo::Bar qw(f);\n\npackage Other;\n\nsub run {\n    return f();\n}\n"),
        ("shadow.pl", "use Foo::Bar qw(f);\n\nsub f {\n    return 0;\n}\n\nsub run {\n    return f();\n}\n"),
        ("unlisted.pl", "use Foo::Bar qw(g);\n\nsub run {\n    return f();\n}\n"),
        ("lexical.pl", "use Foo::Bar qw(f);\n\nsub run {\n    my sub f { return 0 }\n    return f();\n}\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "NameOnly lexical.pl#run — Call f@5:12 (unmodeled_scope_rule)",
        "NameOnly shadow.pl#run — Call f@8:12 (ambiguous_binding)",
    ]);
}

#[test]
fn perl_conflicting_module_paths_are_ambiguous() {
    let repo = package(&[("Foo/Bar.pm", "package Foo::Bar;\n1;\n"), ("use.pl", USE)]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "NameOnly use.pl#run — Call f@5:12 (ambiguous_module_route)",
    ]);
}

#[test]
fn perl_dynamic_imports_and_inc_edits_are_dynamic() {
    let repo = package(&[
        ("inc.pl", "BEGIN { unshift @INC, 'vendor' }\nuse Foo::Bar qw(f);\n\nsub run {\n    return f();\n}\n"),
        ("runtime.pl", "require Foo::Bar;\nFoo::Bar->import('f');\n\nsub run {\n    return f();\n}\n"),
        ("computed.pl", "do 'lib/Foo/Bar.pm';\n\nsub run {\n    return f();\n}\n"),
        ("lib/Custom.pm", "package Custom;\n\nsub import {\n    return;\n}\n\n1;\n"),
        ("custom.pl", "use Custom qw(f);\n\nsub run {\n    return f();\n}\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "NameOnly computed.pl#run — Call f@4:12 (dynamic_import)",
        "NameOnly custom.pl#run — Call f@4:12 (dynamic_import)",
        "NameOnly inc.pl#run — Call f@5:12 (dynamic_import)",
        "NameOnly runtime.pl#run — Call f@5:12 (dynamic_import)",
    ]);
}

#[test]
fn perl_computed_lists_typeglobs_and_eval_are_limited() {
    let repo = package(&[
        ("list.pl", "my @names = ('f');\nuse Foo::Bar @names;\n\nsub run {\n    return f();\n}\n"),
        ("glob.pl", "use Foo::Bar qw(f);\n*f = \\&CORE::print;\n\nsub run {\n    return f();\n}\n"),
        ("eval.pl", "use Foo::Bar qw(f);\neval 'sub f { 0 }';\n\nsub run {\n    return f();\n}\n"),
        ("lib/Comp.pm", "package Comp;\nuse Exporter 'import';\nour @EXPORT_OK = map { $_ } qw(f);\n\nsub f {\n    return 3;\n}\n\n1;\n"),
        ("comp.pl", "use Comp qw(f);\n\nsub run {\n    return f();\n}\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    let found = dependents(&report, "Foo::Bar::f");
    assert_eq!(found, [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "NameOnly comp.pl#run — Call f@4:12 (unsupported_form)",
        "NameOnly eval.pl#run — Call f@5:12 (unsupported_form)",
        "NameOnly glob.pl#run — Call f@5:12 (unmodeled_scope_rule)",
        "NameOnly list.pl#run — Call f@5:12 (unsupported_form)",
    ]);
}

#[test]
fn perl_conditional_exports_and_outside_defaults_are_limited() {
    let repo = package(&[
        ("lib/Cond.pm", "package Cond;\nuse Exporter 'import';\nif ($ENV{FULL}) {\n    our @EXPORT_OK = qw(f);\n}\n\nsub f {\n    return 3;\n}\n\n1;\n"),
        ("cond.pl", "use Cond qw(f);\n\nsub run {\n    return f();\n}\n"),
        ("carp.pl", "use Carp;\nuse Foo::Bar qw(f);\n\nsub run {\n    return f();\n}\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Foo::Bar::f"), [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "NameOnly carp.pl#run — Call f@5:12 (outside_scope)",
        "NameOnly cond.pl#run — Call f@4:12 (conditional_declaration)",
    ]);
}

/// `Foo::Bar->f()` is not proven either (method dispatch follows `@ISA`); the
/// search drops that site for a free sub because its written qualifier names
/// another type.
#[test]
fn perl_method_calls_are_not_proven() {
    let repo = package(&[("use.pl", "use Foo::Bar;\n\nsub run {\n    my ($obj) = @_;\n    return Foo::Bar->f() + $obj->f();\n}\n")]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "NameOnly use.pl#run — Call Foo::Bar->f@5:22 (unsupported_form), Call $obj->f@5:34 (unwritten_receiver_type)",
    ]);
}

#[test]
fn perl_removed_sub_still_imported_is_dangling() {
    let repo = package(&[(
        "use.pl",
        "use Foo::Bar qw(f);\n\nsub run {\n    return f();\n}\n\nsub qualified {\n    return Foo::Bar::f();\n}\n",
    )]);
    repo.edit("lib/Foo/Bar.pm", "sub f {\n    return 1;\n}\n\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), [
        "Established dangling lib/Foo/Bar.pm#Foo::Bar::g — Call f@8:12",
        "Resolved dangling use.pl#run — Call f@4:12",
        "Resolved dangling use.pl#qualified — Call Foo::Bar::f@8:22",
    ]);
}

#[test]
fn perl_deleted_module_is_dangling() {
    let repo = package(&[("use.pl", USE)]);
    repo.remove("lib/Foo/Bar.pm");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), ["Resolved dangling use.pl#run — Call f@5:12"]);
}

/// `use.pl` imports `f` from the exporting forwarder `Foo::Api`;
/// `Foo::Bar` is deleted.
fn forwarded() -> Repo {
    let repo = package(&[
        ("lib/Foo/Api.pm", "package Foo::Api;\nuse parent 'Exporter';\nuse Foo::Bar qw(f);\nour @EXPORT = qw(f);\n\n1;\n"),
        ("use.pl", "use Foo::Api;\n\nsub run {\n    return f();\n}\n"),
    ]);
    repo.remove("lib/Foo/Bar.pm");
    repo
}

#[test]
fn perl_deleted_forwarder_route_is_dangling() {
    let repo = forwarded();
    repo.remove("lib/Foo/Api.pm");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), ["Resolved dangling use.pl#run — Call f@4:12"]);
}

#[test]
fn perl_unreadable_forwarder_proves_no_dangling_use() {
    let repo = forwarded();
    repo.unreadable("lib/Foo/Api.pm");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "f"), ["NameOnly use.pl#run — Call f@4:12 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["lib/Foo/Api.pm"]);
}

#[test]
fn perl_inherited_class_method_call_keeps_its_limit() {
    let repo = package(&[
        ("lib/My/Kid.pm", "package My::Kid;\nuse parent -norequire, 'Foo::Bar';\n\n1;\n"),
        ("use.pl", "use Foo::Bar;\nuse My::Kid;\n\nsub run {\n    return My::Kid->f() + My::Kid::f();\n}\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    // A class method dispatches through `@ISA`, so the written package
    // proves no other target; a qualified sub call does not inherit.
    assert_eq!(dependents(&report, "f"), [
        "Established lib/Foo/Bar.pm#Foo::Bar::g — Call f@12:12",
        "NameOnly use.pl#run — Call My::Kid->f@5:21 (unsupported_form)",
    ]);
}

/// R4-F1.6, Perl: the exporting forwarder keeps its import of the deleted
/// module but parsed with recovery, on either side.
#[test]
fn perl_recovered_forwarder_proves_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            package(&[
                ("lib/Foo/Api.pm", "package Foo::Api;\nuse parent 'Exporter';\nuse Foo::Bar qw(f);\nour @EXPORT = qw(f);\n\n1;\n"),
                ("use.pl", "use Foo::Api;\n\nsub run {\n    return f();\n}\n"),
            ])
        },
        "lib/Foo/Api.pm",
        "sub writing {\n",
        |repo| repo.remove("lib/Foo/Bar.pm"),
        "f",
        &["NameOnly use.pl#run — Call f@4:12 (incomplete_sources)".to_string()],
    );
}
