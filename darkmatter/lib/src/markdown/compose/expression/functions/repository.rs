//! `package(where)` and `package_area(where)`: lexical lookups over the
//! request's captured package topology (R12, R26).

use serde_json::Value;

use super::{BoundCall, FunctionBinding, SlotClass, ResolutionContext, required_text, resolve_path_shape};
use crate::markdown::compose::context::ContextGroup;
use crate::markdown::compose::expression::ExpressionError;
use crate::markdown::compose::expression::fault::{FunctionFault, FunctionRule};

pub(super) const BINDINGS: &[FunctionBinding] = &[
    FunctionBinding::context("package_area", &[], package_area_fn).slot(SlotClass::Captured),
    FunctionBinding::context("package", &[], package_fn).slot(SlotClass::Captured),
];

fn package_area_fn(call: &BoundCall<'_>, context: &ResolutionContext) -> Result<Value, ExpressionError> {
    lookup("package_area", call, context).map(|found| Value::String(found.area))
}

fn package_fn(call: &BoundCall<'_>, context: &ResolutionContext) -> Result<Value, ExpressionError> {
    lookup("package", call, context).map(|found| Value::String(found.package))
}

/// Resolves `where` to a path shape through the request's file-resolution
/// snapshot, then looks it up in the captured topology.
///
/// A missing target still has a shape, so a nonexistent descendant matches
/// lexically. A remote reference is rejected before resolution, and typed
/// `FileReference` failures keep their own classification; neither is a miss.
fn lookup(
    function: &'static str,
    call: &BoundCall<'_>,
    context: &ResolutionContext,
) -> Result<crate::markdown::compose::context::PackageMatch, ExpressionError> {
    let raw = required_text(function, call, 0)?;
    // R12 exempts only lookup misses from erroring; these functions take a
    // local path, so a URL is a contract violation rather than a miss.
    if super::is_remote_url(raw) {
        return Err(ExpressionError::violated(
            function,
            format!("{function}() does not accept HTTP(S) URLs"),
            FunctionFault::new(FunctionRule::RemoteUrl),
        ));
    }
    let path = resolve_path_shape(function, raw, context)?;
    let packages = context.observations.packages().ok_or_else(|| {
        ExpressionError::FunctionContextNotCaptured {
            function: function.to_string(),
            group: ContextGroup::Repo,
        }
    })?;
    packages
        .lookup(&path, context.repository_root.as_deref())
        .map_err(|message| {
            ExpressionError::failed(
                function,
                format!("the captured repository topology is invalid: {message}"),
                FunctionFault::new(FunctionRule::InternalDefect).with("defect", "repository_topology"),
            )
        })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use serde_json::{Value, json};
    use sniff::filesystem::repo::{Package, RepoInfo};

    use super::super::call_function;
    use crate::markdown::compose::context::capture::CapturedObservations;
    use crate::markdown::compose::context::{ContextGroup, repository_scope_catalog};
    use crate::markdown::compose::expression::{ExpressionError, ResolutionContext};

    fn package(root: &Path, name: &str, relative: &str, area: &str) -> Package {
        Package {
            name: name.to_owned(),
            relative: relative.to_owned(),
            package_area: area.to_owned(),
            path: root.join(relative),
            ..Package::default()
        }
    }

    fn monorepo(root: &Path) -> RepoInfo {
        RepoInfo {
            is_monorepo: true,
            root: root.to_path_buf(),
            packages: Some(vec![
                package(root, "tool", "tool", ""),
                package(root, "foo-lib", "foo/lib", "foo"),
                package(root, "foo-nested", "foo/lib/nested", "foo"),
            ]),
            ..RepoInfo::default()
        }
    }

    struct Fixture {
        _temp: tempfile::TempDir,
        repo: PathBuf,
        context: ResolutionContext,
    }

    /// A document in `<repo>/docs` whose request captured `topology`, wired the
    /// way `ComposeOptions` builds a function context.
    fn fixture_with(topology: impl FnOnce(&Path) -> RepoInfo) -> Fixture {
        let temp = tempfile::tempdir().unwrap();
        let repo = temp.path().join("repo");
        let cwd = repo.join("docs");
        std::fs::create_dir_all(&cwd).unwrap();
        let topology = topology(&repo);
        let snapshot = biscuit_file::FileResolutionContext::new(&cwd)
            .with_repository_scope_catalog(repository_scope_catalog(&topology, &repo).unwrap());
        let mut context = ResolutionContext::at(cwd)
            .with_repository_root(&repo)
            .with_observations(CapturedObservations::for_test_packages(&repo, &topology));
        context.file_resolution_context = snapshot;
        Fixture { _temp: temp, repo, context }
    }

    fn fixture() -> Fixture {
        fixture_with(monorepo)
    }

    fn names(fixture: &Fixture, where_value: Value) -> (Value, Value) {
        let call = |name| {
            call_function(name, std::slice::from_ref(&where_value), Some(&fixture.context))
                .expect("registered context function")
                .unwrap_or_else(|error| panic!("{name}({where_value}): {error}"))
        };
        (call("package"), call("package_area"))
    }

    #[test]
    fn nonexistent_descendants_select_the_deepest_package_and_area() {
        let fixture = fixture();
        assert_eq!(names(&fixture, json!("../foo/lib/src/lib.rs")), (json!("foo-lib"), json!("foo")));
        assert_eq!(
            names(&fixture, json!("../foo/lib/nested/src/new.rs")),
            (json!("foo-nested"), json!("foo"))
        );
        assert_eq!(names(&fixture, json!("../tool/main.rs")), (json!("tool"), json!("")));
        // An area directory with no containing package.
        assert_eq!(names(&fixture, json!("../foo/docs/guide.md")), (json!(""), json!("foo")));
        let absolute = fixture.repo.join("foo/lib/Cargo.toml");
        assert_eq!(
            names(&fixture, json!(absolute.to_string_lossy())),
            (json!("foo-lib"), json!("foo"))
        );
    }

    /// An implicit bare reference that exists only under the repository root
    /// resolves there through `FileReference`, not against the document directory.
    #[test]
    fn existing_implicit_references_resolve_before_lookup() {
        let fixture = fixture();
        std::fs::create_dir_all(fixture.repo.join("foo/lib/src")).unwrap();
        std::fs::write(fixture.repo.join("foo/lib/src/lib.rs"), "").unwrap();
        assert_eq!(names(&fixture, json!("foo/lib/src/lib.rs")), (json!("foo-lib"), json!("foo")));
    }

    /// AC17 misses are `""`, never `null`: a sibling with a shared string
    /// prefix, a repository-root file, an unobserved directory, and a path
    /// outside the repository.
    #[test]
    fn valid_misses_are_empty_strings() {
        let fixture = fixture();
        for where_value in [
            json!("../foobar/lib/src/lib.rs"),
            json!("../README.md"),
            json!("../scaffold/new/file.md"),
        ] {
            assert_eq!(names(&fixture, where_value.clone()), (json!(""), json!("")), "{where_value}");
        }
    }

    /// The repository is the document's tree root, so a relative `where` that
    /// leaves it is a boundary error, not a miss: the escaping candidate is
    /// never looked up in the topology.
    #[test]
    fn references_leaving_the_repository_tree_are_errors_not_misses() {
        let fixture = fixture();
        let reference = "../../outside/foo/lib/src/lib.rs";
        for name in ["package", "package_area"] {
            let error = call_function(name, &[json!(reference)], Some(&fixture.context))
                .unwrap()
                .unwrap_err();
            assert!(
                matches!(&error, ExpressionError::FileReference(diagnostic)
                    if diagnostic.function == name
                        && diagnostic.kind == crate::markdown::compose::expression::FileRefFailure::NotFound
                        && matches!(
                            diagnostic.source.as_deref(),
                            Some(biscuit_file::FileReferenceError::RelativeTreeEscape {
                                base_dir,
                                reference: escaping,
                                ..
                            }) if *base_dir == fixture.repo && escaping == reference
                        )),
                "{error:?}"
            );
            assert!(error.is_authoring_fatal());
        }
    }

    #[test]
    fn non_monorepo_misses_everywhere() {
        let fixture = fixture_with(|root| RepoInfo { is_monorepo: false, ..monorepo(root) });
        assert_eq!(names(&fixture, json!("../foo/lib/src/lib.rs")), (json!(""), json!("")));
    }

    #[test]
    fn remote_and_unresolvable_references_are_errors_not_misses() {
        let fixture = fixture();
        for name in ["package", "package_area"] {
            let remote = call_function(name, &[json!("https://example.com/foo/lib")], Some(&fixture.context))
                .unwrap()
                .unwrap_err();
            assert!(matches!(remote, ExpressionError::ContractViolation { .. }), "{remote:?}");
            assert!(remote.is_authoring_fatal());
            assert!(remote.to_string().contains("does not accept HTTP(S) URLs"), "{remote}");

            let vault = call_function(name, &[json!("vault:notes/x.md")], Some(&fixture.context))
                .unwrap()
                .unwrap_err();
            assert!(
                matches!(&vault, ExpressionError::FileReference(diagnostic)
                    if diagnostic.function == name
                        && matches!(
                            diagnostic.source.as_deref(),
                            Some(biscuit_file::FileReferenceError::VaultNotConfigured)
                        )),
                "{vault:?}"
            );
            assert!(vault.is_authoring_fatal());
        }
    }

    /// Ledger rows 67-68 (`where: file`, no null arm): `null` and a list fail
    /// at binding; a number converts to a text path and is looked up.
    #[test]
    fn non_text_arguments_bind_or_are_type_errors() {
        let fixture = fixture();
        for argument in [json!(null), json!(["foo"])] {
            assert!(matches!(
                call_function("package", &[argument], Some(&fixture.context)),
                Some(Err(ExpressionError::Call(_)))
            ));
        }
        assert_eq!(names(&fixture, json!(3)), names(&fixture, json!("3")));
    }

    #[test]
    fn uncaptured_repository_observation_is_fatal() {
        let mut context = fixture().context;
        context.observations = CapturedObservations::default();
        let error = call_function("package_area", &[json!("../foo/lib")], Some(&context)).unwrap().unwrap_err();
        assert!(matches!(
            error,
            ExpressionError::FunctionContextNotCaptured { group: ContextGroup::Repo, .. }
        ));
        assert!(error.is_authoring_fatal());
    }
}
