//! What a scope's publication serves: answers with no listing and no source
//! read, how old an advisory answer may be, and who may see a capture that
//! was refused some files.

use super::*;
use crate::blast_radius::RefreshOutcome;
use crate::work_counters::{Work, snapshot};

/// `run`'s result with the directories it listed and the source files it
/// read for a symbol scope.
fn counted<T>(run: impl FnOnce() -> T) -> (T, (u64, u64)) {
    let before = snapshot();
    let result = run();
    let work = snapshot().since(&before);
    (result, (work.get(Work::SymbolScopeListing), work.get(Work::SymbolSourceRead)))
}

/// Ages every publication by `seconds`.
fn age_publications(fixture: &Fixture, seconds: i64) {
    let sql = format!("UPDATE package SET last_used = last_used - {seconds}");
    tree_hugger::cache::testing::execute(&fixture.database(), &sql);
}

/// Publishes the scope of `name(args)` through the refresh an editor's
/// answer asks for.
fn refresh(context: &ResolutionContext, name: &str, args: Vec<Value>) -> RefreshOutcome {
    let editor = stored_only(&next_request(context), 0);
    call(name, args, &editor).unwrap();
    let refreshes = editor.data.take_symbol_refreshes();
    assert_eq!(refreshes.len(), 1, "{refreshes:?}");
    refreshes[0].run(&AtomicBool::new(false)).unwrap()
}

/// `context` in a new command, which shares nothing but the database.
fn next_request(context: &ResolutionContext) -> ResolutionContext {
    let mut next = context.clone();
    next.data = crate::markdown::compose::DataRuntime::new();
    next
}

fn public_names(context: &ResolutionContext) -> Value {
    call("get_public_symbols", vec![], context).unwrap()
}

#[test]
fn a_published_scope_answers_a_command_without_listing_or_reading_even_once_its_sources_are_gone() {
    let fixture = Fixture::new();
    let first = fixture.context("a/lib/docs");
    let (names, (listings, reads)) = counted(|| public_names(&first));
    assert_eq!(names, json!(["alpha", "hidden_secret"]));
    assert_eq!(reads, 3, "the first use captures the area's three source files");
    assert!(listings > 0);

    std::fs::remove_dir_all(fixture.root.join("a/lib/src")).unwrap();
    std::fs::remove_dir_all(fixture.root.join("a/other/src")).unwrap();
    let warm = next_request(&first);
    let mark = warm.data.read_mark();

    assert_eq!(counted(|| public_names(&warm)), (names, (0, 0)));

    let observed = warm.data.observations_since(mark);
    let entry = |path: &str| biscuit_file::to_forward_slash_string(&fixture.root.join(path));
    let of = |kind: ObservationKind| -> Vec<(String, Option<[u8; 32]>)> {
        observed.iter().filter(|seen| seen.kind == kind).map(|seen| (seen.entry.clone(), seen.hash)).collect()
    };
    assert_eq!(of(ObservationKind::Listing), [(entry("a"), None)]);
    assert_eq!(
        of(ObservationKind::Indexed),
        ["a/lib/src/lib.rs", "a/lib/src/secret.rs", "a/other/src/lib.rs"].map(|path| (entry(path), None))
    );
    assert!(of(ObservationKind::File).is_empty(), "{observed:?}");
    assert!(warm.data.read_set().contains(&entry("a/lib/src/lib.rs")));
}

#[test]
fn every_function_answers_the_editor_from_the_publication_alone() {
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    let glob = || vec![json!("../../other/**/*.rs#be*")];
    for (name, args) in [
        ("get_public_symbols", vec![]),
        ("get_symbols", vec![json!("alpha")]),
        ("get_symbols", glob()),
    ] {
        assert!(refresh(&context, name, args).published, "{name} is published first by its own refresh");
    }
    std::fs::remove_dir_all(fixture.root.join("a/lib/src")).unwrap();
    std::fs::remove_dir_all(fixture.root.join("a/other")).unwrap();
    let editor = stored_only(&next_request(&context), 1);

    let (answers, work) = counted(|| {
        [
            public_names(&editor),
            call("get_symbols", vec![json!("*l*")], &editor).unwrap(),
            call("find_symbol", vec![json!("alpha")], &editor).unwrap(),
            call("get_symbols", glob(), &editor).unwrap(),
            call("find_symbol", glob(), &editor).unwrap(),
        ]
    });

    assert_eq!(work, (0, 0));
    let [public, package, alpha, by_glob, one_by_glob] = answers;
    assert_eq!(public, json!(["alpha", "hidden_secret"]));
    assert_eq!(qualified_names(&package), ["alpha", "private_helper"]);
    assert_eq!((alpha["path"].as_str(), alpha["span"]["line"].as_u64()), (Some("a/lib/src/lib.rs"), Some(1)));
    assert_eq!(qualified_names(&by_glob), ["beta"]);
    assert_eq!(one_by_glob, by_glob[0]);
}

#[test]
fn a_glob_publishes_only_the_files_it_selects_under_its_own_name() {
    let fixture = Fixture::new();
    let context = fixture.context("notes");
    let select = |context: &ResolutionContext, query: &str| call("get_symbols", vec![json!(query)], context).unwrap();

    let (found, (_, reads)) = counted(|| select(&context, "a/other/**#*"));
    assert_eq!((qualified_names(&found), reads), (vec!["Widget".to_owned(), "beta".to_owned()], 1));

    let editor = stored_only(&next_request(&context), 1);
    assert_eq!(select(&editor, "a/other/**#*"), found);
    // The same files, but another pattern, or the same pattern written from
    // another place, has no publication.
    assert_eq!(select(&editor, "a/other/src/**#*"), json!([]));
    let elsewhere = stored_only(&next_request(&fixture.context("a/lib/docs")), 1);
    refresh(&context, "get_symbols", vec![json!("./**/*.rs#*")]);
    assert_eq!(select(&elsewhere, "./**/*.rs#*"), json!([]));
}

#[test]
fn an_advisory_answer_is_verified_again_once_it_is_older_than_the_bound() {
    let fixture = Fixture::new();
    let context = fixture.context("a/docs");
    assert_eq!(public_names(&context), json!(["alpha", "beta", "hidden_secret"]));
    // One file edited, one removed, one renamed, one added.
    let source = |path: &str| fixture.root.join("a/lib/src").join(path);
    std::fs::write(source("lib.rs"), "pub fn alpha_two() {}\n").unwrap();
    std::fs::rename(source("secret.rs"), source("renamed.rs")).unwrap();
    std::fs::remove_file(fixture.root.join("a/other/src/lib.rs")).unwrap();
    std::fs::write(source("added.rs"), "pub fn added() {}\n").unwrap();
    let bound = crate::blast_radius::symbols::ADVISORY_AGE.as_secs() as i64;

    age_publications(&fixture, bound - 60);
    assert_eq!(
        counted(|| public_names(&next_request(&context))),
        (json!(["alpha", "beta", "hidden_secret"]), (0, 0)),
        "a younger publication still answers"
    );

    age_publications(&fixture, 61);
    let (names, (_, reads)) = counted(|| public_names(&next_request(&context)));
    assert_eq!(names, json!(["added", "alpha_two", "hidden_secret"]));
    assert_eq!(reads, 3);
    let moved = call("find_symbol", vec![json!("a/**#hidden_secret")], &next_request(&context)).unwrap();
    assert_eq!(moved["path"], "a/lib/src/renamed.rs");

    // Verified now, so the next command reads the publication again, and a
    // clock that moved back proves nothing.
    assert_eq!(counted(|| public_names(&next_request(&context))).1, (0, 0));
    age_publications(&fixture, -2 * bound);
    assert_eq!(counted(|| public_names(&next_request(&context))).1.1, 3);
}

#[test]
fn a_command_that_asks_for_current_declarations_sees_an_edit_at_once() {
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    let names = |context: &ResolutionContext| qualified_names(&call("get_symbols", vec![json!("alpha*")], context).unwrap());
    assert_eq!(names(&context), ["alpha"]);

    std::fs::write(fixture.root.join("a/lib/src/lib.rs"), "pub fn alpha_now() {}\n").unwrap();

    assert_eq!(names(&next_request(&context)), ["alpha_now"]);
    // The same request keeps one answer, and an advisory call after it uses
    // that capture rather than reading again.
    let area = next_request(&fixture.context("a/docs"));
    let (_, (_, reads)) = counted(|| call("get_symbols", vec![json!("*")], &area).unwrap());
    assert_eq!(reads, 3);
    assert_eq!(counted(|| public_names(&area)).1, (0, 0));
    assert_eq!(area.data.observations_since(Default::default()).iter().filter(|seen| seen.kind == ObservationKind::Indexed).count(), 0);
}

#[test]
fn test_declarations_are_never_offered_as_public_names() {
    let fixture = Fixture::new();
    std::fs::write(fixture.root.join("a/lib/Cargo.toml"), "[package]\nname = \"a-lib\"\n").unwrap();
    std::fs::create_dir_all(fixture.root.join("a/lib/tests")).unwrap();
    std::fs::write(fixture.root.join("a/lib/tests/support.rs"), "pub fn support_only() {}\n").unwrap();
    std::fs::write(fixture.root.join("a/lib/src/secret.rs"), "#[cfg(test)]\npub fn fixture_only() {}\n").unwrap();
    let context = fixture.context("a/lib/docs");

    assert_eq!(public_names(&context), json!(["alpha"]));
    assert_eq!(counted(|| public_names(&next_request(&context))), (json!(["alpha"]), (0, 0)), "nor by its publication");
}

#[test]
fn a_partial_capture_is_served_to_gated_readers_alone_and_keeps_the_rows_it_was_refused() {
    let fixture = Fixture::new();
    let secret = fixture.root.join("a/lib/src/secret.rs");
    let context = fixture.context("a/docs");
    let gate = DenyingGate::new(secret.clone(), true);
    let slot = |context: &ResolutionContext, gate: &Arc<DenyingGate>| gated(&next_request(context), gate);

    // First, and refused a file: published for gated readers only.
    let outcome = refresh(&gated(&context, &gate), "get_public_symbols", vec![]);
    assert_eq!((outcome.published, outcome.refused), (true, vec![secret.clone()]));
    assert_eq!(public_names(&stored_only(&slot(&context, &gate), 1)), json!(["alpha", "beta"]));
    assert_eq!(public_names(&stored_only(&next_request(&context), 1)), json!([]), "no complete publication exists");
    age_publications(&fixture, 10);
    let (names, (_, reads)) = counted(|| public_names(&next_request(&context)));
    assert_eq!((names, reads), (json!(["alpha", "beta", "hidden_secret"]), 3), "so an ungated command captures");

    // With that complete publication, a refused capture carries over the row
    // it may not read, which its own reader is never shown.
    std::fs::write(&secret, "pub fn hidden_edit() {}\n").unwrap();
    std::fs::write(fixture.root.join("a/other/src/lib.rs"), OTHER.replace("beta", "beta_two")).unwrap();
    assert!(refresh(&gated(&context, &gate), "get_public_symbols", vec![]).published);
    assert_eq!(public_names(&stored_only(&slot(&context, &gate), 1)), json!(["alpha", "beta_two"]));
    let open = DenyingGate::new(secret.clone(), false);
    assert_eq!(
        public_names(&stored_only(&slot(&context, &open), 1)),
        json!(["alpha", "beta_two", "hidden_secret"]),
        "a reader allowed the file gets its last known declarations"
    );
    assert_eq!(
        public_names(&stored_only(&next_request(&context), 1)),
        json!(["alpha", "beta", "hidden_secret"]),
        "the complete publication is untouched"
    );

    // Nothing refused any more: the capture is complete for everyone.
    assert!(refresh(&gated(&context, &open), "get_public_symbols", vec![]).published);
    for reader in [slot(&context, &open), next_request(&context)] {
        assert_eq!(public_names(&stored_only(&reader, 1)), json!(["alpha", "beta_two", "hidden_edit"]));
    }
}

#[test]
fn a_published_file_is_admitted_again_on_every_use() {
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    public_names(&context);
    let secret = fixture.root.join("a/lib/src/secret.rs");
    let secret_entry = biscuit_file::to_forward_slash_string(&secret);
    let gate = DenyingGate::new(secret, false);
    let editor = stored_only(&gated(&next_request(&context), &gate), 1);
    assert_eq!(public_names(&editor), json!(["alpha", "hidden_secret"]));

    gate.deny.store(true, Ordering::SeqCst);
    let mark = editor.data.read_mark();
    assert_eq!(public_names(&editor), json!(["alpha"]), "refused since the answer was memoized");
    let observed = editor.data.observations_since(mark);
    assert!(observed.iter().all(|seen| seen.entry != secret_entry), "{observed:?}");
    assert_eq!(public_names(&gated(&next_request(&context), &gate)), json!(["alpha"]));
}

#[test]
fn a_canceled_refresh_publishes_nothing() {
    /// Sets the flag when the capture asks to read the second source file.
    struct CancelAt<'a>(&'a AtomicBool, &'a Path);
    impl tree_hugger::blast_radius::LocalReadObserver for CancelAt<'_> {
        fn admit(&self, path: &Path, _: tree_hugger::blast_radius::LocalProbe) -> bool {
            if path == self.1 {
                self.0.store(true, Ordering::SeqCst);
            }
            true
        }
    }
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    public_names(&context);
    std::fs::write(fixture.root.join("a/lib/src/lib.rs"), "pub fn alpha_two() {}\n").unwrap();
    let cache = Arc::new(tree_hugger::cache::SymbolCache::open(fixture.database()));
    let index = crate::blast_radius::SymbolIndex::new(&fixture.root, Some(cache), false);
    let cancel = AtomicBool::new(false);
    let last = fixture.root.join("a/other/src/lib.rs");

    let area = crate::blast_radius::FileSelection::Directory("a".into());
    let outcome = index.refresh(&area, &CancelAt(&cancel, &last), &cancel).unwrap().outcome;

    assert_eq!((outcome.canceled, outcome.published), (true, false), "{outcome:?}");
    assert_eq!(public_names(&stored_only(&next_request(&context), 1)), json!(["alpha", "hidden_secret"]));
}

#[test]
fn a_deletion_changes_the_publication_though_nothing_is_analyzed() {
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    refresh(&context, "get_public_symbols", vec![]);
    let after = |context: &ResolutionContext| public_names(&stored_only(&next_request(context), 1));

    std::fs::remove_file(fixture.root.join("a/lib/src/secret.rs")).unwrap();
    let outcome = refresh(&context, "get_public_symbols", vec![]);
    assert_eq!((outcome.analyzed, outcome.published), (0, true));
    assert_eq!(after(&context), json!(["alpha"]));

    // Down to no source file at all, which is an inventory like any other.
    std::fs::remove_dir_all(fixture.root.join("a/lib/src")).unwrap();
    std::fs::remove_dir_all(fixture.root.join("a/other/src")).unwrap();
    let outcome = refresh(&context, "get_public_symbols", vec![]);
    assert_eq!((outcome.analyzed, outcome.published), (0, true));
    assert_eq!(after(&context), json!([]));
}

#[test]
fn a_capture_that_could_not_be_stored_says_so() {
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    assert!(!refresh(&context, "get_public_symbols", vec![]).unstored);
    let refuse = "CREATE TRIGGER refuse BEFORE INSERT ON file BEGIN SELECT RAISE(ABORT, 'refused'); END";
    tree_hugger::cache::testing::execute(&fixture.database(), refuse);
    std::fs::write(fixture.root.join("a/lib/src/secret.rs"), "pub fn later() {}\n").unwrap();
    let outcome = refresh(&context, "get_public_symbols", vec![]);
    assert_eq!((outcome.unstored, outcome.published), (true, false), "{outcome:?}");
}

#[test]
fn a_scope_with_nothing_admitted_creates_no_database() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.root.join("a/lib/docs/empty")).unwrap();
    let context = fixture.context("a/lib/docs");
    assert_eq!(call("get_symbols", vec![json!("./empty/**#*")], &context).unwrap(), json!([]));
    assert!(!fixture.database().exists());
}

#[test]
fn damaged_rows_are_left_out_for_the_editor_and_make_a_command_capture_again() {
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    public_names(&context);
    tree_hugger::cache::testing::execute(
        &fixture.database(),
        &format!(
            "DELETE FROM section WHERE analysis_key = (SELECT analysis_key FROM file WHERE path = x'{}')",
            path_key_hex(&fixture.root.join("a").join("lib").join("src").join("secret.rs"))
        ),
    );

    assert_eq!(public_names(&stored_only(&next_request(&context), 1)), json!(["alpha"]));
    let (names, (_, reads)) = counted(|| public_names(&next_request(&context)));
    assert_eq!((names, reads), (json!(["alpha", "hidden_secret"]), 3));
    assert_eq!(counted(|| public_names(&next_request(&context))).1, (0, 0), "the capture repaired the rows");
}

/// The stored key of `path`: a platform tag, then the native bytes.
fn path_key_hex(path: &Path) -> String {
    #[cfg(unix)]
    let (tag, bytes) = (0u8, std::os::unix::ffi::OsStrExt::as_bytes(path.as_os_str()).to_vec());
    #[cfg(windows)]
    let (tag, bytes) = (
        1u8,
        std::os::windows::ffi::OsStrExt::encode_wide(path.as_os_str()).flat_map(u16::to_le_bytes).collect::<Vec<u8>>(),
    );
    std::iter::once(tag).chain(bytes).map(|byte| format!("{byte:02X}")).collect()
}
