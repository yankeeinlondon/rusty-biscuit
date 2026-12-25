//! Guards, sort keys, and the type scope over stored named types.
//!
//! An acyclic named type imported from a schema file is stored once in the
//! definition table and read through a reference, even when it is used once.
//! Expression analysis must still see its alternatives: every case below
//! declares the same type stored (`Choice@./types.yaml`) and written inline,
//! and requires the two to agree.

use std::path::{Path, PathBuf};

use darkmatter::markdown::compose::expression::{DeclaredTypes, Polarity, ScopedType, Shape, TypeScope, parse};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeSource};
use darkmatter::markdown::schemas::DarkmatterSchemas;
use darkmatter::markdown::{Markdown, MarkdownError};
use simplified_schema::simplified::serialize_property_atom;
use tempfile::TempDir;

/// `Choice` is an enum/object union; `Contact` aliases the object `Profile`.
const TYPES: &str = concat!(
    "kind: schema\n",
    "types:\n",
    "  Choice:\n",
    "    - enum(disabled)\n",
    "    - \"{ age: number(required) }\"\n",
    "  Profile: \"{ name: string(required) }\"\n",
    "  Contact: Profile\n",
    "  ByAlias: \"{ name: string(required), contact: Contact(required) }\"\n",
    "  ByProfile: \"{ name: string(required), contact: Profile(required) }\"\n",
);

const STORED_CHOICE: &str = "Choice(required)@./types.yaml";
const INLINE_CHOICE: &str = "\n    - enum(disabled; required)\n    - \"{ age: number(required) }(required)\"";

/// A fixture directory holding `types.yaml`, canonicalized so the document's
/// relative import resolves the same on every host.
fn fixture() -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    std::fs::write(root.join("types.yaml"), TYPES).unwrap();
    (dir, root)
}

/// A document whose `target` is declared `choice` and holds `{ age: 3 }`,
/// iterated by a `kind` region gated by `gate`.
fn guarded(choice: &str, kind: &str, gate: &str) -> String {
    format!(
        "---\n$schema:\n  target: {choice}\n  disabled: literal(disabled; required)\ntarget: {{ age: 3 }}\ndisabled: disabled\n---\n::{kind} target when=\"{gate}\"\n- {{{{ i.value }}}}\n::end-{kind}\n"
    )
}

fn options(dir: &Path, path: &Path) -> ComposeOptions {
    ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, "")).with_source_file(path.to_path_buf())
}

fn compose_in(dir: &Path, text: &str, dry_run: bool) -> Result<String, MarkdownError> {
    let path = dir.join("doc.md");
    std::fs::write(&path, text).unwrap();
    let options = if dry_run { options(dir, &path).with_dry_run() } else { options(dir, &path) };
    Markdown::try_from(path.as_path())
        .unwrap()
        .compose_with(&crate::request_support::request_at(dir, options))
        .map(|(composed, _)| composed.content().to_string())
}

fn codes(error: &MarkdownError) -> Vec<String> {
    error_diagnostics(error).into_iter().map(|diagnostic| diagnostic.code).collect()
}

/// The gate accepts the guarded object in both representations, for `::map`
/// and `::filter`, and the region renders its one entry.
#[track_caller]
fn accepted(gate: &str) {
    let (_dir, root) = fixture();
    for choice in [STORED_CHOICE, INLINE_CHOICE] {
        for kind in ["map", "filter"] {
            let composed = compose_in(&root, &guarded(choice, kind, gate), false)
                .unwrap_or_else(|error| panic!("{gate} over {choice:?} ({kind}): {error} {:?}", codes(&error)));
            assert_eq!(composed.trim_end(), "- 3", "{gate} over {choice:?} ({kind})");
        }
    }
}

/// The gate leaves a scalar possible in both representations.
#[track_caller]
fn rejected(gate: &str) {
    let (_dir, root) = fixture();
    for choice in [STORED_CHOICE, INLINE_CHOICE] {
        let error = compose_in(&root, &guarded(choice, "map", gate), false)
            .expect_err(&format!("{gate} over {choice:?} leaves a scalar"));
        assert_eq!(codes(&error), ["dm.collection.invalid_source"], "{gate} over {choice:?}");
    }
}

#[test]
fn a_type_predicate_keeps_the_object_arm_of_a_stored_union() {
    accepted("is_object(target)");
}

#[test]
fn a_negated_type_predicate_drops_the_string_arm_of_a_stored_union() {
    accepted("!is_string(target)");
}

#[test]
fn inequality_with_a_literal_drops_the_sole_enum_member_of_a_stored_union() {
    accepted("target != 'disabled'");
}

#[test]
fn inequality_with_a_finite_subject_drops_the_enum_arm_of_a_stored_union() {
    accepted("target != disabled");
}

#[test]
fn equality_with_an_object_literal_keeps_only_the_object_arm_of_a_stored_union() {
    accepted("target == { age: 3 }");
}

#[test]
fn guards_that_leave_a_scalar_still_reject_a_stored_union_source() {
    rejected("target != null");
    rejected("target == 'disabled'");
}

/// Normal and dry-run composition both accept the guarded stored union.
#[test]
fn a_dry_run_accepts_the_guarded_stored_union_like_composition() {
    let (_dir, root) = fixture();
    let text = guarded(STORED_CHOICE, "map", "is_object(target)");
    for dry_run in [false, true] {
        let composed = compose_in(&root, &text, dry_run).unwrap_or_else(|error| panic!("dry run {dry_run}: {error}"));
        assert_eq!(composed.trim_end(), "- 3", "dry run {dry_run}");
    }
}

/// A sort key typed through an alias of an object is rejected at the
/// callback, as the object named directly is.
#[test]
fn a_sort_key_through_an_object_alias_is_rejected_like_the_object() {
    let (_dir, root) = fixture();
    for member in ["ByAlias", "ByProfile"] {
        let text = format!(
            "---\n$schema:\n  team: {member}[](required)@./types.yaml\nteam:\n  - {{ name: a, contact: {{ name: x }} }}\n---\n::map team \"p => p.name\" sort=\"p => p.contact\"\n- {{{{ p }}}}\n::end-map\n"
        );
        let error = compose_in(&root, &text, false).expect_err(member);
        assert_eq!(codes(&error), ["dm.collection.invalid_sort_key"], "{member}: {error}");
        let source = error_diagnostics(&error).remove(0).source.expect("located");
        let line = text.lines().position(|line| line.starts_with("::map")).unwrap() + 1;
        let column = text.lines().nth(line - 1).unwrap().find("p.contact").unwrap() + 1;
        assert_eq!((source.line, source.column), (Some(line), Some(column)), "{member}: at p.contact");
    }
}

// ── the type-scope API ────────────────────────────────────────────────────

/// The scope of a document declaring `declarations` under `$schema`.
struct Declared {
    _dir: TempDir,
    effective: darkmatter::markdown::schemas::EffectiveSchema,
}

fn declared(declarations: &str) -> Declared {
    let (dir, root) = fixture();
    let path = root.join("doc.md");
    std::fs::write(&path, format!("---\n$schema:\n{declarations}---\nBody\n")).unwrap();
    let markdown = Markdown::try_from(path.as_path()).unwrap().with_source(ComposeSource::File(path.clone()));
    let effective = DarkmatterSchemas::new(crate::request_support::context_at(&root))
        .effective_for(&markdown)
        .expect("schema resolves")
        .expect("an effective schema");
    Declared { _dir: dir, effective }
}

/// The alternatives of `subject` on the true side of `guard`, as text.
fn narrowed(declared: &Declared, guard: &str, subject: &str) -> String {
    let types = DeclaredTypes::for_schema(Some(&declared.effective));
    let scope = TypeScope::unguarded(&types).assume(&parse(guard).unwrap(), Polarity::True);
    arms_text(&scope.type_of_expr(&parse(subject).unwrap()).expect("a subject"))
}

fn declared_text(declared: &Declared, subject: &str) -> String {
    let types = DeclaredTypes::for_schema(Some(&declared.effective));
    arms_text(&TypeScope::unguarded(&types).type_of_expr(&parse(subject).unwrap()).expect("a subject"))
}

fn arms_text(ty: &ScopedType) -> String {
    match ty.shape() {
        Shape::Unknown { .. } => "unknown".to_string(),
        Shape::Arms { arms, nullable } => {
            let mut parts: Vec<String> = arms
                .iter()
                .map(|arm| {
                    let mut arm = arm.clone();
                    arm.constraints.retain(|constraint| constraint.keyword() != "required");
                    serialize_property_atom(&arm)
                })
                .collect();
            if *nullable {
                parts.push("null".to_string());
            }
            parts.join(" | ")
        }
    }
}

/// `is_file_type` cannot hold for an object, so its true side keeps the
/// alias's declared type; for the union it proves `file` from the enum arm.
#[test]
fn is_file_type_narrows_a_stored_alias_and_union_like_their_inline_copies() {
    let stored = declared("  contact: Contact(required)@./types.yaml\n  choice: Choice(required)@./types.yaml\n");
    let inline = declared(&format!("  contact: '{{ name: string(required) }}(required)'\n  choice:{INLINE_CHOICE}\n"));
    for scope in [&stored, &inline] {
        assert_eq!(narrowed(scope, "is_file_type(contact)", "contact"), declared_text(scope, "contact"));
        assert_eq!(narrowed(scope, "is_file_type(choice)", "choice"), "file");
    }
    assert_ne!(declared_text(&stored, "contact"), "file");
}

#[test]
fn equality_with_an_enum_member_narrows_a_stored_union_to_the_literal() {
    let stored = declared("  choice: Choice(required)@./types.yaml\n");
    let inline = declared(&format!("  choice:{INLINE_CHOICE}\n"));
    for scope in [&stored, &inline] {
        assert_eq!(narrowed(scope, "choice == 'disabled'", "choice"), "literal(disabled)");
        assert_eq!(narrowed(scope, "is_object(choice)", "choice"), "{age: number(required)}");
    }
}
