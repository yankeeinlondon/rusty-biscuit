//! PHP package resolution through `blast_radius`.

use crate::resolution_support::*;

const COMPOSER: (&str, &str) = ("composer.json", "{\"name\": \"demo/app\"}\n");
const HELPER_PATH: &str = "src/Util/Helper.php";
const HELPER: &str = "<?php\nnamespace App\\Util;\n\nfinal class Helper\n{\n    public static function twice($x)\n    {\n        return $x * 2;\n    }\n}\n\nfunction double($x)\n{\n    return $x + $x;\n}\n\nconst LIMIT = 3;\n";

/// A Composer package holding `App\Util\Helper`, plus `extra`.
fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![COMPOSER, (HELPER_PATH, HELPER)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_twice(repo: &Repo) {
    repo.edit(HELPER_PATH, "return $x * 2;", "return 2 * $x;");
}

#[test]
fn php_use_aliases_are_resolved() {
    let repo = package(&[(
        "src/App/Run.php",
        "<?php\nnamespace App\\App;\n\nuse App\\Util\\Helper;\nuse App\\Util\\Helper as H;\n\nfunction plain()\n{\n    return Helper::twice(1);\n}\n\nfunction aliased()\n{\n    return H::twice(2);\n}\n",
    )]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), [
        "Resolved src/App/Run.php#App\\App\\plain — Call Helper::twice@9:20",
        "Resolved src/App/Run.php#App\\App\\aliased — Call H::twice@14:15",
    ]);
    assert_eq!(route(&report, "twice", "src/App/Run.php", "App\\App\\plain"), ["Import src/App/Run.php:4"]);
    assert_eq!(route(&report, "twice", "src/App/Run.php", "App\\App\\aliased"), ["Import src/App/Run.php:5"]);
}

#[test]
fn php_qualified_and_same_namespace_names_are_resolved() {
    let repo = package(&[
        ("src/App/Full.php", "<?php\nnamespace App\\App;\n\nfunction full()\n{\n    return \\App\\Util\\Helper::twice(1);\n}\n"),
        ("src/Util/Near.php", "<?php\nnamespace App\\Util;\n\nfunction near()\n{\n    return Helper::twice(1);\n}\n"),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), [
        "Resolved src/App/Full.php#App\\App\\full — Call \\App\\Util\\Helper::twice@6:30",
        "Resolved src/Util/Near.php#App\\Util\\near — Call Helper::twice@6:20",
    ]);
    assert!(route(&report, "twice", "src/App/Full.php", "App\\App\\full").is_empty());
    assert_eq!(route(&report, "twice", "src/Util/Near.php", "App\\Util\\near"), ["Module src/Util/Helper.php:2"]);
}

#[test]
fn php_function_and_constant_imports_are_resolved() {
    let repo = package(&[(
        "src/App/Run.php",
        "<?php\nnamespace App\\App;\n\nuse function App\\Util\\double;\nuse const App\\Util\\LIMIT;\n\nfunction run()\n{\n    return double(LIMIT) + \\App\\Util\\double(2);\n}\n",
    )]);
    repo.edit(HELPER_PATH, "return $x + $x;", "return $x * 2;");
    repo.edit(HELPER_PATH, "const LIMIT = 3;", "const LIMIT = 4;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "double"), ["Resolved src/App/Run.php#App\\App\\run — Call double@9:12, Call \\App\\Util\\double@9:38"]);
    assert_eq!(route(&report, "double", "src/App/Run.php", "App\\App\\run"), ["Import src/App/Run.php:4"]);
    assert_eq!(dependents(&report, "LIMIT"), ["Resolved src/App/Run.php#App\\App\\run — Usage LIMIT@9:19"]);
}

#[test]
fn php_shadowing_and_global_fallback() {
    let repo = package(&[
        ("src/global.php", "<?php\nfunction double($x)\n{\n    return $x;\n}\n"),
        ("src/Other/Kept.php", "<?php\nnamespace App\\Other;\n\nuse App\\Util\\Helper;\n\nfunction kept()\n{\n    return Helper::twice(1);\n}\n"),
        (
            "src/Other/Own.php",
            "<?php\nnamespace App\\Other;\n\nclass Helper\n{\n    public static function twice($x)\n    {\n        return $x;\n    }\n}\n\nfunction own()\n{\n    return Helper::twice(1) + double(2);\n}\n",
        ),
    ]);
    edit_twice(&repo);
    repo.edit("src/global.php", "return $x;", "return $x + 1;");
    let report = run(repo.path());
    // `App\Other\Helper` is the namespace's own class; the import in
    // `Kept.php` still binds the seed.
    assert_eq!(dependents(&report, "App\\Util\\Helper::twice"), [
        "Resolved src/Other/Kept.php#App\\Other\\kept — Call Helper::twice@8:20",
    ]);
    // `double` is not declared in `App\Other`: PHP falls back to the global
    // function only if no `App\Other\double` exists at run time.
    assert_eq!(dependents(&report, "double"), ["NameOnly src/Other/Own.php#App\\Other\\own — Call double@14:31 (ambiguous_binding)"]);
}

#[test]
fn php_duplicate_classes_are_ambiguous() {
    let repo = package(&[
        ("src/Copy/Helper.php", HELPER),
        ("src/App/Run.php", "<?php\nnamespace App\\App;\n\nuse App\\Util\\Helper;\n\nfunction run()\n{\n    return Helper::twice(1);\n}\n"),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), ["NameOnly src/App/Run.php#App\\App\\run — Call Helper::twice@8:20 (ambiguous_binding)"]);
}

#[test]
fn php_dynamic_and_late_bound_forms_are_limited() {
    let repo = package(&[
        (
            "src/App/Late.php",
            "<?php\nnamespace App\\App;\n\nuse App\\Util\\Helper;\n\nclass Late extends Base\n{\n    public static function run($cls)\n    {\n        return static::twice(1) + parent::twice(2) + $cls::twice(3);\n    }\n}\n",
        ),
        ("src/App/Loaded.php", "<?php\nnamespace App\\App;\n\nfunction loaded($file)\n{\n    include $file;\n    return twice(1);\n}\n"),
        (
            "src/Magic/Helper.php",
            "<?php\nnamespace App\\Magic;\n\nclass Helper\n{\n    public static function __callStatic($name, $args)\n    {\n        return 0;\n    }\n}\n\nfunction magic()\n{\n    return Helper::twice(1);\n}\n",
        ),
        (
            "src/Traited/Helper.php",
            "<?php\nnamespace App\\Traited;\n\nclass Helper\n{\n    use Doubling;\n}\n\nfunction traited()\n{\n    return Helper::twice(1);\n}\n",
        ),
        (
            "src/Aliased/Run.php",
            "<?php\nnamespace App\\Aliased;\n\nclass_alias('App\\Util\\Helper', 'App\\Aliased\\Helper');\n\nfunction aliased()\n{\n    return Helper::twice(1);\n}\n",
        ),
        (
            "src/Guarded/Run.php",
            "<?php\nnamespace App\\Guarded;\n\nif (!class_exists('App\\Guarded\\Helper')) {\n    class Helper\n    {\n        public static function twice($x)\n        {\n            return $x;\n        }\n    }\n}\n\nfunction guarded()\n{\n    return Helper::twice(1);\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "App\\Util\\Helper::twice"), [
        "NameOnly src/Aliased/Run.php#App\\Aliased\\aliased — Call Helper::twice@8:20 (unsupported_form)",
        "NameOnly src/App/Late.php#App\\App\\Late::run — Call static::twice@10:24 (multiple_member_candidates), Call parent::twice@10:43 (unmodeled_scope_rule), Call $cls::twice@10:60 (unsupported_form)",
        "NameOnly src/App/Loaded.php#App\\App\\loaded — Call twice@7:12 (dynamic_import)",
        "NameOnly src/Guarded/Run.php#App\\Guarded\\guarded — Call Helper::twice@16:20 (conditional_declaration)",
        "NameOnly src/Magic/Helper.php#App\\Magic\\magic — Call Helper::twice@14:20 (unsupported_form)",
        "NameOnly src/Traited/Helper.php#App\\Traited\\traited — Call Helper::twice@11:20 (unsupported_form)",
    ]);
}

#[test]
fn php_removed_member_is_dangling() {
    let repo = package(&[(
        "src/App/Run.php",
        "<?php\nnamespace App\\App;\n\nuse App\\Util\\Helper;\n\nfunction run()\n{\n    return Helper::twice(1);\n}\n",
    )]);
    repo.edit(HELPER_PATH, "    public static function twice($x)\n    {\n        return $x * 2;\n    }\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), ["Resolved dangling src/App/Run.php#App\\App\\run — Call Helper::twice@8:20"]);
}

#[test]
fn php_members_resolve_from_written_classes() {
    let repo = Repo::committed(&[
        COMPOSER,
        (
            "src/Shapes/Point.php",
            "<?php\nnamespace App\\Shapes;\n\nfinal class Point\n{\n    public static $origin = 0;\n\n    public function norm()\n    {\n        return 1;\n    }\n\n    public function twice()\n    {\n        return $this->norm() + self::$origin;\n    }\n}\n",
        ),
        (
            "src/Shapes/Shape.php",
            "<?php\nnamespace App\\Shapes;\n\nclass Shape\n{\n    private Point $center;\n\n    public function area()\n    {\n        return 2;\n    }\n\n    final public function fixed()\n    {\n        return $this->center->norm();\n    }\n}\n",
        ),
        (
            "src/Shapes/Use.php",
            "<?php\nnamespace App\\Shapes;\n\nfunction typed(Point $p, Shape $s)\n{\n    return $p->norm() + $s->area() + $s->fixed() + Point::$origin;\n}\n\nfunction reassigned(Point $p)\n{\n    $p = other();\n    return $p->norm();\n}\n\nfunction untyped($q)\n{\n    return $q->norm();\n}\n",
        ),
    ]);
    repo.edit("src/Shapes/Point.php", "return 1;", "return 10;");
    repo.edit("src/Shapes/Point.php", "public static $origin = 0;", "public static $origin = 5;");
    repo.edit("src/Shapes/Shape.php", "return 2;", "return 20;");
    repo.edit("src/Shapes/Shape.php", "return $this->center->norm();", "return $this->center->norm() + 1;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "norm"), [
        "Established src/Shapes/Point.php#App\\Shapes\\Point::twice — Call $this->norm@15:23",
        "Resolved src/Shapes/Shape.php#App\\Shapes\\Shape::fixed — Call $this->center->norm@15:31",
        "Resolved src/Shapes/Use.php#App\\Shapes\\typed — Call $p->norm@6:16",
        "NameOnly src/Shapes/Use.php#App\\Shapes\\reassigned — Call $p->norm@12:16 (unmodeled_scope_rule)",
        "NameOnly src/Shapes/Use.php#App\\Shapes\\untyped — Call $q->norm@17:16 (unwritten_receiver_type)",
    ]);
    assert_eq!(dependents(&report, "origin"), [
        "Established src/Shapes/Point.php#App\\Shapes\\Point::twice — Usage self::$origin@15:39",
        "Resolved src/Shapes/Use.php#App\\Shapes\\typed — Usage Point::$origin@6:60",
    ]);
    // `area` may be overridden; `fixed` is final.
    assert_eq!(dependents(&report, "area"), ["NameOnly src/Shapes/Use.php#App\\Shapes\\typed — Call $s->area@6:29 (multiple_member_candidates)"]);
    assert_eq!(dependents(&report, "fixed"), ["Resolved src/Shapes/Use.php#App\\Shapes\\typed — Call $s->fixed@6:42"]);
}


#[test]
fn php_use_alias_reaches_the_class() {
    let repo = package(&[(
        "src/App/Make.php",
        "<?php\nnamespace App\\App;\n\nuse App\\Util\\Helper as H;\n\nfunction make()\n{\n    return new H();\n}\n",
    )]);
    repo.edit(HELPER_PATH, "final class Helper", "final class Helper implements \\Countable");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Helper"), [
        "Resolved src/App/Make.php#[1:10] — Usage App\\Util\\Helper@4:14",
        "Resolved src/App/Make.php#App\\App\\make — Call H@8:16",
    ]);
    assert_eq!(route(&report, "Helper", "src/App/Make.php", "App\\App\\make"), ["Import src/App/Make.php:4"]);
}

/// A removed namespaced function beside an unreadable source of the same
/// namespace: the source might declare it again.
#[test]
fn php_unreadable_namespace_source_proves_no_dangling_use() {
    let run_php = "<?php\nnamespace App\\App;\n\nuse function App\\Util\\double;\n\nfunction run()\n{\n    return double(2);\n}\n";
    let repo = package(&[("src/App/Run.php", run_php), ("src/Util/Extra.php", "<?php\nnamespace App\\Util;\n\nconst EXTRA = 1;\n")]);
    repo.edit(HELPER_PATH, "function double($x)\n{\n    return $x + $x;\n}\n\n", "");
    let control = run(repo.path());
    assert_eq!(dependents(&control, "double"), ["Resolved dangling src/App/Run.php#App\\App\\run — Call double@8:12"]);
    repo.unreadable("src/Util/Extra.php");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "double"), ["NameOnly src/App/Run.php#App\\App\\run — Call double@8:12 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["src/Util/Extra.php"]);
}

#[test]
fn php_class_alias_under_another_name_keeps_its_limit() {
    let repo = package(&[
        (
            "src/Aliased/Run.php",
            "<?php\nnamespace App\\Aliased;\n\nclass_alias('App\\Util\\Helper', 'App\\Aliased\\Alias');\n\nfunction aliased()\n{\n    return Alias::twice(1);\n}\n",
        ),
        (
            "src/Imported/Run.php",
            "<?php\nnamespace App\\Imported;\n\nuse App\\Util\\Helper as Alias;\n\nfunction imported()\n{\n    return Alias::twice(1);\n}\n",
        ),
        (
            "src/Other/Run.php",
            "<?php\nnamespace App\\Other;\n\nclass Other\n{\n    public static function twice($x)\n    {\n        return $x;\n    }\n}\n\nclass Empty_\n{\n}\n\nfunction other()\n{\n    return Other::twice(1) + Empty_::twice(2);\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    // `class_alias` leaves `Alias` unproven, so its spelling is no proof
    // of another class; an import alias is proven, and a declared class
    // proves another target whether or not it has the member.
    assert_eq!(dependents(&report, "App\\Util\\Helper::twice"), [
        "Resolved src/Imported/Run.php#App\\Imported\\imported — Call Alias::twice@8:19",
        "NameOnly src/Aliased/Run.php#App\\Aliased\\aliased — Call Alias::twice@8:19 (unsupported_form)",
    ]);
}

/// R4-F1.5: a recovered source of the namespace might declare the removed
/// function again, on either side.
#[test]
fn php_recovered_namespace_source_proves_no_dangling_use() {
    let run_php = "<?php\nnamespace App\\App;\n\nuse function App\\Util\\double;\n\nfunction run()\n{\n    return double(2);\n}\n";
    assert_damage_withholds_dangling(
        || package(&[("src/App/Run.php", run_php), ("src/Util/Extra.php", "<?php\nnamespace App\\Util;\n\nconst EXTRA = 1;\n")]),
        "src/Util/Extra.php",
        "\nfunction writing(\n",
        |repo| repo.edit(HELPER_PATH, "function double($x)\n{\n    return $x + $x;\n}\n\n", ""),
        "double",
        &["NameOnly src/App/Run.php#App\\App\\run — Call double@8:12 (incomplete_sources)".to_string()],
    );
}

#[test]
fn review7_scope_php_foreach_reads_and_catch_assignments() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = package(&[
        ("src/Old.php", "<?php\nnamespace App;\nfinal class Old { public int $x = 0; public function area() { return 1; } }\n"),
        ("src/Replacement.php", "<?php\nnamespace App;\nfinal class Replacement extends \\RuntimeException { public function area() { return 2; } }\n"),
        ("src/Scope.php", r#"<?php
namespace App;
function sequence(Old $p) {
    foreach ($p as $item) { if ($item) break; }
    foreach ($p as $key => $value) { if ($value) break; }
    return $p->area();
}
function rewritten(Old $p) {
    foreach ([new Replacement()] as $p) { return $p->area(); }
    return 0;
}
function caught(Old $p) {
    try { throw new Replacement(); }
    catch (Replacement $p) { return $p->area(); }
}
function destructured(Old $p) {
    foreach ([[new Replacement()]] as [$p]) { return $p->area(); }
    return 0;
}
function unnamed(Old $p) {
    try { throw new Replacement(); }
    catch (Replacement) { return $p->area(); }
}
"#),
    ]);
    repo.edit("src/Old.php", "return 1", "return 3");
    repo.edit("src/Replacement.php", "return 2", "return 4");
    let report = run(repo.path());
    let lines = |name| scope_sites(&report, name, "src/Scope.php").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(lines("App\\Old::area"), [(6, Resolved), (9, NameOnly), (14, NameOnly), (17, NameOnly), (22, Resolved)]);
    assert_eq!(lines("App\\Replacement::area"), [(9, NameOnly), (14, NameOnly), (17, NameOnly)]);
}
