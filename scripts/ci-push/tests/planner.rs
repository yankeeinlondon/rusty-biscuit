//! The hook's planner tools answer what the planner's own do; one that does
//! not makes the hook plan another selection than CI, and publish none.

use ci_planner::host::{ProcessTools, Revision, Tools};
use test_toolkit::{expect_level, Level};

use super::git::Fixture;
use crate::ci_push::HookTools;

#[test]
fn the_hook_lists_both_sides_of_a_change_as_the_planner_does() {
    let git = std::process::Command::new("git").arg("--version").output().is_ok();
    expect_level!(Level::L1, git, "the git command");
    let fixture = Fixture::new();
    fixture.write("justfile", "one:\n    echo one\n");
    fixture.write("just/old.just", "zero:\n");
    let base = fixture.commit("base").to_string();
    fixture.write("justfile", "one:\n    echo two\n");
    let head = fixture.commit("head").to_string();
    fixture.write("just/new.just", "two:\n");
    for revision in [Revision::Commit(&base), Revision::Commit(&head), Revision::Checkout(&head)] {
        let listed = |tools: &dyn Tools| -> Vec<(String, String)> {
            let view = tools.files(&fixture.root, revision).expect("a readable repository").expect("every file");
            view.files().map(|(path, file)| (path.to_owned(), format!("{file:?}"))).collect()
        };
        let hook = listed(&HookTools);
        assert!(hook.iter().any(|(path, _)| path == "justfile"), "{revision:?}: {hook:?}");
        assert_eq!(hook.iter().any(|(path, _)| path == "just/new.just"), matches!(revision, Revision::Checkout(_)));
        assert_eq!(hook, listed(&ProcessTools), "{revision:?}");
        assert!(HookTools.source_tree(&fixture.root, revision).expect("a readable repository").is_some());
    }
}
