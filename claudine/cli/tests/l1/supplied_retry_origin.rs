//! A live failure on a retried or resumed attempt that judges a value the
//! run supplied (a `retry.with`, or a lifecycle `set` earlier in the run)
//! names that supplier and shows no excerpt of the document's displaced line.
//! The control fails the retried attempt on the value the document writes,
//! which is excerpted.

use std::fs;

use crate::common::CliProcessFixture;

/// A required number the document writes as `3`, and the lifecycle `stack`
/// its failing first attempt runs.
fn document(stack: &str) -> String {
    format!("---\nagent: goose\n$schema:\n  qty: number(required)\nqty: 3\nfailure:\n{stack}---\n\nBody.\n")
}

/// The stderr words, with excerpts enabled as on a terminal, of a run whose
/// first attempt fails and whose retried attempt is refused before it
/// launches. `rewrite` replaces the document during the first attempt.
fn refused_retry(name: &str, stack: &str, rewrite: Option<&str>) -> String {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fixture.seed_user_config();
    let path = fixture.cwd().join("doc.md");
    fs::write(&path, document(stack)).unwrap();
    let launches = fixture.cwd().join("launches");
    let mut command = fixture.command();
    command
        .env("FAKE_DIR", &launches)
        .env("FAKE_PLAN", "fail,ok")
        .env("FORCE_COLOR", "1")
        .args(["compose", "doc.md"]);
    if let Some(text) = rewrite {
        let replacement = fixture.cwd().join("rewrite.txt");
        fs::write(&replacement, text).unwrap();
        command.env("FAKE_FIRST_REWRITE_PATH", &path).env("FAKE_FIRST_REWRITE_FROM", &replacement);
    }
    let output = command.output().unwrap();
    let words = plain_words(&String::from_utf8_lossy(&output.stderr));
    assert_ne!(output.status.code(), Some(0), "{words}");
    assert!(launches.join("launch-1.txt").exists(), "{words}");
    assert!(!launches.join("launch-2.txt").exists(), "{words}");
    words
}

/// `text` without terminal styling or block borders, as single-spaced words.
fn plain_words(text: &str) -> String {
    let mut plain = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        match character {
            // A control sequence ends at its final letter.
            '\u{1b}' => {
                if characters.next() == Some('[') {
                    characters.by_ref().find(|next| next.is_ascii_alphabetic());
                }
            }
            '┃' => {}
            other => plain.push(other),
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn a_retry_with_value_names_the_retry_and_excerpts_no_displaced_line() {
    let words = refused_retry("retry-origin-with", "  - retry: { max_attempts: 1, with: { qty: abc } }\n", None);
    assert!(words.contains("the `retry` action's `with.qty`"), "{words}");
    assert!(!words.contains("proxy") && !words.contains("qty: 3"), "{words}");
}

#[test]
fn a_value_set_before_a_retry_names_the_set_and_excerpts_no_displaced_line() {
    let words =
        refused_retry("retry-origin-set", "  - set: { qty: abc }\n  - retry: { max_attempts: 1 }\n", None);
    assert!(words.contains("a lifecycle `set` earlier in the run"), "{words}");
    assert!(!words.contains("qty: 3"), "{words}");
}

#[test]
fn a_retry_with_section_names_the_retry() {
    let words = refused_retry(
        "retry-origin-section",
        "  - retry: { max_attempts: 1, with: { prologue: ./absent.md } }\n",
        None,
    );
    assert!(words.contains("the `retry` action's `with.prologue`"), "{words}");
    assert!(!words.contains("proxy"), "{words}");
}

/// Control: the document's own wrong value, written during the first attempt,
/// is excerpted on the retry.
#[test]
fn a_documents_own_wrong_value_is_excerpted_on_a_retry() {
    let stack = "  - retry: { max_attempts: 1 }\n";
    let rewrite = document(stack).replace("qty: 3", "qty: wrong");
    let words = refused_retry("retry-origin-authored", stack, Some(&rewrite));
    assert!(words.contains("qty: wrong"), "{words}");
    assert!(!words.contains("the value came from"), "{words}");
}

/// A resumed attempt prepares through the same read. Codex's stub reports a
/// session to resume.
#[cfg(unix)]
mod resumed {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn refused_resume(name: &str, stack: &str, rewrite: Option<&str>) -> String {
        let fixture = CliProcessFixture::named(name);
        fixture.seed_user_config();
        let path = fixture.cwd().join("doc.md");
        let text = document(stack).replace("agent: goose", "agent: codex");
        fs::write(&path, &text).unwrap();
        let replacement = fixture.cwd().join("rewrite.txt");
        fs::write(&replacement, rewrite.map_or(text.clone(), |from| text.replace("qty: 3", from))).unwrap();
        let marker = fixture.cwd().join("launches.txt");
        // One thread, then a failure; the replacement lands during it.
        let stub = format!(
            "#!/bin/sh\n\
             echo run >> '{marker}'\n\
             cp '{replacement}' '{document}'\n\
             printf '%s\\n' '{{\"type\":\"thread.started\",\"thread_id\":\"thread-7\"}}'\n\
             printf '%s\\n' '{{\"type\":\"turn.started\"}}'\n\
             printf '%s\\n' '{{\"type\":\"turn.completed\",\"usage\":{{\"input_tokens\":1,\"output_tokens\":1}}}}'\n\
             exit 1\n",
            marker = marker.display(),
            replacement = replacement.display(),
            document = path.display(),
        );
        let codex = fixture.bin_dir().join("codex");
        fs::write(&codex, stub).unwrap();
        fs::set_permissions(&codex, fs::Permissions::from_mode(0o755)).unwrap();
        let output = fixture.command().env("FORCE_COLOR", "1").args(["compose", "doc.md"]).output().unwrap();
        let words = plain_words(&String::from_utf8_lossy(&output.stderr));
        assert_ne!(output.status.code(), Some(0), "{words}");
        assert_eq!(fs::read_to_string(&marker).unwrap().lines().count(), 1, "{words}");
        words
    }

    #[test]
    fn a_value_set_before_a_resume_excerpts_no_displaced_line() {
        let words = refused_resume("resume-origin-set", "  - set: { qty: abc }\n  - resume: continue\n", None);
        assert!(words.contains("a lifecycle `set` earlier in the run"), "{words}");
        assert!(!words.contains("qty: 3"), "{words}");
    }

    #[test]
    fn a_documents_own_wrong_value_is_excerpted_on_a_resume() {
        let words = refused_resume("resume-origin-authored", "  - resume: continue\n", Some("qty: wrong"));
        assert!(words.contains("qty: wrong"), "{words}");
        assert!(!words.contains("the value came from"), "{words}");
    }
}
