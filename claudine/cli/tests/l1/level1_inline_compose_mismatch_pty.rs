//! L1 PTY capture of inline-compose's sequence-mismatch entry.
//!
//! The real binary draws a styled entry and an OSC 8 document link on stderr.
//! The authored `sequence` key is marked, with its value, between the
//! frontmatter lines beside it; there is no full YAML appendix.
//! Unix-only `expectrl` supplies the PTY; `expect_level!` fails if it is absent.

use expectrl::Session;
use expectrl::session::OsSession;
use std::io::Write;
use std::time::{Duration, Instant};
use test_toolkit::{Level, expect_level};

use crate::common;
use common::{CliProcessFixture, pty_available, strip_ansi, write};

/// A mismatch fixture that exercises the YAML fidelity surface: a leading
/// comment, non-canonical property order (`sequence` before `prompt`), a YAML
/// anchor + alias, and a block scalar. Both `prompt` and `sequence` are
/// non-null, so the document is an inline-compose / sequence mismatch.
// NB: a plain literal with explicit `\n` — a `\`-newline line continuation
// would strip each line's leading indentation and corrupt the YAML structure.
const MISMATCH_FIXTURE: &str = "---\n# leading comment\nsequence: &seq\n  - name: Hello\n  - name: Goodbye\nprompt: |-\n  multi\n  line\nalias: *seq\n---\nbody\n";

/// Drain whatever bytes are currently buffered on the PTY master side until a
/// quiet period or the overall deadline elapses.
fn read_all_available(session: &mut OsSession, total_deadline: Duration) -> String {
    let mut buf = Vec::new();
    let mut scratch = [0u8; 4096];
    let deadline = Instant::now() + total_deadline;
    session.set_expect_timeout(Some(Duration::from_millis(300)));
    while Instant::now() < deadline {
        match session.try_read(&mut scratch) {
            Ok(0) => break,
            Ok(n) => buf.extend_from_slice(&scratch[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// Write `MISMATCH_FIXTURE` into a fresh workspace and run
/// `claudine inline-compose <doc>` under an optimistic-color PTY, returning the
/// merged stdout/stderr transcript and the resolved document path.
fn run_mismatch_under_pty() -> (String, std::path::PathBuf) {
    let fixture = CliProcessFixture::named("level1-inline-compose-mismatch-pty");
    // Under a PTY claudine sees an interactive stdin and runs the first-run
    // wizard when the user config is absent; it would swallow the transcript.
    // (Before the fixture, this passed only because it inherited the
    // developer's own `~/.claudine/config.yaml`.)
    fixture.seed_user_config();
    let md_file = fixture.cwd().join("doc.md");
    write(&md_file, MISMATCH_FIXTURE);

    // `expectrl` needs a live `std::process::Command`; the builder's raw
    // surface hands one over carrying the same policy.
    let mut cmd = fixture.command_std();
    cmd.arg("inline-compose").arg(&md_file);
    // Force a known-good color terminal so SGR + OSC 8 are emitted regardless of
    // the inherited environment; strip anything that would suppress color.
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    cmd.env("FORCE_COLOR", "1");
    cmd.env_remove("NO_COLOR");
    cmd.env_remove("CLAUDINE_PLAIN");

    let mut session: OsSession = Session::spawn(cmd).expect("spawn PTY session");
    session.set_expect_timeout(Some(Duration::from_secs(5)));
    let transcript = read_all_available(&mut session, Duration::from_secs(5));
    let _ = session.flush();

    let canonical = md_file.canonicalize().unwrap_or(md_file);
    (transcript, canonical)
}

#[test]
fn level1_pty_mismatch_marks_the_authored_sequence_key_between_its_neighbors() {
    expect_level!(Level::L1, pty_available(), "PTY (/dev/ptmx)");
    let (transcript, _doc) = run_mismatch_under_pty();

    assert!(
        !transcript.is_empty(),
        "inline-compose on a mismatch must produce a non-empty transcript",
    );

    let plain = strip_ansi(&transcript).replace('\r', "");
    assert_eq!(plain.matches("(command/invalid-value)").count(), 1, "{transcript:?}");
    assert!(plain.contains("doc.md"), "the proven document: {transcript:?}");
    let flat = plain.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
    assert!(flat.contains("cannot run this document: its sequence key makes it an inline sequence"), "{transcript:?}");
    assert!(flat.contains("Run it with claudine sequence instead"), "{transcript:?}");
    let rows: Vec<&str> =
        plain.lines().filter_map(|line| line.strip_prefix('┃')).map(|row| row.strip_prefix(' ').unwrap_or(row).trim_end()).collect();
    let link = rows.iter().position(|row| row.ends_with("doc.md")).unwrap_or_else(|| panic!("no location link: {transcript:?}"));
    let shown: Vec<&str> = rows[link + 1..].iter().copied().filter(|row| !row.is_empty()).collect();
    assert_eq!(
        shown,
        ["   ---", "   # leading comment", " ▶ sequence: &seq", " ▶   - name: Hello", " ▶   - name: Goodbye", "   prompt: |-", "     multi"],
        "the `sequence` key and its value are marked between their neighbors, by highlight and not by carets: {transcript:?}"
    );
    assert!(!plain.contains("alias:"), "frontmatter outside the context is not shown: {transcript:?}");
}

#[test]
fn level1_pty_mismatch_emits_sgr_and_osc8_link() {
    expect_level!(Level::L1, pty_available(), "PTY (/dev/ptmx)");
    let (transcript, doc) = run_mismatch_under_pty();

    assert!(
        transcript.contains("\x1b["),
        "transcript must contain at least one SGR/CSI escape; transcript: {transcript:?}",
    );

    // The resolved document is rendered as an OSC 8 hyperlink: `\x1b]8;;<uri>`
    // with the canonical path as the target.
    assert!(
        transcript.contains("\x1b]8;;"),
        "transcript must contain an OSC 8 hyperlink introducer; transcript: {transcript:?}",
    );
    let doc_name = doc.file_name().unwrap().to_string_lossy();
    assert!(
        transcript.contains(doc_name.as_ref()),
        "OSC 8 link must reference the resolved document `{doc_name}`; transcript: {transcript:?}",
    );
}
