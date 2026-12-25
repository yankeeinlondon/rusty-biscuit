//! When a symbol scope is captured again, over refreshes that run nothing.

use darkmatter::blast_radius::FileSelection;

use super::*;

/// A refresh of `checkout/<scope>` that may read the files named `admits`.
#[derive(Clone)]
struct Fake {
    key: SymbolRefreshKey,
    root: PathBuf,
    admits: &'static [&'static str],
}

impl Refresh for Fake {
    fn key(&self) -> &SymbolRefreshKey {
        &self.key
    }

    fn roots(&self) -> Vec<PathBuf> {
        vec![self.root.clone()]
    }

    fn admits_any(&self, refused: &[PathBuf]) -> bool {
        refused.iter().any(|path| self.admits.iter().any(|name| path.ends_with(name)))
    }
}

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
    scopes: SymbolRefreshes<Fake>,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(temp.path()).unwrap();
        for scope in ["a/src", "b/src"] {
            std::fs::create_dir_all(root.join(scope)).unwrap();
        }
        Self { _temp: temp, root, scopes: SymbolRefreshes::default() }
    }

    fn refresh(&self, scope: &str, admits: &'static [&'static str]) -> Fake {
        let key = SymbolRefreshKey {
            checkout: self.root.clone(),
            selection: FileSelection::Directory(scope.to_owned()),
            database: self.root.join("symbols.db"),
        };
        Fake { key, root: self.root.join(scope), admits }
    }

    /// `document` asks about scope `a` alone.
    fn ask(&self, document: &str, admits: &'static [&'static str]) {
        self.scopes.request(Path::new(document), Part::Slots, vec![self.refresh("a", admits)], true);
    }

    /// The one refresh queued since the last call.
    fn queued(&self) -> SymbolJob<Fake> {
        let mut jobs = self.scopes.take_demands();
        assert_eq!(jobs.len(), 1, "one refresh is queued");
        jobs.pop().unwrap()
    }

    fn idle(&self) -> bool {
        self.scopes.take_demands().is_empty()
    }

    fn change(&self, path: &str) {
        self.scopes.source_changed(&[self.root.join(path)]);
    }

    fn finish(&self, job: &SymbolJob<Fake>, refused: &[&str]) -> Option<Vec<PathBuf>> {
        let refused = refused.iter().map(|path| self.root.join(path)).collect();
        self.finish_with(job, Ok(RefreshOutcome { refused, ..RefreshOutcome::default() }))
    }

    fn finish_with(
        &self,
        job: &SymbolJob<Fake>,
        outcome: Result<RefreshOutcome, SymbolQueryError>,
    ) -> Option<Vec<PathBuf>> {
        self.scopes.finish(SymbolJobResult { key: job.refresh.key.clone(), id: job.id, outcome })
    }

    /// Scope `a`, asked about by `page.md` and verified.
    fn verified() -> Self {
        let fixture = Self::new();
        fixture.ask("page.md", &[]);
        assert!(fixture.finish(&fixture.queued(), &[]).is_none(), "an unchanged scope announces nothing");
        fixture
    }
}

#[test]
fn a_verified_scope_is_not_captured_again_however_often_it_is_asked_about() {
    let fixture = Fixture::verified();
    for _ in 0..3 {
        fixture.ask("page.md", &[]);
        fixture.ask("other.md", &[]);
    }
    assert!(fixture.idle());
}

#[test]
fn a_burst_of_changes_while_running_runs_the_scope_once_more() {
    let fixture = Fixture::new();
    fixture.ask("page.md", &[]);
    let first = fixture.queued();
    for _ in 0..3 {
        fixture.change("a/src/lib.rs");
        fixture.ask("page.md", &[]);
    }
    assert!(fixture.idle(), "nothing is queued beside the running one");
    fixture.finish(&first, &[]);
    let second = fixture.queued();
    fixture.finish(&second, &[]);
    assert!(fixture.idle());
}

#[test]
fn changes_before_the_refresh_is_dispatched_are_covered_by_it() {
    let fixture = Fixture::verified();
    fixture.change("a/src/lib.rs");
    fixture.change("a/src/other.rs");
    fixture.finish(&fixture.queued(), &[]);
    assert!(fixture.idle());
}

#[test]
fn only_a_change_that_can_reach_the_scope_verifies_it() {
    let cases: &[(&str, bool)] = &[
        ("a/src/lib.rs", true),
        ("a/src/LIB.PY", true),
        ("a/Cargo.toml", true),
        ("a/.gitignore", true),
        // A directory, one that is gone, and the one holding the scope.
        ("a/src", true),
        ("a/gone", true),
        ("a", true),
        ("a/notes.md", false),
        ("b/src/lib.rs", false),
        ("ab/lib.rs", false),
        ("a/.git/index", false),
    ];
    for (path, reaches) in cases {
        let fixture = Fixture::verified();
        std::fs::write(fixture.root.join("a/notes.md"), "").unwrap();
        fixture.change(path);
        assert_eq!(!fixture.idle(), *reaches, "{path}");
    }
}

#[test]
fn a_failed_canceled_or_unstored_refresh_waits_for_the_next_request_or_change() {
    let outcomes: [fn() -> Result<RefreshOutcome, SymbolQueryError>; 3] = [
        || Err(SymbolQueryError::IndexUnavailable { reason: darkmatter::blast_radius::IndexUnavailableReason::OpenFailed }),
        || Ok(RefreshOutcome { canceled: true, ..RefreshOutcome::default() }),
        || Ok(RefreshOutcome { unstored: true, ..RefreshOutcome::default() }),
    ];
    for outcome in outcomes {
        let fixture = Fixture::new();
        fixture.ask("page.md", &[]);
        fixture.finish_with(&fixture.queued(), outcome());
        assert!(fixture.idle(), "it does not queue itself: {:?}", outcome());
        fixture.ask("page.md", &[]);
        fixture.finish_with(&fixture.queued(), outcome());
        fixture.change("a/src/lib.rs");
        fixture.queued();
    }
}

#[test]
fn a_requester_that_admits_refused_files_gets_its_own_refresh_once() {
    let fixture = Fixture::new();
    fixture.ask("one.md", &["one.rs"]);
    fixture.finish(&fixture.queued(), &["a/src/two.rs"]);
    fixture.ask("same.md", &["one.rs"]);
    assert!(fixture.idle(), "it would be refused the same file");
    fixture.ask("two.md", &["two.rs"]);
    let second = fixture.queued();
    assert_eq!(second.refresh.admits, ["two.rs"]);
    fixture.finish(&second, &["a/src/one.rs"]);
    // Between them both files were captured.
    for (document, admits) in [("one.md", &["one.rs"]), ("two.md", &["two.rs"]), ("new.md", &["one.rs"])] {
        fixture.ask(document, admits);
        assert!(fixture.idle(), "{document}");
    }
    // A change is captured under both again, without either asking.
    fixture.change("a/src/one.rs");
    let first = fixture.queued();
    fixture.finish(&first, &["a/src/two.rs"]);
    let second = fixture.queued();
    assert_eq!(second.refresh.admits, ["two.rs"]);
    fixture.finish(&second, &["a/src/one.rs"]);
    assert!(fixture.idle());
}

#[test]
fn a_requester_waiting_on_a_running_refresh_is_judged_when_it_finishes() {
    let fixture = Fixture::new();
    fixture.ask("one.md", &["one.rs"]);
    let first = fixture.queued();
    fixture.ask("two.md", &["two.rs"]);
    assert!(fixture.idle());
    fixture.finish(&first, &["a/src/two.rs"]);
    assert_eq!(fixture.queued().refresh.admits, ["two.rs"]);
}

#[test]
fn a_refused_directory_covers_the_files_below_it() {
    let path = |text: &str| PathBuf::from(text);
    let left = [path("/a/private"), path("/a/one.rs")];
    let right = [path("/a/private/two.rs"), path("/a/three.rs")];
    assert_eq!(refused_by_both(&left, &right), [path("/a/private/two.rs")]);
    assert_eq!(refused_by_both(&right, &left), [path("/a/private/two.rs")]);
}

#[test]
fn a_refresh_asked_for_under_permissions_that_may_have_changed_is_not_run_again() {
    let fixture = Fixture::verified();
    fixture.scopes.documents_stale(&[PathBuf::from("page.md")]);
    fixture.change("a/src/lib.rs");
    assert!(fixture.idle());
    fixture.ask("page.md", &[]);
    fixture.queued();
}

#[test]
fn clearing_cancels_what_runs_and_still_announces_what_it_had_published() {
    let fixture = Fixture::new();
    fixture.ask("page.md", &[]);
    let running = fixture.queued();
    fixture.scopes.clear();
    assert!(running.cancel.load(Ordering::Acquire));
    assert!(fixture.scopes.roots().is_empty());
    // The permissions changed, so the document asks again.
    fixture.ask("page.md", &[]);
    let second = fixture.queued();
    let roots = vec![fixture.root.join("a")];
    let published = || Ok(RefreshOutcome { published: true, roots: roots.clone(), ..RefreshOutcome::default() });
    assert_eq!(fixture.finish_with(&running, published()), Some(roots.clone()));
    // The late result did not retire the second refresh.
    fixture.change("a/src/lib.rs");
    assert!(fixture.idle());
    fixture.finish(&second, &[]);
    fixture.queued();
}

#[test]
fn a_scope_lives_as_long_as_a_document_asks_about_it() {
    let fixture = Fixture::verified();
    let page = Path::new("page.md");
    fixture.ask("other.md", &[]);
    // The property observation is another job, which leaves the slots' alone.
    fixture.scopes.request(page, Part::Properties, vec![fixture.refresh("b", &[])], true);
    assert_eq!(fixture.scopes.roots().len(), 2);
    let running = fixture.queued();
    fixture.scopes.request(page, Part::Properties, Vec::new(), false);
    assert_eq!(fixture.scopes.roots().len(), 2, "a canceled job may not have reached its queries");
    fixture.scopes.request(page, Part::Properties, Vec::new(), true);
    assert_eq!(fixture.scopes.roots(), BTreeSet::from([fixture.root.join("a")]));
    assert!(running.cancel.load(Ordering::Acquire));
    fixture.scopes.forget(page);
    assert_eq!(fixture.scopes.roots().len(), 1, "other.md still asks");
    fixture.scopes.forget(Path::new("other.md"));
    assert!(fixture.scopes.roots().is_empty());
}

#[test]
fn a_save_without_watches_verifies_the_scopes_of_its_checkout() {
    let fixture = Fixture::verified();
    let elsewhere = tempfile::tempdir().unwrap();
    fixture.scopes.saved_unwatched(&elsewhere.path().join("page.md"));
    assert!(fixture.idle());
    fixture.scopes.saved_unwatched(&fixture.root.join("docs/page.md"));
    fixture.queued();
}
