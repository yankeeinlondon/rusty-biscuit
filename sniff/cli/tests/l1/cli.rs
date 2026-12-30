use std::path::{Path, PathBuf};

use predicates::prelude::*;
use serde_json::Value;

use crate::common;
use common::DisposableAmbientContext as _;

#[test]
fn files_association_is_stable_inside_a_large_monorepo() {
    let fixture = common::SniffCliFixture::named("sniff-files-association");
    let root = fixture.cwd();
    git2::Repository::init(root).unwrap();
    let area = root.join("area");
    let package = area.join("lib");
    std::fs::create_dir_all(package.join("src")).unwrap();
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"area/lib\"]\n",
    )
    .unwrap();
    std::fs::write(
        package.join("Cargo.toml"),
        "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::write(package.join("src/lib.rs"), "pub fn sample() {}\n").unwrap();
    for index in 0..3 {
        std::fs::write(
            package.join(format!("image-{index}.png")),
            b"\x89PNG\r\n\x1a\n",
        )
        .unwrap();
    }
    for index in 0..7 {
        std::fs::write(package.join(format!("note-{index}.txt")), "text\n").unwrap();
    }
    std::fs::write(area.join("README.md"), "# Area\n").unwrap();
    std::fs::write(area.join("justfile"), "default:\n    echo sample\n").unwrap();
    // A sibling outside every `--base`: a walk that strays into it visits at
    // least this many entries, which the `entries_visited` bound below catches
    // directly. It need not exceed the 10,000-file inventory cap, which would
    // cost seconds of fixture writes on Windows.
    const UNRELATED: u64 = 64;
    let unrelated = root.join("unrelated");
    std::fs::create_dir(&unrelated).unwrap();
    for index in 0..UNRELATED {
        std::fs::write(unrelated.join(format!("file-{index}.txt")), "text\n").unwrap();
    }

    for (base, total) in [(&area, 14), (&package.join("src"), 12)] {
        let output = fixture
            .command()
            .args([
                "--base", base.to_str().unwrap(), "--perf", "files", "--json",
            ])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let json: Value = serde_json::from_slice(&output).unwrap();
        let counters = &json["performance"]["counters"];
        assert_eq!(counters["filesystem.file_inventory.files_accepted"], total, "{json}");
        let visited = counters["filesystem.walk.entries_visited"].as_u64().unwrap();
        assert!(visited < UNRELATED, "the walk left `--base`: {json}");
        for counter in [
            "git.status_walks",
            "filesystem.docs.documents_parsed",
            "filesystem.file_inventory.entries_over_cap",
        ] {
            assert_eq!(counters[counter].as_u64().unwrap_or(0), 0, "{json}");
        }
        let mut previous = None;
        for verbose in [false, true, false] {
            let mut command = fixture.command();
            command.args([
                "--base", base.to_str().unwrap(), "files", "--association", "image", "--json",
            ]);
            if verbose {
                command.arg("-v");
            }
            let output = command.assert().success().get_output().stdout.clone();
            let json: Value = serde_json::from_slice(&output).unwrap();
            assert!(json.get("truncated").is_none(), "{json}");
            assert_eq!(json["total_files"], 3);
            assert_eq!(json["by_association"][0]["file_count"], 3);
            let percentage = json["by_association"][0]["percentage"].as_f64().unwrap();
            assert!(
                (percentage - 300.0 / f64::from(total)).abs() < 0.0001,
                "{json}"
            );
            if let Some(previous) = previous.as_ref() {
                assert_eq!(&json, previous);
            }
            previous = Some(json);
        }
        // Verbose filtered text appends the captured image list; non-verbose
        // keeps the existing report. The captured paths are relative to the
        // scan root — the owning package root for the package-subdirectory
        // base, the area base itself otherwise.
        let expected_labels: Vec<String> = if base == &area {
            (0..3)
                .map(|index| plain_files_label(&Path::new("lib").join(format!("image-{index}.png"))))
                .collect()
        } else {
            (0..3).map(|index| format!("image-{index}.png")).collect()
        };
        for verbose in [false, true, false] {
            let mut command = fixture.command();
            command.args([
                "--base", base.to_str().unwrap(), "--plain", "files", "--association", "image",
            ]);
            if verbose {
                command.arg("-v");
            }
            let output = command.assert().success().get_output().stdout.clone();
            let text = String::from_utf8(output).unwrap();
            assert!(
                text.contains(&format!("3 ({:.1}%)", 300.0 / f64::from(total))),
                "{text}"
            );
            assert!(!text.contains("Incomplete scan"), "{text}");
            if verbose {
                assert_files_list_entries(&text, &expected_labels);
            } else {
                assert!(!text.contains("Files:"), "{text}");
            }
        }
    }
}

fn run_isolated_software(args: &[&str]) -> assert_cmd::assert::Assert {
    // These tests verify the CLI contract, not the host's installed inventory.
    // The fake-only escape proves no host executable can be version-probed.
    let fixture = common::SniffCliFixture::named("sniff-software-contract");
    fixture
        .command_builder()
        // Proves the absence of every host program: `sniff software` must find
        // no `rg`, `fd`, `node`, or any other real binary to version-probe.
        .fake_only_path()
        .build()
        .args(args)
        .assert()
}

// ============================================================================
// Filtered verbose file-list helpers
// ============================================================================

/// The reversible label for a well-formed Unicode relative path. The only
/// applicable label transform for such names is backslash doubling (native
/// Windows separators); control bytes and non-Unicode values do not occur in
/// these fixtures and are covered by renderer unit tests.
fn plain_files_label(relative: &Path) -> String {
    relative.to_string_lossy().replace('\\', "\\\\")
}

/// The file-list entries of a report, in order: the text after each bullet,
/// with any hanging-indent continuation lines joined by one space.
///
/// The list ends at the first blank or unindented line after its heading
/// (the language and framework details are unindented).
fn file_list_entries(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    lines
        .by_ref()
        .find(|line| line.trim() == "Files:")
        .unwrap_or_else(|| panic!("verbose filtered report must carry a Files: heading:\n{text}"));
    let mut entries: Vec<String> = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if let Some(entry) = trimmed.strip_prefix("- ") {
            entries.push(entry.to_string());
        } else if !trimmed.is_empty()
            && line.starts_with(char::is_whitespace)
            && let Some(entry) = entries.last_mut()
        {
            entry.push(' ');
            entry.push_str(trimmed);
        } else {
            break;
        }
    }
    entries
}

/// Asserts a filtered verbose `files` report lists exactly `labels`, once
/// each, under a `Files:` heading, in the given native sorted order.
///
/// Each entry must equal its reversible label exactly: a piped subprocess
/// has no OSC8 capability, and the list then renders the bare label with no
/// link syntax or added escapes.
fn assert_files_list_entries(text: &str, labels: &[String]) {
    assert_eq!(
        file_list_entries(text),
        labels,
        "file list must hold exactly the reversible labels, in native order:\n{text}"
    );
}

/// Runs a filtered verbose report inside a pseudo-terminal that advertises
/// OSC8 support, returning the raw output (escape sequences included).
///
/// A piped subprocess renders no hyperlinks, so destination identity needs a
/// TTY; the `WezTerm` program name is one `biscuit-terminal` recognizes as
/// OSC8-capable.
#[cfg(unix)]
fn osc8_report(mut command: std::process::Command) -> String {
    use expectrl::{Eof, Expect, Session};
    command.env("TERM_PROGRAM", "WezTerm");
    let mut session = Session::spawn(command).expect("spawn sniff in a PTY");
    session.set_expect_timeout(Some(std::time::Duration::from_secs(60)));
    let captures = session.expect(Eof).expect("report runs to EOF");
    let raw = String::from_utf8_lossy(captures.as_bytes()).into_owned();
    let status = session.get_process_mut().wait().expect("child exit status");
    assert!(
        format!("{status:?}").ends_with(", 0)"),
        "report must succeed ({status:?}):\n{raw:?}"
    );
    raw
}

/// The non-empty OSC8 destinations of a raw report, in order (closing
/// sequences carry an empty destination and are skipped).
#[cfg(unix)]
fn osc8_destinations(raw: &str) -> Vec<String> {
    raw.split("\x1b]8;;")
        .skip(1)
        .filter_map(|rest| {
            let end = rest.find(['\x1b', '\x07'])?;
            let destination = &rest[..end];
            (!destination.is_empty()).then(|| destination.to_string())
        })
        .collect()
}

/// Asserts an OSC8 report links each listed label to its native absolute
/// file, and that the rich labels equal the plain reversible labels once the
/// renderer's styling and OSC8 sequences are stripped.
#[cfg(unix)]
fn assert_osc8_destination_identity(
    command: std::process::Command,
    root: &Path,
    stored_paths: &[PathBuf],
    labels: &[String],
) {
    let raw = osc8_report(command);
    let visible = biscuit_terminal::prelude::strip_escape_codes(&raw).replace('\r', "");
    assert_files_list_entries(&visible, labels);
    let destinations = osc8_destinations(&raw);
    let mut expected: Vec<PathBuf> = stored_paths
        .iter()
        .map(|relative| identity_path(&root.join(relative)))
        .collect();
    expected.sort();
    assert_eq!(
        destinations.len(),
        expected.len(),
        "one destination per listed file:\n{raw:?}"
    );
    for (destination, expected) in destinations.iter().zip(&expected) {
        let native = identity_path(&file_url_to_native_path(destination));
        assert_eq!(
            &native, expected,
            "decoded destination {destination} must identify the native file"
        );
    }
}

/// Percent-decodes a file-URL path segment per RFC 3986 (tests only).
#[cfg_attr(windows, allow(dead_code, reason = "only the unix-gated OSC8 link-identity tests use it"))]
fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                out.push(byte);
                index += 3;
                continue;
            }
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Converts a `file://` URL back to its native path for identity comparison,
/// allowing the URL forms the encoder produces on Windows (forward slashes,
/// lowered drive letter, `file://server/share` network shares).
#[cfg_attr(windows, allow(dead_code, reason = "only the unix-gated OSC8 link-identity tests use it"))]
fn file_url_to_native_path(url: &str) -> PathBuf {
    let rest = url.strip_prefix("file://").expect("file URL");
    // `file:///…` has an empty authority; `file://server/share/…` names a
    // network share (Windows encoder output).
    let (server, path_part) = match rest.strip_prefix('/') {
        Some(after) => (None, after),
        None => {
            let (server, share) = rest.split_once('/').expect("UNC share path");
            (Some(server), share)
        }
    };
    let decoded = percent_decode(path_part);
    #[cfg(windows)]
    {
        let decoded = decoded.replace('/', "\\");
        if let Some(server) = server {
            return PathBuf::from(format!(r"\\{server}\{decoded}"));
        }
        let mut chars = decoded.chars();
        match (chars.next(), chars.next()) {
            // Restore the conventional uppercase drive spelling the URL
            // encoder lowered.
            (Some(letter), Some(':')) if letter.is_ascii_alphabetic() => {
                let rest: String = chars.collect();
                PathBuf::from(format!("{}:\\{}", letter.to_ascii_uppercase(), rest))
            }
            _ => PathBuf::from(decoded),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = server;
        let mut path = PathBuf::from("/");
        path.push(decoded.as_str());
        path
    }
}

/// Normalizes a path for link-identity comparison. On Windows,
/// `canonicalize` returns extended-length `\\?\` paths while file URLs carry
/// the plain drive spelling, and NTFS identity is case-insensitive; other
/// platforms compare natively.
#[cfg_attr(windows, allow(dead_code, reason = "only the unix-gated OSC8 link-identity tests use it"))]
fn identity_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let text = path.to_string_lossy();
        let stripped = match text.strip_prefix(r"\\?\UNC\") {
            Some(rest) => format!(r"\\{rest}"),
            None => match text.strip_prefix(r"\\?\") {
                Some(rest) => rest.to_string(),
                None => text.into_owned(),
            },
        };
        PathBuf::from(stripped.to_lowercase())
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

/// The fixture path as the CLI resolves it: one canonicalization of the
/// fixture-root alias (macOS `/var` → `/private/var`) so link-identity
/// comparisons never probe per file.
fn canonical_fixture_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

// ============================================================================
// Filtered verbose file-list fixtures
// ============================================================================

/// A small complete fixture for filtered verbose `files` reports: a git
/// workspace whose `area/lib` package holds image files (duplicate basenames
/// across directories, spaces, Unicode, markup-sensitive names), Rust
/// sources, Vue framework files, and unknown-association files. The image,
/// programming-language, and unknown associations each include a bracketed
/// name or directory (`photo[x].png`, `dir[x]/…`).
struct FilesListFixture {
    fixture: common::SniffCliFixture,
    /// `repo/area` — inside the repository, outside any package.
    area_root: PathBuf,
    /// `repo/area/lib` — the workspace package whose files get captured.
    package_root: PathBuf,
    /// Canonical package root (fixture alias normalized once).
    #[cfg_attr(windows, allow(dead_code, reason = "only the unix-gated OSC8 link-identity tests use it"))]
    canonical_package_root: PathBuf,
}

impl FilesListFixture {
    fn new(prefix: &str) -> Self {
        let fixture = common::SniffCliFixture::named(prefix);
        let repo_root = fixture.workspace_path().join("repo");
        let area_root = repo_root.join("area");
        let package_root = area_root.join("lib");
        for dir in ["src", "assets", "brand"] {
            std::fs::create_dir_all(package_root.join(dir)).unwrap();
        }
        git2::Repository::init(&repo_root).unwrap();
        std::fs::write(
            repo_root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"area/lib\"]\n",
        )
        .unwrap();
        std::fs::write(
            package_root.join("Cargo.toml"),
            "[package]\nname = \"sample\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        std::fs::write(package_root.join("src/lib.rs"), "pub fn sample() {}\n").unwrap();
        let png = b"\x89PNG\r\n\x1a\n";
        let mut image_names = vec![
            "assets/logo.png",
            "brand/logo.png",
            "assets/sp ace.png",
            "assets/héllo→😀.png",
        ];
        image_names.extend(Self::markup_image_names());
        for name in image_names {
            std::fs::write(package_root.join(name), png).unwrap();
        }
        std::fs::create_dir_all(package_root.join("dir[x]")).unwrap();
        std::fs::write(package_root.join("dir[x]/ordinary.png"), png).unwrap();
        std::fs::write(package_root.join("photo[x].png"), png).unwrap();
        std::fs::write(package_root.join("dir[x]/mod[y].rs"), "pub fn bracketed() {}\n")
            .unwrap();
        std::fs::write(package_root.join("odd[x].zzz"), b"zzz").unwrap();
        std::fs::create_dir_all(package_root.join("web")).unwrap();
        std::fs::write(package_root.join("web/App.vue"), "<template><div /></template>\n")
            .unwrap();
        std::fs::write(package_root.join("mystery.zzz"), b"zzz").unwrap();
        std::fs::write(package_root.join("noext"), b"x").unwrap();
        std::fs::write(area_root.join("README.md"), "# Area\n").unwrap();
        let canonical_package_root = canonical_fixture_path(&package_root);
        Self {
            fixture,
            area_root,
            package_root,
            canonical_package_root,
        }
    }

    /// Markup-sensitive filenames that are legal on the test OS. Windows
    /// cannot host `<>:"|?*`, so its subset keeps the characters the label
    /// must render literally there.
    fn markup_image_names() -> &'static [&'static str] {
        if cfg!(windows) {
            &["assets/markup_&_[x](y).png", "assets/under_score.png"]
        } else {
            &[
                "assets/markup_<b>&[x](y)*.png",
                "assets/under_score.png",
                "assets/we\\ird.png",
            ]
        }
    }

    /// The filtered JSON `files` for one association, sorted natively.
    fn json_paths(&self, association: &str, base: &Path) -> Vec<PathBuf> {
        let output = self
            .fixture
            .command()
            .args([
                "--base",
                base.to_str().unwrap(),
                "--json",
                "files",
                "--association",
                association,
            ])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let json: Value = serde_json::from_slice(&output).expect("filtered files JSON");
        let mut paths: Vec<PathBuf> = json["by_association"][0]["files"]
            .as_array()
            .expect("files array")
            .iter()
            .map(|entry| PathBuf::from(entry.as_str().expect("path string")))
            .collect();
        paths.sort();
        paths
    }

    /// Runs a filtered verbose text report over `base`.
    fn verbose_text(&self, base: &Path, association: &str) -> String {
        let output = self
            .fixture
            .command()
            .args([
                "--base",
                base.to_str().unwrap(),
                "--plain",
                "files",
                "--association",
                association,
                "-v",
            ])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).expect("utf8 text report")
    }
}

// ============================================================================
// Task 3.4 — parity and JSON tests (AC 1, 2, 3)
// ============================================================================

#[test]
fn files_filtered_verbose_text_lists_exactly_the_captured_json_paths() {
    let fx = FilesListFixture::new("sniff_files_verbose_parity");
    // Images plus other associations plus `unknown` (AC 1); the fixture is
    // complete and its names are all representable in JSON.
    for association in ["image", "unknown", "programming-language", "framework-file"] {
        let paths = fx.json_paths(association, &fx.package_root);
        assert!(!paths.is_empty(), "{association} must have matches");
        let labels: Vec<String> = paths.iter().map(|path| plain_files_label(path)).collect();
        let text = fx.verbose_text(&fx.package_root, association);
        assert_files_list_entries(&text, &labels);

        // Language and framework details survive and follow the list; each
        // is retained only by the filter that selects its association.
        let details = match association {
            "programming-language" => Some("Languages:"),
            "framework-file" => Some("Frameworks: Vue"),
            _ => None,
        };
        if let Some(details) = details {
            let list_heading = text.find("Files:").expect("Files: heading");
            let detail = text.find(details).expect("retained details line");
            assert!(
                detail > list_heading,
                "{details} must follow the list:\n{text}"
            );
        }
    }
}

#[test]
fn files_verbose_flag_position_and_level_show_one_list() {
    let fx = FilesListFixture::new("sniff_files_verbose_position");
    let labels: Vec<String> = fx
        .json_paths("image", &fx.package_root)
        .iter()
        .map(|path| plain_files_label(path))
        .collect();
    let base = fx.package_root.to_str().unwrap();
    // `-v` before the subcommand, after it, `-vv`, and `-vv` after: every
    // spelling renders the same list, each path exactly once.
    for args in [
        vec!["--base", base, "-v", "files", "--association", "image", "--plain"],
        vec!["--base", base, "files", "-v", "--association", "image", "--plain"],
        vec!["--base", base, "-vv", "files", "--association", "image", "--plain"],
        vec![
            "--base", base, "files", "--association", "image", "-vv", "--plain",
        ],
    ] {
        let output = fx
            .fixture
            .command()
            .args(&args)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let text = String::from_utf8(output).expect("utf8");
        assert_files_list_entries(&text, &labels);
    }
}

#[test]
fn files_plain_verbose_output_has_no_terminal_escape_sequences() {
    let fx = FilesListFixture::new("sniff_files_verbose_plain");
    let text = fx.verbose_text(&fx.package_root, "image");
    assert!(
        !text.contains('\x1b'),
        "--plain output must carry no ANSI/OSC bytes:\n{text:?}"
    );
    let labels: Vec<String> = fx
        .json_paths("image", &fx.package_root)
        .iter()
        .map(|path| plain_files_label(path))
        .collect();
    assert_files_list_entries(&text, &labels);
}

/// A piped run never emits OSC8 or color, so `--plain` must also be proven
/// where the rich report would carry both: an OSC8-capable PTY.
#[cfg(unix)]
#[test]
fn files_plain_verbose_strips_links_on_an_osc8_terminal() {
    let fx = FilesListFixture::new("sniff_files_verbose_plain_pty");
    let paths = fx.json_paths("image", &fx.package_root);
    let labels: Vec<String> = paths.iter().map(|path| plain_files_label(path)).collect();
    let base = fx.package_root.to_str().unwrap();

    let mut rich = fx.fixture.command_std();
    rich.args(["--base", base, "files", "--association", "image", "-v"]);
    let rich = osc8_report(rich);
    assert!(
        rich.contains("\x1b]8;;file://"),
        "the same terminal must link the rich report, or this test proves nothing:\n{rich:?}"
    );

    let mut plain = fx.fixture.command_std();
    plain.args(["--base", base, "--plain", "files", "--association", "image", "-v"]);
    let plain = osc8_report(plain).replace('\r', "");
    // A PTY run also captures the terminal-capability queries (OSC 10/11,
    // DA1) that detection writes before the report; they are not report
    // content, so the check covers the new section the fix renders.
    let section = &plain[plain.find("Files:").expect("Files: heading")..];
    assert!(
        !section.contains('\x1b'),
        "--plain must carry no ANSI/OSC bytes on a capable terminal:\n{plain:?}"
    );
    assert_files_list_entries(&plain, &labels);
}

#[test]
fn files_json_is_byte_identical_with_and_without_verbose() {
    let fx = FilesListFixture::new("sniff_files_verbose_json");
    let base = fx.package_root.to_str().unwrap();
    let plain = fx
        .fixture
        .command()
        .args(["--base", base, "--json", "files", "--association", "image"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let verbose = fx
        .fixture
        .command()
        .args(["--base", base, "--json", "-v", "files", "--association", "image"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(plain, verbose, "verbosity must not change JSON stdout");
}

#[test]
fn files_json_perf_verbose_stdout_is_one_json_document() {
    let fx = FilesListFixture::new("sniff_files_verbose_json_perf");
    let output = fx
        .fixture
        .command()
        .args([
            "--base",
            fx.package_root.to_str().unwrap(),
            "--perf",
            "--json",
            "-v",
            "files",
            "--association",
            "image",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output.clone()).expect("utf8");
    assert!(
        !text.contains("Files:"),
        "JSON stdout must not carry the file list:\n{text}"
    );
    assert!(!text.contains('\x1b'), "no terminal bytes in JSON");
    let json: Value = serde_json::from_slice(&output).expect("one valid JSON document");
    assert!(json["performance"].is_object(), "perf attached: {json}");
}

#[test]
fn files_unfiltered_nonverbose_and_filesystem_reports_gain_no_list() {
    let fx = FilesListFixture::new("sniff_files_verbose_unchanged");
    let base = fx.package_root.to_str().unwrap();
    // Unfiltered verbose: table and language details, no list.
    let output = fx
        .fixture
        .command()
        .args(["--base", base, "--plain", "files", "-v"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).expect("utf8");
    assert!(!text.contains("Files:"), "unfiltered verbose must not list:\n{text}");
    assert!(text.contains("Languages:"), "details kept:\n{text}");

    // Filtered non-verbose: unchanged report, no list.
    let output = fx
        .fixture
        .command()
        .args(["--base", base, "--plain", "files", "--association", "image"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).expect("utf8");
    assert!(
        !text.contains("Files:"),
        "filtered non-verbose must not list:\n{text}"
    );

    // Aggregate `filesystem` report gains no list either.
    let output = fx
        .fixture
        .command()
        .args(["--base", base, "--plain", "filesystem", "-v"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).expect("utf8");
    assert!(
        !text.contains("Files:"),
        "aggregate filesystem report must not list:\n{text}"
    );
}

// ============================================================================
// Task 3.5 — names and roots tests (AC 4)
// ============================================================================

/// Labels are exact in piped plain output for every root shape; on Unix a
/// PTY run also decodes each OSC8 destination and compares it with the full
/// native absolute file (canonical fixture root joined with the stored
/// relative path).
#[test]
fn files_verbose_link_destinations_match_native_absolute_paths() {
    let fx = FilesListFixture::new("sniff_files_verbose_roots");
    let package_args = ["files", "--association", "image", "-v"];
    let relative_base_args = [
        "--base",
        "../repo/area/lib",
        "files",
        "--association",
        "image",
        "-v",
    ];

    // (a) Invocation from a package subdirectory, no `--base`: the owning
    // package root is the link root even though the process runs deeper.
    let output = fx
        .fixture
        .command_builder()
        .ambient_context(&fx.package_root.join("src"))
        .build()
        .args(package_args)
        .arg("--plain")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).expect("utf8");
    let paths = fx.json_paths("image", &fx.package_root);
    let labels: Vec<String> = paths.iter().map(|path| plain_files_label(path)).collect();
    assert_files_list_entries(&text, &labels);
    #[cfg(unix)]
    {
        let mut command = fx
            .fixture
            .command_builder()
            .ambient_context(&fx.package_root.join("src"))
            .build_std();
        command.args(package_args);
        assert_osc8_destination_identity(command, &fx.canonical_package_root, &paths, &labels);
    }

    // (b) Absolute `--base` from outside the repository (fixture cwd is
    // outside the git repo): same labels, same targets.
    let text = fx.verbose_text(&fx.package_root, "image");
    assert_files_list_entries(&text, &labels);
    #[cfg(unix)]
    {
        let mut command = fx.fixture.command_std();
        command.args(["--base", fx.package_root.to_str().unwrap()]).args(package_args);
        assert_osc8_destination_identity(command, &fx.canonical_package_root, &paths, &labels);
    }

    // (c) Relative `--base` from outside the repository resolves against the
    // invocation directory, not the git root.
    let output = fx
        .fixture
        .command()
        .args(relative_base_args)
        .arg("--plain")
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).expect("utf8");
    assert_files_list_entries(&text, &labels);
    #[cfg(unix)]
    {
        let mut command = fx.fixture.command_std();
        command.args(relative_base_args);
        assert_osc8_destination_identity(command, &fx.canonical_package_root, &paths, &labels);
    }

    // (d) A base outside any package is itself the link root: labels and
    // targets are area-relative.
    let paths = fx.json_paths("image", &fx.area_root);
    let labels: Vec<String> = paths.iter().map(|path| plain_files_label(path)).collect();
    let text = fx.verbose_text(&fx.area_root, "image");
    assert_files_list_entries(&text, &labels);
    #[cfg(unix)]
    {
        let mut command = fx.fixture.command_std();
        command.args(["--base", fx.area_root.to_str().unwrap()]).args(package_args);
        assert_osc8_destination_identity(
            command,
            &canonical_fixture_path(&fx.area_root),
            &paths,
            &labels,
        );
    }
}

#[test]
fn files_verbose_keeps_duplicate_and_markup_sensitive_names_distinguishable() {
    let fx = FilesListFixture::new("sniff_files_verbose_names");
    let paths = fx.json_paths("image", &fx.package_root);
    let labels: Vec<String> = paths.iter().map(|path| plain_files_label(path)).collect();

    // Duplicate basenames in different directories both appear with
    // distinguishable labels.
    for directory in ["assets", "brand"] {
        let expected = plain_files_label(&Path::new(directory).join("logo.png"));
        assert!(
            labels.contains(&expected),
            "{directory}/logo.png must be listed: {labels:?}"
        );
    }
    let text = fx.verbose_text(&fx.package_root, "image");
    assert_files_list_entries(&text, &labels);

    // Hostile names survive the whole pipeline: spaces, Unicode, brackets,
    // markup characters, and (on Unix) a literal backslash.
    for name in FilesListFixture::markup_image_names() {
        assert!(
            paths.iter().any(|path| path == &PathBuf::from(name)),
            "{name} must be captured: {paths:?}"
        );
    }

    // Destinations are distinct per file and each decodes to its native file.
    #[cfg(unix)]
    {
        let mut command = fx.fixture.command_std();
        command
            .args(["--base", fx.package_root.to_str().unwrap()])
            .args(["files", "--association", "image", "-v"]);
        assert_osc8_destination_identity(command, &fx.canonical_package_root, &paths, &labels);
    }
}

#[test]
fn files_verbose_capability_fallback_shows_literal_labels_without_links() {
    // A piped subprocess is hyperlink-incapable: without `--plain`, every
    // entry is its exact reversible label (brackets unescaped) and no
    // Markdown-style link text replaces the missing OSC8 link.
    let fx = FilesListFixture::new("sniff_files_verbose_fallback");
    for association in ["image", "unknown", "programming-language"] {
        let paths = fx.json_paths(association, &fx.package_root);
        assert!(
            paths.iter().any(|path| path.to_string_lossy().contains(']')),
            "{association} fixture must hold a bracketed name: {paths:?}"
        );
        let labels: Vec<String> = paths.iter().map(|path| plain_files_label(path)).collect();
        let output = fx
            .fixture
            .command()
            .args([
                "--base",
                fx.package_root.to_str().unwrap(),
                "files",
                "--association",
                association,
                "-v",
            ])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let text = String::from_utf8(output).expect("utf8");
        assert_files_list_entries(&text, &labels);
        assert!(!text.contains("file://"), "no link fallback text:\n{text}");
        assert!(!text.contains('\x1b'), "no escape sequences when piped:\n{text:?}");
    }
}

// ============================================================================
// Task 3.6 — empty and truncated observations (AC 5)
// ============================================================================

#[test]
fn files_filtered_verbose_empty_category_keeps_table_and_zero_counts() {
    let fx = FilesListFixture::new("sniff_files_verbose_empty");
    // `video` has no captured files in the fixture: an empty successful
    // observation keeps the summary behavior and omits the list, exit 0.
    let output = fx
        .fixture
        .command()
        .args([
            "--base",
            fx.package_root.to_str().unwrap(),
            "--plain",
            "files",
            "--association",
            "video",
            "-v",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8(output).expect("utf8");
    assert!(
        !text.contains("Files:"),
        "an empty category must not grow a list:\n{text}"
    );

    let output = fx
        .fixture
        .command()
        .args([
            "--base",
            fx.package_root.to_str().unwrap(),
            "--json",
            "files",
            "--association",
            "video",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let json: Value = serde_json::from_slice(&output).expect("filtered JSON");
    assert_eq!(json["total_files"], 0, "zero-count JSON shape: {json}");
}

// ============================================================================
// Task 3.7 — counters and failure semantics (AC 6, 8)
// ============================================================================

#[test]
fn files_verbose_work_counters_match_non_verbose() {
    let fx = FilesListFixture::new("sniff_files_verbose_counters");
    let run = |verbose: bool| -> Value {
        let mut command = fx.fixture.command();
        command.args([
            "--base",
            fx.package_root.to_str().unwrap(),
            "--perf",
            "--json",
            "files",
            "--association",
            "image",
        ]);
        if verbose {
            command.arg("-v");
        }
        let output = command.assert().success().get_output().stdout.clone();
        serde_json::from_slice::<Value>(&output).expect("one JSON document")
    };
    let plain = run(false)["performance"]["counters"].clone();
    let verbose = run(true)["performance"]["counters"].clone();
    assert!(
        plain
            .get("filesystem.file_inventory.files_accepted")
            .is_some_and(|value| value.as_u64() > Some(0)),
        "the fixture must have done real scan work: {plain}"
    );
    // Verbosity changes presentation only: every acquisition counter (scan,
    // classification, manifest parsing, Git discovery/status, docs) is
    // identical, treating an absent counter as zero. Timings live outside
    // `counters` and are not compared.
    let plain_map = plain.as_object().expect("counter map");
    let verbose_map = verbose.as_object().expect("counter map");
    let mut keys: Vec<&String> = plain_map.keys().collect();
    keys.extend(verbose_map.keys());
    for key in keys {
        let left = plain_map.get(key).and_then(Value::as_u64).unwrap_or(0);
        let right = verbose_map.get(key).and_then(Value::as_u64).unwrap_or(0);
        assert_eq!(left, right, "counter {key} must not change with verbosity");
    }
    // The scoped request keeps docs and status walks off in both modes.
    for mode in [&plain_map, &verbose_map] {
        assert_eq!(
            mode.get("filesystem.docs.documents_parsed")
                .and_then(Value::as_u64)
                .unwrap_or(0),
            0
        );
        assert_eq!(
            mode.get("git.status_walks").and_then(Value::as_u64).unwrap_or(0),
            0
        );
    }
}

/// Ruling 2(a): a relative base whose current directory cannot be read must
/// not produce a report or guessed links — stderr error, nonzero exit,
/// nothing on stdout. The cwd is deleted between fork and exec so the child
/// launches with an unusable working directory; the Git discovery that every
/// `files` request performs fails first with its own cwd error, so the
/// assertion holds for the first failing boundary rather than one specific
/// message (the resolver's own branch is exercised by unit tests).
#[cfg(unix)]
#[test]
fn files_verbose_root_failure_errors_on_stderr_without_stdout() {
    use std::os::unix::process::CommandExt;

    let fx = FilesListFixture::new("sniff_files_verbose_rootfail");
    let gone = fx.fixture.tmp_dir().join("deleted_cwd");
    std::fs::create_dir_all(&gone).unwrap();
    // The fixture's raw-command surface carries the full environment policy;
    // std applies its own chdir (to the fixture cwd) before pre_exec
    // closures, so the closure's deleted-cwd chdir is the one that sticks.
    let mut command = fx.fixture.command_std();
    // The base is relative (and unresolvable with the cwd gone), verbose,
    // filtered: exactly the shape that must resolve a link root.
    command.args(["--base", "repo", "-v", "files", "--association", "image"]);
    let deleted = gone.clone();
    unsafe {
        command.pre_exec(move || {
            std::env::set_current_dir(&deleted)?;
            std::fs::remove_dir(&deleted)?;
            Ok(())
        });
    }
    let output = command.output().expect("spawn must succeed");
    assert!(
        !output.status.success(),
        "an unresolvable root must exit nonzero"
    );
    assert!(
        output.stdout.is_empty(),
        "no report on stdout for a root failure, got:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Error:") && !stderr.trim().is_empty(),
        "the failure must be reported on stderr:\n{stderr}"
    );
    assert!(
        !stderr.contains("file://"),
        "no guessed links: {stderr}"
    );
}

// ============================================================================
// Help and Version Tests
// ============================================================================

#[test]
fn test_help_flag() {
    common::owned_sniff_command()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Detect system"));
}

#[test]
fn test_version_flag() {
    common::owned_sniff_command()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("sniff"));
}

#[test]
fn test_help_mentions_subcommands() {
    common::owned_sniff_command()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Commands:"))
        .stdout(predicate::str::contains("sniff os"))
        .stdout(predicate::str::contains("sniff cpu"))
        .stdout(predicate::str::contains("sniff hardware"))
        .stdout(predicate::str::contains("sniff software"));
}

// ============================================================================
// Shell Completions Tests
// ============================================================================

#[test]
fn test_completions_bash_shows_setup() {
    common::owned_sniff_command()
        .args(["--completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("source <(COMPLETE=bash sniff)"))
        .stdout(predicate::str::contains("~/.bashrc"));
}

#[test]
fn test_completions_zsh_shows_setup() {
    common::owned_sniff_command()
        .args(["--completions", "zsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains("source <(COMPLETE=zsh sniff)"))
        .stdout(predicate::str::contains("~/.zshrc"));
}

#[test]
fn test_completions_fish_shows_setup() {
    common::owned_sniff_command()
        .args(["--completions", "fish"])
        .assert()
        .success()
        .stdout(predicate::str::contains("COMPLETE=fish sniff | source"))
        .stdout(predicate::str::contains("config.fish"));
}

#[test]
fn test_completions_powershell_shows_setup() {
    common::owned_sniff_command()
        .args(["--completions", "powershell"])
        .assert()
        .success()
        .stdout(predicate::str::contains("$env:COMPLETE"))
        .stdout(predicate::str::contains("$PROFILE"));
}

#[test]
fn test_dynamic_completions_bash() {
    common::owned_sniff_command()
        .env("COMPLETE", "bash")
        .assert()
        .success()
        .stdout(predicate::str::contains("_clap_complete_sniff"))
        .stdout(predicate::str::contains("COMPREPLY"));
}

#[test]
fn test_dynamic_completions_zsh() {
    common::owned_sniff_command()
        .env("COMPLETE", "zsh")
        .assert()
        .success()
        .stdout(predicate::str::contains("#compdef sniff"))
        .stdout(predicate::str::contains("_clap_dynamic_completer_sniff"));
}

#[test]
fn test_dynamic_completions_fish() {
    common::owned_sniff_command()
        .env("COMPLETE", "fish")
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "complete --keep-order --exclusive --command sniff",
        ));
}

#[test]
fn test_help_mentions_completions() {
    common::owned_sniff_command()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("--completions").not())
        .stdout(predicate::str::contains("Shell completions").not());
}

#[test]
fn test_completions_help_flag_shows_setup() {
    common::owned_sniff_command()
        .args(["--completions", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Shell completions"))
        .stdout(predicate::str::contains("sniff --completions"))
        .stdout(predicate::str::contains("COMPLETE=bash sniff"));
}

// ============================================================================
// Output Mode Tests
// No subcommand = show help
// No subcommand + --json = JSON output (all data)
// With subcommand = text output by default, --json for JSON
// ============================================================================

#[test]
fn test_no_subcommand_shows_help() {
    // Without a subcommand, the output should be the help text
    common::owned_sniff_command()
        .assert()
        .success()
        .stdout(predicate::str::contains("Commands:"))
        .stdout(predicate::str::contains("sniff os"));
}

#[test]
fn test_no_subcommand_with_json_outputs_json() {
    // Without a subcommand but with --json, the output should be JSON
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .arg("--json")
        .assert()
        .success()
        .stdout(predicate::str::contains("\"hardware\""))
        .stdout(predicate::str::contains("\"os\""));
}

#[test]
fn test_subcommand_outputs_text_by_default() {
    // With a subcommand (os), the output should be text by default
    common::owned_sniff_command()
        .arg("os")
        .assert()
        .success()
        .stdout(predicate::str::contains("Operating System"));
}

#[test]
fn test_subcommand_with_json_flag_outputs_json() {
    // With a subcommand and --json, output should be JSON
    common::owned_sniff_command()
        .args(["os", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"name\""))
        .stdout(predicate::str::contains("\"kernel\""));
}

// ============================================================================
// Global Flag Position Tests
// Global flags should work before or after subcommand
// ============================================================================

#[test]
fn test_json_flag_before_subcommand() {
    common::owned_sniff_command()
        .args(["--json", "cpu"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"brand\""))
        .stdout(predicate::str::contains("\"logical_cores\""));
}

#[test]
fn test_json_flag_after_subcommand() {
    common::owned_sniff_command()
        .args(["cpu", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"brand\""))
        .stdout(predicate::str::contains("\"logical_cores\""));
}

#[test]
fn test_verbose_flag_before_subcommand() {
    common::owned_sniff_command()
        .args(["-v", "cpu"])
        .assert()
        .success()
        .stdout(predicate::str::contains("=== CPU ==="));
}

#[test]
fn test_verbose_flag_after_subcommand() {
    common::owned_sniff_command()
        .args(["cpu", "-v"])
        .assert()
        .success()
        .stdout(predicate::str::contains("=== CPU ==="));
}

#[test]
fn test_double_verbose_flag() {
    common::owned_sniff_command()
        .args(["cpu", "-vv"])
        .assert()
        .success();
}

#[test]
fn with_network_global_flag_is_rejected() {
    common::owned_sniff_command()
        .args(["--with-network", "repo", "name"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--with-network"));
}

#[test]
fn with_network_subcommand_flag_is_rejected() {
    common::owned_sniff_command()
        .args(["repo", "name", "--with-network"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--with-network"));
}

#[test]
fn repo_name_json_is_leaf_only() {
    let (_dir, path) = create_test_repo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "name", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");

    let obj = json.as_object().expect("json should be an object");

    // The only key allowed is `name`. No version, language, is_monorepo,
    // or package_count may appear at the leaf level.
    assert_eq!(
        obj.len(),
        1,
        "repo name --json must contain exactly one key; got: {json}"
    );
    assert!(
        obj.contains_key("name"),
        "repo name --json must contain `name`: {json}"
    );
    assert!(
        obj.get("name").and_then(|v| v.as_str()).is_some(),
        "`name` must be a string: {json}"
    );

    for forbidden in ["version", "language", "is_monorepo", "package_count"] {
        assert!(
            !obj.contains_key(forbidden),
            "repo name --json must NOT contain `{forbidden}`: {json}"
        );
    }
}

// ============================================================================
// `sniff repo --json` aggregate tests (scope-complete-json plan, Phase 2)
// ============================================================================

fn repo_aggregate_json_output() -> std::process::Output {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "--json"])
        .output()
        .expect("run sniff repo --json")
}

#[test]
fn repo_aggregate_json_is_valid_object() {
    let output = repo_aggregate_json_output();

    assert!(
        output.status.success(),
        "sniff repo --json must succeed: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");
    assert!(
        json.is_object(),
        "repo --json aggregate must be an object: {json}"
    );
}

#[test]
fn repo_aggregate_perf_covers_complete_command() {
    let (_dir, path) = create_cli_monorepo();
    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "--perf",
            "--plain",
            "repo",
            "--json",
        ])
        .output()
        .expect("run sniff repo --json --perf");

    assert!(
        output.status.success(),
        "aggregate command must succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).expect("valid aggregate JSON");
    let report = &value["performance"];
    let counters = report["counters"]
        .as_object()
        .expect("performance counters");
    let stages = report["stages"].as_object().expect("performance stages");

    for (counter, expected) in [
        ("git.repository_discoveries", 1),
        ("git.status_walks", 1),
        ("git.ref_walks", 1),
        ("git.worktree_opens", 0),
    ] {
        assert_eq!(
            counters.get(counter).and_then(Value::as_u64).unwrap_or(0),
            expected,
            "complete aggregate command counter `{counter}`: {counters:?}"
        );
    }

    let aggregate_stage = &stages["cli.repo.aggregate_projection"];
    assert_eq!(aggregate_stage["calls"], 1);
    let aggregate_ms = aggregate_stage["total_duration_ms"]
        .as_f64()
        .expect("aggregate stage duration");
    let detect_ms = stages["detect.total"]["total_duration_ms"]
        .as_f64()
        .expect("detection stage duration");
    let total_ms = report["total_duration_ms"]
        .as_f64()
        .expect("complete command duration");
    assert!(
        total_ms >= detect_ms + aggregate_ms,
        "complete elapsed time must cover detection plus aggregate projection: \
         total={total_ms}, detection={detect_ms}, aggregate={aggregate_ms}"
    );

    // The human report is a hierarchy: rows carry the last dotted segment of
    // their key, and the measured value sits in its own aligned column. Keys are
    // matched segment-wise rather than as whole dotted strings, and the connector
    // glyph is never asserted because it follows the runner's locale.
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("aggregate_projection"),
        "stderr report must include post-detection aggregate projection: {stderr}"
    );
    for (counter, expected) in [("repository_discoveries", "1"), ("status_walks", "1")] {
        let row = stderr
            .lines()
            .find(|line| line.contains(counter))
            .unwrap_or_else(|| {
                panic!("stderr report must include command-wide bounds: {stderr}")
            });
        let cells: Vec<&str> = row.split_whitespace().collect();
        let label = cells
            .iter()
            .position(|cell| *cell == counter)
            .expect("the label owns its own cell");
        assert_eq!(
            cells.get(label + 1).copied(),
            Some(expected),
            "unexpected `{counter}` row: {row}"
        );
    }
}

// ============================================================================
// `--perf` rendering contract tests
// ============================================================================

/// Everything the `## Performance` heading introduces.
fn performance_section(rendered: &str) -> &str {
    rendered
        .split_once("## Performance")
        .unwrap_or_else(|| panic!("output must carry a performance section:\n{rendered}"))
        .1
}

/// The row a metrics-tree label owns. Labels are matched as whole whitespace
/// cells so a short label can never hit a substring of a longer one, and the
/// connector prefix is never matched — it follows the runner's locale rather
/// than the report.
fn metric_row<'a>(section: &'a str, label: &str) -> &'a str {
    section
        .lines()
        .find(|line| line.split_whitespace().any(|cell| cell == label))
        .unwrap_or_else(|| panic!("performance section must carry a `{label}` row:\n{section}"))
}

/// A row's measured value: the cell immediately after its label. Reading from
/// the end of the row would pick up the share instead, which folds from an em
/// dash to a hyphen on a runner without Unicode.
fn metric_value<'a>(section: &'a str, label: &str) -> &'a str {
    let row = metric_row(section, label);
    let cells: Vec<&str> = row.split_whitespace().collect();
    let label_cell = cells
        .iter()
        .position(|cell| *cell == label)
        .expect("a located row owns its label cell");
    cells
        .get(label_cell + 1)
        .copied()
        .unwrap_or_else(|| panic!("`{label}` row carries no value: {row}"))
}

/// How deep a row sits, as the offset its label starts at. Connectors occupy
/// that prefix under either glyph set, so a child's offset always exceeds its
/// parent's — an ordering that holds without naming a single glyph.
fn metric_offset(section: &str, label: &str) -> usize {
    let row = metric_row(section, label);
    row.find(label).expect("a located row contains its label")
}

/// `--plain` must remove every escape sequence while leaving the timing tree a
/// hierarchy. Rows are found by the last dotted segment of their stage name,
/// never by a connector glyph.
#[test]
fn perf_plain_output_is_ansi_free_and_hierarchical() {
    let assert = common::owned_sniff_command()
        .args(["os", "--perf", "--plain"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();

    assert!(
        !stdout.contains('\u{1b}'),
        "--plain output must carry no escape sequence: {stdout:?}"
    );

    let section = performance_section(&stdout);
    assert!(
        metric_row(section, "Total").contains("100%"),
        "the synthetic root owns the full share: {section}"
    );
    assert!(
        metric_offset(section, "detect") < metric_offset(section, "os"),
        "`detect.os` must render as an `os` row nested below `detect`: {section}"
    );

    // The retired flat list must be gone, not merely joined by a tree: it
    // printed one `- <full.dotted.key>: N ms total (...)` bullet per stage
    // under a `Stages:` header.
    for retired in ["Stages:", "ms total", "Total: ", "detect.os"] {
        assert!(
            !section.contains(retired),
            "the flat stage list must not survive alongside the tree (`{retired}`): {section}"
        );
    }
}

/// A scriptable text command keeps its data on stdout and the whole
/// performance section — both trees and the overlap note — on stderr.
#[test]
fn perf_on_a_scriptable_text_command_stays_off_stdout() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "language",
            "--perf",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();

    assert_eq!(
        stdout.trim(),
        "Rust",
        "scriptable stdout must carry its datum alone: {stdout:?}"
    );
    for leaked in ["## Performance", "Total", "Counters", "may overlap"] {
        assert!(
            !stdout.contains(leaked),
            "`{leaked}` must not reach a scriptable command's stdout: {stdout:?}"
        );
    }

    let section = performance_section(&stderr);
    metric_row(section, "Total");
    metric_row(section, "Counters");
    assert!(
        section.contains("may overlap"),
        "the overlap note travels with the section: {section}"
    );
}

/// `--json --perf` stdout must remain exactly one JSON document carrying the
/// structured report, with the human tree routed to stderr.
#[test]
fn json_perf_stdout_is_exactly_one_document() {
    let assert = common::owned_sniff_command()
        .args(["os", "--json", "--perf", "--plain"])
        .assert()
        .success();
    let stdout = assert.get_output().stdout.clone();

    let mut documents = serde_json::Deserializer::from_slice(&stdout).into_iter::<Value>();
    let value = documents
        .next()
        .unwrap_or_else(|| panic!("stdout must carry a JSON document: {stdout:?}"))
        .unwrap_or_else(|error| {
            panic!(
                "stdout must parse as JSON: {error}\n{}",
                String::from_utf8_lossy(&stdout)
            )
        });
    assert!(
        documents.next().is_none(),
        "stdout must hold one document and nothing after it: {}",
        String::from_utf8_lossy(&stdout)
    );

    let report = value
        .get("performance")
        .unwrap_or_else(|| panic!("--perf must attach the structured report: {value}"));
    assert!(
        report.get("total_duration_ms").is_some()
            && report["stages"].is_object()
            && report["counters"].is_object(),
        "the structured report keeps its schema: {report}"
    );
    assert!(
        !String::from_utf8_lossy(&stdout).contains("## Performance"),
        "the human report must never reach JSON stdout"
    );

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).into_owned();
    let section = performance_section(&stderr);
    assert!(
        metric_offset(section, "detect") < metric_offset(section, "os"),
        "the human tree still renders on stderr: {section}"
    );
}

/// Counters reach the human report as their own tree below the timing one, and
/// never as timing rows.
#[test]
fn counter_tree_reaches_the_human_report() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "filesystem",
            "--perf",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    let section = performance_section(&stdout);

    let (timing, counters) = section
        .split_once("Counters")
        .unwrap_or_else(|| panic!("the report must carry a counter tree: {section}"));
    assert!(
        timing.contains("shared_walk"),
        "the timing tree precedes the counter tree: {section}"
    );
    assert!(
        !timing.contains("bytes_read"),
        "counter data must never enter the timing tree: {section}"
    );

    // `filesystem.io.bytes_read` counts bytes read from the fixture's
    // manifests, so the row exists on every platform and is never zero.
    let bytes_read: u64 = metric_value(counters, "bytes_read")
        .parse()
        .unwrap_or_else(|error| panic!("`bytes_read` must render as a count: {error}\n{counters}"));
    assert!(bytes_read > 0, "manifest reads move bytes: {counters}");
    assert!(
        !counters.contains("HOT"),
        "the counter tree carries no HOT marker: {counters}"
    );
}

#[test]
fn repo_aggregate_json_excludes_network_and_parameterized_keys() {
    let output = repo_aggregate_json_output();

    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");
    let obj = json.as_object().expect("aggregate object");

    for forbidden in ["remote", "pr", "hash"] {
        assert!(
            !obj.contains_key(forbidden),
            "aggregate must not contain network/parameterized key `{forbidden}`: {json}"
        );
    }
}

#[test]
fn repo_aggregate_json_not_partial() {
    let output = repo_aggregate_json_output();

    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");
    let obj = json.as_object().expect("aggregate object");

    let expected = [
        "name",
        "version",
        "language",
        "is_monorepo",
        "package_count",
        "root",
        "structure",
        "packages",
        "package_areas",
        "package_manager",
        "test_runner",
        "package_dependencies",
        "dependencies",
        "git_status",
        "branches",
        "worktrees",
        "context",
        "dirty",
        "staged",
        "unstaged",
        "untracked",
        "has_merge_conflict",
        "recent_commits",
        "source_code_changes",
        "documentation_changes",
    ];

    for key in expected {
        assert!(
            obj.contains_key(key),
            "aggregate must contain participating key `{key}`: {json}"
        );
    }
}

#[test]
fn repo_aggregate_json_uses_snake_case_and_drops_old_kebab_keys() {
    let output = repo_aggregate_json_output();

    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");
    let obj = json.as_object().expect("aggregate object");

    for key in obj.keys() {
        assert!(
            !key.contains('-'),
            "aggregate top-level key must be snake_case, got `{key}`: {json}"
        );
    }

    for old_key in [
        "is-monorepo",
        "package-count",
        "package-areas",
        "package-dependencies",
        "git-status",
        "staged-files",
        "unstaged-files",
        "untracked-files",
        "dirty-source-code",
        "staged-source-code",
        "unstaged-source-code",
        "dirty-files",
        "package-area",
        "package-root",
        "package-area-root",
        "is-current-package-area-dirty",
        "package-area-has-source-code-changes",
        "has-merge-conflict",
        "recent-commits",
        "source-code-changes",
        "documentation-changes",
    ] {
        assert!(
            !obj.contains_key(old_key),
            "aggregate must not contain old kebab-case key `{old_key}`: {json}"
        );
    }
}

#[test]
fn repo_aggregate_json_context_groups_cwd_relative_facts() {
    let output = repo_aggregate_json_output();

    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");

    // Identity leaves are unwrapped values, not nested objects.
    assert!(json["name"].is_string());
    assert!(json["is_monorepo"].is_boolean());
    assert!(
        json["package_count"].is_number(),
        "package_count must be unwrapped number: {json}"
    );

    assert!(json["root"].is_string());

    let context = json["context"].as_object().expect("context object");
    assert!(context["package"].is_string());
    assert!(context["package_area"].is_string());
    assert!(context["area"].is_string());
    assert!(context["package_root"].is_string());
    assert!(context["package_area_root"].is_string());
    assert!(context["worktree"].is_string() || context["worktree"].is_null());
    assert!(context["is_current_package_area_dirty"].is_boolean());
    assert!(context["package_area_has_source_code_changes"].is_boolean());
    assert!(json["has_merge_conflict"].is_boolean());
}

#[test]
fn repo_json_output_is_valid_json_on_stdout_with_clean_stderr() {
    let output = repo_aggregate_json_output();

    assert!(
        output.status.success(),
        "sniff repo --json must succeed: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = std::str::from_utf8(&output.stdout).expect("stdout should be UTF-8");
    let _: serde_json::Value =
        serde_json::from_str(stdout).expect("repo --json stdout must be valid JSON");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.trim().is_empty(),
        "repo --json must not emit diagnostics on stderr: {stderr}"
    );
}

/// `--json` stdout must be exactly one document, not a document followed by
/// anything else. A trailing render or perf block would still let a lenient
/// `from_str` succeed on some inputs, so this asserts the stream is fully
/// consumed by the single value.
#[test]
fn repo_json_stdout_is_exactly_one_json_document() {
    let (_dir, path) = create_test_repo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "--json"])
        .output()
        .expect("run sniff repo --json");

    assert!(output.status.success(), "sniff repo --json must succeed");

    let stdout = std::str::from_utf8(&output.stdout).expect("stdout should be UTF-8");
    let mut stream = serde_json::Deserializer::from_str(stdout).into_iter::<serde_json::Value>();

    let first = stream
        .next()
        .expect("stdout must carry a JSON document")
        .expect("that document must be valid JSON");
    assert!(first.is_object(), "the aggregate must be a JSON object");
    assert!(
        stream.next().is_none(),
        "stdout must carry exactly one JSON document, found trailing content"
    );
}

/// `--json` must survive a **shallow** repository, because that is the normal CI
/// checkout: `actions/checkout@v4` fetches depth 1 by default.
///
/// A shallow clone's HEAD can name a parent absent from the object database;
/// resolving it must not abort aggregate reporting.
#[test]
fn repo_json_succeeds_in_a_shallow_clone() {
    fn git(args: &[&str], cwd: &std::path::Path, global_config: &std::path::Path) {
        let output = common::git_command(global_config)
            .args(args)
            .current_dir(cwd)
            .output()
            .unwrap_or_else(|e| panic!("git {args:?}: {e}"));
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let root = tempfile::tempdir().unwrap();
    let global_config = root.path().join("git-config-global");
    std::fs::write(&global_config, b"").unwrap();
    let origin = root.path().join("origin");
    std::fs::create_dir(&origin).unwrap();

    // `-b main` explicitly: an ambient `init.defaultBranch` would otherwise
    // decide the branch this fixture clones.
    git(&["init", "-b", "main"], &origin, &global_config);
    git(
        &["config", "user.email", "test@example.com"],
        &origin,
        &global_config,
    );
    git(&["config", "user.name", "Test"], &origin, &global_config);

    // Two commits, so a depth-1 clone genuinely has an unreachable parent. One
    // commit would make HEAD a root and never exercise the boundary.
    for n in 1..=2 {
        std::fs::write(origin.join(format!("file{n}.txt")), format!("contents {n}"))
            .expect("write fixture file");
        git(&["add", "."], &origin, &global_config);
        git(
            &["commit", "-m", &format!("commit {n}")],
            &origin,
            &global_config,
        );
    }

    let shallow = root.path().join("shallow");
    // A `file://` URL is required: git silently ignores `--depth` for a plain
    // local path clone, which would make this test vacuous.
    git(
        &[
            "clone",
            "--depth",
            "1",
            "--single-branch",
            "--branch",
            "main",
            &format!("file://{}", origin.display()),
            shallow.to_str().expect("utf8 path"),
        ],
        root.path(),
        &global_config,
    );
    assert!(
        shallow.join(".git/shallow").exists(),
        "fixture must actually be shallow, or this test proves nothing"
    );

    let output = common::owned_sniff_command()
        .args(["repo", "--json"])
        .ambient_context(&shallow)
        .output()
        .expect("run sniff repo --json in a shallow clone");

    assert!(
        output.status.success(),
        "sniff repo --json must succeed in a shallow clone: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = std::str::from_utf8(&output.stdout).expect("stdout should be UTF-8");
    let value: serde_json::Value =
        serde_json::from_str(stdout).expect("shallow-clone stdout must be valid JSON");
    assert!(value.is_object(), "the aggregate must be a JSON object");
}

/// Bare `sniff repo` renders text and `--plain` renders plain text; neither
/// goes through the `--json` aggregate. Pinned so the aggregate rewrite cannot
/// leak JSON into, or diagnostics out of, the human-facing paths.
#[test]
fn repo_default_and_plain_emit_text_with_clean_stderr() {
    let (_dir, path) = create_test_repo();
    for args in [vec!["repo"], vec!["repo", "--plain"]] {
        let label = args.join(" ");
        let output = common::owned_sniff_command()
            .ambient_context(&path)
            .args(&args)
            .output()
            .unwrap_or_else(|e| panic!("run sniff {label}: {e}"));

        assert!(output.status.success(), "sniff {label} must succeed");

        let stdout = std::str::from_utf8(&output.stdout).expect("stdout should be UTF-8");
        assert!(
            !stdout.trim().is_empty(),
            "sniff {label} must render output"
        );
        assert!(
            serde_json::from_str::<serde_json::Value>(stdout).is_err(),
            "sniff {label} must render text, not JSON"
        );

        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.trim().is_empty(),
            "sniff {label} must not emit diagnostics on stderr: {stderr}"
        );
    }
}

#[test]
fn repo_structure_json_output_is_valid_json_on_stdout_with_clean_stderr() {
    let (_dir, path) = create_test_repo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "structure", "--json"])
        .output()
        .expect("run sniff repo structure --json");

    assert!(
        output.status.success(),
        "sniff repo structure --json must succeed: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = std::str::from_utf8(&output.stdout).expect("stdout should be UTF-8");
    let _: serde_json::Value =
        serde_json::from_str(stdout).expect("repo structure --json stdout must be valid JSON");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.trim().is_empty(),
        "repo structure --json must not emit diagnostics on stderr: {stderr}"
    );
}

/// [`create_cli_monorepo`] plus a committed `Cargo.lock` that names both
/// members, so a corroborating request reports `members_present` subset
/// evidence (Cargo never upgrades provenance).
fn create_cli_monorepo_with_matching_cargo_lock() -> (tempfile::TempDir, PathBuf) {
    let (dir, path) = create_cli_monorepo();
    test_commit_file(
        &path,
        "Cargo.lock",
        "version = 4\n\n\
         [[package]]\nname = \"pkg-a\"\nversion = \"0.1.0\"\n\n\
         [[package]]\nname = \"pkg-b\"\nversion = \"0.1.0\"\n",
    );
    (dir, path)
}

/// Run `sniff --base <path> <args>` and parse its stdout, which must be one
/// JSON document and nothing else.
fn sniff_json_at(path: &Path, args: &[&str]) -> Value {
    let output = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap()])
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("run sniff {args:?}: {e}"));
    assert!(
        output.status.success(),
        "sniff {args:?} must succeed: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = std::str::from_utf8(&output.stdout).expect("stdout should be UTF-8");
    serde_json::from_str(stdout).unwrap_or_else(|e| {
        panic!("sniff {args:?} stdout must be JSON only: {e}\n---\n{stdout}\n---")
    })
}

#[test]
fn repo_structure_tier_json_is_json_only_with_a_lockfile_present() {
    let (_dir, path) = create_cli_monorepo_with_matching_cargo_lock();

    assert_eq!(
        sniff_json_at(&path, &["repo", "is-monorepo", "--json"]),
        serde_json::json!({ "authority": "cargo-workspace", "is_monorepo": true })
    );
    assert_eq!(
        sniff_json_at(&path, &["repo", "packages", "--json"]),
        serde_json::json!(["pkg-a", "pkg-b"])
    );
}

/// `repo structure` runs the full request, which keeps lockfile corroboration.
/// A `Cargo.lock` holding every member yields subset evidence only, which
/// never upgrades provenance (ruling R1 of `2026-09-26-lockfile-corroboration`).
#[test]
fn repo_structure_json_reports_cargo_subset_evidence_for_matching_lockfile() {
    let (_dir, path) = create_cli_monorepo_with_matching_cargo_lock();
    let json = sniff_json_at(&path, &["repo", "structure", "--json"]);

    let layers = json["monorepo_layers"]
        .as_array()
        .expect("monorepo_layers array");
    assert_eq!(layers.len(), 1, "{json}");
    assert_eq!(layers[0]["authority"], "cargo-workspace", "{json}");
    assert_eq!(layers[0]["provenance"], "globbed", "{json}");
    assert_eq!(
        layers[0]["lockfile"],
        serde_json::json!({
            "status": "members_present",
            "paths": ["Cargo.lock"],
            "reason": "subset_only",
            "extra": [],
            "missing": [],
        }),
        "{json}"
    );
    assert_eq!(
        layers[0]["packages"],
        serde_json::json!(["pkg-a/lib", "pkg-b/lib"]),
        "{json}"
    );

    let packages: Vec<(&str, &str)> = json["packages"]
        .as_array()
        .expect("packages array")
        .iter()
        .map(|p| {
            (
                p["name"].as_str().unwrap(),
                p["provenance"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        packages,
        [("pkg-a", "globbed"), ("pkg-b", "globbed")],
        "{json}"
    );

    assert_eq!(
        normalized_structure_json(&json, &path),
        expected_lockfile_structure_json(),
        "{json}"
    );
}

/// `sniff repo structure --json` output with its reported root replaced by
/// `<root>` and `\` separators turned into `/`. The acting-binary lookup reads
/// the fixture's minimal system `PATH`, which no fixture file controls, so it
/// becomes `<host PATH lookup>` once any binary it found is checked to be
/// `cargo`.
fn normalized_structure_json(json: &Value, fixture_root: &Path) -> Value {
    fn normalize(value: &mut Value, root: &str) {
        match value {
            Value::String(text) => *text = text.replace(root, "<root>").replace('\\', "/"),
            Value::Array(items) => items.iter_mut().for_each(|item| normalize(item, root)),
            Value::Object(fields) => fields.values_mut().for_each(|item| normalize(item, root)),
            _ => {}
        }
    }

    // The CLI reports the canonical root (`/private/var/...` for a macOS
    // temporary directory), so the placeholder follows the reported spelling
    // after checking it names the fixture.
    let root = json["root"].as_str().expect("root string").to_owned();
    assert_eq!(
        std::fs::canonicalize(&root).expect("canonical reported root"),
        std::fs::canonicalize(fixture_root).expect("canonical fixture root"),
    );
    let mut value = json.clone();
    for standard in value["monorepo_standards"]
        .as_array_mut()
        .expect("monorepo_standards array")
    {
        let binary = standard["binary"].take();
        if !binary.is_null() {
            assert_eq!(binary["name"], "cargo", "{binary}");
        }
        standard["binary"] = Value::from("<host PATH lookup>");
    }
    normalize(&mut value, &root);
    value
}

/// The complete `repo structure --json` document for
/// [`create_cli_monorepo_with_matching_cargo_lock`], written out field by
/// field.
fn expected_lockfile_structure_json() -> Value {
    let package = |name: &str| {
        let relative = format!("{name}/lib");
        let manifest = format!("{relative}/Cargo.toml");
        let source = format!("{relative}/src/lib.rs");
        serde_json::json!({
            "path": format!("<root>/{relative}"),
            "relative": relative,
            "package_area": name,
            "name": name,
            "name_source": "manifest",
            "ecosystem": "cargo",
            "standard": "cargo-workspace",
            "provenance": "globbed",
            "primary_language": "rust",
            "languages": [{
                "language": "rust",
                "language_type": "compiled_binary",
                "percentage": 100.0,
                "signal": 1.0,
                "direct_file_count": 1,
                "direct_files": [source],
                "framework_file_count": 0,
                "framework_files": [],
                "total_file_count": 1,
            }],
            "file_associations": [
                {
                    "association": "configuration",
                    "file_count": 1,
                    "percentage": 50.0,
                    "files": [manifest],
                },
                {
                    "association": "programming_language",
                    "file_count": 1,
                    "percentage": 50.0,
                    "files": [source],
                },
            ],
            // Pre-existing behavior pinned as the pre-change contract, not
            // endorsed: `configuration` prefixes the package's relative path
            // onto an already repository-relative file path.
            "configuration": [format!("{relative}/{manifest}")],
            "package_managers": ["cargo"],
            "test_runners": [{
                "runner": "CargoTest",
                "source": { "kind": "ecosystem_default" },
            }],
            "version": "0.1.0",
        })
    };
    serde_json::json!({
        "is_monorepo": true,
        "root": "<root>",
        "packages": [package("pkg-a"), package("pkg-b")],
        "monorepo_standards": [{
            "standard": "cargo-workspace",
            "root": "<root>",
            "matched_markers": ["<root>/Cargo.toml"],
            "binary": "<host PATH lookup>",
            "confidence": "marker-confirmed",
        }],
        "monorepo_layers": [{
            "root": "<root>",
            "authority": "cargo-workspace",
            "orchestrators": [],
            "provenance": "globbed",
            "lockfile": {
                "status": "members_present",
                "paths": ["Cargo.lock"],
                "reason": "subset_only",
                "extra": [],
                "missing": [],
            },
            "root_is_package": false,
            "packages": ["pkg-a/lib", "pkg-b/lib"],
        }],
    })
}

/// Bare `sniff repo` opts its aggregate request in to lockfile provenance.
#[test]
fn repo_aggregate_json_reports_cargo_subset_evidence_for_matching_lockfile() {
    let (_dir, path) = create_cli_monorepo_with_matching_cargo_lock();
    let json = sniff_json_at(&path, &["repo", "--json"]);

    let layers = json["structure"]["monorepo_layers"]
        .as_array()
        .expect("structure.monorepo_layers array");
    assert_eq!(layers.len(), 1, "{json}");
    assert_eq!(layers[0]["authority"], "cargo-workspace", "{json}");
    assert_eq!(layers[0]["provenance"], "globbed", "{json}");
    assert_eq!(
        layers[0]["lockfile"],
        serde_json::json!({
            "status": "members_present",
            "paths": ["Cargo.lock"],
            "reason": "subset_only",
            "extra": [],
            "missing": [],
        }),
        "{json}"
    );
    assert_eq!(
        json["structure"]["standalone_lockfiles"],
        serde_json::json!([]),
        "{json}"
    );
}

#[test]
fn repo_aggregate_json_scope_buckets_have_stable_shape() {
    let output = repo_aggregate_json_output();

    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");

    for key in ["dirty", "staged", "unstaged", "untracked"] {
        let leaf = &json[key];
        assert!(
            leaf.is_object(),
            "{key} must be an object in aggregate: {json}"
        );
        for field in [
            "files",
            "source_code",
            "documentation",
            "packages",
            "package_areas",
        ] {
            assert!(
                leaf[field].is_array(),
                "{key}.{field} must be an array: {leaf}"
            );
        }
    }
}

#[test]
fn repo_aggregate_json_does_not_duplicate_full_package_catalogs() {
    let output = repo_aggregate_json_output();

    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");

    assert!(json["packages"].is_array(), "top-level packages: {json}");
    assert!(
        json["structure"].get("packages").is_none(),
        "structure must not duplicate the full package catalog: {json}"
    );
    assert!(
        json["recent_commits"].get("packages").is_none(),
        "recent_commits must not duplicate the full package catalog: {json}"
    );
    assert!(
        json["package_dependencies"]["packages"].is_array(),
        "package_dependencies keeps only its narrow dependency projection: {json}"
    );
}

/// Generalized form of [`repo_aggregate_json_does_not_duplicate_full_package_catalogs`]:
/// the full package catalog may live only in its designated homes; no other
/// section anywhere in the tree may re-embed it. Walks the whole document
/// rather than two named keys, so a *new* section that starts serializing full
/// `Package` objects is caught. Replaces the former absolute-byte size check,
/// which tracked git-history growth rather than catalog duplication.
#[test]
fn repo_aggregate_json_never_re_embeds_the_full_package_catalog() {
    let output = repo_aggregate_json_output();
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid json");

    // Dotted paths permitted to carry full-catalog entries. Every other section
    // must reference packages by a slim summary or a narrow projection.
    const ALLOWED: &[&str] = &["packages", "package_dependencies.packages"];

    // The heavy structural field `package_area` is emitted only by full
    // `Package` serialization — the slim top-level summary (strings), the narrow
    // dependency projection, and the git-status change buckets all omit it.
    fn is_full_catalog_entry(v: &serde_json::Value) -> bool {
        v.get("package_area").is_some()
    }

    fn walk(v: &serde_json::Value, path: &str, offenders: &mut Vec<String>) {
        match v {
            serde_json::Value::Array(items) => {
                if items.iter().any(is_full_catalog_entry) && !ALLOWED.contains(&path) {
                    offenders.push(path.to_string());
                }
                for item in items {
                    walk(item, path, offenders);
                }
            }
            serde_json::Value::Object(map) => {
                for (k, child) in map {
                    let next = if path.is_empty() {
                        k.clone()
                    } else {
                        format!("{path}.{k}")
                    };
                    walk(child, &next, offenders);
                }
            }
            _ => {}
        }
    }

    let mut offenders = Vec::new();
    walk(&json, "", &mut offenders);
    assert!(
        offenders.is_empty(),
        "sections re-embed the full package catalog (entries carrying `package_area`); \
         the catalog belongs only at {ALLOWED:?}, found at: {offenders:?}"
    );
}

#[test]
fn repo_aggregate_json_is_offline() {
    // The aggregate must not trigger a network call. We verify this indirectly
    // by ensuring the output completes successfully and does not contain the
    // excluded network-primary keys; the spec excludes `remote`, `pr`, and
    // `hash` from the aggregate.
    let output = repo_aggregate_json_output();

    assert!(
        output.status.success(),
        "offline aggregate must succeed: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");
    let obj = json.as_object().expect("aggregate object");
    assert!(!obj.contains_key("remote"));
    assert!(!obj.contains_key("pr"));
    assert!(!obj.contains_key("hash"));
}

#[test]
fn repo_name_json_is_still_leaf_only() {
    // Regression guard: `sniff repo name --json` must remain a single-key leaf
    // even after the bare `repo --json` aggregate landed.
    let (_dir, path) = create_test_repo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "name", "--json"])
        .output()
        .expect("run sniff repo name --json");

    assert!(output.status.success());
    let json_str = std::str::from_utf8(&output.stdout).expect("utf8");
    let json: serde_json::Value = serde_json::from_str(json_str).expect("valid json");
    let obj = json.as_object().expect("object");
    assert_eq!(
        obj.len(),
        1,
        "repo name --json must remain leaf-only: {json}"
    );
    assert!(obj.contains_key("name"));
}

// ============================================================================
// `repo is-monorepo` / `package-count` / `version` leaf end-to-end tests
// (scope-complete-json plan — single-key public leaves)
// ============================================================================

#[test]
fn repo_is_monorepo_json_emits_object() {
    let (_dir, path) = create_cli_monorepo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "is-monorepo", "--json"])
        .output()
        .expect("run sniff repo is-monorepo --json");

    assert!(
        output.status.success(),
        "repo is-monorepo --json must exit 0: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value =
        serde_json::from_str(std::str::from_utf8(&output.stdout).expect("utf8")).expect("json");
    let obj = json.as_object().expect("object");
    assert!(
        obj["is_monorepo"].as_bool().unwrap_or(false),
        "is-monorepo --json must report a monorepo: {json}"
    );
    assert!(
        obj["authority"].as_str().is_some(),
        "is-monorepo --json must include authority: {json}"
    );
    if obj.contains_key("orchestrators") {
        assert!(
            obj["orchestrators"].is_array(),
            "orchestrators must be an array when present: {json}"
        );
    }
}

#[test]
fn repo_is_monorepo_text_prints_label() {
    let (_dir, path) = create_cli_monorepo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "is-monorepo"])
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo is-monorepo");

    assert!(output.status.success());
    let stdout = std::str::from_utf8(&output.stdout).expect("utf8").trim();
    assert!(
        stdout != "yes" && stdout != "no",
        "repo is-monorepo text must no longer be `yes`/`no`: {stdout:?}"
    );
    assert!(
        !stdout.is_empty(),
        "repo is-monorepo text must print the monorepo label: {stdout:?}"
    );
}

#[test]
fn repo_is_monorepo_no_error_exits_zero_when_false() {
    let dir = tempfile::tempdir().unwrap();
    let global_config = dir.path().join("git-config-global");
    std::fs::write(&global_config, b"").unwrap();
    let git_init = common::git_command(&global_config)
        .args(["init"])
        .current_dir(dir.path())
        .output()
        .expect("git init");
    assert!(git_init.status.success(), "git init failed");

    let output = common::owned_sniff_command()
        .args(["repo", "is-monorepo", "--no-error"])
        .ambient_context(dir.path())
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo is-monorepo --no-error in non-monorepo");

    assert!(
        output.status.success(),
        "repo is-monorepo --no-error in a non-monorepo must exit 0: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = std::str::from_utf8(&output.stdout).expect("utf8").trim();
    assert_eq!(
        stdout, "false",
        "--no-error in a non-monorepo must print false"
    );
}

#[test]
fn repo_is_monorepo_text_in_monorepo_exits_zero_with_label() {
    let (_dir, path) = create_cli_monorepo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "is-monorepo"])
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo is-monorepo");

    assert!(
        output.status.success(),
        "repo is-monorepo in a monorepo must exit 0: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = std::str::from_utf8(&output.stdout).expect("utf8").trim();
    assert_eq!(
        stdout, "cargo",
        "repo is-monorepo text must print the unified label `cargo`: {stdout:?}"
    );
    assert!(
        output.stderr.is_empty(),
        "repo is-monorepo in a monorepo must not emit stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn repo_is_monorepo_text_in_non_monorepo_exits_nonzero_with_false() {
    let dir = tempfile::tempdir().unwrap();
    let global_config = dir.path().join("git-config-global");
    std::fs::write(&global_config, b"").unwrap();
    let git_init = common::git_command(&global_config)
        .args(["init"])
        .current_dir(dir.path())
        .output()
        .expect("git init");
    assert!(git_init.status.success(), "git init failed");

    let output = common::owned_sniff_command()
        .args(["repo", "is-monorepo"])
        .ambient_context(dir.path())
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo is-monorepo in non-monorepo");

    assert!(
        !output.status.success(),
        "repo is-monorepo in a non-monorepo must exit non-zero"
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "repo is-monorepo in a non-monorepo must exit 1"
    );
    let stdout = std::str::from_utf8(&output.stdout).expect("utf8").trim();
    assert_eq!(stdout, "false");
    assert!(
        output.stderr.is_empty(),
        "predicate failure must not emit stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn repo_is_monorepo_json_in_non_monorepo_exits_nonzero_with_valid_json() {
    let dir = tempfile::tempdir().unwrap();
    let global_config = dir.path().join("git-config-global");
    std::fs::write(&global_config, b"").unwrap();
    let git_init = common::git_command(&global_config)
        .args(["init"])
        .current_dir(dir.path())
        .output()
        .expect("git init");
    assert!(git_init.status.success(), "git init failed");

    let output = common::owned_sniff_command()
        .args(["repo", "is-monorepo", "--json"])
        .ambient_context(dir.path())
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo is-monorepo --json in non-monorepo");

    assert!(
        !output.status.success(),
        "repo is-monorepo --json in a non-monorepo must exit non-zero"
    );
    assert_eq!(output.status.code(), Some(1));

    let json: Value =
        serde_json::from_str(std::str::from_utf8(&output.stdout).expect("utf8")).expect("json");
    assert_eq!(json, serde_json::json!({ "is_monorepo": false }));
    assert!(
        output.stderr.is_empty(),
        "predicate failure must not emit stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn repo_is_monorepo_genuine_failure_exits_nonzero_with_stderr_even_with_no_error() {
    let dir = tempfile::tempdir().unwrap();
    // Not a git repository — genuine failure path.

    let output = common::owned_sniff_command()
        .args(["repo", "is-monorepo", "--no-error"])
        .ambient_context(dir.path())
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo is-monorepo --no-error outside a repo");

    assert!(
        !output.status.success(),
        "genuine failure must exit non-zero even with --no-error"
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "genuine failure must exit 1 even with --no-error"
    );
    assert!(
        output.stdout.is_empty(),
        "genuine failure must not emit stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Not a git repository"),
        "genuine failure must report to stderr: {stderr}"
    );
}

#[test]
fn repo_package_count_json_is_single_key_number() {
    let output = common::owned_sniff_command()
        .args(["repo", "package-count", "--json"])
        .output()
        .expect("run sniff repo package-count --json");

    assert!(
        output.status.success(),
        "repo package-count --json must exit 0: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value =
        serde_json::from_str(std::str::from_utf8(&output.stdout).expect("utf8")).expect("json");
    let obj = json.as_object().expect("object");
    assert_eq!(
        obj.len(),
        1,
        "package-count --json must be a single key: {json}"
    );
    assert!(
        obj["package-count"].is_u64() || obj["package-count"].is_i64(),
        "package-count value must be an integer (kebab-case key): {json}"
    );
}

#[test]
fn repo_package_count_text_is_integer() {
    let output = common::owned_sniff_command()
        .args(["repo", "package-count"])
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo package-count");

    assert!(output.status.success());
    let stdout = std::str::from_utf8(&output.stdout).expect("utf8").trim();
    assert!(
        stdout.parse::<u64>().is_ok(),
        "repo package-count text must be an integer: {stdout:?}"
    );
}

#[test]
fn repo_version_json_returns_array_shape_under_real_repo() {
    // A real Cargo workspace with packages must report
    // the new `{ "versions": [...] }` contract — never the legacy
    // `{ "version": ... }` single-key shape.
    let (_dir, path) = create_cli_monorepo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "version", "--json"])
        .output()
        .expect("run sniff repo version --json");

    assert!(
        output.status.success(),
        "version --json must exit 0 for the real repo: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_str(std::str::from_utf8(&output.stdout).expect("utf8"))
        .expect("stdout is valid JSON");
    let obj = json.as_object().expect("JSON object at the top level");
    assert!(
        obj.contains_key("versions"),
        "version --json must surface the `versions` array, got {json}"
    );
    let versions = obj["versions"].as_array().expect("`versions` is an array");
    assert!(
        !versions.is_empty(),
        "real repo should report at least one version"
    );
    for entry in versions {
        let entry_obj = entry.as_object().expect("entry is an object");
        assert!(entry_obj.contains_key("version"));
        assert!(entry_obj.contains_key("packages"));
        assert!(entry_obj.contains_key("sources"));
    }
}

#[test]
fn repo_version_json_no_error_exits_zero() {
    // The real repo always has at least one resolvable version, so
    // `--no-error` is exercised on the success path. The empty
    // `--no-error` behaviour is covered by integration tests in the
    // `repo_version_empty_with_no_error` family.
    let output = common::owned_sniff_command()
        .args(["repo", "version", "--json", "--no-error"])
        .output()
        .expect("run sniff repo version --json --no-error");

    assert!(
        output.status.success(),
        "version --json --no-error must exit 0: stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let json: Value = serde_json::from_str(std::str::from_utf8(&output.stdout).expect("utf8"))
        .expect("stdout is valid JSON");
    assert!(
        json.as_object()
            .expect("JSON object")
            .contains_key("versions")
    );
}

#[test]
fn repo_version_text_absent_exits_one() {
    // Run from a clean temp dir (no recognizable repo) so the command has
    // nothing to report. This exercises the empty-result path under real
    // shell conditions.
    let tmp = tempfile::tempdir().expect("tempdir");
    let output = common::owned_sniff_command()
        .args(["repo", "version"])
        .env("NO_COLOR", "1")
        .ambient_context(tmp.path())
        .output()
        .expect("run sniff repo version in empty dir");

    assert_eq!(
        output.status.code(),
        Some(1),
        "repo version with no resolvable version must exit 1; stdout={:?}, stderr={:?}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

// ============================================================================
// `sniff repo` / `sniff repo name` terminal-subset tests (Phase 3)
// ============================================================================

#[test]
fn repo_name_verbose_is_name_only() {
    let (_dir, path) = create_test_repo();
    let name_output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "name"])
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo name");

    let name_verbose_output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "name", "-v"])
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo name -v");

    assert!(name_verbose_output.status.success());
    let stdout = std::str::from_utf8(&name_verbose_output.stdout).expect("utf8");
    let name_stdout = std::str::from_utf8(&name_output.stdout).expect("utf8");

    assert_eq!(
        stdout, name_stdout,
        "repo name -v must match repo name (no foreign fields): got {stdout:?}"
    );
    assert!(
        !stdout.contains(" v"),
        "repo name -v must not contain version suffix: {stdout:?}"
    );
    assert!(
        !stdout.contains("package monorepo"),
        "repo name -v must not contain monorepo suffix: {stdout:?}"
    );
}

#[test]
fn repo_default_is_bare_name() {
    let (_dir, path) = create_test_repo();
    let name_output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "name"])
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo name");

    let default_output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo"])
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo");

    assert!(default_output.status.success());
    assert_eq!(
        std::str::from_utf8(&default_output.stdout).expect("utf8"),
        std::str::from_utf8(&name_output.stdout).expect("utf8"),
        "sniff repo must print the bare name"
    );
}

#[test]
fn repo_default_verbose_is_rich_oneliner() {
    let (_dir, path) = create_cli_monorepo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "-v"])
        .env("NO_COLOR", "1")
        .output()
        .expect("run sniff repo -v");

    assert!(output.status.success());
    let stdout = std::str::from_utf8(&output.stdout).expect("utf8");

    assert!(
        stdout.contains(" v")
            || stdout.contains("package monorepo")
            || (stdout.contains('[') && stdout.contains(']')),
        "sniff repo -v must print a rich one-liner with version, monorepo, or language suffix: {stdout:?}"
    );
}

#[test]
fn test_base_flag_before_subcommand() {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .args(["-b", ".", "filesystem"])
        .assert()
        .success();
}

#[test]
fn test_base_flag_after_subcommand_is_accepted() {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .args(["filesystem", "-b", "."])
        .assert()
        .success();
}

#[test]
fn test_filesystem_scoped_flags_parse_in_help() {
    common::owned_sniff_command()
        .args(["filesystem", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--refresh-remotes"))
        .stdout(predicate::str::contains("--latest-versions"));
}

#[test]
fn test_repo_scoped_flags_parse_in_help() {
    common::owned_sniff_command()
        .args(["repo", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--latest-versions"))
        .stdout(predicate::str::contains("package-dependencies"))
        .stdout(predicate::str::contains("packages"))
        .stdout(predicate::str::contains("package-area"))
        .stdout(predicate::str::contains("dirty-packages"))
        .stdout(predicate::str::contains("dirty-package-areas"))
        .stdout(predicate::str::contains("--refresh-remotes").not());
}

#[test]
fn test_topics_subcommand_output() {
    common::owned_sniff_command()
        .arg("topics")
        .assert()
        .success()
        .stdout(predicate::str::contains("hardware"))
        .stdout(predicate::str::contains("filesystem"))
        .stdout(predicate::str::contains("software"))
        .stdout(predicate::str::contains("test-runners"));
}

// ============================================================================
// Top-Level Section Subcommand Tests
// os, hardware, network, filesystem
// ============================================================================

#[test]
fn test_os_subcommand_text_output() {
    common::owned_sniff_command()
        .arg("os")
        .assert()
        .success()
        .stdout(predicate::str::contains("Operating System"))
        .stdout(predicate::str::contains("Name:"))
        .stdout(predicate::str::contains("Kernel:"));
}

#[test]
fn test_os_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["os", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Should have OS fields at top level (flattened)
    assert!(json.get("name").is_some(), "name should be at top level");
    assert!(
        json.get("kernel").is_some(),
        "kernel should be at top level"
    );
    assert!(
        json.get("hostname").is_some(),
        "hostname should be at top level"
    );

    // Should NOT have wrapper or other sections
    assert!(json.get("os").is_none(), "os wrapper should not exist");
    assert!(json.get("hardware").is_none());
    assert!(json.get("network").is_none());
    assert!(json.get("filesystem").is_none());
}

#[test]
fn test_runtime_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["runtime", "--plain"])
        .assert()
        .success()
        .stdout(predicate::str::starts_with("Runtime: "));
}

#[test]
fn test_runtime_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["runtime", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let runtime: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert!(
        matches!(runtime.as_str(), Some("native" | "wsl1" | "wsl2")),
        "unexpected runtime: {runtime}"
    );
}

#[test]
fn test_hardware_subcommand_text_output() {
    common::owned_sniff_command()
        .arg("hardware")
        .assert()
        .success()
        .stdout(predicate::str::contains("=== Hardware ==="))
        .stdout(predicate::str::contains("CPU:"))
        .stdout(predicate::str::contains("Memory:"));
}

#[test]
fn test_hardware_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["hardware", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Should have hardware fields at top level (flattened)
    assert!(json.get("cpu").is_some(), "cpu should be at top level");
    assert!(json.get("gpu").is_some(), "gpu should be at top level");
    assert!(
        json.get("memory").is_some(),
        "memory should be at top level"
    );
    assert!(
        json.get("storage").is_some(),
        "storage should be at top level"
    );

    // Should NOT have wrapper or other sections
    assert!(
        json.get("hardware").is_none(),
        "hardware wrapper should not exist"
    );
    assert!(json.get("os").is_none());
    assert!(json.get("network").is_none());
    assert!(json.get("filesystem").is_none());
}

#[test]
fn test_network_subcommand_text_output() {
    common::owned_sniff_command()
        .arg("network")
        .assert()
        .success()
        .stdout(predicate::str::contains("Network"))
        .stdout(predicate::str::contains("Primary interface:"))
        .stdout(predicate::str::contains("##").not());
}

#[test]
fn test_network_subcommand_verbose_text_output() {
    common::owned_sniff_command()
        .args(["network", "-v"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Interfaces"))
        .stdout(predicate::str::contains("##").not());
}

#[test]
fn test_network_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["network", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Should have network fields at top level (flattened)
    assert!(
        json.get("interfaces").is_some(),
        "interfaces should be at top level"
    );
    assert!(
        json.get("permission_denied").is_some(),
        "permission_denied should be at top level"
    );
    assert!(
        json.get("wan_ip_address").is_some(),
        "wan_ip_address should be at top level"
    );

    // Should NOT have wrapper or other sections
    assert!(
        json.get("network").is_none(),
        "network wrapper should not exist"
    );
    assert!(json.get("os").is_none());
    assert!(json.get("hardware").is_none());
    assert!(json.get("filesystem").is_none());
}

#[test]
fn test_filesystem_subcommand_text_output() {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .arg("filesystem")
        .assert()
        .success()
        .stdout(predicate::str::contains("=== Filesystem ==="));
}

#[test]
fn test_filesystem_subcommand_json_output() {
    let (_dir, path) = create_test_repo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["filesystem", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Should have filesystem fields at top level (flattened)
    assert!(json.get("git").is_some(), "git should be at top level");

    // Should NOT have wrapper or other sections
    assert!(
        json.get("filesystem").is_none(),
        "filesystem wrapper should not exist"
    );
    assert!(json.get("os").is_none());
    assert!(json.get("hardware").is_none());
    assert!(json.get("network").is_none());
}

// ============================================================================
// Hardware Detail Subcommand Tests
// cpu, gpu, memory, storage
// ============================================================================

#[test]
fn test_cpu_subcommand_text_output() {
    common::owned_sniff_command()
        .arg("cpu")
        .assert()
        .success()
        .stdout(predicate::str::contains("=== CPU ==="))
        .stdout(predicate::str::contains("Brand:"))
        .stdout(predicate::str::contains("Logical cores:"));
}

#[test]
fn test_cpu_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["cpu", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Should have CPU fields at top level (flattened)
    assert!(json.get("brand").is_some(), "brand should be at top level");
    assert!(
        json.get("logical_cores").is_some(),
        "logical_cores should be at top level"
    );
    assert!(json.get("simd").is_some(), "simd should be at top level");

    // Should NOT have wrappers
    assert!(json.get("cpu").is_none(), "cpu wrapper should not exist");
    assert!(json.get("hardware").is_none());
}

#[test]
fn test_gpu_subcommand_text_output() {
    common::owned_sniff_command()
        .arg("gpu")
        .assert()
        .success()
        .stdout(predicate::str::contains("=== GPU ==="));
}

#[test]
fn test_gpu_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["gpu", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Top level should be an array (GPU list)
    assert!(
        json.is_array(),
        "GPU output should be an array at top level"
    );
}

#[test]
fn test_memory_subcommand_text_output() {
    common::owned_sniff_command()
        .arg("memory")
        .assert()
        .success()
        .stdout(predicate::str::contains("=== Memory ==="))
        .stdout(predicate::str::contains("Total:"))
        .stdout(predicate::str::contains("Available:"));
}

#[test]
fn test_memory_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["memory", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Should have memory fields at top level (flattened)
    assert!(
        json.get("total_bytes").is_some(),
        "total_bytes should be at top level"
    );
    assert!(
        json.get("available_bytes").is_some(),
        "available_bytes should be at top level"
    );
    assert!(
        json.get("used_bytes").is_some(),
        "used_bytes should be at top level"
    );

    // Should NOT have wrappers
    assert!(
        json.get("memory").is_none(),
        "memory wrapper should not exist"
    );
    assert!(json.get("hardware").is_none());
}

#[test]
fn test_storage_subcommand_text_output() {
    common::owned_sniff_command()
        .arg("storage")
        .assert()
        .success()
        .stdout(predicate::str::contains("=== Storage ==="));
}

#[test]
fn test_storage_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["storage", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Top level should be an array (storage/disk list)
    assert!(
        json.is_array(),
        "Storage output should be an array at top level"
    );

    // Should have at least one disk
    let storage = json.as_array().unwrap();
    assert!(!storage.is_empty(), "storage should have at least one disk");
}

// ============================================================================
// Filesystem Detail Subcommand Tests
// git, repo, language
// ============================================================================

#[test]
fn test_git_status_subcommand_text_output() {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "git-status"])
        .assert()
        .success()
        // Rich output format has Status and Meta sections
        .stdout(predicate::str::contains("Status"))
        .stdout(predicate::str::contains("Meta"));
}

#[test]
fn test_git_status_subcommand_with_history_flag() {
    // Test that the --history flag is accepted
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "git-status", "--history", "3"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Status"));
}

#[test]
fn test_git_status_subcommand_compact_output() {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "git-status", "--compact"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Status"))
        .stdout(predicate::str::contains("\x1b[1m\x1b[4mMeta").not());
}

/// `merge.renormalize` makes the prediction an error, so the text report
/// succeeding under it shows that no prediction ran.
#[test]
fn git_status_predicts_worktree_conflicts_only_for_json() {
    let (_dir, path) = create_test_repo();
    let repo = git2::Repository::open(&path).unwrap();
    let commit = |repo: &git2::Repository, content: &str| {
        let root = repo.workdir().unwrap();
        std::fs::write(root.join("shared.txt"), content).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new("shared.txt")).unwrap();
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = repo.head().unwrap().peel_to_commit().unwrap();
        let sig = git2::Signature::now("Test", "test@test.com").unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, content, &tree, &[&parent])
            .unwrap();
    };
    commit(&repo, "base\n");
    let worktrees = tempfile::tempdir().unwrap();
    let feature = worktrees.path().join("feature");
    repo.worktree("feature", &feature, None).unwrap();
    commit(&repo, "main\n");
    commit(&git2::Repository::open(&feature).unwrap(), "feature\n");

    let status = |args: &[&str]| {
        common::owned_sniff_command()
            .ambient_context(&feature)
            .args(["repo", "git-status"])
            .args(args)
            .assert()
    };
    let output = status(&["--json"]).success().get_output().stdout.clone();
    let json: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(json["worktrees"]["feature"]["has_conflicts"], true, "{json}");

    repo.config()
        .unwrap()
        .set_bool("merge.renormalize", true)
        .unwrap();
    status(&["--json"]).failure();
    status(&[]).success().stdout(predicate::str::contains("feature"));
}

#[test]
fn test_git_status_subcommand_json_output() {
    let (_dir, path) = create_test_repo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "git-status", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // `repo git-status --json` returns a focused `GitInfo` object — not the
    // full `RepoInfo` blob. Top-level keys mirror `GitInfo` fields.
    assert!(json.is_object(), "git-status JSON should be an object");
    assert!(
        json.get("repo_root").is_some(),
        "git-status JSON should have top-level `repo_root`: {json}"
    );
    assert!(
        json.get("status").is_some(),
        "git-status JSON should have top-level `status`: {json}"
    );
    assert!(
        json.get("recent").is_some(),
        "git-status JSON should have top-level `recent`: {json}"
    );
    assert!(
        json.get("branches").is_some(),
        "git-status JSON should have top-level `branches`: {json}"
    );

    // The identity-only `head_id` field must not appear in status-bearing
    // git-status JSON — the identity request work did not expand this shape.
    assert!(
        json.get("head_id").is_none(),
        "git-status JSON should NOT contain identity-only `head_id`: {json}"
    );

    // RepoInfo-only fields must not leak into git-status JSON.
    assert!(
        json.get("is_monorepo").is_none(),
        "git-status JSON should NOT contain RepoInfo `is_monorepo`: {json}"
    );
    assert!(
        json.get("packages").is_none(),
        "git-status JSON should NOT contain RepoInfo `packages`: {json}"
    );
}

#[test]
fn test_repo_subcommand_text_output() {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .arg("repo")
        .assert()
        .success();
}

#[test]
fn test_repo_subcommand_json_output() {
    let (_dir, path) = create_test_repo();
    let output = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Should be object or null at top level
    assert!(
        json.is_object() || json.is_null(),
        "repo output should be object or null at top level"
    );

    // Should NOT have wrappers
    assert!(json.get("repo").is_none(), "repo wrapper should not exist");
    assert!(json.get("filesystem").is_none());
}

#[test]
fn test_language_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["repo", "language", "--breakdown"])
        .assert()
        .success();
}

#[test]
fn test_language_subcommand_json_output() {
    let output = common::owned_sniff_command()
        .args(["repo", "language", "--breakdown", "--json"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap();
    let json: serde_json::Value = serde_json::from_str(json_str).unwrap();

    // Should be object or null at top level
    assert!(
        json.is_object() || json.is_null(),
        "language output should be object or null at top level"
    );

    // Should NOT have wrappers
    assert!(
        json.get("language").is_none(),
        "language wrapper should not exist"
    );
    assert!(json.get("filesystem").is_none());
}

// ============================================================================
// `sniff repo language` Subcommand Tests (review-plan-1, Phase 2)
// Pins:
//   - text output exact contract: `Rust\n` / empty + exit 1
//   - JSON output exact contract: `{"language":"Rust"}` / `{"language":null}` + exit 1
//   - `--base` works in all three placements (global pre, repo-nested, leaf)
// ============================================================================

#[test]
fn test_repo_language_text_returns_rust_for_rust_repo() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let assert = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "language"])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert_eq!(stdout, "Rust\n", "expected exact `Rust\\n` output");
}

#[test]
fn test_repo_language_json_returns_rust_for_rust_repo() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "language",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json_str = std::str::from_utf8(&output).unwrap().trim_end();
    let parsed: serde_json::Value =
        serde_json::from_str(json_str).expect("repo language --json must emit valid JSON");

    // Exact shape contract: object with single key "language" → "Rust".
    assert_eq!(parsed, serde_json::json!({ "language": "Rust" }));
}

#[test]
fn test_repo_language_base_flag_all_three_placements() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    let base = path.to_str().unwrap();

    // Placement A: `sniff --base <repo> repo language` (global, before subcommand)
    let a = common::owned_sniff_command()
        .args(["--base", base, "repo", "language"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        String::from_utf8(a).unwrap(),
        "Rust\n",
        "placement A failed"
    );

    // Placement B: `sniff repo --base <repo> language` (between repo and leaf)
    let b = common::owned_sniff_command()
        .args(["repo", "--base", base, "language"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        String::from_utf8(b).unwrap(),
        "Rust\n",
        "placement B failed"
    );

    // Placement C: `sniff repo language --base <repo>` (after the leaf subcommand)
    let c = common::owned_sniff_command()
        .args(["repo", "language", "--base", base])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(
        String::from_utf8(c).unwrap(),
        "Rust\n",
        "placement C failed"
    );
}

#[test]
fn test_repo_language_text_empty_repo_exits_one_with_no_stdout() {
    // create_test_repo creates a git repo with one empty initial commit
    // and no source files — primary language detection returns None.
    let (_dir, path) = create_test_repo();

    let assert = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "language"])
        .assert()
        .failure() // exit 1 by Phase 1 contract
        .code(1);

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert_eq!(
        stdout, "",
        "text mode must emit no stdout when no language detected"
    );
}

#[test]
fn test_repo_language_json_empty_repo_emits_null_and_exits_one() {
    let (_dir, path) = create_test_repo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "language",
            "--json",
        ])
        .assert()
        .failure()
        .code(1);

    let stdout = assert.get_output().stdout.clone();
    let json_str = std::str::from_utf8(&stdout).unwrap().trim_end();
    let parsed: serde_json::Value = serde_json::from_str(json_str)
        .expect("repo language --json must emit valid JSON even when null");
    assert_eq!(parsed, serde_json::json!({ "language": null }));
}

#[test]
fn test_repo_help_lists_language_subcommand() {
    common::owned_sniff_command()
        .args(["repo", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("sniff repo language"));
}

// ============================================================================
// Software Subcommand Tests
// sniff software and all reparented categories
// ============================================================================

#[test]
fn test_software_subcommand_text_output() {
    // In a non-TTY context, terminal width defaults to 80 columns which may be
    // too narrow for the programs table. Accept either the rendered table
    // or the graceful width error message.
    run_isolated_software(&["software"]).success().stdout(
        predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
    );
}

#[test]
fn test_software_subcommand_json_output() {
    let output = run_isolated_software(&["software", "--json"])
        .success()
        .get_output()
        .stdout
        .clone();

    let json: Value = serde_json::from_slice(&output).unwrap();
    let entries = json
        .as_array()
        .expect("software --json should return an array");
    assert!(!entries.is_empty(), "software JSON should not be empty");

    let first = entries[0]
        .as_object()
        .expect("software JSON entries should be objects");
    assert!(first.contains_key("name"));
    assert!(first.contains_key("binary_name"));
    assert!(first.contains_key("description"));
    assert!(first.contains_key("website"));
}

#[test]
fn test_software_subcommand_rejects_json_format_flag() {
    common::owned_sniff_command()
        .args(["software", "--json-format", "full"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "unexpected argument '--json-format'",
        ));
}

#[test]
fn test_software_editors_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["software", "editors"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_editors_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["software", "editors", "--json"])
        .assert()
        .success();
}

#[test]
fn test_software_utilities_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["software", "utilities"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_utilities_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["software", "utilities", "--json"])
        .assert()
        .success();
}

#[test]
fn test_software_language_package_managers_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["software", "language-package-managers"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_language_package_managers_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["software", "language-package-managers", "--json"])
        .assert()
        .success();
}

#[test]
fn test_software_os_package_managers_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["software", "os-package-managers"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Name"))
        .stdout(predicate::str::contains("Installed"));
}

#[test]
fn test_software_os_package_managers_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["software", "os-package-managers", "--json"])
        .assert()
        .success();
}

#[test]
fn test_software_tts_clients_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["software", "tts-clients"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_tts_clients_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["software", "tts-clients", "--json"])
        .assert()
        .success();
}

#[test]
fn test_software_terminal_apps_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["software", "terminal-apps"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_terminal_apps_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["software", "terminal-apps", "--json"])
        .assert()
        .success();
}

#[test]
fn test_software_audio_players_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["software", "audio-players"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_audio_players_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["software", "audio-players", "--json"])
        .assert()
        .success();
}

#[test]
fn test_software_agents_subcommand_text_output() {
    common::owned_sniff_command()
        .args(["software", "agents"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_agents_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["software", "agents", "--json"])
        .assert()
        .success();
}

#[test]
fn test_software_notification_helpers_subcommand_text_output() {
    run_isolated_software(&["software", "notification-helpers"]).success();
}

#[test]
fn test_software_notification_helpers_subcommand_json_output() {
    run_isolated_software(&["software", "notification-helpers", "--json"]).success();
}

// ============================================================================
// Test runner subcommand
// ============================================================================

#[test]
fn test_software_test_runners_subcommand_text_output() {
    // In a non-TTY context, terminal width defaults to 80 columns which may be
    // too narrow for the test-runner table. Accept either the rendered table
    // or the graceful width error message.
    run_isolated_software(&["software", "test-runners"])
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_test_runners_subcommand_json_output_shape() {
    let output = run_isolated_software(&["software", "test-runners", "--json"])
        .success()
        .get_output()
        .stdout
        .clone();

    let json: Value = serde_json::from_slice(&output).expect("stdout is valid JSON");
    let entries = json
        .as_object()
        .expect("software test-runners --json should return a map keyed by serde_key");
    assert!(!entries.is_empty(), "test-runner map should not be empty");

    // Every entry must carry an `availability` discriminator with one of the
    // four documented values. The discriminator and per-variant fields
    // (`path`, `root`, `parent`) live at the same level as the entry metadata.
    let allowed = ["installed", "local", "via_parent", "not_found"];
    for (_, entry) in entries {
        let entry = entry.as_object().expect("test-runner entry is an object");
        assert!(entry.contains_key("name"), "entry has a name: {:?}", entry);
        assert!(entry.contains_key("binary_name"), "entry has a binary_name");
        assert!(
            entry.contains_key("ecosystem"),
            "entry carries its ecosystem"
        );
        let availability = entry
            .get("availability")
            .and_then(Value::as_str)
            .expect("entry has an availability discriminator");
        assert!(
            allowed.contains(&availability),
            "availability {availability:?} is one of {allowed:?}"
        );

        // Per-variant fields must be present when the discriminator claims them.
        match availability {
            "installed" => assert!(entry.contains_key("path")),
            "local" => {
                assert!(entry.contains_key("path"));
                assert!(entry.contains_key("root"));
            }
            "via_parent" => assert!(entry.contains_key("parent")),
            _ => {}
        }
    }

    // cargo_test is one of the catalog entries; it should be present.
    assert!(
        entries.contains_key("cargo_test"),
        "cargo_test entry is present: keys = {:?}",
        entries.keys().collect::<Vec<_>>()
    );
}

#[test]
fn test_software_test_runners_json_stdout_is_parseable_without_stderr() {
    // The search-context hint must go to stderr, not stdout, so stdout is
    // valid JSON even when the hint is shown.
    let output = run_isolated_software(&["software", "test-runners", "--json"])
        .success()
        .get_output()
        .clone();
    let _: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    assert!(
        output.stderr.is_empty(),
        "software test-runners --json must not emit hints or legends to stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn test_software_test_runners_plain_suppresses_hint_and_ansi() {
    let output = run_isolated_software(&["software", "test-runners", "--plain"])
        .success()
        .get_output()
        .clone();

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("\x1b["),
        "plain software test-runners stdout must not contain ANSI escapes: {stdout:?}"
    );
    assert!(
        output.stderr.is_empty(),
        "plain software test-runners must not emit the styled search hint: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn create_cargo_workspace_repo() -> (tempfile::TempDir, PathBuf) {
    let (dir, path) = create_test_repo();
    std::fs::write(
        path.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/app\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    std::fs::create_dir_all(path.join("crates/app/src")).unwrap();
    std::fs::write(
        path.join("crates/app/Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )
    .unwrap();
    std::fs::write(path.join("crates/app/src/lib.rs"), "pub fn app() {}\n").unwrap();
    (dir, path)
}

#[test]
fn test_repo_test_runner_json_reports_package_usage() {
    let (_dir, path) = create_cargo_workspace_repo();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "test-runner",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json: Value = serde_json::from_slice(&output).expect("stdout is valid JSON");
    let runners = json["test_runners"]
        .as_array()
        .expect("test_runners is always an array");
    assert_eq!(runners.len(), 1, "single Rust crate => one runner");
    let entry = &runners[0];
    assert_eq!(entry["runner"], "CargoTest");
    assert_eq!(entry["source"]["kind"], "ecosystem_default");
    // Enriched metadata: the run command and documentation website.
    assert_eq!(entry["binary"], "cargo test");
    assert_eq!(
        entry["website"],
        "https://doc.rust-lang.org/cargo/commands/cargo-test.html"
    );
}

#[test]
fn test_repo_test_runner_list_reports_library_values() {
    let (_dir, path) = create_cargo_workspace_repo();

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "test-runner",
            "--list",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("cargo test"));
}

#[test]
fn test_repo_test_runner_output_modes() {
    let (_dir, path) = create_cargo_workspace_repo();
    let base = path.to_str().unwrap();

    common::owned_sniff_command()
        .args(["--base", base, "repo", "test-runner", "--csv"])
        .assert()
        .success()
        .stdout("cargo test\n");

    common::owned_sniff_command()
        .args(["--base", base, "repo", "test-runner", "--md"])
        .assert()
        .success()
        .stdout("- cargo test\n");

    let output = common::owned_sniff_command()
        .args(["--base", base, "repo", "test-runner", "--plain"])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("\x1b["),
        "plain repo test-runner stdout must not contain ANSI escapes: {stdout:?}"
    );
}

#[test]
fn test_repo_test_runner_verbose_machine_formats_keep_evidence() {
    // `--list`/`--md`/`--csv` with `-v` carry the same styled provenance the
    // default CSV shows, formatted per their delimiter (`--plain` strips ANSI;
    // the config link degrades to a Markdown link in plain mode).
    let (_dir, path) = create_cargo_workspace_repo();
    std::fs::create_dir_all(path.join(".config")).unwrap();
    std::fs::write(path.join(".config/nextest.toml"), "[profile.default]\n").unwrap();
    let base = path.to_str().unwrap();

    let list = common::owned_sniff_command()
        .args([
            "--base",
            base,
            "repo",
            "test-runner",
            "-v",
            "--list",
            "--plain",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let list = String::from_utf8_lossy(&list);
    assert!(
        list.starts_with("cargo-nextest (configuration located at:")
            && list.contains(".config/nextest.toml"),
        "--list -v should keep the evidence, got {list:?}"
    );

    common::owned_sniff_command()
        .args([
            "--base",
            base,
            "repo",
            "test-runner",
            "-v",
            "--md",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(
            predicate::str::starts_with("- cargo-nextest (configuration located at:")
                .and(predicate::str::contains(".config/nextest.toml")),
        );

    // Without -v the machine formats stay names-only.
    common::owned_sniff_command()
        .args(["--base", base, "repo", "test-runner", "--list"])
        .assert()
        .success()
        .stdout("cargo-nextest\n");
}

#[test]
fn test_repo_test_runner_detects_workspace_root_nextest() {
    // nextest is configured once at the workspace root; the member crate carries
    // no nextest marker of its own. The repo aggregate must still surface it.
    let (_dir, path) = create_cargo_workspace_repo();
    std::fs::create_dir_all(path.join(".config")).unwrap();
    std::fs::write(path.join(".config/nextest.toml"), "[profile.default]\n").unwrap();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "test-runner",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();

    let json: Value = serde_json::from_slice(&output).expect("stdout is valid JSON");
    let runners = json["test_runners"]
        .as_array()
        .expect("test_runners is always an array");
    // The configured runner supersedes the cargo test ecosystem default, so the
    // single member crate collapses to nextest alone.
    assert_eq!(
        runners.len(),
        1,
        "configured nextest should be the lone answer, got {json}"
    );
    let entry = &runners[0];
    assert_eq!(entry["runner"], "Nextest");
    assert_eq!(entry["source"]["kind"], "config");
    assert_eq!(entry["source"]["filename"], ".config/nextest.toml");
    assert_eq!(entry["binary"], "cargo nextest run");

    // Default text output is the single answer with no cargo test noise.
    let text = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "test-runner",
            "--plain",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8_lossy(&text);
    assert_eq!(text.trim(), "cargo-nextest");
    assert!(
        !text.contains("cargo test"),
        "cargo test must be superseded by configured nextest, got {text:?}"
    );
}

#[test]
fn test_repo_package_manager_json_uses_shared_collapse() {
    let (_dir, path) = create_cargo_workspace_repo();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-manager",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();

    assert!(
        output.stderr.is_empty(),
        "repo package-manager --json must not emit hints or legends to stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    assert_eq!(json["package_manager"], "cargo");
}

// ============================================================================
// `sniff repo version` integration tests — focused array contract mirroring
// the test-runner JSON shape.
// ============================================================================

/// Monorepo root reports its cross-package collapse with the new
/// `{ "versions": [...] }` shape, never the legacy `{ "version": ... }`.
#[test]
fn test_repo_version_json_reports_array_shape() {
    let (_dir, path) = create_cli_monorepo();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    let versions = json["versions"]
        .as_array()
        .expect("`versions` is always an array");
    assert_eq!(versions.len(), 1, "two crates at 0.1.0 → one entry");
    let entry = &versions[0];
    assert_eq!(entry["version"], "0.1.0");
    assert!(
        entry["packages"].as_array().expect("packages array").len() >= 2,
        "in-scope packages should be reported, got {entry:?}"
    );
    let sources = entry["sources"]
        .as_array()
        .expect("sources is always an array");
    assert!(!sources.is_empty(), "at least one source, got {entry:?}");
    assert_eq!(sources[0]["manifest"], "Cargo.toml");
    assert_eq!(sources[0]["inherited"], false);
    assert!(
        sources[0]["href"]
            .as_str()
            .expect("href is a string")
            .starts_with("file://")
    );
}

#[test]
fn test_repo_version_text_output_default() {
    let (_dir, path) = create_cli_monorepo();
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("0.1.0"));
}

#[test]
fn test_repo_version_csv_output_is_names_only() {
    let (_dir, path) = create_cli_monorepo();
    common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "version", "--csv"])
        .assert()
        .success()
        .stdout(predicate::str::contains("0.1.0"));
}

#[test]
fn test_repo_version_md_output_uses_dash_prefix() {
    let (_dir, path) = create_cli_monorepo();
    common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "version", "--md"])
        .assert()
        .success()
        .stdout(predicate::str::contains("- 0.1.0"));
}

#[test]
fn test_repo_version_list_output_is_names_only() {
    let (_dir, path) = create_cli_monorepo();
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--list",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("0.1.0"));
}

/// Monorepo root with no flag reports the cross-package collapse (all crates
/// at `0.1.0` collapse to one entry).
#[test]
fn test_repo_version_monorepo_root_reports_collapsed_versions() {
    let (_dir, path) = create_cli_monorepo();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    let versions = json["versions"].as_array().expect("versions array");
    assert_eq!(versions.len(), 1, "uniform collapse, got {json}");
    assert_eq!(versions[0]["version"], "0.1.0");
    let packages = versions[0]["packages"].as_array().expect("packages array");
    let names: Vec<&str> = packages.iter().map(|p| p.as_str().unwrap()).collect();
    assert!(names.contains(&"pkg-a"));
    assert!(names.contains(&"pkg-b"));
}

/// `--all` from inside a package directory must discover the *enclosing* repo
/// and span every package, not analyze the subdir as a standalone package.
/// Asserting the package list (not just the collapsed string) is what proves
/// the enclosing repo was discovered — uniform versions alone would mask a
/// missing `pkg-b`.
#[test]
fn test_repo_version_all_override_returns_repo_scope() {
    let (_dir, path) = create_cli_monorepo();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.join("pkg-a/lib").to_str().unwrap(),
            "repo",
            "version",
            "--all",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    let versions = json["versions"].as_array().expect("versions array");
    assert_eq!(versions.len(), 1, "uniform collapse, got {json}");
    assert_eq!(versions[0]["version"], "0.1.0");
    let names: Vec<&str> = versions[0]["packages"]
        .as_array()
        .expect("packages array")
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"pkg-a") && names.contains(&"pkg-b"),
        "`--all` from inside pkg-a must span the whole repo, got {names:?}"
    );
}

/// `--package <name>` scopes the collapse to one package.
#[test]
fn test_repo_version_package_override_scopes_to_single_package() {
    let (_dir, path) = create_cli_monorepo();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--package",
            "pkg-a",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    let versions = json["versions"].as_array().expect("versions array");
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0]["version"], "0.1.0");
    let packages = versions[0]["packages"].as_array().expect("packages array");
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0], "pkg-a");
}

/// `--package-area <name>` scopes the collapse to one area.
#[test]
fn test_repo_version_package_area_override_scopes_to_single_area() {
    let (_dir, path) = create_cli_monorepo();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--package-area",
            "pkg-a",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    let versions = json["versions"].as_array().expect("versions array");
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0]["version"], "0.1.0");
    let packages = versions[0]["packages"].as_array().expect("packages array");
    let names: Vec<&str> = packages.iter().map(|p| p.as_str().unwrap()).collect();
    assert_eq!(names, vec!["pkg-a"]);
}

/// Unknown `--package` errors clearly (no JSON, exit non-zero).
#[test]
fn test_repo_version_unknown_package_errors() {
    let (_dir, path) = create_cli_monorepo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--package",
            "ghost",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("ghost") || stderr.contains("package"),
        "expected unknown-package error, got {stderr}"
    );
}

/// Unknown `--package-area` errors clearly.
#[test]
fn test_repo_version_unknown_package_area_errors() {
    let (_dir, path) = create_cli_monorepo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--package-area",
            "ghost",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("ghost") || stderr.contains("area"),
        "expected unknown-area error, got {stderr}"
    );
}

/// A synthesized single-package repo (`is_monorepo == false`) must still
/// validate `--package` against its catalog: an unknown name errors clearly
/// instead of silently printing the local version.
#[test]
fn test_repo_version_single_package_unknown_package_errors() {
    let (_dir, path) = create_single_package_repo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--package",
            "ghost",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("ghost") || stderr.contains("package"),
        "expected unknown-package error on a single-package repo, got {stderr}"
    );
}

/// A synthesized single-package repo also validates `--package-area`: an
/// unknown area errors rather than falling back to the local version.
#[test]
fn test_repo_version_single_package_unknown_area_errors() {
    let (_dir, path) = create_single_package_repo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--package-area",
            "ghost",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("ghost") || stderr.contains("area"),
        "expected unknown-area error on a single-package repo, got {stderr}"
    );
}

/// The known package on a single-package repo resolves and reports its
/// version, confirming override validation accepts valid catalog targets.
#[test]
fn test_repo_version_single_package_known_package_resolves() {
    let (_dir, path) = create_single_package_repo();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--package",
            "solo",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    let versions = json["versions"].as_array().expect("versions array");
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0]["version"], "0.4.2");
    let names: Vec<&str> = versions[0]["packages"]
        .as_array()
        .expect("packages array")
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["solo"]);
}

/// Variance across packages: two distinct versions render as a multi-entry
/// list, with each version collapsing its own packages.
#[test]
fn test_repo_version_variance_reports_each_version_separately() {
    let (_dir, path) = create_cli_monorepo();
    // Bump pkg-b to a different version to force variance.
    std::fs::write(
        path.join("pkg-b/lib/Cargo.toml"),
        r#"[package]
name = "pkg-b"
version = "2.0.0"
edition = "2024"
"#,
    )
    .unwrap();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    let versions = json["versions"].as_array().expect("versions array");
    assert_eq!(
        versions.len(),
        2,
        "variance should not collapse, got {json}"
    );
    let mut values: Vec<&str> = versions
        .iter()
        .map(|v| v["version"].as_str().unwrap())
        .collect();
    values.sort();
    assert_eq!(values, vec!["0.1.0", "2.0.0"]);

    let list = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--list",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let list = String::from_utf8_lossy(&list);
    assert!(list.contains("0.1.0") && list.contains("2.0.0"));
}

/// Empty result (no resolvable version) prints nothing and exits 1.
#[test]
fn test_repo_version_empty_exits_one_with_no_stdout() {
    let (_dir, path) = create_test_repo();
    // No manifest → nothing to read.
    let assert = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "version"])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.trim().is_empty(),
        "no-version context must print nothing, got {stdout:?}"
    );
}

/// `--no-error` flips empty to exit 0 (and JSON still emits `{ "versions": [] }`).
#[test]
fn test_repo_version_empty_with_no_error_exits_zero() {
    let (_dir, path) = create_test_repo();

    let json = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--json",
            "--no-error",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let json: Value = serde_json::from_slice(&json).expect("stdout is valid JSON");
    assert_eq!(json["versions"], serde_json::json!([]));

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--no-error",
        ])
        .assert()
        .success();
}

/// Verbose mode shows the manifest source for each entry; the single-source
/// path is hyperlinked, and workspace inheritance is named explicitly.
#[test]
fn test_repo_version_verbose_named_workspace_inheritance() {
    let (_dir, path) = create_test_repo();
    // Multi-member workspace with `[workspace.package].version`; one member
    // uses `version.workspace = true` so the inheritance path is exercised.
    std::fs::write(
        path.join("Cargo.toml"),
        r#"[workspace]
members = ["pkg-a/lib", "pkg-b/lib"]
resolver = "2"

[workspace.package]
version = "3.1.4"
edition = "2024"
"#,
    )
    .unwrap();
    let pkg_a = path.join("pkg-a/lib");
    std::fs::create_dir_all(pkg_a.join("src")).unwrap();
    std::fs::write(
        pkg_a.join("Cargo.toml"),
        r#"[package]
name = "pkg-a"
version.workspace = true
edition.workspace = true
"#,
    )
    .unwrap();
    std::fs::write(pkg_a.join("src/lib.rs"), "pub fn a() {}").unwrap();
    let pkg_b = path.join("pkg-b/lib");
    std::fs::create_dir_all(pkg_b.join("src")).unwrap();
    std::fs::write(
        pkg_b.join("Cargo.toml"),
        r#"[package]
name = "pkg-b"
version = "0.5.0"
edition = "2024"
"#,
    )
    .unwrap();
    std::fs::write(pkg_b.join("src/lib.rs"), "pub fn b() {}").unwrap();

    let json = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let json: Value = serde_json::from_slice(&json).expect("stdout is valid JSON");
    let versions = json["versions"].as_array().expect("versions array");
    // Two distinct versions, one inherited.
    let mut seen: Vec<&str> = versions
        .iter()
        .map(|v| v["version"].as_str().unwrap())
        .collect();
    seen.sort();
    assert_eq!(seen, vec!["0.5.0", "3.1.4"]);
    let inherited_entry = versions
        .iter()
        .find(|v| v["version"] == "3.1.4")
        .expect("3.1.4 entry");
    let sources = inherited_entry["sources"]
        .as_array()
        .expect("sources array");
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0]["inherited"], true, "inherited flag must be set");
    assert_eq!(sources[0]["path"], "Cargo.toml");

    // Verbose text surfaces `[workspace.package]` rather than a misleading
    // member-crate path.
    let text = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--verbose",
            "--plain",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let text = String::from_utf8_lossy(&text);
    assert!(
        text.contains("[workspace.package]"),
        "verbose text should name the inherited source, got {text:?}"
    );
}

/// Bare `sniff repo --json` invoked from inside a member package of a
/// Cargo workspace that inherits its version must still collapse the
/// top-level `version` to the workspace's `[workspace.package].version`.
///
/// Regression guard: the aggregate previously resolved inheritance relative
/// to the invocation directory (the member), where `Cargo.toml` carries no
/// `[workspace.package]`, so the top-level `version` came back `null`. It
/// must be rooted at the repo root instead.
#[test]
fn test_bare_repo_json_version_collapses_workspace_inheritance_from_member() {
    let (_dir, path) = create_test_repo();
    std::fs::write(
        path.join("Cargo.toml"),
        r#"[workspace]
members = ["member"]
resolver = "2"

[workspace.package]
version = "7.2.0"
edition = "2024"
"#,
    )
    .unwrap();
    let member = path.join("member");
    std::fs::create_dir_all(member.join("src")).unwrap();
    std::fs::write(
        member.join("Cargo.toml"),
        r#"[package]
name = "member"
version.workspace = true
edition.workspace = true
"#,
    )
    .unwrap();
    std::fs::write(member.join("src/lib.rs"), "pub fn m() {}").unwrap();

    let output = common::owned_sniff_command()
        .args(["--base", member.to_str().unwrap(), "repo", "--json"])
        .assert()
        .success()
        .get_output()
        .clone();

    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout is valid JSON");
    assert_eq!(
        json["version"], "7.2.0",
        "bare repo --json from a member must inherit the workspace version, got {json}"
    );
}

/// `--json` on an empty result still emits valid JSON; nothing leaks to
/// stderr in JSON mode (stdout stays machine-parseable).
#[test]
fn test_repo_version_empty_json_emits_array_shape() {
    let (_dir, path) = create_test_repo();
    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "version",
            "--json",
        ])
        .assert()
        .failure()
        .get_output()
        .clone();
    let json: Value =
        serde_json::from_slice(&output.stdout).expect("stdout is valid JSON even on empty result");
    assert_eq!(json["versions"], serde_json::json!([]));
}

#[test]
fn test_repo_package_manager_variant_list_uses_unique_values() {
    let (_dir, path) = create_cargo_workspace_repo();
    std::fs::write(
        path.join("crates/app/package.json"),
        r#"{"name":"app-js","version":"0.1.0"}"#,
    )
    .unwrap();

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-manager",
            "--list",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("cargo"))
        .stdout(predicate::str::contains("npm"));
}

#[test]
fn test_repo_package_manager_output_modes() {
    let (_dir, path) = create_cargo_workspace_repo();
    let base = path.to_str().unwrap();

    common::owned_sniff_command()
        .args(["--base", base, "repo", "package-manager", "--csv"])
        .assert()
        .success()
        .stdout("cargo\n");

    common::owned_sniff_command()
        .args(["--base", base, "repo", "package-manager", "--md"])
        .assert()
        .success()
        .stdout("- cargo\n");

    let output = common::owned_sniff_command()
        .args(["--base", base, "repo", "package-manager", "--plain"])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("\x1b["),
        "plain repo package-manager stdout must not contain ANSI escapes: {stdout:?}"
    );
}

// ============================================================================
// Negative tests — old top-level program paths are rejected
// ============================================================================

#[test]
fn test_old_programs_command_fails() {
    common::owned_sniff_command()
        .arg("programs")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_editors_command_fails() {
    common::owned_sniff_command()
        .arg("editors")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_utilities_command_fails() {
    common::owned_sniff_command()
        .arg("utilities")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_language_package_managers_command_fails() {
    common::owned_sniff_command()
        .arg("language-package-managers")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_os_package_managers_command_fails() {
    common::owned_sniff_command()
        .arg("os-package-managers")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_tts_clients_command_fails() {
    common::owned_sniff_command()
        .arg("tts-clients")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_terminal_apps_command_fails() {
    common::owned_sniff_command()
        .arg("terminal-apps")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_audio_players_command_fails() {
    common::owned_sniff_command()
        .arg("audio-players")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_agents_command_fails() {
    common::owned_sniff_command()
        .arg("agents")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_old_notification_helpers_command_fails() {
    common::owned_sniff_command()
        .arg("notification-helpers")
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

// ============================================================================
// Services Subcommand Tests
// ============================================================================

#[test]
fn test_services_subcommand_text_output() {
    common::owned_sniff_command()
        .arg("services")
        .assert()
        .success()
        .stdout(predicate::str::contains("=== Services ==="))
        .stdout(predicate::str::contains("Init System:"));
}

#[test]
fn test_services_subcommand_json_output() {
    common::owned_sniff_command()
        .args(["services", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("init_system"))
        .stdout(predicate::str::contains("services"));
}

#[test]
fn test_services_state_all() {
    common::owned_sniff_command()
        .args(["services", "--state", "all"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Services:"));
}

#[test]
fn test_services_state_running() {
    common::owned_sniff_command()
        .args(["services", "--state", "running"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Running Services:"));
}

#[test]
fn test_services_state_stopped() {
    common::owned_sniff_command()
        .args(["services", "--state", "stopped"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Stopped Services:"));
}

// ============================================================================
// Scoped Enrichment Flag Tests
// ============================================================================

#[test]
fn test_enrichment_flags_in_help() {
    // Top-level help should mention --plain and repo, but not --deep
    common::owned_sniff_command()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("--deep").not())
        .stdout(predicate::str::contains("--plain"))
        .stdout(predicate::str::contains("sniff repo"));
}

#[test]
fn test_filesystem_help_mentions_scoped_flags() {
    common::owned_sniff_command()
        .args(["filesystem", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--refresh-remotes"))
        .stdout(predicate::str::contains("--latest-versions"));
}

#[test]
fn test_git_status_help_mentions_refresh_remotes() {
    common::owned_sniff_command()
        .args(["repo", "git-status", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--refresh-remotes"))
        .stdout(predicate::str::contains("--compact"));
}

#[test]
fn test_repo_help_mentions_latest_versions() {
    common::owned_sniff_command()
        .args(["repo", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--latest-versions"))
        .stdout(predicate::str::contains("--refresh-remotes").not());
}

#[test]
fn test_git_status_json_is_git_info() {
    // Verify JSON output is a `GitInfo` object — not the full `RepoInfo`
    // blob. The top-level `repo_root` field is unique to `GitInfo`'s shape
    // (RepoInfo serializes its root field as `root`).
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "git-status", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("repo_root"))
        .stdout(predicate::str::contains("\"is_monorepo\"").not())
        .stdout(predicate::str::contains("\"packages\"").not());
}

#[test]
fn test_repo_package_dependencies_help_mentions_ui() {
    common::owned_sniff_command()
        .args(["repo", "package-dependencies", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--ui"));
}

#[test]
fn test_repo_deps_is_not_an_alias() {
    common::owned_sniff_command()
        .args(["repo", "deps"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unrecognized subcommand"));
}

#[test]
fn test_repo_branches_json_shape() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "branches",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();
    assert!(
        output.stderr.is_empty(),
        "repo branches --json must not emit hints or legends to stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: Value = serde_json::from_str(&stdout).expect("branches JSON is valid");
    let branches = json.as_array().expect("branches JSON is an array");
    let current = branches
        .iter()
        .find(|branch| branch["current"].as_bool() == Some(true))
        .expect("one current branch");

    // Every contract key must be present, even when the value is null.
    let obj = current.as_object().expect("branch is an object");
    for key in [
        "name",
        "current",
        "sha",
        "remote_represented",
        "upstream",
        "ahead",
        "behind",
    ] {
        assert!(
            obj.contains_key(key),
            "branch is missing key `{key}`: {json}"
        );
    }

    assert!(current["name"].is_string(), "branch has name: {json}");
    assert!(current["sha"].is_string(), "branch has sha: {json}");
    assert!(
        current["remote_represented"].is_boolean(),
        "branch has remote_represented: {json}"
    );

    // A freshly created repo has no configured upstream, so the tracking fields
    // serialize as null rather than collapsing to `0` / an omitted key.
    assert!(
        current["upstream"].is_null(),
        "no-upstream branch serializes upstream as null: {json}"
    );
    assert!(
        current["ahead"].is_null(),
        "no-upstream branch serializes ahead as null: {json}"
    );
    assert!(
        current["behind"].is_null(),
        "no-upstream branch serializes behind as null: {json}"
    );
}

/// Run `sniff <args>` against `path` and return parsed stdout JSON.
fn repo_json_at(path: &Path, args: &[&str]) -> Value {
    let mut full = vec!["--base", path.to_str().unwrap()];
    full.extend_from_slice(args);
    let output = common::owned_sniff_command()
        .args(&full)
        .assert()
        .success()
        .get_output()
        .clone();
    serde_json::from_str(&String::from_utf8_lossy(&output.stdout)).expect("valid JSON on stdout")
}

#[test]
fn test_single_package_cargo_reports_root_facts() {
    let (_dir, path) = create_test_repo();
    std::fs::write(
        path.join("Cargo.toml"),
        "[package]\nname = \"solo\"\nversion = \"0.4.2\"\nedition = \"2021\"\n\n\
         [dependencies]\nserde = \"1\"\n",
    )
    .unwrap();

    // A plain Cargo package (no `[workspace]`) still reports its package manager.
    let pm = repo_json_at(&path, &["repo", "package-manager", "--json"]);
    assert_eq!(pm["package_manager"], "cargo");

    // ... and its declared external dependencies.
    let deps = repo_json_at(&path, &["repo", "dependencies", "--json"]);
    let names: Vec<&str> = deps["dependencies"]
        .as_array()
        .expect("dependencies array")
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"serde"), "single-package deps: {deps}");

    // The bare aggregate carries the same root-package facts.
    let agg = repo_json_at(&path, &["repo", "--json"]);
    assert_eq!(agg["package_manager"], "cargo", "aggregate pm: {agg}");
    assert!(
        agg["dependencies"]["dependencies"]
            .as_array()
            .is_some_and(|d| !d.is_empty()),
        "aggregate external deps populated: {agg}"
    );
    assert!(
        agg["package_dependencies"]["packages"]
            .as_array()
            .is_some_and(|p| !p.is_empty()),
        "aggregate package_dependencies populated: {agg}"
    );

    // The standalone package counts as one in the catalog: `package_count` and
    // `packages` must describe the same single-package universe.
    assert_eq!(agg["package_count"], 1, "aggregate package_count: {agg}");
    assert_eq!(
        agg["packages"],
        serde_json::json!(["solo"]),
        "aggregate packages: {agg}"
    );

    // Focused package commands agree with the aggregate.
    let count = repo_json_at(&path, &["repo", "package-count", "--json"]);
    assert_eq!(count["package-count"], 1, "focused package-count: {count}");
    let packages = repo_json_at(&path, &["repo", "packages", "--json"]);
    assert_eq!(
        packages,
        serde_json::json!(["solo"]),
        "focused packages: {packages}"
    );
}

#[test]
fn test_single_package_node_reports_root_facts() {
    let (_dir, path) = create_test_repo();
    std::fs::write(
        path.join("package.json"),
        r#"{"name":"node-app","version":"1.0.0","dependencies":{"lodash":"^4"}}"#,
    )
    .unwrap();

    let pm = repo_json_at(&path, &["repo", "package-manager", "--json"]);
    assert_eq!(pm["package_manager"], "npm");

    let deps = repo_json_at(&path, &["repo", "dependencies", "--json"]);
    let names: Vec<&str> = deps["dependencies"]
        .as_array()
        .expect("dependencies array")
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"lodash"), "single-package deps: {deps}");

    let agg = repo_json_at(&path, &["repo", "--json"]);
    assert_eq!(agg["package_manager"], "npm", "aggregate pm: {agg}");
    assert_eq!(agg["package_count"], 1, "aggregate package_count: {agg}");
    assert_eq!(
        agg["packages"],
        serde_json::json!(["node-app"]),
        "aggregate packages: {agg}"
    );
}

#[test]
fn test_single_package_python_reports_root_facts() {
    let (_dir, path) = create_test_repo();
    std::fs::write(
        path.join("pyproject.toml"),
        "[project]\nname = \"py-app\"\nversion = \"2.1.0\"\ndependencies = [\"requests>=2\"]\n",
    )
    .unwrap();

    let pm = repo_json_at(&path, &["repo", "package-manager", "--json"]);
    assert_eq!(pm["package_manager"], "pip");

    let deps = repo_json_at(&path, &["repo", "dependencies", "--json"]);
    let names: Vec<&str> = deps["dependencies"]
        .as_array()
        .expect("dependencies array")
        .iter()
        .map(|d| d["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"requests"), "single-package deps: {deps}");

    let agg = repo_json_at(&path, &["repo", "--json"]);
    assert_eq!(agg["package_manager"], "pip", "aggregate pm: {agg}");
    assert_eq!(agg["package_count"], 1, "aggregate package_count: {agg}");
    assert_eq!(
        agg["packages"],
        serde_json::json!(["py-app"]),
        "aggregate packages: {agg}"
    );
}

#[test]
fn test_repo_dependencies_filters_dev_dependencies() {
    let (_dir, path) = create_test_repo();
    std::fs::write(
        path.join("Cargo.toml"),
        "[workspace]\nmembers = [\"app\"]\nresolver = \"3\"\n",
    )
    .unwrap();
    std::fs::create_dir_all(path.join("app")).unwrap();
    std::fs::write(
        path.join("app/Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
         [dependencies]\nserde = \"1\"\n\n[dev-dependencies]\ninsta = \"1\"\n",
    )
    .unwrap();

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dependencies",
            "--dev-dependencies",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .clone();
    assert!(
        output.stderr.is_empty(),
        "repo dependencies --json must not emit hints or legends to stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: Value = serde_json::from_str(&stdout).expect("dependencies JSON is valid");
    let deps = json["dependencies"]
        .as_array()
        .expect("dependencies key is an array");

    assert_eq!(
        deps.len(),
        1,
        "only dev dependencies should be emitted: {json}"
    );
    assert_eq!(deps[0]["name"], "insta");
    assert_eq!(deps[0]["family"], "dev_dependencies");
    assert_eq!(deps[0]["package"], "app");
}

#[test]
fn test_repo_aggregate_dependencies_are_cwd_invariant() {
    // The bare `repo --json` aggregate classifies `dependencies` as a repo-wide
    // group-A fact: it must report the same set regardless of where in the tree
    // the command runs. Two packages declare distinct external dependencies; the
    // aggregate's `.dependencies.dependencies` must be byte-identical whether
    // invoked at the repo root or inside one package directory.
    let (_dir, path) = create_test_repo();
    std::fs::write(
        path.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/app-a\", \"crates/app-b\"]\nresolver = \"2\"\n",
    )
    .unwrap();
    std::fs::create_dir_all(path.join("crates/app-a/src")).unwrap();
    std::fs::write(
        path.join("crates/app-a/Cargo.toml"),
        "[package]\nname = \"app-a\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
         [dependencies]\nserde = \"1\"\n",
    )
    .unwrap();
    std::fs::write(path.join("crates/app-a/src/lib.rs"), "pub fn a() {}\n").unwrap();
    std::fs::create_dir_all(path.join("crates/app-b/src")).unwrap();
    std::fs::write(
        path.join("crates/app-b/Cargo.toml"),
        "[package]\nname = \"app-b\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n\
         [dependencies]\nrand = \"0.8\"\n",
    )
    .unwrap();
    std::fs::write(path.join("crates/app-b/src/lib.rs"), "pub fn b() {}\n").unwrap();

    let aggregate_deps = |base: &Path| -> Value {
        let output = common::owned_sniff_command()
            .args(["--base", base.to_str().unwrap(), "repo", "--json"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let json: Value = serde_json::from_slice(&output).expect("aggregate JSON is valid");
        json["dependencies"]["dependencies"].clone()
    };

    let from_root = aggregate_deps(&path);
    let from_package = aggregate_deps(&path.join("crates/app-a"));

    // Repo-wide set must include both packages' externals from either vantage.
    let names: Vec<&str> = from_root
        .as_array()
        .expect("dependencies is an array")
        .iter()
        .filter_map(|d| d["name"].as_str())
        .collect();
    assert!(
        names.contains(&"serde") && names.contains(&"rand"),
        "repo-root aggregate must list both packages' externals: {from_root}"
    );

    assert_eq!(
        from_root, from_package,
        "aggregate `.dependencies.dependencies` must be identical at the repo root and inside a package"
    );
}

#[test]
fn test_invalid_refresh_remotes_on_remote_subcommand_fails() {
    // --refresh-remotes is only valid on git-status, not on remote
    common::owned_sniff_command()
        .args(["repo", "remote", "origin", "--refresh-remotes"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--refresh-remotes"));
}

// ============================================================================
// Verbose Flag Tests with Subcommands
// ============================================================================

#[test]
fn test_verbose_with_software_adds_columns() {
    // In a non-TTY context, terminal width defaults to 80 columns which may be
    // too narrow for the verbose programs table. Accept either the rendered table
    // or the graceful width error message.
    run_isolated_software(&["software", "-v"]).success().stdout(
        predicate::str::contains("Binary").or(predicate::str::contains("could not be rendered")),
    );
}

#[test]
fn test_verbose_with_hardware_shows_details() {
    common::owned_sniff_command()
        .args(["hardware", "-v"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Total:"));
}

// ============================================================================
// Invalid Subcommand Tests
// ============================================================================

#[test]
fn test_invalid_subcommand_fails() {
    common::owned_sniff_command()
        .arg("invalid-subcommand")
        .assert()
        .failure();
}

#[test]
fn test_old_flag_syntax_fails() {
    // Old --hardware flag should not work (not a valid subcommand or flag)
    common::owned_sniff_command()
        .arg("--hardware")
        .assert()
        .failure();
}

// ============================================================================
// Remote Subcommand Tests
// ============================================================================

#[test]
fn test_repo_remote_help() {
    // Remote subcommand is documented via `sniff repo --help`
    common::owned_sniff_command()
        .args(["repo", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("remote"));
}

#[test]
fn test_help_mentions_remote_via_repo() {
    // Remote inspection is now under `sniff repo --help`
    common::owned_sniff_command()
        .args(["repo", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("sniff repo remote origin"))
        .stdout(predicate::str::contains("Inspect the 'origin' remote"));
}

// ============================================================================
// Install Subcommand Tests
// ============================================================================

#[test]
fn test_software_editors_shows_table_without_install() {
    common::owned_sniff_command()
        .args(["software", "editors"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Name").or(predicate::str::contains("could not be rendered")),
        );
}

#[test]
fn test_software_editors_install_invalid_name_fails() {
    common::owned_sniff_command()
        .args(["software", "editors", "install", "nonexistent-editor-xyz"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Unknown editor"))
        .stderr(predicate::str::contains("Valid names:"));
}

#[test]
fn test_software_utilities_install_invalid_name_fails() {
    common::owned_sniff_command()
        .args(["software", "utilities", "install", "nonexistent-util-xyz"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Unknown utility"))
        .stderr(predicate::str::contains("Valid names:"));
}

#[test]
fn test_software_install_invalid_name_fails() {
    common::owned_sniff_command()
        .args(["software", "install", "nonexistent-program-xyz"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Unknown program"));
}

#[test]
fn test_software_editors_install_help_works() {
    common::owned_sniff_command()
        .args(["software", "editors", "install", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Install a program"));
}

#[test]
fn test_help_mentions_software_install() {
    // Top-level help mentions software editors with install support
    common::owned_sniff_command()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("sniff software"));
}

#[test]
fn test_software_editors_json_still_works_with_install_subcommand() {
    // --json flag should still work for listing (no install action)
    common::owned_sniff_command()
        .args(["software", "editors", "--json"])
        .assert()
        .success();
}

// ============================================================================
// --plain flag tests
// ============================================================================

#[test]
fn test_plain_flag_strips_escape_codes() {
    let output = common::owned_sniff_command()
        .args(["os", "--plain"])
        .output()
        .expect("failed to run sniff os --plain");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    // ANSI escape codes start with \x1b[
    assert!(
        !stdout.contains("\x1b["),
        "Plain output should not contain ANSI escape codes"
    );
}

#[test]
fn test_plain_with_json_ignores_plain() {
    // --plain --json should produce normal JSON (plain is irrelevant for JSON)
    common::owned_sniff_command()
        .args(["os", "--plain", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"name\""));
}

// ============================================================================
// ============================================================================
// Repo subcommand tests (Phase 1 verification)
// ============================================================================

#[test]
fn test_repo_git_status_subcommand() {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "git-status"])
        .assert()
        .success();
}

#[test]
fn test_repo_help_shows_examples() {
    common::owned_sniff_command()
        .args(["repo", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("sniff repo git-status"))
        .stdout(predicate::str::contains("sniff repo hash"))
        .stdout(predicate::str::contains("sniff repo staged-files"));
}

// ============================================================================
// Blast-radius CLI integration tests (temp-repo based)
// ============================================================================

/// Create a temp git repo with an initial commit.
fn create_test_repo() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();

    let mut config = repo.config().unwrap();
    config.set_str("user.email", "test@test.com").unwrap();
    config.set_str("user.name", "Test").unwrap();
    // git2 reads the system configuration, where Git for Windows sets this to
    // true; the `sniff` child does not and would see its checkouts as changed.
    config.set_bool("core.autocrlf", false).unwrap();

    let sig = repo.signature().unwrap();
    let tree_id = repo.index().unwrap().write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "initial", &tree, &[])
        .unwrap();

    let path = dir.path().to_path_buf();
    (dir, path)
}

/// Commit a file to the test repo.
fn test_commit_file(repo_path: &Path, relative: &str, content: &str) {
    test_commit_file_with_message(repo_path, relative, content, "add file");
}

/// Commit a file to the test repo with a custom commit message.
fn test_commit_file_with_message(repo_path: &Path, relative: &str, content: &str, message: &str) {
    let full = repo_path.join(relative);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&full, content).unwrap();

    let repo = git2::Repository::open(repo_path).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(relative)).unwrap();
    index.write().unwrap();

    let sig = repo.signature().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &[&head])
        .unwrap();
}

/// Overwrite the loose object file for `sha` with garbage so any decode fails.
/// Git creates objects read-only, so make the file writable first.
fn corrupt_loose_object(repo_path: &Path, sha: &str) {
    let obj_path = repo_path
        .join(".git")
        .join("objects")
        .join(&sha[..2])
        .join(&sha[2..]);
    let mut perms = std::fs::metadata(&obj_path).unwrap().permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.set_mode(0o644);
    }
    #[cfg(not(unix))]
    #[allow(clippy::permissions_set_readonly_false, reason = "Windows only: clears the read-only bit Git sets on objects")]
    perms.set_readonly(false);
    std::fs::set_permissions(&obj_path, perms).unwrap();
    std::fs::write(&obj_path, b"garbage").unwrap();
}

/// Flip the trailing checksum byte of the index so a read detects the mismatch.
fn corrupt_index(repo_path: &Path) {
    let index_path = repo_path.join(".git").join("index");
    let mut bytes = std::fs::read(&index_path).unwrap();
    let len = bytes.len();
    assert!(len >= 20, "index must have a trailing checksum to corrupt");
    bytes[len - 1] = bytes[len - 1].wrapping_add(1);
    std::fs::write(&index_path, bytes).unwrap();
}

/// A corrupt index must surface as a CLI failure through `repo has-merge-conflict`,
/// not be reported as a clean "no conflicts" result.
#[test]
fn test_repo_has_merge_conflict_surfaces_corrupt_index() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    corrupt_index(&path);

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "has-merge-conflict",
        ])
        .assert()
        .failure();
}

/// A corrupt commit object must surface as a CLI failure through `repo hash`,
/// not be reported as "commit not found".
#[test]
fn test_repo_hash_surfaces_corrupt_commit_object() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let repo = git2::Repository::open(&path).unwrap();
    let sha = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    corrupt_loose_object(&path, &sha);

    common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "hash", &sha])
        .assert()
        .failure();
}

/// `repo hash` and `repo git-status` link a commit only when a local
/// remote-tracking ref contains it. The unpushed tip carries no remote-tracking
/// decoration and must not be linked, and neither command may fetch.
#[test]
fn test_repo_hash_and_git_status_link_only_remote_contained_commits() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "pushed.txt", "pushed");
    let repo = git2::Repository::open(&path).unwrap();
    let pushed_oid = repo.head().unwrap().peel_to_commit().unwrap().id();
    repo.remote("origin", "git@github.com:o/r.git").unwrap();
    repo.reference("refs/remotes/origin/main", pushed_oid, true, "test remote tip")
        .unwrap();
    test_commit_file(&path, "unpushed.txt", "unpushed");
    let unpushed = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    let pushed = pushed_oid.to_string();
    let pushed_url = format!("https://github.com/o/r/commit/{pushed}");

    let stdout = |args: &[&str]| {
        let output = common::owned_sniff_command()
            .args(["--base", path.to_str().unwrap()])
            .args(args)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8(output).unwrap()
    };

    // `-v`: piped, a commit link prints its URL only when verbose.
    assert!(stdout(&["-v", "repo", "hash", &pushed]).contains(&pushed_url));
    assert!(!stdout(&["-v", "repo", "hash", &unpushed]).contains("github.com/o/r/commit"));
    assert!(!stdout(&["repo", "hash", &pushed]).contains(&pushed_url));

    // Piped, a link cannot be clickable and prints its text alone, so
    // git-status shows both short hashes and no commit URL; which commits link
    // is proven by `repo hash` above.
    let status = stdout(&["repo", "git-status"]);
    assert!(status.contains(&format!("[{}]", &pushed[..7])), "{status}");
    assert!(status.contains(&format!("[{}]", &unpushed[..7])), "{status}");
    assert!(!status.contains("github.com/o/r/commit"), "{status}");
}

/// Commit `relative` on the distinct-area monorepo fixture and return the
/// new HEAD's full ID.
fn commit_and_head(path: &Path, relative: &str, content: &str, message: &str) -> String {
    test_commit_file_with_message(path, relative, content, message);
    git2::Repository::open(path)
        .unwrap()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string()
}

/// Distinct-area monorepo with `origin/main` at an `alpha/core` commit, one
/// unpushed `beta/core` commit at HEAD, a `side` branch off the initial
/// commit, and a linked worktree `wt` with a commit of its own.
struct StatusViews {
    _dir: tempfile::TempDir,
    _worktrees: tempfile::TempDir,
    path: PathBuf,
    initial: String,
    alpha: String,
    beta: String,
    side: String,
    worktree: String,
}

fn status_views_fixture() -> StatusViews {
    let (dir, path) = create_cli_monorepo_distinct_area_and_package();
    let repo = git2::Repository::open(&path).unwrap();
    let initial = repo.head().unwrap().peel_to_commit().unwrap().id().to_string();
    repo.remote("origin", "git@github.com:o/r.git").unwrap();
    let alpha = commit_and_head(&path, "alpha/core/src/lib.rs", "pub fn a() {}", "alpha work");
    repo.reference(
        "refs/remotes/origin/main",
        git2::Oid::from_str(&alpha).unwrap(),
        true,
        "test remote tip",
    )
    .unwrap();
    let beta = commit_and_head(&path, "beta/core/src/lib.rs", "pub fn b() {}", "beta work");

    let base = repo.find_commit(git2::Oid::from_str(&initial).unwrap()).unwrap();
    let sig = repo.signature().unwrap();
    let side = repo
        .commit(Some("refs/heads/side"), &sig, &sig, "side work", &base.tree().unwrap(), &[&base])
        .unwrap()
        .to_string();

    let worktrees = tempfile::tempdir().unwrap();
    let wt_path = worktrees.path().join("wt-dir");
    repo.worktree("wt", &wt_path, None).unwrap();
    let worktree = commit_and_head(&wt_path, "alpha/cli/src/lib.rs", "pub fn w() {}", "wt work");

    StatusViews {
        _dir: dir,
        _worktrees: worktrees,
        path,
        initial,
        alpha,
        beta,
        side,
        worktree,
    }
}

fn git_status_stdout(path: &Path, args: &[&str]) -> String {
    let output = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "git-status"])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git-status {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    biscuit_terminal::prelude::strip_escape_codes(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Assert the rendered history shows exactly `shown` of the fixture's
/// commits, each as its short hash with no URL (piped output cannot carry a
/// hyperlink, so a linked hash prints its text alone).
fn assert_shows(views: &StatusViews, args: &[&str], shown: &[&str]) {
    let text = git_status_stdout(&views.path, args);
    for sha in [&views.initial, &views.alpha, &views.beta, &views.side, &views.worktree] {
        let visible = text.contains(&format!("[{}]", &sha[..7]));
        assert_eq!(visible, shown.contains(&sha.as_str()), "{args:?} {sha}:\n{text}");
    }
    assert!(!text.contains("github.com/o/r/commit"), "{args:?}:\n{text}");
}

#[test]
fn test_repo_git_status_views_show_their_final_history() {
    let v = status_views_fixture();
    let all = [v.beta.as_str(), v.alpha.as_str(), v.initial.as_str()];
    assert_shows(&v, &[], &all);
    assert_shows(&v, &["--compact"], &all);
    assert_shows(&v, &["--branch"], &all);
    let current = git2::Repository::open(&v.path)
        .unwrap()
        .head()
        .unwrap()
        .shorthand()
        .unwrap()
        .to_string();
    assert_shows(&v, &["--branch", &current], &all);
    assert_shows(&v, &["-p", "alpha-core"], &[&v.alpha, &v.initial]);
    assert_shows(&v, &["-a", "beta"], &[&v.beta, &v.initial]);
}

#[test]
fn test_repo_git_status_later_selectors_replace_earlier_history() {
    let v = status_views_fixture();
    assert_shows(&v, &["--branch", "side"], &[&v.side, &v.initial]);
    assert_shows(&v, &["-p", "alpha-core", "--branch", "side"], &[&v.side, &v.initial]);
    // The worktree branched from HEAD, so its history includes `beta`.
    let worktree = [v.worktree.as_str(), v.beta.as_str(), v.alpha.as_str(), v.initial.as_str()];
    assert_shows(&v, &["--worktree", "wt"], &worktree);
    assert_shows(&v, &["-a", "beta", "--worktree", "wt-dir"], &worktree);

    common::owned_sniff_command()
        .args(["--base", v.path.to_str().unwrap(), "repo", "git-status"])
        .args(["--branch", "side", "--worktree", "wt"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
    common::owned_sniff_command()
        .args(["--base", v.path.to_str().unwrap(), "repo", "git-status"])
        .args(["--worktree", "nope"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Worktree not found: nope"));
}

/// The value printed after `label` in the text performance report, for every
/// row with that label. Tree glyphs, alignment, and paths are ignored.
fn perf_rows(stdout: &str, label: &str) -> Vec<String> {
    let report = stdout
        .split_once("Performance")
        .map(|(_, report)| report)
        .unwrap_or_else(|| panic!("no performance report:\n{stdout}"));
    report
        .lines()
        .filter_map(|line| {
            let mut tokens = line
                .split_whitespace()
                .map(|token| token.trim_start_matches(|c: char| !c.is_alphanumeric()));
            tokens.find(|token| *token == label)?;
            Some(tokens.next().unwrap_or_default().to_string())
        })
        .collect()
}

fn perf_counter(stdout: &str, label: &str) -> u64 {
    match perf_rows(stdout, label).as_slice() {
        [] => 0,
        [value] => value.parse().unwrap_or_else(|_| panic!("{label} = {value}")),
        rows => panic!("{label} reported {} times: {rows:?}", rows.len()),
    }
}

fn json_perf(path: &Path, args: &[&str]) -> (Value, String) {
    let output = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "--perf", "repo", "git-status", "--json"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let value: Value = serde_json::from_slice(&output.stdout).expect("stdout is one JSON value");
    (value, String::from_utf8_lossy(&output.stderr).into_owned())
}

fn json_visits(value: &Value) -> u64 {
    value["performance"]["counters"]["git.commit_visits"]
        .as_u64()
        .unwrap_or(0)
}

#[test]
fn test_repo_git_status_text_perf_measures_linking_with_one_discovery_and_ref_walk() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "pushed.txt", "pushed");
    let repo = git2::Repository::open(&path).unwrap();
    let pushed = repo.head().unwrap().peel_to_commit().unwrap().id();
    repo.remote("origin", "git@github.com:o/r.git").unwrap();
    repo.reference("refs/remotes/origin/main", pushed, true, "test remote tip")
        .unwrap();
    test_commit_file(&path, "unpushed.txt", "unpushed");
    let head = repo.head().unwrap().peel_to_commit().unwrap().id();

    for detached in [false, true] {
        if detached {
            repo.set_head_detached(head).unwrap();
        }
        let text = git_status_stdout(&path, &["--perf"]);
        assert_eq!(perf_rows(&text, "commit_links").len(), 1, "detached={detached}:\n{text}");
        assert_eq!(perf_counter(&text, "repository_discoveries"), 1, "{text}");
        assert_eq!(perf_counter(&text, "ref_walks"), 1, "{text}");
    }
}

#[test]
fn test_repo_git_status_scoped_linking_adds_exactly_the_remote_history() {
    let v = status_views_fixture();
    // An unpushed alpha commit keeps the walk going over the whole remote
    // history without finding it.
    commit_and_head(&v.path, "alpha/core/src/lib.rs", "pub fn c() {}", "unpushed alpha");
    let repo = git2::Repository::open(&v.path).unwrap();
    let mut walk = repo.revwalk().unwrap();
    walk.push(git2::Oid::from_str(&v.alpha).unwrap()).unwrap();
    let remote_history = walk.count() as u64;
    assert_eq!(remote_history, 2);

    let scope = ["-p", "alpha-core"];
    let linked = git_status_stdout(&v.path, &[&scope[..], &["--perf"]].concat());
    let plain = git_status_stdout(&v.path, &[&scope[..], &["--perf", "--plain"]].concat());
    let (json, stderr) = json_perf(&v.path, &scope);

    assert_eq!(perf_rows(&linked, "commit_links").len(), 1, "{linked}");
    assert!(perf_rows(&plain, "commit_links").is_empty(), "{plain}");
    let stages = json["performance"]["stages"].as_object().unwrap();
    assert!(!stages.contains_key("filesystem.git.commit_links"), "{stages:?}");
    assert!(stages.contains_key("filesystem.git.selection"), "{stages:?}");

    let unlinked = perf_counter(&plain, "commit_visits");
    assert_eq!(json_visits(&json), unlinked);
    assert_eq!(perf_counter(&linked, "commit_visits") - unlinked, remote_history);
    assert!(stderr.contains("commit_visits"), "JSON perf diagnostic on stderr: {stderr}");
}

#[test]
fn test_repo_git_status_zero_history_links_nothing_with_or_without_scope() {
    let v = status_views_fixture();
    for scope in [&[][..], &["-p", "alpha-core"][..]] {
        let args = [scope, &["--history", "0"]].concat();
        let text = git_status_stdout(&v.path, &[&args[..], &["--perf"]].concat());
        let (json, _) = json_perf(&v.path, &args);
        assert!(perf_rows(&text, "commit_links").is_empty(), "{scope:?}:\n{text}");
        assert_eq!(perf_counter(&text, "commit_visits"), json_visits(&json), "{scope:?}");
    }
}

#[test]
fn test_repo_git_status_json_is_one_unlinked_git_info_value() {
    let v = status_views_fixture();
    let output = common::owned_sniff_command()
        .args(["--base", v.path.to_str().unwrap(), "repo", "git-status", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let (with_perf, _) = json_perf(&v.path, &[]);
    for value in [serde_json::from_slice::<Value>(&output.stdout).unwrap(), with_perf] {
        assert!(value["repo_root"].is_string() && value["status"].is_object(), "{value}");
        let recent = value["recent"].as_array().unwrap();
        assert_eq!(recent[0]["sha"], v.beta);
        for commit in recent {
            let keys: Vec<&String> = commit.as_object().unwrap().keys().collect();
            assert!(
                keys.iter().all(|key| !key.contains("link") && !key.contains("url")),
                "{keys:?}"
            );
        }
    }
}

/// Corrupt the HEAD commit object of a freshly-built test repo and return its
/// path, so corruption surfaces through any history-reading command.
fn repo_with_corrupt_head() -> (tempfile::TempDir, PathBuf) {
    let (dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let repo = git2::Repository::open(&path).unwrap();
    let sha = repo
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string();
    corrupt_loose_object(&path, &sha);
    (dir, path)
}

/// A corrupt commit object must surface as a CLI failure through
/// `repo git-status`, not be reported as a clean, empty history.
#[test]
fn test_repo_git_status_surfaces_corrupt_history() {
    let (_dir, path) = repo_with_corrupt_head();

    common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "git-status"])
        .assert()
        .failure();
}

/// A corrupt commit object must surface as a CLI failure through
/// `repo recent-commits`, not produce a successful but empty list.
#[test]
fn test_repo_recent_commits_surfaces_corrupt_history() {
    let (_dir, path) = repo_with_corrupt_head();

    common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "recent-commits"])
        .assert()
        .failure();
}

/// A corrupt commit object must surface as a CLI failure through
/// `repo source-code-changes`, not produce a successful but empty report.
#[test]
fn test_repo_source_code_changes_surfaces_corrupt_history() {
    let (_dir, path) = repo_with_corrupt_head();

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "source-code-changes",
        ])
        .assert()
        .failure();
}

/// Pack the loose ref for the checked-out branch into `packed-refs` and delete
/// the loose file, mirroring `git pack-refs --all --prune`. Returns the branch.
fn pack_and_prune_head_branch(repo_path: &Path) -> String {
    let repo = git2::Repository::open(repo_path).unwrap();
    let branch = repo.head().unwrap().shorthand().unwrap().to_string();
    let git = repo_path.join(".git");
    let loose = git.join("refs").join("heads").join(&branch);
    let oid = std::fs::read_to_string(&loose).unwrap().trim().to_string();
    std::fs::write(
        git.join("packed-refs"),
        format!("# pack-refs with: peeled fully-peeled\n{oid} refs/heads/{branch}\n"),
    )
    .unwrap();
    std::fs::remove_file(&loose).unwrap();
    branch
}

/// A checked-out branch that lives only in `packed-refs` (after a pack + prune)
/// must still be reported by `repo git-status`, not collapse to a null branch.
#[test]
fn test_repo_git_status_reports_packed_checkout_branch() {
    let (_dir, path) = create_test_repo();
    let branch = pack_and_prune_head_branch(&path);

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "git-status",
            "--json",
        ])
        .assert()
        .success();

    let json: Value = serde_json::from_slice(&assert.get_output().stdout).unwrap();
    assert_eq!(
        json.get("current_branch").and_then(|v| v.as_str()),
        Some(branch.as_str()),
        "packed checked-out branch must appear in git-status JSON: {json}"
    );
}

/// A malformed `refs/remotes/origin/main` must surface as a CLI failure through
/// `repo git-status --branch origin/main`, not be reported as an empty history.
#[test]
fn test_repo_git_status_branch_surfaces_malformed_remote_ref() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let remote_ref = path
        .join(".git")
        .join("refs")
        .join("remotes")
        .join("origin")
        .join("main");
    std::fs::create_dir_all(remote_ref.parent().unwrap()).unwrap();
    std::fs::write(&remote_ref, b"not a valid ref target\n").unwrap();

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "git-status",
            "--branch",
            "origin/main",
        ])
        .assert()
        .failure();
}

/// An absent branch whose name is hex but too short for an object-ID prefix
/// (`add`, 3 chars) is genuine absence — `repo git-status --branch add`
/// succeeds with empty history rather than failing as a malformed-SHA lookup.
#[test]
fn test_repo_git_status_branch_absent_short_hex_succeeds() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "git-status",
            "--branch",
            "add",
        ])
        .assert()
        .success();
}

/// A validly-shaped hex branch name that matches no object resolves to empty
/// history, not a CLI failure.
#[test]
fn test_repo_git_status_branch_absent_valid_length_hex_succeeds() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "git-status",
            "--branch",
            "abcdef12",
        ])
        .assert()
        .success();
}

/// An absent non-hex branch name resolves to empty history, not a CLI failure.
#[test]
fn test_repo_git_status_branch_absent_ordinary_name_succeeds() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "git-status",
            "--branch",
            "nonexistent",
        ])
        .assert()
        .success();
}

/// Stage a file in the test repo (no commit).
fn test_stage_file(repo_path: &Path, relative: &str, content: &str) {
    let full = repo_path.join(relative);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&full, content).unwrap();

    let repo = git2::Repository::open(repo_path).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(relative)).unwrap();
    index.write().unwrap();
}

#[test]
fn test_repo_dirty_source_code_returns_source_files() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    // Create a dirty source file
    std::fs::write(path.join("src/main.rs"), "fn main() { dirty }").unwrap();

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-source-code",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("src/main.rs"));
}

#[test]
fn test_repo_staged_source_code_returns_staged_only() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/a.rs", "a");
    test_commit_file(&path, "src/b.rs", "b");

    // Stage a change to a.rs only
    test_stage_file(&path, "src/a.rs", "a modified");
    // Modify b.rs without staging
    std::fs::write(path.join("src/b.rs"), "b modified").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "staged-source-code",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(stdout.contains("a.rs"), "Should contain staged file a.rs");
    assert!(
        !stdout.contains("b.rs"),
        "Should not contain unstaged file b.rs"
    );
}

#[test]
fn test_repo_staged_files_uses_new_path() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    test_commit_file(&path, "docs/guide.md", "# Guide");

    // Stage changes to both
    test_stage_file(&path, "src/main.rs", "fn main() { updated }");
    test_stage_file(&path, "docs/guide.md", "# Updated Guide");

    // staged-files should now go through the new path (all files, not just source)
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "staged-files",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(stdout.contains("main.rs"), "Should contain source file");
    assert!(stdout.contains("guide.md"), "Should contain markdown file");
}

#[test]
fn test_repo_staged_files_json_uses_new_shape() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    test_stage_file(&path, "src/main.rs", "fn main() { updated }");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "staged-files",
            "--json",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("Should be valid JSON");
    assert_eq!(json["scope"], "staged", "scope should be lowercase");
    assert_eq!(json["kind"], "all_files", "kind should be snake_case");
    let paths = json["paths"].as_array().expect("paths should be an array");
    assert!(
        paths
            .iter()
            .any(|p| p.as_str().unwrap().contains("main.rs"))
    );
}

#[test]
fn test_repo_unstaged_files_json_uses_new_shape() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    // Modify without staging
    std::fs::write(path.join("src/main.rs"), "fn main() { updated }").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "unstaged-files",
            "--json",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("Should be valid JSON");
    assert_eq!(json["scope"], "unstaged", "scope should be lowercase");
    assert_eq!(json["kind"], "all_files", "kind should be snake_case");
    let paths = json["paths"].as_array().expect("paths should be an array");
    assert!(
        paths
            .iter()
            .any(|p| p.as_str().unwrap().contains("main.rs"))
    );
}

#[test]
fn test_repo_untracked_files_json_uses_new_shape() {
    let (_dir, path) = create_test_repo();
    // Create a new file without adding it to git
    std::fs::write(path.join("new_file.rs"), "// new").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "untracked-files",
            "--json",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("Should be valid JSON");
    assert_eq!(json["scope"], "untracked", "scope should be lowercase");
    assert_eq!(json["kind"], "all_files", "kind should be snake_case");
    let paths = json["paths"].as_array().expect("paths should be an array");
    assert!(
        paths
            .iter()
            .any(|p| p.as_str().unwrap().contains("new_file.rs"))
    );
}

#[test]
fn test_repo_dirty_files_returns_all_file_types() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    test_commit_file(&path, "config.json", "{}");

    // Dirty both files
    std::fs::write(path.join("src/main.rs"), "fn main() { dirty }").unwrap();
    std::fs::write(path.join("config.json"), "{\"key\": true}").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-files",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(stdout.contains("main.rs"));
    assert!(stdout.contains("config.json"));
}

#[test]
fn test_repo_file_list_no_results_exits_1() {
    let (_dir, path) = create_test_repo();
    // Commit a file, no dirty files
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-source-code",
        ])
        .assert()
        .code(1);
}

#[test]
fn test_repo_file_list_no_error_exits_0() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-source-code",
            "--no-error",
        ])
        .assert()
        .success();
}

#[test]
fn test_repo_file_list_on_error_to_stderr() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-source-code",
            "--on-error",
            "No dirty source code found",
            "--plain",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("No dirty source code found"));
}

#[test]
fn test_repo_file_list_on_error_plus_no_error_to_stdout() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-source-code",
            "--no-error",
            "--on-error",
            "clean!",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("clean!"));
}

#[test]
fn test_blast_radius_dirty_matches_documents() {
    let (_dir, path) = create_test_repo();
    // Commit source and doc
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    let doc = "---\ntitle: Guide\nblast_radius:\n  - src/main.rs\n---\n# Guide\n";
    test_commit_file(&path, "docs/guide.md", doc);

    // Dirty the source file
    std::fs::write(path.join("src/main.rs"), "fn main() { changed }").unwrap();

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "blast-radius",
            "dirty",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("docs/guide.md"));
}

#[test]
fn test_blast_radius_staged_matches_documents() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    let doc = "---\ntitle: Guide\nblast_radius:\n  - src/main.rs\n---\n# Guide\n";
    test_commit_file(&path, "docs/guide.md", doc);

    // Stage a modification
    test_stage_file(&path, "src/main.rs", "fn main() { staged }");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "blast-radius",
            "staged",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("docs/guide.md"));
}

#[test]
fn test_blast_radius_last_commit_matches_documents() {
    let (_dir, path) = create_test_repo();
    let doc = "---\ntitle: Guide\nblast_radius:\n  - src/main.rs\n---\n# Guide\n";
    test_commit_file(&path, "docs/guide.md", doc);
    // Commit the source file last (it will be in HEAD)
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "blast-radius",
            "last-commit",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("docs/guide.md"));
}

#[test]
fn test_blast_radius_no_matches_exits_1() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    // No dirty files -> no blast radius matches

    common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "blast-radius", "dirty"])
        .assert()
        .code(1);
}

#[test]
fn test_blast_radius_no_error_exits_0() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "blast-radius",
            "dirty",
            "--no-error",
        ])
        .assert()
        .success();
}

#[test]
fn test_blast_radius_on_error_to_stderr() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "blast-radius",
            "dirty",
            "--on-error",
            "No docs affected",
            "--plain",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("No docs affected"));
}

#[test]
fn test_blast_radius_json_output() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    let doc = "---\ntitle: Guide\nblast_radius:\n  - src/main.rs\n---\n# Guide\n";
    test_commit_file(&path, "docs/guide.md", doc);
    std::fs::write(path.join("src/main.rs"), "fn main() { changed }").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "blast-radius",
            "dirty",
            "--json",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("Should be valid JSON");
    assert_eq!(json["scope"], "dirty", "scope should be lowercase");
    let docs = json["documents"]
        .as_array()
        .expect("documents should be an array");
    assert_eq!(docs.len(), 1);
    assert_eq!(
        docs[0].as_str().unwrap(),
        "docs/guide.md",
        "documents should be path strings"
    );
}

#[test]
fn test_blast_radius_list_format() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    let doc = "---\ntitle: Guide\nblast_radius:\n  - src/main.rs\n---\n# Guide\n";
    test_commit_file(&path, "docs/guide.md", doc);
    std::fs::write(path.join("src/main.rs"), "fn main() { changed }").unwrap();

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "blast-radius",
            "dirty",
            "--list",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("docs/guide.md"));
}

#[test]
fn test_docs_stdout_stderr_split() {
    let (_dir, path) = create_test_repo();
    test_commit_file(
        &path,
        "docs/readme.md",
        "---\ntitle: Readme\n---\n# Readme\n",
    );

    let assert = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "docs", "--plain"])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);

    // Header should be on stderr
    assert!(stderr.contains("Docs"), "Header should be on stderr");
    // Document list should be on stdout
    assert!(stdout.contains("readme.md"), "Doc list should be on stdout");
    // Footer should be on stderr
    assert!(stderr.contains("--verbose"), "Footer should be on stderr");
}

#[test]
fn test_docs_blast_radius_filter() {
    let (_dir, path) = create_test_repo();
    // Doc WITH blast_radius
    let doc_with = "---\ntitle: API Guide\nblast_radius:\n  - src/main.rs\n---\n# API Guide\n";
    test_commit_file(&path, "docs/api.md", doc_with);
    // Doc WITHOUT blast_radius
    let doc_without = "---\ntitle: Readme\n---\n# Readme\n";
    test_commit_file(&path, "docs/readme.md", doc_without);

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "docs",
            "--blast-radius",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.contains("api.md"),
        "Should include doc with blast_radius"
    );
    assert!(
        !stdout.contains("readme.md"),
        "Should exclude doc without blast_radius"
    );
}

#[test]
fn test_repo_dirty_source_code_with_list_flag() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    std::fs::write(path.join("src/main.rs"), "fn main() { dirty }").unwrap();

    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-source-code",
            "--list",
            "--plain",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("main.rs"));
}

#[test]
fn test_repo_unstaged_source_code_returns_modified_only() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/a.rs", "a");
    test_commit_file(&path, "src/b.rs", "b");

    // Stage a.rs
    test_stage_file(&path, "src/a.rs", "a staged");
    // Modify b.rs without staging
    std::fs::write(path.join("src/b.rs"), "b modified").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "unstaged-source-code",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(stdout.contains("b.rs"), "Should contain unstaged file b.rs");
    assert!(
        !stdout.contains("a.rs"),
        "Should not contain staged file a.rs"
    );
}

// ============================================================================
// Recent Commits CLI Integration Tests
// ============================================================================

const COMMIT_FAMILY_SUBCOMMANDS: [&str; 3] = [
    "recent-commits",
    "source-code-changes",
    "documentation-changes",
];

/// Run `sniff --base <path> repo <args>` and return its output.
fn run_repo(path: &Path, args: &[&str]) -> std::process::Output {
    common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo"])
        .args(args)
        .output()
        .expect("run sniff repo")
}

/// Run a commit-family command in JSON mode, requiring success and a bare
/// JSON array on stdout.
fn run_commit_json(path: &Path, args: &[&str]) -> Vec<Value> {
    let output = run_repo(path, args);
    assert!(
        output.status.success(),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("{args:?} stdout is not JSON ({error}): {stdout}"));
    value
        .as_array()
        .unwrap_or_else(|| panic!("{args:?} stdout is not a bare array: {value}"))
        .clone()
}

fn headings(commits: &[Value]) -> Vec<&str> {
    commits
        .iter()
        .map(|commit| commit["heading"].as_str().expect("heading is a string"))
        .collect()
}

fn file_paths(commit: &Value) -> Vec<&str> {
    commit["files"]
        .as_array()
        .expect("files is an array")
        .iter()
        .map(|file| file["path"].as_str().expect("path is a string"))
        .collect()
}

/// Commit several files at once with `message`.
fn commit_files_with_message(repo_path: &Path, files: &[(&str, &str)], message: &str) {
    let repo = git2::Repository::open(repo_path).unwrap();
    let mut index = repo.index().unwrap();
    for (relative, content) in files {
        let full = repo_path.join(relative);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, content).unwrap();
        index.add_path(Path::new(relative)).unwrap();
    }
    index.write().unwrap();
    let sig = repo.signature().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &[&head])
        .unwrap();
}

/// Commit `files` on `HEAD` as Ada at a fixed `seconds` timestamp and return
/// the new commit id. An empty `files` list makes an empty commit.
fn commit_files_at(
    repo_path: &Path,
    files: &[(&str, &str)],
    message: &str,
    seconds: i64,
) -> git2::Oid {
    let repo = git2::Repository::open(repo_path).unwrap();
    let mut index = repo.index().unwrap();
    for (relative, content) in files {
        let full = repo_path.join(relative);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, content).unwrap();
        index.add_path(Path::new(relative)).unwrap();
    }
    index.write().unwrap();
    let sig = git2::Signature::new("Ada Lovelace", "ada@example.com", &git2::Time::new(seconds, 0))
        .unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parents: Vec<git2::Commit<'_>> = repo
        .head()
        .ok()
        .and_then(|head| head.peel_to_commit().ok())
        .into_iter()
        .collect();
    let parent_refs: Vec<&git2::Commit<'_>> = parents.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &parent_refs)
        .unwrap()
}

/// Run bare `sniff repo --json` and return the aggregate object.
fn run_aggregate_json(path: &Path) -> Value {
    let output = run_repo(path, &["--json"]);
    assert!(
        output.status.success(),
        "repo --json failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("repo --json stdout must be JSON")
}

/// The aggregate's three commit families are the focused commands' default
/// bare arrays, byte-for-byte in value: last 10 regardless of age, with
/// author, file types, attribution, and local links, and with the sibling
/// projections pruned identically.
#[test]
fn test_repo_aggregate_commit_families_match_the_focused_commands() {
    // 2020-01-01T00:00:00Z: far older than the removed 3-day aggregate window.
    const OLD: i64 = 1_577_836_800;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().to_path_buf();
    let repo = git2::Repository::init(&path).unwrap();
    repo.remote("origin", "https://github.com/acme/widgets.git")
        .unwrap();

    commit_files_at(
        &path,
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"pkg-a/lib\", \"pkg-b/lib\"]\n"),
            (
                "pkg-a/lib/Cargo.toml",
                "[package]\nname = \"pkg-a\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            ),
            ("pkg-a/lib/src/lib.rs", "pub fn a() {}\n"),
            (
                "pkg-b/lib/Cargo.toml",
                "[package]\nname = \"pkg-b\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
            ),
            ("pkg-b/lib/src/lib.rs", "pub fn b() {}\n"),
        ],
        "chore: scaffold workspace",
        OLD,
    );
    let mut pushed = None;
    for i in 1..=9 {
        let seconds = OLD + i * 3_600;
        let (files, message): (Vec<(String, String)>, String) = match i % 3 {
            0 => (
                vec![(format!("docs/guide{i}.md"), format!("# Guide {i}\n"))],
                format!("docs: guide {i}"),
            ),
            1 => (
                vec![("pkg-a/lib/src/lib.rs".to_string(), format!("pub fn a() {{ /* {i} */ }}\n"))],
                format!("feat(pkg-a): source change {i}"),
            ),
            _ => (
                vec![
                    ("pkg-b/lib/src/lib.rs".to_string(), format!("pub fn b() {{ /* {i} */ }}\n")),
                    ("pkg-b/lib/README.md".to_string(), format!("# pkg-b {i}\n")),
                ],
                format!("fix(pkg-b): mixed change {i}"),
            ),
        };
        let borrowed: Vec<(&str, &str)> = files
            .iter()
            .map(|(file, content)| (file.as_str(), content.as_str()))
            .collect();
        let id = commit_files_at(&path, &borrowed, &message, seconds);
        if i == 5 {
            pushed = Some(id);
        }
    }
    commit_files_at(&path, &[], "chore: empty marker", OLD + 10 * 3_600);
    let pushed = pushed.unwrap();
    repo.reference("refs/remotes/origin/main", pushed, true, "fixture remote tip")
        .unwrap();

    let aggregate = run_aggregate_json(&path);
    for (key, command) in [
        ("recent_commits", "recent-commits"),
        ("source_code_changes", "source-code-changes"),
        ("documentation_changes", "documentation-changes"),
    ] {
        let focused = run_commit_json(&path, &[command, "--json"]);
        assert_eq!(
            aggregate[key],
            Value::Array(focused),
            "aggregate `{key}` must equal `repo {command} --json`"
        );
    }

    let recent = aggregate["recent_commits"].as_array().unwrap();
    assert_eq!(recent.len(), 10, "last 10 of 11 commits, however old");
    assert_eq!(recent[0]["heading"], "empty marker");
    assert_eq!(recent[0]["files"], serde_json::json!([]));
    assert!(
        recent
            .iter()
            .all(|commit| commit["datetime"].as_str().unwrap().starts_with("2020-01-01")),
        "old quiet history must still be reported: {recent:?}"
    );
    assert_eq!(
        recent[0]["author"],
        serde_json::json!({"name": "Ada Lovelace", "email": "ada@example.com"})
    );
    let pushed_hash = pushed.to_string();
    let pushed_commit = recent
        .iter()
        .find(|commit| commit["hash"] == pushed_hash.as_str())
        .expect("the pushed commit is inside the last 10");
    assert_eq!(pushed_commit["remote"], Value::Bool(true));
    assert_eq!(
        pushed_commit["commit_url"],
        format!("https://github.com/acme/widgets/commit/{pushed_hash}")
    );
    assert_eq!(pushed_commit["packages"], serde_json::json!(["pkg-b"]));
    assert_eq!(pushed_commit["file_types"]["documentation"], true);
    assert_eq!(recent[1]["remote"], Value::Bool(false));
    assert!(recent[1].get("commit_url").is_none());

    // Sibling projections prune files, drop emptied commits, and keep
    // whole-commit facts.
    let source = aggregate["source_code_changes"].as_array().unwrap();
    let documentation = aggregate["documentation_changes"].as_array().unwrap();
    assert!(source.iter().flat_map(file_paths).all(|file| file.ends_with(".rs")));
    assert!(documentation.iter().flat_map(file_paths).all(|file| file.ends_with(".md")));
    // Of the last 10: three source-only, three docs-only, and three mixed
    // commits; the empty commit touches neither category.
    assert_eq!(source.len(), 6, "{aggregate}");
    assert_eq!(documentation.len(), 6, "{aggregate}");
    let pruned_mixed = source
        .iter()
        .find(|commit| commit["hash"] == pushed_hash.as_str())
        .expect("mixed commit keeps its source file");
    assert_eq!(file_paths(pruned_mixed), ["pkg-b/lib/src/lib.rs"]);
    assert_eq!(pruned_mixed["file_types"], pushed_commit["file_types"]);
}

/// A family with no matching commits embeds `[]`, exactly as its focused
/// command emits.
#[test]
fn test_repo_aggregate_embeds_empty_commit_families_as_empty_arrays() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let aggregate = run_aggregate_json(&path);
    assert_eq!(aggregate["documentation_changes"], serde_json::json!([]));
    assert_eq!(
        aggregate["documentation_changes"],
        Value::Array(run_commit_json(&path, &["documentation-changes", "--json"]))
    );
    assert!(!aggregate["recent_commits"].as_array().unwrap().is_empty());
}

#[test]
fn test_recent_commits_defaults_to_the_last_ten_as_a_bare_json_array() {
    let (_dir, path) = create_test_repo();
    for i in 0..12 {
        test_commit_file(&path, &format!("src/file{i}.rs"), "fn main() {}");
    }

    let commits = run_commit_json(&path, &["recent-commits", "--json"]);
    assert_eq!(commits.len(), 10, "no period must select the last 10 commits");
    assert_eq!(
        file_paths(&commits[0]),
        ["src/file11.rs"],
        "newest commit comes first"
    );

    let mut keys: Vec<&str> = commits[0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "author",
            "bullet_points",
            "datetime",
            "description",
            "file_types",
            "files",
            "hash",
            "heading",
            "operation",
            "remote",
            "scope",
        ]
    );
    assert_eq!(commits[0]["heading"], "add file");
    assert_eq!(
        commits[0]["author"],
        serde_json::json!({"name": "Test", "email": "test@test.com"})
    );
    assert_eq!(commits[0]["remote"], Value::Bool(false));
    assert_eq!(
        commits[0]["files"][0],
        serde_json::json!({"kind": "added", "path": "src/file11.rs", "added": 1, "removed": 0})
    );

    assert_eq!(run_commit_json(&path, &["recent-commits", "2", "--json"]).len(), 2);
}

#[test]
fn test_commit_family_json_ignores_display_flags() {
    let (_dir, path) = create_test_repo();
    test_commit_file_with_message(
        &path,
        "src/main.rs",
        "fn main() {}",
        "feat(cli): add main\n\nMore detail.\n\n- first point",
    );
    test_commit_file(&path, "README.md", "# readme");

    for subcommand in COMMIT_FAMILY_SUBCOMMANDS {
        let baseline = run_repo(&path, &[subcommand, "--json"]);
        for display in [&["-v", "--show-author"][..], &["-c"][..]] {
            let mut args = vec![subcommand, "--json"];
            args.extend_from_slice(display);
            let output = run_repo(&path, &args);
            assert!(output.status.success(), "{args:?}");
            assert_eq!(
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&baseline.stdout),
                "{args:?} must not change JSON"
            );
        }
    }
}

#[test]
fn test_commit_family_empty_results_succeed_with_empty_output() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    for subcommand in COMMIT_FAMILY_SUBCOMMANDS {
        let json = run_repo(&path, &[subcommand, "2099-01-01", "--json"]);
        assert!(json.status.success(), "{subcommand} --json must exit 0");
        assert_eq!(String::from_utf8_lossy(&json.stdout).trim(), "[]", "{subcommand}");
        assert!(json.stderr.is_empty(), "{subcommand} --json stderr: {:?}", json.stderr);

        for format in [&[][..], &["--plain"][..]] {
            let mut args = vec![subcommand, "2099-01-01"];
            args.extend_from_slice(format);
            let text = run_repo(&path, &args);
            assert!(text.status.success(), "{args:?} must exit 0");
            assert!(text.stdout.is_empty(), "{args:?} stdout: {:?}", text.stdout);
            assert!(
                String::from_utf8_lossy(&text.stderr).contains("No commits matched."),
                "{args:?} stderr: {}",
                String::from_utf8_lossy(&text.stderr)
            );
        }
    }

    // A filter that matches nothing is the same successful empty result.
    assert!(run_commit_json(&path, &["recent-commits", "--author", "nobody", "--json"]).is_empty());
    // Only documentation files were never committed.
    assert!(run_commit_json(&path, &["documentation-changes", "--json"]).is_empty());
}

#[test]
fn test_commit_family_invalid_inputs_are_typed_failures() {
    let (_mono_dir, mono) = create_cli_monorepo();
    let (_plain_dir, plain) = create_test_repo();
    test_commit_file(&plain, "src/main.rs", "fn main() {}");

    for (path, args, stderr_fragment) in [
        (&plain, vec!["invalid-period"], "invalid-period"),
        (&plain, vec!["0"], "0"),
        (&plain, vec!["--branch", "no-such-branch"], "no-such-branch"),
        (&plain, vec!["abcdef1234567"], "abcdef1234567"),
        (&plain, vec!["--package", "pkg-a"], "onorepo"),
        (&mono, vec!["--package", "nonexistent"], "pkg-a"),
        (&mono, vec!["--package-area", "nonexistent"], "pkg-b"),
    ] {
        for subcommand in COMMIT_FAMILY_SUBCOMMANDS {
            let mut full = vec![subcommand];
            full.extend_from_slice(&args);
            full.push("--json");
            let output = run_repo(path, &full);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success(), "{full:?} must fail");
            assert!(output.stdout.is_empty(), "{full:?} stdout: {:?}", output.stdout);
            assert!(stderr.contains(stderr_fragment), "{full:?} stderr: {stderr}");
        }
    }

    // The default selection is a count, so the guidance must name that form.
    for period in ["notaperiod", "0"] {
        let output = run_repo(&plain, &["recent-commits", period]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "{period} must fail");
        assert!(output.stdout.is_empty(), "{period} stdout: {:?}", output.stdout);
        assert!(stderr.contains("positive count (e.g., 10)"), "{period} stderr: {stderr}");
    }
}

/// A duration scope too large for `chrono::Duration` used to abort the binary
/// inside a panicking constructor; it must read as ordinary invalid input.
#[test]
fn test_commit_family_rejects_oversized_duration_scopes() {
    let (_dir, path) = create_test_repo();

    for period in [
        "9223372036854775807h",
        "9223372036854775807d",
        "9223372036854775807w",
        "9223372036854775807mo",
        "9223372036854775807y",
    ] {
        for subcommand in COMMIT_FAMILY_SUBCOMMANDS {
            let args = [subcommand, period, "--json"];
            let output = run_repo(&path, &args);
            let stderr = String::from_utf8_lossy(&output.stderr);

            assert!(!output.status.success(), "{args:?} must fail");
            assert_ne!(output.status.code(), Some(101), "{args:?} panicked: {stderr}");
            assert!(!stderr.contains("panicked"), "{args:?} stderr: {stderr}");
            assert!(output.stdout.is_empty(), "{args:?} stdout: {:?}", output.stdout);
            assert!(
                stderr.contains("invalid period specifier") && stderr.contains(period),
                "{args:?} stderr: {stderr}"
            );
        }
    }
}

#[test]
fn test_recent_commits_plain_output_is_the_library_plain_report() {
    let (_dir, path) = create_test_repo();
    test_commit_file_with_message(
        &path,
        "src/main.rs",
        "fn main() {}",
        "feat(cli): add main\n\nMore detail.\n\n- first point",
    );

    let normal = String::from_utf8(run_repo(&path, &["recent-commits", "--plain"]).stdout).unwrap();
    let lines: Vec<&str> = normal.lines().collect();
    assert!(lines[0].starts_with("- ["), "{normal}");
    assert!(lines[0].contains("] feat(cli) at "), "{normal}");
    assert!(lines[0].ends_with(": add main"), "{normal}");
    assert_eq!(lines[1..4], ["  Files Impacted:", "  - added: src/main.rs", ""], "{normal}");
    assert!(lines[4].ends_with(": initial"), "{normal}");
    assert_eq!(lines[5], "  Files Impacted: none", "empty initial commit: {normal}");
    for marker in ["**", "\x1b", "](", "file://", "<bold>", "\\["] {
        assert!(!normal.contains(marker), "{marker:?} in plain output: {normal}");
    }

    let verbose =
        String::from_utf8(run_repo(&path, &["recent-commits", "--plain", "-v"]).stdout).unwrap();
    assert!(
        verbose.contains(
            ": add main\n  More detail.\n\n  Details:\n\n  - first point\n\n  Files Impacted:\n  - added: src/main.rs\n"
        ),
        "{verbose}"
    );

    let compact =
        String::from_utf8(run_repo(&path, &["recent-commits", "--plain", "-c", "--show-author"]).stdout)
            .unwrap();
    let compact_lines: Vec<&str> = compact.lines().collect();
    assert_eq!(compact_lines.len(), 2, "{compact}");
    assert!(compact_lines[0].contains("] feat(cli) by Test at "), "{compact}");
    assert!(compact_lines[1].contains("] by Test at "), "{compact}");
}

#[test]
fn test_recent_commits_terminal_output_renders_library_prose() {
    let (_dir, path) = create_test_repo();
    test_commit_file_with_message(
        &path,
        "src/main.rs",
        "fn main() {}",
        "fix(cli): handle <red>tags</red> and _em_ literally",
    );

    let output = run_repo(&path, &["recent-commits"]);
    assert!(output.status.success());
    let stdout =
        biscuit_terminal::prelude::strip_escape_codes(String::from_utf8_lossy(&output.stdout).into_owned());

    assert!(
        stdout.contains("fix(cli) at "),
        "operation and scope render as text: {stdout}"
    );
    assert!(
        stdout.contains("handle <red>tags</red> and _em_ literally"),
        "commit text must not be read as markup: {stdout}"
    );
    assert!(stdout.contains("Files Impacted:"), "{stdout}");
    // Piped, a link prints its text alone.
    assert!(stdout.contains("src/main.rs") && !stdout.contains("](file://"), "file link: {stdout}");
    for leaked in ["<bold>", "<italic>", "<blue>", "\\[", "**"] {
        assert!(!stdout.contains(leaked), "{leaked:?} leaked: {stdout}");
    }
}

#[test]
fn test_source_and_documentation_changes_project_their_files() {
    let (_dir, path) = create_test_repo();
    test_commit_file_with_message(&path, "src/main.rs", "fn main() {}", "feat: add main");
    test_commit_file_with_message(&path, "README.md", "# readme", "docs: add readme");
    commit_files_with_message(
        &path,
        &[("src/lib.rs", "pub fn lib() {}"), ("docs/guide.md", "# Guide")],
        "feat: add lib and guide",
    );

    let all = run_commit_json(&path, &["recent-commits", "--json"]);
    assert_eq!(file_paths(&all[0]), ["docs/guide.md", "src/lib.rs"]);

    let source = run_commit_json(&path, &["source-code-changes", "--json"]);
    assert_eq!(headings(&source), ["add lib and guide", "add main"]);
    assert_eq!(file_paths(&source[0]), ["src/lib.rs"]);
    assert_eq!(
        source[0]["file_types"]["documentation"],
        Value::Bool(true),
        "file_types still describe the whole commit"
    );

    let documentation = run_commit_json(&path, &["documentation-changes", "--json"]);
    assert_eq!(headings(&documentation), ["add lib and guide", "add readme"]);
    assert_eq!(file_paths(&documentation[0]), ["docs/guide.md"]);

    let source_plain =
        String::from_utf8(run_repo(&path, &["source-code-changes", "--plain"]).stdout).unwrap();
    assert!(source_plain.starts_with("Source Code Changes\n\n- ["), "{source_plain}");
    assert!(source_plain.contains("  - added: src/lib.rs\n"), "{source_plain}");
    assert!(!source_plain.contains("guide.md"), "{source_plain}");
    assert!(!source_plain.contains("README.md"), "{source_plain}");

    let documentation_plain =
        String::from_utf8(run_repo(&path, &["documentation-changes", "--plain"]).stdout).unwrap();
    assert!(
        documentation_plain.starts_with("Documentation Changes\n\n- ["),
        "{documentation_plain}"
    );
    assert!(!documentation_plain.contains(".rs"), "{documentation_plain}");
}

#[test]
fn test_recent_commits_filters_run_through_the_library() {
    let (_dir, path) = create_test_repo();
    test_commit_file_with_message(&path, "src/a.rs", "a", "feat(cli): add a");
    test_commit_file_with_message(&path, "src/b.rs", "b", "refactor(lib): simplify b");
    test_commit_file_with_message(&path, "src/c.rs", "c", "fix(cli): repair c");
    test_commit_file_with_message(&path, "docs/d.md", "d", "Planning(sniff): record d");
    test_commit_file_with_message(&path, "e.png", "e", "chore: add image");

    let operations = run_commit_json(
        &path,
        &["recent-commits", "--operation", "feat", "--operation", "planning", "--json"],
    );
    assert_eq!(headings(&operations), ["record d", "add a"]);

    let scoped = run_commit_json(&path, &["recent-commits", "--scope", "CLI", "--json"]);
    assert_eq!(headings(&scoped), ["repair c", "add a"]);

    let combined = run_commit_json(
        &path,
        &["recent-commits", "--scope", "cli", "--operation", "fix", "--json"],
    );
    assert_eq!(headings(&combined), ["repair c"]);

    let by_author = run_commit_json(&path, &["recent-commits", "--author", "TEST.COM", "--json"]);
    assert_eq!(by_author.len(), 6);

    let images = run_commit_json(&path, &["recent-commits", "--images", "--json"]);
    assert_eq!(headings(&images), ["add image"]);
    let documentation = run_commit_json(&path, &["recent-commits", "--documentation", "--json"]);
    assert_eq!(headings(&documentation), ["record d"]);

    // Count selection is satisfied by matching commits found during the walk.
    let last_source = run_commit_json(&path, &["recent-commits", "2", "--source-code", "--json"]);
    assert_eq!(headings(&last_source), ["repair c", "simplify b"]);
}

#[test]
fn test_recent_commits_operation_filter_accepts_breaking_change_commits() {
    let (_dir, path) = create_test_repo();
    test_commit_file_with_message(&path, "src/a.rs", "a", "feat!: breaking without scope");
    test_commit_file_with_message(&path, "src/b.rs", "b", "feat(api)!: breaking with scope");
    test_commit_file_with_message(&path, "src/c.rs", "c", "fix: unrelated");

    let breaking = run_commit_json(&path, &["recent-commits", "--operation", "feat", "--json"]);
    assert_eq!(
        headings(&breaking),
        ["breaking with scope", "breaking without scope"]
    );
    assert_eq!(breaking[0]["operation"], Value::from("feat"));
    assert_eq!(breaking[0]["scope"], Value::from("api"));
    assert_eq!(breaking[1]["operation"], Value::from("feat"));
    assert_eq!(breaking[1]["scope"], Value::Null);

    let scoped = run_commit_json(&path, &["recent-commits", "--scope", "api", "--json"]);
    assert_eq!(headings(&scoped), ["breaking with scope"]);
}

#[test]
fn test_recent_commits_branch_is_a_history_base() {
    let (_dir, path) = create_test_repo();
    test_commit_file_with_message(&path, "src/a.rs", "a", "feat: before branch");
    {
        let repo = git2::Repository::open(&path).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        repo.branch("feature", &head, false).unwrap();
    }
    test_commit_file_with_message(&path, "src/b.rs", "b", "feat: after branch");

    let head = run_commit_json(&path, &["recent-commits", "--json"]);
    assert_eq!(headings(&head)[..2], ["after branch", "before branch"]);

    let feature = run_commit_json(&path, &["recent-commits", "--branch", "feature", "--json"]);
    assert_eq!(headings(&feature), ["before branch", "initial"]);
}

#[test]
fn test_recent_commits_hash_period_walks_back_to_the_hash() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    test_commit_file_with_message(&path, "src/lib.rs", "pub fn lib() {}", "feat: add lib");

    let parent_hash = {
        let repo = git2::Repository::open(&path).unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        head.parent(0).unwrap().id().to_string()
    };

    let commits = run_commit_json(&path, &["recent-commits", &parent_hash[..10], "--json"]);
    assert_eq!(headings(&commits), ["add lib", "add file"]);
    assert_eq!(commits[1]["hash"], Value::String(parent_hash));
}

#[test]
fn test_recent_commits_package_filters_and_attribution_in_a_monorepo() {
    let (_dir, path) = create_cli_monorepo();
    test_commit_file_with_message(&path, "pkg-a/lib/src/lib.rs", "pub fn a2() {}", "feat: a2");
    test_commit_file_with_message(&path, "pkg-b/lib/src/lib.rs", "pub fn b2() {}", "feat: b2");

    let package = run_commit_json(&path, &["recent-commits", "--package", "pkg-a", "--json"]);
    assert_eq!(headings(&package), ["a2", "initial monorepo"]);
    assert_eq!(package[0]["packages"], serde_json::json!(["pkg-a"]));
    assert_eq!(package[0]["package_areas"], serde_json::json!(["pkg-a"]));
    assert_eq!(file_paths(&package[0]), ["pkg-a/lib/src/lib.rs"]);

    let area = run_commit_json(&path, &["recent-commits", "--package-area", "pkg-b", "--json"]);
    assert_eq!(headings(&area), ["b2", "initial monorepo"]);
}

/// A workspace with `worktree/lib` (`worktree`), `worktree/cli`
/// (`git-wt-cli`), and `other/lib` (`other`), and commits touching shared
/// area files, look-alike paths, and a misleading scope. Returns the commit
/// ids oldest first, labeled `C0`..=`C9` in the assertions.
fn create_area_membership_repo() -> (tempfile::TempDir, PathBuf, Vec<String>) {
    const BASE: i64 = 1_763_158_400;
    const PACKAGE: &str = "[package]\nversion = \"0.1.0\"\nedition = \"2024\"\nname = ";
    let dir = tempfile::tempdir().unwrap();
    git2::Repository::init(dir.path()).unwrap();
    let path = dir.path().to_path_buf();
    let worktree_manifest = format!("{PACKAGE}\"worktree\"\n");
    let cli_manifest = format!("{PACKAGE}\"git-wt-cli\"\n");
    let other_manifest = format!("{PACKAGE}\"other\"\n");
    let history: [(&[(&str, &str)], &str); 10] = [
        (
            &[
                ("Cargo.toml", "[workspace]\nmembers = [\"worktree/lib\", \"worktree/cli\", \"other/lib\"]\n"),
                ("worktree/lib/Cargo.toml", &worktree_manifest),
                ("worktree/lib/src/lib.rs", "pub fn worktree() {}\n"),
                ("worktree/cli/Cargo.toml", &cli_manifest),
                ("worktree/cli/src/main.rs", "fn main() {}\n"),
                ("other/lib/Cargo.toml", &other_manifest),
                ("other/lib/src/lib.rs", "pub fn other() {}\n"),
                ("worktree/README.md", "# worktree\n"),
            ],
            "chore: initial workspace",
        ),
        (&[("worktree/lib/src/lib.rs", "pub fn worktree() { /* 1 */ }\n")], "feat(worktree): lib change"),
        (&[("other/lib/src/lib.rs", "pub fn other() { /* 2 */ }\n")], "chore: other change"),
        (
            &[
                ("worktree/fixes/2026-09-25-worktree-file/plan.md", "# plan\n"),
                ("worktree/fixes/2026-09-25-worktree-file/spec.md", "# spec\n"),
            ],
            "planning(worktree): record execution plan for 2026-09-25-worktree-file",
        ),
        (&[(".claude/skills/worktree/SKILL.md", "# skill\n")], "planning(worktree): skill note"),
        (&[("worktree-other/README.md", "# sibling\n")], "docs: sibling readme"),
        (&[("worktree/README.md", "# worktree v2\n")], "docs: refresh readme"),
        (&[("worktree/fixes/2026-09-25-worktree-file/review-1.md", "# review\n")], "review: first review"),
        (&[("worktree/cli/src/main.rs", "fn main() { /* 8 */ }\n")], "fix(cli): cli change"),
        (
            &[
                ("worktree/features/x/spec.md", "# x\n"),
                ("other/lib/src/lib.rs", "pub fn other() { /* 9 */ }\n"),
            ],
            "chore: mixed",
        ),
    ];
    let ids = history
        .iter()
        .zip(0..)
        .map(|((files, message), minute)| {
            commit_files_at(&path, files, message, BASE + 60 * minute).to_string()
        })
        .collect();
    (dir, path, ids)
}

/// The 2026-09-25-recent-commits regression through the shipped binary: a
/// planning-only commit under `worktree/fixes/` belongs to the `worktree`
/// area but to no package.
#[test]
fn test_recent_commits_package_area_selects_shared_area_files_by_location() {
    let (_dir, path, ids) = create_area_membership_repo();
    let hashes = |commits: &[Value]| -> Vec<String> {
        commits
            .iter()
            .map(|commit| commit["hash"].as_str().unwrap().to_string())
            .collect()
    };
    let pick = |indices: &[usize]| -> Vec<String> { indices.iter().map(|i| ids[*i].clone()).collect() };

    let area = run_commit_json(&path, &["recent-commits", "5", "--package-area", "worktree", "--json"]);
    assert_eq!(hashes(&area), pick(&[9, 8, 7, 6, 3]), "count 5 fills with area matches");
    let all_area = run_commit_json(&path, &["recent-commits", "50", "--package-area", "worktree", "--json"]);
    assert_eq!(hashes(&all_area), pick(&[9, 8, 7, 6, 3, 1, 0]), "C4 and C5 are outside the area");

    let package = run_commit_json(&path, &["recent-commits", "50", "--package", "worktree", "--json"]);
    assert_eq!(hashes(&package), pick(&[1, 0]), "the planning commit touches no package");
    let cli = run_commit_json(&path, &["recent-commits", "50", "--package", "git-wt-cli", "--json"]);
    assert_eq!(hashes(&cli), pick(&[8, 0]));

    // Attribution comes from the files, not from the filter being present.
    let unfiltered = run_commit_json(&path, &["recent-commits", "50", "--json"]);
    let record = |hash: &str| unfiltered.iter().find(|c| c["hash"] == hash).unwrap().clone();
    let planning = record(&ids[3]);
    assert_eq!(planning["packages"], serde_json::json!([]));
    assert_eq!(planning["package_areas"], serde_json::json!(["worktree"]));
    assert_eq!(
        file_paths(&planning),
        [
            "worktree/fixes/2026-09-25-worktree-file/plan.md",
            "worktree/fixes/2026-09-25-worktree-file/spec.md"
        ]
    );
    let mixed = record(&ids[9]);
    assert_eq!(mixed["packages"], serde_json::json!(["other"]));
    assert_eq!(mixed["package_areas"], serde_json::json!(["other", "worktree"]));
    assert_eq!(file_paths(&mixed), ["other/lib/src/lib.rs", "worktree/features/x/spec.md"]);
    for commit in &area {
        assert_eq!(commit, &record(commit["hash"].as_str().unwrap()), "filtered record differs");
    }

    let plain = run_repo(&path, &["recent-commits", "--package-area", "worktree", "--plain"]);
    assert!(plain.status.success());
    let stdout = String::from_utf8(plain.stdout).unwrap();
    let stderr = String::from_utf8(plain.stderr).unwrap();
    assert!(
        stdout.contains("record execution plan for 2026-09-25-worktree-file"),
        "{stdout}"
    );
    assert!(!stdout.contains("skill note"), "{stdout}");
    assert!(!stderr.contains("record execution plan"), "result data on stderr: {stderr}");
}

/// The aggregate collects recent commits through the caller-observed catalog
/// (`collect_observed`), so a shared area file must be attributed there
/// exactly as the focused command attributes it.
#[test]
fn test_repo_aggregate_attributes_shared_area_files_like_the_focused_command() {
    let (_dir, path, ids) = create_area_membership_repo();

    let aggregate = run_aggregate_json(&path);
    let focused = run_commit_json(&path, &["recent-commits", "--json"]);
    assert_eq!(aggregate["recent_commits"], Value::Array(focused));

    let planning = aggregate["recent_commits"]
        .as_array()
        .unwrap()
        .iter()
        .find(|commit| commit["hash"] == ids[3].as_str())
        .expect("the planning commit is inside the last 10");
    assert_eq!(planning["packages"], serde_json::json!([]));
    assert_eq!(planning["package_areas"], serde_json::json!(["worktree"]));
    // The documentation projection prunes files but keeps whole-commit
    // attribution.
    let documentation = aggregate["documentation_changes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|commit| commit["hash"] == ids[3].as_str())
        .expect("the planning commit changes documentation");
    assert_eq!(documentation["package_areas"], serde_json::json!(["worktree"]));
}

/// Review 1 of 2026-09-25-recent-commits through the shipped binary:
/// `dm/dmls` is both the `dmls` package directory and the area of the nested
/// `zed` package, as `darkmatter/dmls` is in this repository. Area membership
/// follows location, so a `dmls`-owned file belongs to the `dm/dmls` area
/// rather than `dmls`'s declared `dm`, while package ownership is unchanged.
#[test]
fn test_recent_commits_package_area_selects_files_in_a_package_directory_that_is_also_an_area() {
    const BASE: i64 = 1_763_158_400;
    const PACKAGE: &str = "[package]\nversion = \"0.1.0\"\nedition = \"2024\"\nname = ";
    let dir = tempfile::tempdir().unwrap();
    git2::Repository::init(dir.path()).unwrap();
    let path = dir.path();
    let lib_manifest = format!("{PACKAGE}\"dm\"\n");
    let dmls_manifest = format!("{PACKAGE}\"dmls\"\n");
    let zed_manifest = format!("{PACKAGE}\"zed\"\n");
    let history: [(&[(&str, &str)], &str); 4] = [
        (
            &[
                ("Cargo.toml", "[workspace]\nmembers = [\"dm/lib\", \"dm/dmls\", \"dm/dmls/zed\"]\n"),
                ("dm/lib/Cargo.toml", &lib_manifest),
                ("dm/lib/src/lib.rs", "pub fn dm() {}\n"),
                ("dm/dmls/Cargo.toml", &dmls_manifest),
                ("dm/dmls/src/main.rs", "fn main() {}\n"),
                ("dm/dmls/zed/Cargo.toml", &zed_manifest),
                ("dm/dmls/zed/src/lib.rs", "pub fn zed() {}\n"),
            ],
            "chore: initial workspace",
        ),
        (&[("dm/dmls/README.md", "# dmls\n")], "docs: dmls readme"),
        (&[("dm/lib/src/lib.rs", "pub fn dm() { /* 2 */ }\n")], "feat: lib change"),
        (&[("dm/dmls-extra/README.md", "# sibling\n")], "docs: sibling readme"),
    ];
    let ids: Vec<String> = history
        .iter()
        .zip(0..)
        .map(|((files, message), minute)| {
            commit_files_at(path, files, message, BASE + 60 * minute).to_string()
        })
        .collect();
    let hashes = |commits: &[Value]| -> Vec<String> {
        commits
            .iter()
            .map(|commit| commit["hash"].as_str().unwrap().to_string())
            .collect()
    };
    let pick = |indices: &[usize]| -> Vec<String> { indices.iter().map(|i| ids[*i].clone()).collect() };

    let nested = run_commit_json(path, &["recent-commits", "--package-area", "dm/dmls", "--json"]);
    assert_eq!(hashes(&nested), pick(&[1, 0]), "the sibling `dm/dmls-extra` is outside the area");
    let parent = run_commit_json(path, &["recent-commits", "--package-area", "dm", "--json"]);
    assert_eq!(hashes(&parent), pick(&[3, 2, 1, 0]), "a parent area selects its nested areas");
    let package = run_commit_json(path, &["recent-commits", "--package", "dmls", "--json"]);
    assert_eq!(hashes(&package), pick(&[1, 0]));
    let zed = run_commit_json(path, &["recent-commits", "--package", "zed", "--json"]);
    assert_eq!(hashes(&zed), pick(&[0]), "the nested area confers no ownership of `dmls` files");

    let unfiltered = run_commit_json(path, &["recent-commits", "--json"]);
    let record = |index: usize| unfiltered.iter().find(|c| c["hash"] == ids[index].as_str()).unwrap().clone();
    let readme = record(1);
    assert_eq!(readme["packages"], serde_json::json!(["dmls"]));
    assert_eq!(readme["package_areas"], serde_json::json!(["dm/dmls"]));
    assert_eq!(file_paths(&readme), ["dm/dmls/README.md"]);
    assert_eq!(nested[0], readme, "filtered record differs");
    let initial = record(0);
    assert_eq!(initial["packages"], serde_json::json!(["dm", "dmls", "zed"]));
    assert_eq!(initial["package_areas"], serde_json::json!(["dm", "dm/dmls"]));
    let sibling = record(3);
    assert_eq!(sibling["packages"], serde_json::json!([]));
    assert_eq!(sibling["package_areas"], serde_json::json!(["dm"]));
}

#[test]
fn test_recent_commits_no_change_commit_is_reported_with_no_files() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    {
        let repo = git2::Repository::open(&path).unwrap();
        let sig = repo.signature().unwrap();
        let head = repo.head().unwrap().peel_to_commit().unwrap();
        let tree = head.tree().unwrap();
        repo.commit(Some("HEAD"), &sig, &sig, "chore: empty marker", &tree, &[&head])
            .unwrap();
    }

    let commits = run_commit_json(&path, &["recent-commits", "--json"]);
    assert_eq!(commits[0]["heading"], "empty marker");
    assert_eq!(commits[0]["files"], serde_json::json!([]));

    let plain = String::from_utf8(run_repo(&path, &["recent-commits", "1", "--plain"]).stdout).unwrap();
    assert!(plain.ends_with(": empty marker\n  Files Impacted: none\n"), "{plain}");
}

// ============================================================================
// Monorepo and single-package repository fixtures
// ============================================================================

/// Create a monorepo-style test repo for CLI testing.
fn create_cli_monorepo() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();

    let mut config = repo.config().unwrap();
    config.set_str("user.email", "test@test.com").unwrap();
    config.set_str("user.name", "Test").unwrap();

    // Create workspace Cargo.toml
    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"[workspace]
members = ["pkg-a/lib", "pkg-b/lib"]
"#,
    )
    .unwrap();

    // Package A
    let pkg_a = dir.path().join("pkg-a/lib");
    std::fs::create_dir_all(pkg_a.join("src")).unwrap();
    std::fs::write(
        pkg_a.join("Cargo.toml"),
        r#"[package]
name = "pkg-a"
version = "0.1.0"
edition = "2024"
"#,
    )
    .unwrap();
    std::fs::write(pkg_a.join("src/lib.rs"), "pub fn a() {}").unwrap();

    // Package B
    let pkg_b = dir.path().join("pkg-b/lib");
    std::fs::create_dir_all(pkg_b.join("src")).unwrap();
    std::fs::write(
        pkg_b.join("Cargo.toml"),
        r#"[package]
name = "pkg-b"
version = "0.1.0"
edition = "2024"
"#,
    )
    .unwrap();
    std::fs::write(pkg_b.join("src/lib.rs"), "pub fn b() {}").unwrap();

    // Commit everything
    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let sig = repo.signature().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "initial monorepo", &tree, &[])
        .unwrap();

    let path = dir.path().to_path_buf();
    (dir, path)
}

/// A standalone single-package Cargo project (no `[workspace]`). Detection
/// synthesizes a one-package catalog with `is_monorepo == false`, so this
/// exercises the non-monorepo override-validation path of `repo version`.
fn create_single_package_repo() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("user.email", "test@test.com").unwrap();
    config.set_str("user.name", "Test").unwrap();

    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"[package]
name = "solo"
version = "0.4.2"
edition = "2024"
"#,
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/lib.rs"), "pub fn solo() {}").unwrap();

    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let sig = repo.signature().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "initial solo", &tree, &[])
        .unwrap();

    let path = dir.path().to_path_buf();
    (dir, path)
}

fn create_cli_monorepo_with_root_package() -> (tempfile::TempDir, PathBuf) {
    let (dir, path) = create_cli_monorepo();
    let repo = git2::Repository::open(&path).unwrap();

    std::fs::write(
        path.join("Cargo.toml"),
        r#"[package]
name = "root-tool"
version = "0.1.0"
edition = "2024"

[workspace]
members = ["pkg-a/lib", "pkg-b/lib", "."]
"#,
    )
    .unwrap();
    std::fs::create_dir_all(path.join("src")).unwrap();
    std::fs::write(path.join("src/lib.rs"), "pub fn root_tool() {}").unwrap();

    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let sig = repo.signature().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let parent = repo.head().unwrap().peel_to_commit().unwrap();
    repo.commit(
        Some("HEAD"),
        &sig,
        &sig,
        "add root workspace package",
        &tree,
        &[&parent],
    )
    .unwrap();

    (dir, path)
}

// ============================================================================
// repo packages Subcommand Tests
// ============================================================================

#[test]
fn test_repo_packages_csv_default() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-a, pkg-b");
}

#[test]
fn test_repo_packages_md_format() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--md",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "- pkg-a\n- pkg-b");
}

#[test]
fn test_repo_packages_list_format() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--list",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-a\npkg-b");
}

#[test]
fn test_repo_packages_md_and_list_conflict() {
    let (_dir, path) = create_cli_monorepo();
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--md",
            "--list",
        ])
        .assert()
        .failure();
}

#[test]
fn test_repo_packages_package_area_filter() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--package-area",
            "pkg-b",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-b");
}

#[test]
fn test_repo_packages_verbose_shows_root_dir() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--list",
            "--verbose",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.contains("pkg-a(./pkg-a/lib)"),
        "Verbose list output should include the package root, got:\n{stdout}"
    );
    assert!(
        stdout.contains("pkg-b(./pkg-b/lib)"),
        "Verbose list output should include the package root, got:\n{stdout}"
    );
}

#[test]
fn test_repo_packages_verbose_does_not_emit_tracing() {
    let (_dir, path) = create_cli_monorepo();
    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--verbose",
        ])
        .output()
        .expect("failed to run sniff");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("performance stage complete"),
        "--verbose must not leak tracing output to stderr, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("INFO"),
        "--verbose must not emit INFO tracing, got:\n{stderr}"
    );
}

#[test]
fn test_repo_packages_json_output() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("output should be valid JSON");
    let names = json.as_array().expect("top-level JSON must be an array");
    assert_eq!(
        names
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["pkg-a", "pkg-b"]
    );
}

#[test]
fn test_repo_packages_no_error_empty_filter() {
    let (_dir, path) = create_cli_monorepo();
    // Filter that matches nothing — without --no-error should exit 1
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "nonexistent",
            "--plain",
        ])
        .assert()
        .failure();
}

#[test]
fn test_repo_packages_no_error_allows_empty_filter() {
    let (_dir, path) = create_cli_monorepo();
    // Filter that matches nothing — with --no-error should exit 0
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "nonexistent",
            "--no-error",
            "--plain",
        ])
        .assert()
        .success();
}

#[test]
fn test_repo_packages_on_error_message() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "nonexistent",
            "--on-error",
            "nothing here",
            "--plain",
        ])
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("nothing here"),
        "stderr should contain custom error message, got: {stderr}"
    );
}

#[test]
fn test_repo_packages_no_error_json_empty_filter() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "nonexistent",
            "--json",
        ])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("output should be valid JSON");
    let names = json.as_array().expect("top-level JSON must be an array");
    assert!(names.is_empty());
}

#[test]
fn test_repo_packages_no_error_json_with_flag() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "nonexistent",
            "--no-error",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("output should be valid JSON");
    let names = json.as_array().expect("top-level JSON must be an array");
    assert!(names.is_empty());
}

// ============================================================================
// repo package-areas Subcommand Tests
// ============================================================================

#[test]
fn test_repo_package_areas_csv_default() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-a, pkg-b");
}

#[test]
fn test_repo_package_areas_md_format() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--md",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "- pkg-a\n- pkg-b");
}

#[test]
fn test_repo_package_areas_list_format() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--list",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-a\npkg-b");
}

#[test]
fn test_repo_package_areas_md_and_list_conflict() {
    let (_dir, path) = create_cli_monorepo();
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--md",
            "--list",
        ])
        .assert()
        .failure();
}

#[test]
fn test_repo_package_areas_package_area_filter() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--package-area",
            "pkg-b",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-b");
}

#[test]
fn test_repo_package_areas_positional_filter() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "pkg-a",
            "--list",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-a");
}

#[test]
fn test_repo_package_areas_positional_filter_negation() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "!pkg-a",
            "--list",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-b");
}

#[test]
fn test_repo_package_areas_verbose_shows_root_dir() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--list",
            "--verbose",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.contains("pkg-a (./pkg-a)"),
        "Verbose list output should include the area root, got:\n{stdout}"
    );
    assert!(
        stdout.contains("pkg-b (./pkg-b)"),
        "Verbose list output should include the area root, got:\n{stdout}"
    );
}

#[test]
fn test_repo_package_areas_root_area_verbose_renders_dot_slash() {
    let (_dir, path) = create_cli_monorepo_with_root_package();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--list",
            "--verbose",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.contains("(root) (./)"),
        "Root package area should render as the repo root, got:\n{stdout}"
    );
    assert!(
        !stdout.contains("(./root)"),
        "Root package area should not render a non-existent root directory, got:\n{stdout}"
    );
}

#[test]
fn test_repo_package_areas_verbose_does_not_emit_tracing() {
    let (_dir, path) = create_cli_monorepo();
    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--verbose",
        ])
        .output()
        .expect("failed to run sniff");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        !stderr.contains("performance stage complete"),
        "--verbose must not leak tracing output to stderr, got:\n{stderr}"
    );
    assert!(
        !stderr.contains("INFO"),
        "--verbose must not emit INFO tracing, got:\n{stderr}"
    );
}

#[test]
fn test_repo_package_areas_json_output() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("output should be valid JSON");
    let names = json.as_array().expect("top-level JSON must be an array");
    assert_eq!(
        names
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["pkg-a", "pkg-b"]
    );
}

#[test]
fn test_repo_package_areas_json_perf_stdout_is_valid_json() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "--json",
            "--perf",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("output should be valid JSON");
    let names = json.as_array().expect("top-level JSON must be an array");
    assert_eq!(
        names
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["pkg-a", "pkg-b"]
    );

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        !stderr.trim().is_empty(),
        "perf output should be written to stderr"
    );
    assert!(
        stderr.contains("Performance") || stderr.contains("Total"),
        "stderr should contain performance timing text, got:\n{stderr}"
    );
}

#[test]
fn test_repo_package_areas_no_error_empty_filter() {
    let (_dir, path) = create_cli_monorepo();
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "nonexistent",
            "--plain",
        ])
        .assert()
        .failure();
}

#[test]
fn test_repo_package_areas_no_error_allows_empty_filter() {
    let (_dir, path) = create_cli_monorepo();
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "nonexistent",
            "--no-error",
            "--plain",
        ])
        .assert()
        .success();
}

#[test]
fn test_repo_package_areas_on_error_message() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "nonexistent",
            "--on-error",
            "no areas",
            "--plain",
        ])
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("no areas"),
        "stderr should contain custom error message, got: {stderr}"
    );
}

#[test]
fn test_repo_package_areas_no_error_json_empty_filter() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "nonexistent",
            "--json",
        ])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("output should be valid JSON");
    let names = json.as_array().expect("top-level JSON must be an array");
    assert!(names.is_empty());
}

#[test]
fn test_repo_package_areas_no_error_json_with_flag() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-areas",
            "nonexistent",
            "--no-error",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let json: Value = serde_json::from_str(&stdout).expect("output should be valid JSON");
    let names = json.as_array().expect("top-level JSON must be an array");
    assert!(names.is_empty());
}

#[test]
fn test_repo_root_json_perf_stdout_is_valid_json() {
    // `repo root --json --perf` must produce parseable JSON on stdout.
    let (_dir, path) = create_test_repo();
    let assert = common::owned_sniff_command()
        .ambient_context(&path)
        .args(["repo", "root", "--json", "--perf"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let _: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert!(stdout.contains("root"), "should contain root key");
}

#[test]
fn test_repo_root_is_absolute_without_base_from_subdir() {
    // Regression: discovering with the default "." (no --base) from a
    // subdirectory must still print an absolute root, not a relative ".."/".".
    let (_dir, repo_path) = create_test_repo();
    let subdir = repo_path.join("nested/deep");
    std::fs::create_dir_all(&subdir).unwrap();

    let assert = common::owned_sniff_command()
        .ambient_context(&subdir)
        .args(["repo", "root"])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let printed = stdout.trim();
    let root = Path::new(printed);
    assert!(
        root.is_absolute(),
        "root must be absolute, got: {printed:?}"
    );
    assert!(
        !printed.ends_with('/'),
        "root must not have a trailing separator, got: {printed:?}"
    );
    assert_eq!(
        std::fs::canonicalize(root).unwrap(),
        std::fs::canonicalize(&repo_path).unwrap(),
        "root must resolve to the repository working directory"
    );
}

#[test]
fn test_repo_dirty_files_json_perf_stdout_is_valid_json() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    std::fs::write(path.join("src/main.rs"), "fn main() { dirty }").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-files",
            "--json",
            "--perf",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let _: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
}

#[test]
fn test_repo_recent_commits_json_perf_stdout_is_valid_json() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "recent-commits",
            "--json",
            "--perf",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    // `--perf` wraps a bare array as `{ data, performance }`.
    assert!(value["data"].is_array(), "commits array under data: {value}");
    assert!(value["performance"].is_object(), "performance report: {value}");
}

#[test]
fn test_repo_has_merge_conflict_json_perf_stdout_is_valid_json() {
    let (_dir, path) = create_test_repo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "has-merge-conflict",
            "--json",
            "--perf",
        ])
        .assert();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let _: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
}

// ============================================================================
// Phase 2 — Stable JSON shape for `package` / `package-area` / `root`
// when the result resolves to empty.
// ============================================================================
//
// JSON consumers must always see a stable object even when the lookup
// resolves to nothing. Text mode emits prose via `handle_no_results`, but
// JSON mode emits `{ "name": "" }` (or `{ "root": "" }`) and exits 1.

#[test]
fn test_package_json_empty_name_stable_shape() {
    // A bare git repo with no packages — `repo package --json` must emit
    // `{ "name": "" }` instead of prose / no output.
    let (_dir, path) = create_test_repo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package",
            "--json",
        ])
        .assert();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["name"], Value::String(String::new()));
}

#[test]
fn test_package_area_json_empty_name_stable_shape() {
    let (_dir, path) = create_test_repo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-area",
            "--json",
        ])
        .assert();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["name"], Value::String(String::new()));
}

#[test]
fn test_root_json_outside_git_repo_stable_shape() {
    // Pointing `--base` at a non-git directory must still emit
    // `{ "root": "" }` so JSON consumers see a stable shape rather than
    // a Box<dyn Error> bubble.
    let dir = tempfile::tempdir().unwrap();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            dir.path().to_str().unwrap(),
            "repo",
            "root",
            "--json",
        ])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["root"], Value::String(String::new()));
}

// ============================================================================
// `repo {dirty,staged,unstaged}-{packages,package-areas} --json` Shape Tests
// ============================================================================
//
// Phase 3 of the `incorrect-json` feature: every package/area family
// subcommand returns `{ scope, kind, names }` instead of the full RepoInfo
// blob. Non-monorepo repos return an empty `names` array, NOT a prose
// "only intended to be used in a monorepo" error string.

fn assert_package_family_shape_when_non_monorepo(
    subcommand: &str,
    expected_scope: &str,
    expected_kind: &str,
) {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");
    // Modify so there's something to scan.
    std::fs::write(path.join("src/main.rs"), "fn main() { dirty }").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            subcommand,
            "--json",
        ])
        .assert();

    // Accept either exit code: text mode exits 1 on empty rendered output,
    // but JSON mode is structurally well-formed regardless.
    let output = assert.get_output();
    let stdout = String::from_utf8_lossy(&output.stdout);

    let json: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("expected JSON for `{subcommand}`, got: {stdout:?} ({e})"));
    assert_eq!(
        json["scope"], expected_scope,
        "scope mismatch for {subcommand}"
    );
    assert_eq!(
        json["kind"], expected_kind,
        "kind mismatch for {subcommand}"
    );
    let names = json["names"]
        .as_array()
        .unwrap_or_else(|| panic!("expected `names` array for {subcommand}, got: {stdout}"));
    // Non-monorepo: empty array, not prose error.
    assert!(
        names.is_empty(),
        "non-monorepo repo should produce empty names; got {names:?}"
    );
}

#[test]
fn test_dirty_packages_json_shape() {
    assert_package_family_shape_when_non_monorepo("dirty-packages", "dirty", "packages");
}

#[test]
fn test_dirty_package_areas_json_shape() {
    assert_package_family_shape_when_non_monorepo("dirty-package-areas", "dirty", "package_areas");
}

#[test]
fn test_staged_packages_json_shape() {
    assert_package_family_shape_when_non_monorepo("staged-packages", "staged", "packages");
}

#[test]
fn test_staged_package_areas_json_shape() {
    assert_package_family_shape_when_non_monorepo(
        "staged-package-areas",
        "staged",
        "package_areas",
    );
}

#[test]
fn test_unstaged_packages_json_shape() {
    assert_package_family_shape_when_non_monorepo("unstaged-packages", "unstaged", "packages");
}

#[test]
fn test_unstaged_package_areas_json_shape() {
    assert_package_family_shape_when_non_monorepo(
        "unstaged-package-areas",
        "unstaged",
        "package_areas",
    );
}

#[test]
fn test_dirty_packages_json_does_not_emit_prose_error_for_non_monorepo() {
    // Regression: the legacy text-mode renderer returns
    // "- the \"--dirty-packages\" switch is only intended to be used in a monorepo"
    // for non-monorepos. JSON consumers must NEVER see that prose string —
    // they must see an empty `names` array.
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-packages",
            "--json",
        ])
        .assert()
        .get_output()
        .clone();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !stdout.contains("only intended to be used in a monorepo"),
        "JSON output leaked the prose error string: {stdout}"
    );
    let json: Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert_eq!(json["names"], Value::Array(vec![]));
}

/// A Cargo workspace whose root is itself a member (`root-app`, relative
/// path `""`) beside `area/member`, with one committed source file in each.
fn root_member_workspace() -> (tempfile::TempDir, PathBuf) {
    let (dir, path) = create_test_repo();
    commit_files_with_message(
        &path,
        &[
            (
                "Cargo.toml",
                "[package]\nname = \"root-app\"\nversion = \"0.1.0\"\n\n\
                 [workspace]\nmembers = [\".\", \"area/member\"]\n",
            ),
            ("src/lib.rs", "pub fn original() {}\n"),
            (
                "area/member/Cargo.toml",
                "[package]\nname = \"member\"\nversion = \"0.1.0\"\n",
            ),
            ("area/member/src/lib.rs", "pub fn original() {}\n"),
        ],
        "workspace",
    );
    (dir, path)
}

/// `{ names }` of a package-family `--json` command, requiring success.
fn package_family_names(path: &Path, args: &[&str]) -> Vec<String> {
    let mut full = args.to_vec();
    full.push("--json");
    let output = run_repo(path, &full);
    assert!(
        output.status.success(),
        "{full:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|error| panic!("{full:?} stdout is not JSON ({error}): {stdout}"));
    serde_json::from_value(value["names"].clone())
        .unwrap_or_else(|error| panic!("{full:?} names is not a string array ({error}): {value}"))
}

/// Ordinary collection (file changes without patches) must name every package
/// owning a staged, unstaged, or untracked file. The patch-only
/// `status.dirty` / `status.untracked` arrays are empty in this request.
#[test]
fn dirty_package_families_name_packages_from_ordinary_file_changes() {
    let (_dir, path) = root_member_workspace();
    let repo = git2::Repository::open(&path).unwrap();
    for source in ["src/lib.rs", "area/member/src/lib.rs"] {
        std::fs::write(path.join(source), "pub fn staged() {}\n").unwrap();
    }
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("src/lib.rs")).unwrap();
    index.add_path(Path::new("area/member/src/lib.rs")).unwrap();
    index.write().unwrap();
    for folder in ["src", "area/member/src"] {
        std::fs::write(path.join(folder).join("lib.rs"), "pub fn unstaged() {}\n").unwrap();
        std::fs::write(path.join(folder).join("new.rs"), "// new\n").unwrap();
    }

    assert_eq!(
        package_family_names(&path, &["dirty-packages"]),
        ["member", "root-app"]
    );
    assert_eq!(
        package_family_names(&path, &["dirty-package-areas"]),
        ["", "area"]
    );
    assert_eq!(
        package_family_names(&path, &["dirty-packages", "-p", "member"]),
        ["member"]
    );
    assert_eq!(
        package_family_names(&path, &["dirty-package-areas", "-p", "root-app"]),
        [""]
    );
    assert_eq!(
        package_family_names(&path, &["staged-packages"]),
        ["member", "root-app"]
    );
    assert_eq!(
        package_family_names(&path, &["unstaged-package-areas"]),
        ["", "area"]
    );

    for (command, expected) in [("dirty-packages", "member"), ("dirty-package-areas", "area")] {
        let output = run_repo(&path, &[command, "-p", "member"]);
        assert!(
            output.status.success(),
            "{command} text failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), expected);
    }

    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.reset(head.as_object(), git2::ResetType::Hard, None)
        .unwrap();
    for folder in ["src", "area/member/src"] {
        std::fs::remove_file(path.join(folder).join("new.rs")).unwrap();
    }
    for command in ["dirty-packages", "dirty-package-areas"] {
        assert!(
            package_family_names(&path, &[command]).is_empty(),
            "{command} after reset"
        );
    }
}

/// `area/member` owns only its own directory: a change in the non-package
/// sibling `area/member2` belongs to the root package.
#[test]
fn dirty_packages_respect_package_directory_boundaries() {
    let (_dir, path) = root_member_workspace();
    std::fs::create_dir_all(path.join("area/member2")).unwrap();
    std::fs::write(path.join("area/member2/notes.rs"), "// note\n").unwrap();
    let repo = git2::Repository::open(&path).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("area/member2/notes.rs")).unwrap();
    index.write().unwrap();

    for command in ["staged-packages", "dirty-packages"] {
        assert_eq!(package_family_names(&path, &[command]), ["root-app"], "{command}");
    }
    assert_eq!(package_family_names(&path, &["dirty-package-areas"]), [""]);
}

// ============================================================================
// Phase 5 — `package-dependencies --json` builder
// ============================================================================

/// `sniff repo package-dependencies --json` must return a `{ packages: [...] }` object,
/// not the full `RepoInfo` blob.
///
/// The created test repo is a non-monorepo so `packages` will be empty;
/// the assertion focuses on the top-level shape (object with `packages`
/// array) and the absence of `RepoInfo`-only fields like `is_monorepo`.
#[test]
fn test_repo_deps_json_shape() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let output = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "package-dependencies",
            "--json",
        ])
        .assert()
        .get_output()
        .clone();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("expected JSON, got: {stdout:?} ({e})"));

    assert!(
        json.is_object(),
        "package-dependencies --json must return an object, got: {json}"
    );
    assert!(
        json["packages"].is_array(),
        "package-dependencies --json must have `packages` array, got: {json}"
    );
    // Must NOT leak full RepoInfo blob fields.
    assert!(
        json.get("is_monorepo").is_none(),
        "package-dependencies --json must not include `is_monorepo`: {json}"
    );
}

// ============================================================================
// `repo pr` Subcommand Tests
// ============================================================================

#[test]
fn test_repo_pr_help_documents_bitbucket_draft_limitation() {
    // The --status flag's help text must call out the Bitbucket draft
    // limitation so users know `--status draft` returns nothing for
    // Bitbucket-hosted repositories.
    common::owned_sniff_command()
        .args(["repo", "pr", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--status"))
        .stdout(predicate::str::contains("Bitbucket"));
}

// ============================================================================
// Phase 4 — locator and boolean JSON shapes
// ============================================================================

/// `has-merge-conflict --json` on a clean repo must:
///   - exit 1 (no conflict)
///   - emit `{ "has_merge_conflict": false }` on stdout
#[test]
fn test_has_merge_conflict_json_false() {
    let (_dir, path) = create_test_repo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "has-merge-conflict",
            "--json",
        ])
        .assert()
        .failure()
        .code(1);
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["has_merge_conflict"], Value::Bool(false));
}

/// `is-current-package-area-dirty --json` always emits a `{ "dirty": <bool> }`
/// object, even when invoked outside any package area (where text mode would
/// also exit 1).
///
/// Note: the underlying detection only consults `RepoStatus.dirty` /
/// `RepoStatus.untracked`, which are populated only when `--refresh-remotes`
/// (deep git mode) is in effect. This test pins the JSON contract for the
/// `false` case; the `true` case is exercised at the pure-helper layer in
/// `output::filesystem::tests::boolean_helpers`.
#[test]
fn test_is_current_package_area_dirty_json_outside_area_emits_false() {
    let (_dir, path) = create_test_repo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "is-current-package-area-dirty",
            "--json",
        ])
        .assert()
        .failure()
        .code(1);
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["dirty"], Value::Bool(false));
}

/// `is-current-package-area-dirty --json` on a clean monorepo package area
/// must exit 1 and emit `{ "dirty": false }`.
#[test]
fn test_is_current_package_area_dirty_json_clean() {
    let (_dir, path) = create_cli_monorepo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.join("pkg-a").to_str().unwrap(),
            "repo",
            "is-current-package-area-dirty",
            "--json",
        ])
        .assert()
        .failure()
        .code(1);
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["dirty"], Value::Bool(false));
}

/// `package-area-has-source-code-changes --json` on a clean monorepo
/// package emits `{ "has_source_code_changes": false }` and exits 1.
///
/// Note: like the dirty check, the underlying detection consults
/// `RepoStatus.dirty` / `RepoStatus.untracked`, which are populated only
/// in deep git mode (`--refresh-remotes`). The `true` case is exercised
/// at the pure-helper layer in
/// `output::filesystem::tests::boolean_helpers`.
#[test]
fn test_package_area_has_source_code_changes_json_clean() {
    let (_dir, path) = create_cli_monorepo();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.join("pkg-a").to_str().unwrap(),
            "repo",
            "package-area-has-source-code-changes",
            "--json",
        ])
        .assert()
        .failure()
        .code(1);
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["has_source_code_changes"], Value::Bool(false));
}

/// `package-root --json` inside a known package emits `{ "root": "<abs path>" }`.
#[test]
fn test_package_root_json_when_present() {
    let (_dir, path) = create_cli_monorepo();
    let pkg_a_lib = path.join("pkg-a/lib");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            pkg_a_lib.to_str().unwrap(),
            "repo",
            "package-root",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    let root = value["root"].as_str().expect("root must be a string");
    assert!(
        !root.is_empty(),
        "package-root must be non-empty inside a real package, got: {value}"
    );
    assert!(
        root.contains("pkg-a"),
        "package-root should resolve to the pkg-a directory, got: {root}"
    );
}

/// `package --json` inside a known package emits `{ "name": <pkg> }`.
#[test]
fn test_package_name_json() {
    let (_dir, path) = create_cli_monorepo();
    let pkg_a_lib = path.join("pkg-a/lib");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            pkg_a_lib.to_str().unwrap(),
            "repo",
            "package",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["name"], Value::String("pkg-a".to_string()));
}

// ============================================================================
// Phase 7 — End-to-end regression: every `repo` subcommand emits a
// distinguishable JSON shape, and `--perf` keeps working alongside the
// new shapes.
// ============================================================================

/// Build a monorepo fixture whose package name differs from its area name.
///
/// Used by the Phase 7 distinctness matrix: the legacy `create_cli_monorepo`
/// helper places each package in `<area>/lib`, so `package` and `package-area`
/// resolve to the same string and produce identical `{ "name": ... }`
/// payloads. The `incorrect-json` contract is about distinct *shapes per
/// subcommand* under realistic input — pick a fixture where the values
/// differ so the matrix exercises real-world distinctness without needing
/// shape-only comparisons.
fn create_cli_monorepo_distinct_area_and_package() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();

    let mut config = repo.config().unwrap();
    config.set_str("user.email", "test@test.com").unwrap();
    config.set_str("user.name", "Test").unwrap();

    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"[workspace]
members = ["alpha/core", "alpha/cli", "beta/core"]
"#,
    )
    .unwrap();

    let members = [
        ("alpha/core", "alpha-core"),
        ("alpha/cli", "alpha-cli"),
        ("beta/core", "beta-core"),
    ];
    for (rel, name) in &members {
        let pkg = dir.path().join(rel);
        std::fs::create_dir_all(pkg.join("src")).unwrap();
        std::fs::write(
            pkg.join("Cargo.toml"),
            format!(
                r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"
"#
            ),
        )
        .unwrap();
        std::fs::write(pkg.join("src/lib.rs"), "pub fn entry() {}").unwrap();
    }

    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let sig = repo.signature().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "initial monorepo", &tree, &[])
        .unwrap();

    let path = dir.path().to_path_buf();
    (dir, path)
}

/// Distinctness matrix for `sniff repo <subcommand> --json`.
///
/// The `incorrect-json` feature was triggered by every subcommand returning
/// the same `RepoInfo` blob. This test pins the contract: no two subcommands
/// in the matrix produce identical stdout payloads under a realistic
/// monorepo fixture.
///
/// The matrix deliberately covers every subcommand whose JSON shape changed
/// in Phases 2-6 (`git-status`, `package-dependencies`, the package/area family, the
/// locator family, the boolean family, and the commit-family filtered
/// variants). Bare `repo` and `repo structure` are intentionally excluded —
/// they're meant to be identical (`structure` is the canonical alias).
///
/// The fixture is a monorepo where package names differ from area names
/// (`alpha-core` in area `alpha`, etc.) so `package` vs `package-area` and
/// `package-root` vs `package-area-root` resolve to different strings.
///
/// Some subcommands exit `1` when they have nothing to report; we accept
/// either exit code and only compare stdout.
#[test]
fn test_repo_subcommand_json_shapes_are_distinct() {
    let (_dir, path) = create_cli_monorepo_distinct_area_and_package();
    test_commit_file(&path, "alpha/core/src/lib.rs", "pub fn changed() {}");
    test_commit_file(&path, "README.md", "# readme");

    // Match groups intentionally avoid `structure` / bare `repo`. Each entry
    // is a tuple of (label, args after `repo`).
    let cases: &[(&str, &[&str])] = &[
        ("git-status", &["git-status"]),
        ("package-dependencies", &["package-dependencies"]),
        ("dirty-packages", &["dirty-packages"]),
        ("dirty-package-areas", &["dirty-package-areas"]),
        ("staged-packages", &["staged-packages"]),
        ("staged-package-areas", &["staged-package-areas"]),
        ("unstaged-packages", &["unstaged-packages"]),
        ("unstaged-package-areas", &["unstaged-package-areas"]),
        ("package-root", &["package-root"]),
        ("package-area-root", &["package-area-root"]),
        ("package", &["package"]),
        ("package-area", &["package-area"]),
        (
            "is-current-package-area-dirty",
            &["is-current-package-area-dirty"],
        ),
        (
            "package-area-has-source-code-changes",
            &["package-area-has-source-code-changes"],
        ),
        ("has-merge-conflict", &["has-merge-conflict"]),
        ("source-code-changes", &["source-code-changes"]),
        ("documentation-changes", &["documentation-changes"]),
    ];

    // Run from inside `alpha/core` so locator/boolean subcommands resolve
    // to a real package and area.
    let cwd = path.join("alpha/core");
    let mut payloads: Vec<(String, String)> = Vec::with_capacity(cases.len());

    for (label, sub_args) in cases {
        let mut args: Vec<&str> = vec!["--base", cwd.to_str().unwrap(), "repo"];
        args.extend_from_slice(sub_args);
        args.push("--json");
        let output = common::owned_sniff_command()
            .args(&args)
            .assert()
            .get_output()
            .clone();
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        // Every JSON payload must parse — that's a baseline contract even
        // for empty boolean/locator outputs.
        let _: Value = serde_json::from_str(stdout.trim()).unwrap_or_else(|e| {
            panic!(
                "stdout for `{label}` was not JSON: {e}\n--- stdout ---\n{stdout}\n--------------"
            )
        });
        payloads.push(((*label).to_string(), stdout));
    }

    // Cross-product distinctness check. We compare on raw stdout — the
    // shape, keys, and values combined are what consumers see.
    for i in 0..payloads.len() {
        for j in (i + 1)..payloads.len() {
            let (left_label, left) = &payloads[i];
            let (right_label, right) = &payloads[j];
            assert_ne!(
                left.trim(),
                right.trim(),
                "subcommands `{left_label}` and `{right_label}` returned identical JSON \
                 — every repo subcommand must emit a distinct shape:\n--- {left_label} ---\n{left}\n--- {right_label} ---\n{right}"
            );
        }
    }
}

/// `--perf --json` on a `git-status` invocation must inject a top-level
/// `performance` field into the existing object shape, leaving the rest of
/// the `GitInfo` payload intact.
///
/// Object-shaped payloads receive the perf data via `attach_performance`
/// inserting a sibling key — they are NOT wrapped in `{ data, performance }`.
#[test]
fn test_git_status_json_perf_attaches_performance_field() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "git-status",
            "--json",
            "--perf",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));

    // `GitInfo` fields stay at the top level.
    assert!(
        value.get("repo_root").is_some(),
        "git-status payload should still expose `repo_root`: {value}"
    );
    // `performance` should be a sibling key (not wrapped under `data`).
    assert!(
        value.get("performance").is_some(),
        "--perf must inject a `performance` field into object-shaped payloads: {value}"
    );
    assert!(
        value.get("data").is_none(),
        "object-shaped payloads must NOT be wrapped in `{{ data, ... }}`: {value}"
    );
}

/// `--perf --json` on a boolean subcommand still emits the boolean object
/// alongside the `performance` field, and still honours the boolean's
/// exit-code semantics (clean repo → exit 1 for `is-current-package-area-dirty`).
#[test]
fn test_is_current_package_area_dirty_json_perf_attaches_performance_field() {
    let (_dir, path) = create_cli_monorepo();
    let pkg_a = path.join("pkg-a/lib");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            pkg_a.to_str().unwrap(),
            "repo",
            "is-current-package-area-dirty",
            "--json",
            "--perf",
        ])
        .assert()
        .failure()
        .code(1);
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));

    assert_eq!(
        value["dirty"],
        Value::Bool(false),
        "boolean payload must remain intact alongside --perf: {value}"
    );
    assert!(
        value.get("performance").is_some(),
        "--perf must inject a `performance` field into boolean payloads: {value}"
    );
}

/// Phase 3 — `repo structure --json --filter` must scope the `packages`
/// array, matching text mode. Without `--filter` every workspace member is
/// listed; with `--filter pkg-a` only the matching package remains. The
/// non-`packages` `RepoInfo` fields (workspace tools, monorepo flag, root)
/// stay intact in both cases.
#[test]
fn test_repo_structure_filter_json_filters_packages() {
    let (_dir, path) = create_cli_monorepo();

    let assert_all = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "structure",
            "--json",
        ])
        .assert()
        .success();
    let stdout_all = String::from_utf8(assert_all.get_output().stdout.clone()).unwrap();
    let json_all: Value = serde_json::from_str(stdout_all.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout_all}\n---"));
    let all_packages = json_all["packages"]
        .as_array()
        .expect("packages must be array");
    assert_eq!(
        all_packages.len(),
        2,
        "unfiltered structure should list all 2 monorepo packages: {json_all}"
    );

    let assert_filtered = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "structure",
            "--json",
            "pkg-a",
        ])
        .assert()
        .success();
    let stdout_filtered = String::from_utf8(assert_filtered.get_output().stdout.clone()).unwrap();
    let json_filtered: Value = serde_json::from_str(stdout_filtered.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout_filtered}\n---"));
    let filtered_packages = json_filtered["packages"]
        .as_array()
        .expect("packages must be array");
    assert_eq!(
        filtered_packages.len(),
        1,
        "filter pkg-a should narrow to 1 package: {json_filtered}"
    );
    assert_eq!(filtered_packages[0]["name"], "pkg-a");

    // Non-packages fields must remain intact under the filter.
    assert!(
        json_filtered.get("root").is_some(),
        "filtered structure must preserve `root`: {json_filtered}"
    );
    assert_eq!(
        json_filtered["is_monorepo"],
        Value::Bool(true),
        "filtered structure must preserve `is_monorepo`: {json_filtered}"
    );
}

// ============================================================================
// Phase 4 — Targeted integration coverage for previously untested JSON paths
// ============================================================================
//
// These tests exercise the success branches of locator and boolean
// subcommands that were previously only covered by their empty/false
// branches, plus the `--package` scoping path on `git-status --json`.

/// `package-area --json` from inside a real package emits `{ "name": <area> }`
/// where the area name is distinct from the package name (the fixture
/// places `alpha-core` inside area `alpha`).
#[test]
fn test_package_area_json_resolves_to_real_area() {
    let (_dir, path) = create_cli_monorepo_distinct_area_and_package();
    let cwd = path.join("alpha/core");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            cwd.to_str().unwrap(),
            "repo",
            "package-area",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["name"], Value::String("alpha".to_string()));
}

/// `package-area-root --json` from inside a known package area emits
/// `{ "root": <abs path containing the area name> }`.
#[test]
fn test_package_area_root_json_when_present() {
    let (_dir, path) = create_cli_monorepo_distinct_area_and_package();
    let cwd = path.join("alpha/core");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            cwd.to_str().unwrap(),
            "repo",
            "package-area-root",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    let root = value["root"].as_str().expect("root must be a string");
    assert!(
        !root.is_empty(),
        "package-area-root must be non-empty inside a real area, got: {value}"
    );
    assert!(
        root.contains("alpha"),
        "package-area-root should contain the `alpha` area segment, got: {root}"
    );
}

/// `git-status --package <name> --json` must scope `file_changes` to the
/// named package's path prefix while preserving the `GitInfo` shape (top-level
/// `repo_root` key).
#[test]
fn test_git_status_json_with_package_scope() {
    let (_dir, path) = create_cli_monorepo();
    test_commit_file(&path, "pkg-a/lib/src/lib.rs", "pub fn a2() {}");

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "git-status",
            "--package",
            "pkg-a",
            "--json",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));

    assert!(
        value.get("repo_root").is_some(),
        "package-scoped git-status must keep GitInfo shape (repo_root): {value}"
    );

    if let Some(file_changes) = value["file_changes"].as_array() {
        for fc in file_changes {
            let p = fc["path"].as_str().unwrap_or("");
            assert!(
                !p.starts_with("pkg-b/"),
                "pkg-a-scoped git-status must not contain pkg-b files, got: {p}"
            );
        }
    }
}

/// `is-current-package-area-dirty --json` from inside a package area whose
/// files are dirty must emit `{ "dirty": true }` and exit 0.
#[test]
fn test_is_current_package_area_dirty_json_true_branch() {
    let (_dir, path) = create_cli_monorepo();
    test_commit_file(&path, "pkg-a/lib/src/lib.rs", "pub fn a() {}");
    std::fs::write(path.join("pkg-a/lib/src/lib.rs"), "pub fn a() { dirty }").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.join("pkg-a/lib").to_str().unwrap(),
            "repo",
            "is-current-package-area-dirty",
            "--json",
        ])
        .assert()
        .success()
        .code(0);
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(
        value["dirty"],
        Value::Bool(true),
        "dirty area should emit dirty: true, got: {value}"
    );
}

/// `package-area-has-source-code-changes --json` from inside a package area
/// whose source files are dirty must emit
/// `{ "has_source_code_changes": true }` and exit 0, even in the normal
/// (non-deep) git request path where `RepoStatus.dirty` is empty.
///
/// Regression test for review-4 High finding: the helper used to read only
/// `git.status.dirty` / `git.status.untracked` and missed dirty files
/// surfaced via `git.file_changes`.
#[test]
fn test_package_area_has_source_code_changes_json_true_branch() {
    let (_dir, path) = create_cli_monorepo();
    test_commit_file(&path, "pkg-a/lib/src/lib.rs", "pub fn a() {}");
    std::fs::write(path.join("pkg-a/lib/src/lib.rs"), "pub fn a() { dirty }").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.join("pkg-a/lib").to_str().unwrap(),
            "repo",
            "package-area-has-source-code-changes",
            "--json",
        ])
        .assert()
        .success()
        .code(0);
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(
        value["has_source_code_changes"],
        Value::Bool(true),
        "dirty source file in the area should emit has_source_code_changes: true, got: {value}"
    );
}

/// `package-area-has-source-code-changes --json` must remain `false` when
/// only documentation files are dirty in the current package area, even
/// though those paths are reported via `git.file_changes` in the normal
/// CLI path.
#[test]
fn test_package_area_has_source_code_changes_json_docs_only_is_false() {
    let (_dir, path) = create_cli_monorepo();
    test_commit_file(&path, "pkg-a/lib/README.md", "# pkg-a");
    std::fs::write(path.join("pkg-a/lib/README.md"), "# pkg-a (dirty)").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.join("pkg-a/lib").to_str().unwrap(),
            "repo",
            "package-area-has-source-code-changes",
            "--json",
        ])
        .assert()
        .failure()
        .code(1);
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(
        value["has_source_code_changes"],
        Value::Bool(false),
        "docs-only dirty file must not flip has_source_code_changes, got: {value}"
    );
}

// ============================================================================
// Phase 4 — `repo worktree` CLI integration tests
// ============================================================================

/// Create a temp git repo with an initial commit and a linked worktree.
fn create_test_repo_with_worktree() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let (dir, repo_path) = create_test_repo();
    let repo = git2::Repository::open(&repo_path).unwrap();

    let worktree_path = repo_path.join("my-worktree");
    let _wt = repo.worktree("my-worktree", &worktree_path, None).unwrap();

    (dir, repo_path, worktree_path)
}

/// Add one commit on the branch checked out in `worktree_path`, advancing it
/// past the base branch so its ahead-count is non-zero.
fn commit_in_worktree(worktree_path: &Path, relative: &str, content: &str) {
    std::fs::write(worktree_path.join(relative), content).unwrap();
    let repo = git2::Repository::open(worktree_path).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new(relative)).unwrap();
    index.write().unwrap();
    let sig = repo.signature().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    repo.commit(Some("HEAD"), &sig, &sig, "worktree commit", &tree, &[&head])
        .unwrap();
}

/// Repo with two linked worktrees: `even-wt` left at main's tip, and `ahead-wt`
/// advanced by one commit so it is one ahead of the base branch. Returns
/// `(tempdir, main_repo_path, even_wt_path, ahead_wt_path)`.
fn create_test_repo_with_two_worktrees() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
    let (dir, repo_path) = create_test_repo();
    let repo = git2::Repository::open(&repo_path).unwrap();

    let even_path = repo_path.join("even-wt");
    repo.worktree("even-wt", &even_path, None).unwrap();

    let ahead_path = repo_path.join("ahead-wt");
    repo.worktree("ahead-wt", &ahead_path, None).unwrap();
    commit_in_worktree(&ahead_path, "extra.txt", "extra\n");

    (dir, repo_path, even_path, ahead_path)
}

/// Case A: from inside a linked worktree, the report shows the main worktree
/// location, the current worktree's own details, and a count of the rest.
#[test]
fn test_git_status_from_linked_worktree_renders_case_a() {
    let (_dir, _repo, _even, ahead) = create_test_repo_with_two_worktrees();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            ahead.to_str().unwrap(),
            "repo",
            "git-status",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();

    assert!(
        stdout.contains("main:"),
        "Case A shows main location: {stdout}"
    );
    assert!(
        stdout.contains("Current Worktree:"),
        "Case A shows current worktree: {stdout}"
    );
    assert!(
        stdout.contains("ahead-wt"),
        "current worktree named by its directory: {stdout}"
    );
    // The current worktree gets full detail, so its real ahead-count shows.
    assert!(
        stdout.contains("1 ahead"),
        "current worktree ahead-count is computed: {stdout}"
    );
    assert!(
        stdout.contains("1 other active worktrees in this repo"),
        "exactly one other linked worktree (even-wt): {stdout}"
    );
    // The main worktree is the parent directory, so its visible label is
    // relative (`..`) rather than an absolute or home-abbreviated path.
    assert!(
        stdout.contains("located at .."),
        "main worktree path label is relative to the current worktree: {stdout}"
    );

    // Verify proper nested list layout: headings are top-level bullets and
    // details are indented child bullets, not literal "  - " prefixes.
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines.iter().any(|l| l.starts_with("- Current Worktree:")),
        "Current Worktree heading is a top-level bullet: {stdout}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("  - you are in the")),
        "current worktree details are nested bullets: {stdout}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("  - this worktree is on the")),
        "ahead/behind detail is a nested bullet: {stdout}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("- Other Worktrees:")),
        "Other Worktrees heading is a top-level bullet: {stdout}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("  - there are")),
        "other worktree count is a nested bullet: {stdout}"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("-   -")),
        "no double-bulleted literal prefixes: {stdout}"
    );
}

/// Case B: from the main worktree, the report shows the current (main) worktree
/// and a count of all linked worktrees.
#[test]
fn test_git_status_from_main_worktree_renders_case_b() {
    let (_dir, repo, _even, _ahead) = create_test_repo_with_two_worktrees();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo.to_str().unwrap(),
            "repo",
            "git-status",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();

    assert!(
        stdout.contains("Current Worktree:"),
        "Case B shows current worktree: {stdout}"
    );
    assert!(
        stdout.contains("2 other active worktrees"),
        "both linked worktrees counted as other: {stdout}"
    );
    assert!(
        !stdout.contains("main:"),
        "Case B omits the separate main location line: {stdout}"
    );

    // Verify proper nested list layout for Case B.
    let lines: Vec<&str> = stdout.lines().collect();
    assert!(
        lines.iter().any(|l| l.starts_with("- Current Worktree:")),
        "Current Worktree heading is a top-level bullet: {stdout}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("  - you are in the")),
        "current worktree details are nested bullets: {stdout}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("- Other Worktrees:")),
        "Other Worktrees heading is a top-level bullet: {stdout}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("  - there are")),
        "other worktree count is a nested bullet: {stdout}"
    );
    assert!(
        !lines.iter().any(|l| l.starts_with("-   -")),
        "no double-bulleted literal prefixes: {stdout}"
    );
}

/// Default JSON computes ahead/behind only for the current worktree; a
/// divergent *non-current* worktree reports `ahead == 0` (not computed).
/// `--refresh-remotes` (full detail) restores its real ahead-count.
#[test]
fn test_git_status_json_worktree_ahead_is_lazy_by_default() {
    let (_dir, repo, _even, _ahead) = create_test_repo_with_two_worktrees();

    let read_ahead = |args: &[&str]| -> u64 {
        let assert = common::owned_sniff_command().args(args).assert().success();
        let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
        let json: Value = serde_json::from_str(stdout.trim())
            .unwrap_or_else(|e| panic!("not JSON: {e}\n{stdout}"));
        json["worktrees"]["ahead-wt"]["ahead"]
            .as_u64()
            .unwrap_or_else(|| panic!("missing worktrees.ahead-wt.ahead: {json}"))
    };

    // Default: ahead-wt is not the current worktree, so its ahead-count is
    // skipped and reported as 0 even though it is genuinely one ahead.
    let lazy = read_ahead(&[
        "--base",
        repo.to_str().unwrap(),
        "repo",
        "git-status",
        "--json",
    ]);
    assert_eq!(
        lazy, 0,
        "non-current worktree ahead must be lazy (0) by default"
    );

    // Full detail (deep) computes it: ahead-wt is one ahead of main.
    let eager = read_ahead(&[
        "--base",
        repo.to_str().unwrap(),
        "repo",
        "git-status",
        "--json",
        "--refresh-remotes",
    ]);
    assert_eq!(eager, 1, "full detail restores the real ahead-count");
}

/// Text and JSON must agree on which worktree is current.
#[test]
fn test_git_status_text_and_json_agree_on_current_worktree() {
    let (_dir, _repo, _even, ahead) = create_test_repo_with_two_worktrees();
    let base = ahead.to_str().unwrap();

    let json_assert = common::owned_sniff_command()
        .args(["--base", base, "repo", "git-status", "--json"])
        .assert()
        .success();
    let json_out = String::from_utf8(json_assert.get_output().stdout.clone()).unwrap();
    let json: Value = serde_json::from_str(json_out.trim()).unwrap();

    let current: Vec<&str> = json["worktrees"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, v)| v["is_current"].as_bool() == Some(true))
        .map(|(k, _)| k.as_str())
        .collect();
    assert_eq!(
        current,
        vec!["ahead-wt"],
        "JSON marks exactly the running worktree as current: {json}"
    );

    let text_assert = common::owned_sniff_command()
        .args(["--base", base, "repo", "git-status", "--plain"])
        .assert()
        .success();
    let text = String::from_utf8(text_assert.get_output().stdout.clone()).unwrap();
    assert!(
        text.contains("ahead-wt"),
        "text names the same current worktree: {text}"
    );
}

#[test]
fn test_repo_worktree_inside_linked_worktree_returns_name() {
    let (_dir, _repo_path, worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            worktree_path.to_str().unwrap(),
            "repo",
            "worktree",
        ])
        .assert()
        .success()
        .code(0);

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert_eq!(stdout.trim(), "my-worktree");
}

#[test]
fn test_repo_worktree_inside_main_worktree_exits_1() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args(["--base", repo_path.to_str().unwrap(), "repo", "worktree"])
        .assert()
        .failure()
        .code(1);

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert_eq!(stdout, "");
}

#[test]
fn test_repo_worktree_no_error_exits_0() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktree",
            "--no-error",
        ])
        .assert()
        .success()
        .code(0);
}

#[test]
fn test_repo_worktree_on_error_to_stderr() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktree",
            "--on-error",
            "Not in a worktree",
            "--plain",
        ])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Not in a worktree"));
}

#[test]
fn test_repo_worktree_json_success() {
    let (_dir, _repo_path, worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            worktree_path.to_str().unwrap(),
            "repo",
            "worktree",
            "--json",
        ])
        .assert()
        .success()
        .code(0);

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["worktree"], Value::String("my-worktree".to_string()));
}

#[test]
fn test_repo_worktree_json_failure_no_error() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktree",
            "--json",
            "--no-error",
        ])
        .assert()
        .success()
        .code(0);

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["worktree"], Value::Null);
}

#[test]
fn test_repo_worktree_verbose_includes_path() {
    let (_dir, _repo_path, worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            worktree_path.to_str().unwrap(),
            "repo",
            "worktree",
            "-v",
        ])
        .assert()
        .success()
        .code(0);

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let trimmed = stdout.trim();
    assert!(trimmed.starts_with("my-worktree ["));
    assert!(trimmed.ends_with("]"));
    let expected_path = biscuit_file::to_forward_slash_string(
        &std::fs::canonicalize(worktree_path).expect("canonical worktree path"),
    );
    assert!(trimmed.contains(&expected_path));
}

#[test]
fn test_repo_worktree_help_mentions_subcommand() {
    common::owned_sniff_command()
        .args(["repo", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("worktree"));
}

// ============================================================================
// Phase 3 — `repo worktrees` CLI integration tests
// ============================================================================

#[test]
fn test_repo_worktrees_default_output() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args(["--base", repo_path.to_str().unwrap(), "repo", "worktrees"])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines.len(),
        2,
        "expected main + 1 linked worktree: {stdout}"
    );
    assert!(
        lines.iter().any(|l| l.contains("my-worktree")),
        "should list linked worktree: {stdout}"
    );
    // No worktree line may begin with whitespace; non-current entries are
    // unprefixed, current entries use a "* " marker.
    for line in &lines {
        assert!(
            !line.starts_with(' '),
            "worktree line must not start with a space: {line:?}"
        );
    }

    // The default output must be byte-identical to `--list`.
    let list = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "--list",
        ])
        .assert()
        .success();
    let list_stdout = String::from_utf8(list.get_output().stdout.clone()).unwrap();
    assert_eq!(
        stdout, list_stdout,
        "default output must match `--list` output"
    );
}

#[test]
fn test_repo_worktrees_md_output() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "--md",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    for line in stdout.trim().lines() {
        assert!(
            line.starts_with("- "),
            "md output should start with '- ': {line}"
        );
    }
}

#[test]
fn test_repo_worktrees_list_output() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "--list",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let lines: Vec<&str> = stdout.trim().lines().collect();
    for line in &lines {
        assert!(
            !line.starts_with("- "),
            "list output should not use markdown bullets: {line}"
        );
    }
    assert!(
        lines.iter().any(|l| l.contains("my-worktree")),
        "list should contain worktree name: {stdout}"
    );
}

#[test]
fn test_repo_worktrees_csv_output() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "--csv",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let trimmed = stdout.trim();
    assert!(
        trimmed.contains("my-worktree"),
        "csv should contain worktree name: {stdout}"
    );
    assert!(
        !trimmed.contains('\n'),
        "csv should be single line: {stdout}"
    );
}

#[test]
fn test_repo_worktrees_verbose_output() {
    let (_dir, repo_path, worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "-v",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.contains("my-worktree"),
        "verbose should list worktree name: {stdout}"
    );
    assert!(
        stdout.contains("located at"),
        "verbose should include path: {stdout}"
    );
    let expected_path = biscuit_file::to_forward_slash_string(
        &std::fs::canonicalize(worktree_path).expect("canonical worktree path"),
    );
    assert!(
        stdout.contains(&expected_path),
        "verbose should contain worktree path: {stdout}"
    );
}

#[test]
fn test_repo_worktrees_list_verbose_composes_and_has_no_leading_space() {
    // `-v` must compose with `--list`: metadata is appended, structure stays
    // one-per-line, and no line begins with whitespace. Bare `-v` must be
    // byte-identical to `--list -v`.
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let list_v = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "--list",
            "-v",
            "--plain",
        ])
        .assert()
        .success();
    let list_v_out = String::from_utf8(list_v.get_output().stdout.clone()).unwrap();

    for line in list_v_out.lines() {
        assert!(
            !line.starts_with(' '),
            "verbose list line must not start with a space: {line:?}"
        );
        assert!(
            line.contains("located at"),
            "verbose list line must include metadata: {line:?}"
        );
    }

    let bare_v = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "-v",
            "--plain",
        ])
        .assert()
        .success();
    let bare_v_out = String::from_utf8(bare_v.get_output().stdout.clone()).unwrap();
    assert_eq!(bare_v_out, list_v_out, "bare `-v` must match `--list -v`");
}

#[test]
fn test_repo_worktrees_md_verbose_keeps_bullet_and_metadata() {
    // `--md -v` must keep the markdown bullet AND append metadata.
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "--md",
            "-v",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    for line in stdout.lines() {
        assert!(
            line.starts_with("- "),
            "md verbose line must start with '- ': {line:?}"
        );
        assert!(
            line.contains("located at"),
            "md verbose line must include metadata: {line:?}"
        );
    }
}

#[test]
fn test_repo_worktrees_csv_verbose_single_line_with_metadata() {
    // `--csv -v` must stay a single comma-separated line and gain metadata.
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "--csv",
            "-v",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert_eq!(
        stdout.trim().lines().count(),
        1,
        "csv verbose must be a single line: {stdout}"
    );
    assert!(
        stdout.contains("located at"),
        "csv verbose must include metadata: {stdout}"
    );
    assert!(
        stdout.contains("my-worktree"),
        "csv verbose must list worktree name: {stdout}"
    );
}

#[test]
fn test_repo_worktrees_json_output() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "--json",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    let arr = value["worktrees"]
        .as_array()
        .expect("worktrees must be array");
    assert_eq!(arr.len(), 2, "expected main + 1 linked worktree");
    assert!(
        arr.iter().any(|w| w["name"] == "my-worktree"),
        "should include linked worktree: {value}"
    );
}

#[test]
fn test_repo_worktrees_plain_verbose_no_escape_codes() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "-v",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        !stdout.contains('\x1b'),
        "plain output must not contain escape codes: {stdout:?}"
    );
    assert!(
        stdout.contains("located at"),
        "plain verbose should still show words: {stdout}"
    );
}

#[test]
fn test_repo_worktrees_current_marker_from_main_worktree() {
    let (_dir, repo_path, _worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .ambient_context(&repo_path)
        .args(["repo", "worktrees"])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let lines: Vec<&str> = stdout.trim().lines().collect();
    let current_line = lines
        .iter()
        .find(|l| l.starts_with("* "))
        .expect("should have a current marker line");
    assert!(
        current_line.contains(repo_path.file_name().unwrap().to_str().unwrap()),
        "current marker should be on main worktree: {stdout}"
    );
}

#[test]
fn test_repo_worktrees_current_marker_from_linked_worktree() {
    let (_dir, _repo_path, worktree_path) = create_test_repo_with_worktree();

    let assert = common::owned_sniff_command()
        .ambient_context(&worktree_path)
        .args(["repo", "worktrees"])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    let lines: Vec<&str> = stdout.trim().lines().collect();
    let current_line = lines
        .iter()
        .find(|l| l.starts_with("* "))
        .expect("should have a current marker line");
    assert!(
        current_line.contains("my-worktree"),
        "current marker should be on linked worktree: {stdout}"
    );
}

#[test]
fn test_repo_worktrees_detached_head() {
    let (_dir, repo_path) = create_test_repo();
    let repo = git2::Repository::open(&repo_path).unwrap();

    let worktree_path = repo_path.join("detached-wt");
    let _wt = repo.worktree("detached-wt", &worktree_path, None).unwrap();

    // Detach HEAD in the linked worktree.
    let wt_repo = git2::Repository::open(&worktree_path).unwrap();
    let head_commit = wt_repo.head().unwrap().peel_to_commit().unwrap();
    wt_repo.set_head_detached(head_commit.id()).unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            repo_path.to_str().unwrap(),
            "repo",
            "worktrees",
            "-v",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.contains("detached HEAD"),
        "verbose should show detached HEAD fallback: {stdout}"
    );
}

// ============================================================================
// Phase 5 — `--package` / `--package-area` flag matrix
//
// These tests pin the consistency contract for the new flag pair across the
// `repo` subcommand surface:
//
// 1. `--package` returns exactly one package.
// 2. `--package-area homelab` matches both `homelab` and `homelab/server`
//    (case-insensitive prefix semantics).
// 3. `--package` AND `--package-area` overlapping → success.
// 4. `--package` AND `--package-area` non-overlapping → hard error citing
//    the package's real area.
// 5. Unknown `--package` → error names valid package list.
// 6. Unknown `--package-area` → error names valid area list.
// 7. Positional `filter` plus `--package` → AND of both.
// 8. `-p` short flag works on `FileListArgs`-based commands.
// 9. `git-status -p <area-name>` no longer falls back to area matching —
//    must hard-error.
// ============================================================================

/// Build a monorepo with three areas where two share a common prefix
/// (`homelab` and `homelab/server`) and one is wholly distinct (`sniff`).
///
/// Layout:
///
/// - `homelab/lib`        → area `homelab`,        name `homelab-lib`
/// - `homelab/server/srv` → area `homelab/server`, name `homelab-srv`
/// - `sniff/cli`          → area `sniff`,          name `sniff-detection-cli`
fn create_cli_monorepo_with_nested_areas() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();

    let mut config = repo.config().unwrap();
    config.set_str("user.email", "test@test.com").unwrap();
    config.set_str("user.name", "Test").unwrap();

    std::fs::write(
        dir.path().join("Cargo.toml"),
        r#"[workspace]
members = ["homelab/lib", "homelab/server/srv", "sniff/cli"]
"#,
    )
    .unwrap();

    let members = [
        ("homelab/lib", "homelab-lib"),
        ("homelab/server/srv", "homelab-srv"),
        ("sniff/cli", "sniff-detection-cli"),
    ];
    for (rel, name) in &members {
        let pkg = dir.path().join(rel);
        std::fs::create_dir_all(pkg.join("src")).unwrap();
        std::fs::write(
            pkg.join("Cargo.toml"),
            format!(
                r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2024"
"#
            ),
        )
        .unwrap();
        std::fs::write(pkg.join("src/lib.rs"), "pub fn entry() {}").unwrap();
    }

    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let sig = repo.signature().unwrap();
    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    repo.commit(
        Some("HEAD"),
        &sig,
        &sig,
        "initial nested-area monorepo",
        &tree,
        &[],
    )
    .unwrap();

    let path = dir.path().to_path_buf();
    (dir, path)
}

/// Spec §6.1 — `--package` returns exactly one package.
#[test]
fn test_repo_package_flag_returns_single_package() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--package",
            "sniff-detection-cli",
            "--list",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "sniff-detection-cli");
}

/// Spec §6.2 — `--package-area homelab` matches both `homelab` and
/// `homelab/server` packages via prefix semantics.
#[test]
fn test_repo_package_area_flag_uses_prefix_semantics() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--package-area",
            "homelab",
            "--list",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let mut names: Vec<&str> = stdout.trim().lines().collect();
    names.sort();
    assert_eq!(names, vec!["homelab-lib", "homelab-srv"]);
}

/// Spec §6.3 — `--package` AND `--package-area` overlap → intersection,
/// returns the package itself.
#[test]
fn test_repo_package_and_area_flags_overlap_succeeds() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--package",
            "homelab-srv",
            "--package-area",
            "homelab",
            "--list",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "homelab-srv");
}

/// Spec §6.4 — `--package` AND `--package-area` non-overlapping → hard error
/// naming the package's real area and the requested area.
#[test]
fn test_repo_package_and_area_flags_non_overlap_errors() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--package",
            "sniff-detection-cli",
            "--package-area",
            "homelab",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("sniff-detection-cli"),
        "intersection error must name the package, got:\n{stderr}"
    );
    assert!(
        stderr.contains("sniff"),
        "intersection error must name the package's real area, got:\n{stderr}"
    );
    assert!(
        stderr.contains("homelab"),
        "intersection error must name the requested area, got:\n{stderr}"
    );
}

/// Spec §6.5 — Unknown `--package` → error lists valid package names.
#[test]
fn test_repo_unknown_package_errors_with_valid_list() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--package",
            "no-such-pkg",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("no-such-pkg"),
        "error must name the unknown package, got:\n{stderr}"
    );
    assert!(
        stderr.contains("Valid package names"),
        "error must mention valid package names, got:\n{stderr}"
    );
    assert!(
        stderr.contains("sniff-detection-cli") && stderr.contains("homelab-lib"),
        "error must list the actual valid package names, got:\n{stderr}"
    );
}

/// Spec §6.6 — Unknown `--package-area` → error lists valid package areas.
#[test]
fn test_repo_unknown_package_area_errors_with_valid_list() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "--package-area",
            "no-such-area",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("no-such-area"),
        "error must name the unknown area, got:\n{stderr}"
    );
    assert!(
        stderr.contains("Valid package areas"),
        "error must mention valid package areas, got:\n{stderr}"
    );
    assert!(
        stderr.contains("sniff") && stderr.contains("homelab"),
        "error must list the actual valid areas, got:\n{stderr}"
    );
}

/// Spec §6.7 — Positional `filter` plus `--package` are AND-combined.
///
/// `homelab-lib` and `homelab-srv` are both in areas starting with `homelab`,
/// so the positional `@homelab` filter selects both. The `--package` flag
/// then narrows to the single named package.
#[test]
fn test_repo_positional_filter_and_package_flag_combine() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "packages",
            "@homelab",
            "--package",
            "homelab-lib",
            "--list",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "homelab-lib");
}

/// Spec §6.8 — `-p` short flag works on a `FileListArgs`-based command.
///
/// Stage and modify a file under `sniff/cli` so `dirty-files` has something
/// to report, then verify `-p sniff-detection-cli` scopes the result to that package.
#[test]
fn test_repo_dirty_files_short_p_flag_scopes_to_package() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    // Mark the sniff-detection-cli source file dirty (untracked modification of an
    // already-tracked file).
    std::fs::write(
        path.join("sniff/cli/src/lib.rs"),
        "pub fn entry() { let _x = 1; }",
    )
    .unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "dirty-files",
            "-p",
            "sniff-detection-cli",
            "--list",
            "--plain",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.contains("sniff/cli"),
        "scoped dirty-files must include the sniff/cli path, got:\n{stdout}"
    );
    assert!(
        !stdout.contains("homelab/"),
        "scoped dirty-files must not include unrelated areas, got:\n{stdout}"
    );
}

/// Spec §6.9 — Regression guard: `git-status -p <area-name>` (a real area
/// that is **not** a package name) must hard-error rather than fall back to
/// area matching.
#[test]
fn test_repo_git_status_package_with_area_name_errors() {
    let (_dir, path) = create_cli_monorepo_with_nested_areas();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "git-status",
            "-p",
            "homelab",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stderr.contains("homelab"),
        "error must name the rejected input, got:\n{stderr}"
    );
    assert!(
        stderr.contains("Valid package names"),
        "error must list valid package names (not areas), got:\n{stderr}"
    );
}

/// A root package (Cargo member `"."`) selects the whole repository, not the
/// `"/"` prefix that matches no repository-relative path.
#[test]
fn test_repo_git_status_root_package_keeps_history_and_changes() {
    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("user.email", "test@test.com").unwrap();
    config.set_str("user.name", "Test").unwrap();
    std::fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"root-app\"\nversion = \"0.1.0\"\n\n[workspace]\nmembers = [\".\", \"area/member\"]\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/lib.rs"), "pub fn original() {}\n").unwrap();
    std::fs::create_dir_all(dir.path().join("area/member/src")).unwrap();
    std::fs::write(
        dir.path().join("area/member/Cargo.toml"),
        "[package]\nname = \"member\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("area/member/src/lib.rs"), "pub fn original() {}\n").unwrap();
    let mut index = repo.index().unwrap();
    index
        .add_all(["*"].iter(), git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let sig = repo.signature().unwrap();
    let initial = repo
        .commit(Some("HEAD"), &sig, &sig, "initial", &tree, &[])
        .unwrap()
        .to_string();
    std::fs::write(dir.path().join("src/lib.rs"), "pub fn changed() {}\n").unwrap();

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            dir.path().to_str().unwrap(),
            "--json",
            "repo",
            "git-status",
            "-p",
            "root-app",
        ])
        .assert()
        .success();

    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    let recent: Vec<&str> = value["recent"]
        .as_array()
        .unwrap()
        .iter()
        .map(|commit| commit["sha"].as_str().unwrap())
        .collect();
    assert_eq!(recent, [initial.as_str()]);
    let changes: Vec<&str> = value["file_changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["path"].as_str().unwrap())
        .collect();
    assert_eq!(changes, ["src/lib.rs"]);
    assert_eq!(value["status"]["is_dirty"], Value::Bool(true));
}

// ============================================================================
// `repo area` Subcommand
// ============================================================================
//
// `sniff repo area` returns a single "area" name combining the notions of
// "package" and "package-area": package name when inside a package, else the
// surrounding area string (or "root").

#[test]
fn test_repo_area_inside_package_returns_package_name() {
    let (_dir, path) = create_cli_monorepo();
    let inside_pkg_a = path.join("pkg-a/lib/src");
    let assert = common::owned_sniff_command()
        .args(["--base", inside_pkg_a.to_str().unwrap(), "repo", "area"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-a");
}

#[test]
fn test_repo_area_at_area_dir_returns_area_name() {
    let (_dir, path) = create_cli_monorepo();
    let area_dir = path.join("pkg-a");
    let assert = common::owned_sniff_command()
        .args(["--base", area_dir.to_str().unwrap(), "repo", "area"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert_eq!(stdout.trim(), "pkg-a");
}

#[test]
fn test_repo_area_json_emits_name_outcome() {
    let (_dir, path) = create_cli_monorepo();
    let inside_pkg_b = path.join("pkg-b/lib");
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            inside_pkg_b.to_str().unwrap(),
            "--json",
            "repo",
            "area",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let value: Value = serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("stdout was not JSON: {e}\n---\n{stdout}\n---"));
    assert_eq!(value["name"], Value::String("pkg-b".to_string()));
}

#[test]
fn test_repo_area_non_monorepo_repo_silent_failure() {
    let (_dir, path) = create_test_repo();
    let assert = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "area"])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(stdout.is_empty(), "stdout must be empty, got: {stdout:?}");
    assert!(
        stderr.is_empty(),
        "stderr must be empty without --verbose, got: {stderr:?}"
    );
}

#[test]
fn test_repo_area_non_monorepo_verbose_message_on_stderr() {
    let (_dir, path) = create_test_repo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "--verbose",
            "--plain",
            "repo",
            "area",
        ])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(stdout.is_empty(), "stdout must be empty, got: {stdout:?}");
    assert!(
        stderr.contains("you are in a repo but not a monorepo"),
        "verbose stderr must explain not-a-monorepo, got: {stderr:?}"
    );
}

#[test]
fn test_repo_area_not_in_repo_verbose_message_on_stderr() {
    let dir = tempfile::tempdir().unwrap();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            dir.path().to_str().unwrap(),
            "--verbose",
            "--plain",
            "repo",
            "area",
        ])
        .assert()
        .failure();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(stdout.is_empty(), "stdout must be empty, got: {stdout:?}");
    assert!(
        stderr.contains("you are not in a repo"),
        "verbose stderr must explain not-in-repo, got: {stderr:?}"
    );
}

#[test]
fn test_repo_area_no_error_zero_exit_when_no_monorepo() {
    let (_dir, path) = create_test_repo();
    common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "repo",
            "area",
            "--no-error",
        ])
        .assert()
        .success();
}

#[test]
fn test_repo_area_on_error_prints_message_to_stdout() {
    let (_dir, path) = create_test_repo();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            path.to_str().unwrap(),
            "--plain",
            "repo",
            "area",
            "--no-error",
            "--on-error",
            "n/a",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    assert!(
        stdout.contains("n/a"),
        "--on-error message must reach stdout, got: {stdout:?}"
    );
}

#[test]
fn test_repo_git_status_outside_git_repo_is_graceful() {
    let dir = tempfile::tempdir().unwrap();
    let assert = common::owned_sniff_command()
        .args([
            "--base",
            dir.path().to_str().unwrap(),
            "--plain",
            "repo",
            "git-status",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    assert!(
        stdout.is_empty(),
        "git-status outside a repo should produce no stdout, got: {stdout:?}"
    );
    assert!(
        stderr.is_empty(),
        "git-status outside a repo should produce no stderr, got: {stderr:?}"
    );
}

// ─── merged from feat/dark-fixes: package-area root sentinel ────────────────

#[test]
fn test_repo_area_at_repo_root_prints_an_empty_area() {
    let (_dir, path) = create_cli_monorepo();
    let assert = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "repo", "area"])
        .assert()
        .success();
    // The empty area is still a result: an empty line and exit 0, distinct
    // from the non-monorepo "no results" exit 1.
    assert_eq!(String::from_utf8_lossy(&assert.get_output().stdout), "\n");

    let assert = common::owned_sniff_command()
        .args(["--base", path.to_str().unwrap(), "--json", "repo", "area"])
        .assert()
        .success();
    let value: Value = serde_json::from_slice(&assert.get_output().stdout).unwrap();
    assert_eq!(value["name"], Value::String(String::new()));
}

/// A monorepo with a top-level package (`top`), a package inside a real area
/// named `root` (`root/lib`), and an ordinary area (`pkg-a/lib`).
fn create_cli_monorepo_with_top_level_and_root_named_area() -> (tempfile::TempDir, PathBuf) {
    let (dir, path) = create_cli_monorepo();
    std::fs::write(
        path.join("Cargo.toml"),
        "[workspace]\nmembers = [\"pkg-a/lib\", \"pkg-b/lib\", \"root/lib\", \"top\"]\n",
    )
    .unwrap();
    for (dir_name, name) in [("root/lib", "root-lib"), ("top", "top")] {
        let pkg = path.join(dir_name);
        std::fs::create_dir_all(pkg.join("src")).unwrap();
        std::fs::write(
            pkg.join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        )
        .unwrap();
        std::fs::write(pkg.join("src/lib.rs"), "pub fn f() {}").unwrap();
    }
    (dir, path)
}

fn sniff_stdout(base: &Path, args: &[&str]) -> (String, Option<i32>) {
    let output = common::owned_sniff_command()
        .args(["--base", base.to_str().unwrap()])
        .args(args)
        .output()
        .expect("failed to run sniff");
    (
        String::from_utf8_lossy(&output.stdout).into_owned(),
        output.status.code(),
    )
}

#[test]
fn test_repo_scope_projections_use_the_empty_top_level_area() {
    let (_dir, path) = create_cli_monorepo_with_top_level_and_root_named_area();

    // Inside a top-level package: the area is the package, the package area is
    // empty (a no-result), and no synthetic `root` appears anywhere.
    let top = path.join("top/src");
    assert_eq!(sniff_stdout(&top, &["repo", "area"]), ("top\n".to_string(), Some(0)));
    let (stdout, code) = sniff_stdout(&top, &["repo", "package-area"]);
    assert_eq!(code, Some(1), "an empty package area is no result: {stdout}");
    assert!(!stdout.contains("root"), "{stdout}");
    let (stdout, _) = sniff_stdout(&top, &["--json", "repo", "package-area"]);
    let value: Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(value["name"], Value::String(String::new()));
    let (stdout, _) = sniff_stdout(&top, &["--json", "repo", "package-area-root"]);
    let value: Value = serde_json::from_str(stdout.trim()).unwrap();
    assert_eq!(value["root"], Value::String(String::new()));

    // The aggregate projection carries the semantic empty strings.
    let (stdout, code) = sniff_stdout(&top, &["--json", "repo"]);
    assert_eq!(code, Some(0), "{stdout}");
    let value: Value = serde_json::from_str(stdout.trim()).unwrap();
    let context = value
        .as_object()
        .and_then(|root| root.values().find_map(|v| v.get("package_area_root").map(|_| v)))
        .unwrap_or_else(|| panic!("aggregate context missing:\n{stdout}"));
    assert_eq!(context["area"], "top");
    assert_eq!(context["package_area"], "");
    assert_eq!(context["package_area_root"], "");

    // A real area named `root` is an ordinary area.
    let root_area = path.join("root");
    assert_eq!(
        sniff_stdout(&root_area, &["repo", "area"]),
        ("root\n".to_string(), Some(0))
    );
    assert_eq!(
        sniff_stdout(&path.join("root/lib/src"), &["repo", "package-area"]),
        ("root\n".to_string(), Some(0))
    );
    let (stdout, _) = sniff_stdout(&root_area, &["--json", "repo", "package-area-root"]);
    let value: Value = serde_json::from_str(stdout.trim()).unwrap();
    assert!(
        value["root"].as_str().unwrap().replace('\\', "/").ends_with("/root"),
        "{stdout}"
    );

    // Listings label the empty area at render time only; JSON keeps it empty.
    let (stdout, _) = sniff_stdout(&path, &["repo", "package-areas", "--list", "--plain"]);
    let mut listed: Vec<&str> = stdout.lines().collect();
    listed.sort_unstable();
    assert_eq!(listed, vec!["(root)", "pkg-a", "pkg-b", "root"]);
    let (stdout, _) = sniff_stdout(&path, &["--json", "repo", "package-areas"]);
    let value: Value = serde_json::from_str(stdout.trim()).unwrap();
    let mut areas: Vec<&str> = value
        .as_array()
        .unwrap_or_else(|| panic!("package-areas array missing:\n{stdout}"))
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    areas.sort_unstable();
    assert_eq!(areas, vec!["", "pkg-a", "pkg-b", "root"]);
}

// ─── merged from feat/dark-fixes: plain-output parity, ported to `RecentCommits` ──

fn commit_at(repo: &git2::Repository, files: &[(&str, &str)], message: &str, epoch: i64) {
    let root = repo.workdir().unwrap().to_path_buf();
    let mut index = repo.index().unwrap();
    for (file, content) in files {
        let full = root.join(file);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, content).unwrap();
        index.add_path(Path::new(file)).unwrap();
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let sig = git2::Signature::new("Test", "test@test.com", &git2::Time::new(epoch, 0)).unwrap();
    let parent = repo.head().ok().map(|head| head.peel_to_commit().unwrap());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();
    repo.commit(Some("HEAD"), &sig, &sig, message, &tree, &parents)
        .unwrap();
}

/// `sniff repo recent-commits --plain` prints exactly `RecentCommits::to_plain`,
/// and that report is the per-commit `plain_blocks` joined by one blank line.
/// Darkmatter's `ctx.recent_commits` takes the blocks, so this is the parity
/// chain that keeps its array elements byte-equal to the CLI's output.
#[test]
fn test_repo_recent_commits_plain_is_the_joined_per_commit_blocks() {
    use sniff::filesystem::git::{GitRepo, RecentCommits, RecentCommitsOptions};

    let dir = tempfile::tempdir().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    // 2020-02-03T12:00:00Z and later, one hour apart.
    let base = 1_580_731_200;
    commit_at(&repo, &[("a.txt", "a")], "initial", base);
    commit_at(
        &repo,
        &[("src/lib.rs", "pub fn f() {}"), ("README.md", "# r")],
        "feat(core): add f\n\n- adds f\n- documents f",
        base + 3600,
    );
    commit_at(&repo, &[], "chore: empty commit", base + 7200);
    commit_at(&repo, &[("a.txt", "b")], "tweak a", base + 10_800);

    let assert = common::owned_sniff_command()
        .args([
            "--base",
            dir.path().to_str().unwrap(),
            "repo",
            "recent-commits",
            "4",
            "--plain",
        ])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();

    let git = GitRepo::discover(dir.path()).unwrap().unwrap();
    let options = RecentCommitsOptions::new().count(4);
    let set = RecentCommits::collect(&git, &options).unwrap();
    assert_eq!(set.len(), 4);
    let blocks = set.plain_blocks(&options);
    assert_eq!(blocks.len(), 4, "every collected commit has a block; consumers drop empties");
    assert_eq!(set.to_plain(&options), blocks.join("\n"), "blocks are the units of to_plain");
    assert_eq!(stdout, set.to_plain(&options), "the CLI prints to_plain verbatim");
    for block in &blocks {
        assert!(block.starts_with("- ["), "a block opens with its hash: {block:?}");
        assert!(!block.contains("**"), "plain output carries no markup: {block:?}");
    }
}

#[test]
fn package_identity_shipped_manifest_through_cli() {
    let fixture = common::SniffCliFixture::named("sniff-package-identity");
    let root = fixture.cwd();
    std::fs::create_dir_all(root.join("packages/alpha")).unwrap();
    std::fs::write(root.join("package.json"), r#"{"private":true,"workspaces":["packages/*"]}"#).unwrap();
    let shipped = include_str!("../../../lib/tests/fixtures/lockfiles/pnpm-9.15.9/workspace/packages/alpha/package.json");
    for (content, expected) in [(shipped.to_string(), "alpha"), (shipped.replace("\"alpha\"", "\"   \""), "packages/alpha")] {
        std::fs::write(root.join("packages/alpha/package.json"), content).unwrap();
        let output = fixture.command().args(["repo", "structure", "--json"]).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["packages"].as_array().unwrap().len(), 1);
        assert_eq!(value["packages"][0]["name"], expected);
        if expected == "alpha" {
            assert_eq!(value["packages"][0]["name_source"], "manifest");
        } else {
            assert!(value["packages"][0].get("name_source").is_none());
        }
    }
}

/// `repo state --json` reports the working-tree id, and an edit to a tracked
/// file changes it while the clean tree's id is reproducible.
#[test]
fn test_repo_state_json_tracks_working_tree_content() {
    let (_dir, path) = create_test_repo();
    test_commit_file(&path, "src/main.rs", "fn main() {}");

    let state = |path: &std::path::Path| -> serde_json::Value {
        let output = common::owned_sniff_command()
            .args(["--base", path.to_str().unwrap(), "repo", "state", "--json"])
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice(&output.stdout).expect("valid json")
    };

    let clean = state(&path);
    assert_eq!(clean["id"].as_str().map(str::len), Some(16), "{clean}");
    assert_eq!(clean["head"].as_str().map(str::len), Some(40), "{clean}");
    assert_eq!(clean["changed"], serde_json::json!([]));
    assert_eq!(state(&path)["id"], clean["id"], "the same state has the same id");

    std::fs::write(path.join("src/main.rs"), "fn main() { println!(); }").unwrap();
    let edited = state(&path);
    assert_ne!(edited["id"], clean["id"]);
    assert_eq!(edited["changed"][0]["path"], "src/main.rs");
    assert!(edited["changed"][0]["content"].as_str().unwrap().starts_with("file:"));
}
