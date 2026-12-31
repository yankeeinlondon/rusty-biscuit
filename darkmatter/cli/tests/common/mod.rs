#![allow(dead_code)]

pub mod fixture;
pub mod protected_env;
pub mod style;

// Re-exported so a call site keeps saying `common::CliProcessFixture`; the
// definitions live in their own file so this shared module stays near its
// current size (the area's 500-line soft-cap report flags `cli/tests`). Not
// every including binary uses every name yet (Phase 6 migrates callers).
#[allow(unused_imports)]
pub use fixture::{
    ChildEnvironment, CliProcessFixture, ConfigurableCommand, EnvironmentOp, GIT_PLUMBING_VARS,
    MdCommandBuilder, checkout_containment_error, copy_tree, git, helper_command,
    minimal_system_path, write, write_executable,
};
#[allow(unused_imports)]
pub use protected_env::{ProtectedClass, protected_class};

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
    mpsc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// `stderr` with an error block's frame and line wrapping removed, so a
/// phrase the renderer wrapped (a path split at a hyphen) reads as authored.
/// The block wraps at its own width whatever the terminal's, and the wrap
/// point moves with the temporary directory's length on each OS.
pub fn unwrapped(stderr: &str) -> String {
    biscuit_terminal::utils::escape_codes::strip_escape_codes(stderr)
        .lines()
        .map(|line| line.trim_start_matches(['┃', ' ']).trim_end())
        .collect()
}

/// The 1-based `(line, column)` each entry's excerpt marks in `file`, read
/// back out of `source`, the text that file holds.
///
/// An entry names only its file, so this is how a test proves the entry
/// points at the right place: the marked row must be a line of `source` (or
/// the start of one, when the terminal wrapped it) and the column is where the
/// `^` run under it begins.
pub fn shown_sites(stderr: &str, file: &str, source: &str) -> Vec<(usize, usize)> {
    let plain = biscuit_terminal::utils::escape_codes::strip_escape_codes(stderr).replace("\r\n", "\n");
    let rows: Vec<&str> = plain.lines().map(|row| row.trim_start().strip_prefix('┃').unwrap_or("■")).collect();
    let names_file = |row: &str| row.trim().strip_suffix(file).is_some_and(|before| before.is_empty() || before.ends_with('/'));
    let mut sites = Vec::new();
    for (at, _) in rows.iter().enumerate().filter(|(_, row)| names_file(row)) {
        match rows.get(at + 1).copied() {
            None | Some("■") => continue,
            after => assert_eq!(after, Some(""), "a blank bar follows the file:\n{plain}"),
        }
        let entry: Vec<&str> = rows[at + 2..].iter().take_while(|row| **row != "■").copied().collect();
        let marks = |at: usize| entry[at].starts_with(" ▶ ");
        let caret_under = |at: usize| entry.get(at + 1).is_some_and(|row| row.contains('^') && row.trim().trim_matches('^').is_empty());
        let Some(marked) = (0..entry.len()).find(|&at| marks(at) && caret_under(at)).or((0..entry.len()).find(|&at| marks(at))) else {
            continue;
        };
        let text = entry[marked][" ▶ ".len()..].trim_end();
        let lines: Vec<usize> =
            source.lines().enumerate().filter(|(_, line)| line.trim_end().starts_with(text)).map(|(index, _)| index + 1).collect();
        assert_eq!(lines.len(), 1, "the marked row {text:?} is one line of {file}:\n{plain}");
        let caret = entry.get(marked + 1).and_then(|row| row.chars().position(|ch| ch == '^'));
        sites.push((lines[0], caret.unwrap_or_else(|| panic!("no caret under {text:?}:\n{plain}")) - 2));
    }
    sites
}

/// Asserts that an `md schema validate` report marks `source`'s line `line`
/// with a caret run that covers the 1-based character `column`, and that no
/// row writes a position as text.
pub fn assert_report_marks(report: &str, source: &str, line: usize, column: usize) {
    let plain = biscuit_terminal::utils::escape_codes::strip_escape_codes(report).replace("\r\n", "\n");
    let authored = source.lines().nth(line - 1).unwrap_or_default().trim_end();
    let rows: Vec<&str> = plain.lines().collect();
    let marked = rows.iter().enumerate().any(|(at, row)| {
        let Some(indent) = row.chars().position(|ch| ch == '▶').filter(|_| row.trim_start().starts_with('▶')) else { return false };
        let text: String = row.chars().skip(indent + 2).collect();
        let under: Vec<char> = rows.get(at + 1).map(|under| under.chars().collect()).unwrap_or_default();
        text.trim_end() == authored
            && under.iter().all(|ch| matches!(ch, ' ' | '^'))
            && under.get(indent + 1 + column) == Some(&'^')
    });
    assert!(marked, "line {line} ({authored:?}) is marked at column {column}:\n{plain}");
    assert_no_written_position(&plain);
}

/// Asserts that no row of a human report spells a line and column.
pub fn assert_no_written_position(report: &str) {
    for (at, _) in report.match_indices("line ") {
        let number = report[at + "line ".len()..].starts_with(|ch: char| ch.is_ascii_digit());
        assert!(!number, "a position written as text:\n{report}");
    }
    assert!(!report.contains("(at "), "a position written as text:\n{report}");
}

/// The per-file records of one `md schema validate --output json` report.
pub fn schema_validate_records(stdout: &[u8]) -> Vec<serde_json::Value> {
    let text = String::from_utf8_lossy(stdout);
    let report: serde_json::Value =
        serde_json::from_str(text.trim()).unwrap_or_else(|error| panic!("one JSON report ({error}): {text}"));
    report["files"].as_array().unwrap_or_else(|| panic!("the report has no `files` array: {text}")).clone()
}

/// The only per-file record of one `md schema validate --output json` report.
pub fn schema_validate_record(stdout: &[u8]) -> serde_json::Value {
    let mut records = schema_validate_records(stdout);
    assert_eq!(records.len(), 1, "one file record: {}", String::from_utf8_lossy(stdout));
    records.remove(0)
}

pub fn md_file(content: &str) -> tempfile::NamedTempFile {
    let mut tmp = tempfile::NamedTempFile::new().unwrap();
    write!(tmp, "{}", content).unwrap();
    tmp
}

pub struct MockHttpResponse {
    pub status: u16,
    /// The response body; for a `302`, the `Location` header instead (the
    /// body is then empty).
    pub body: &'static str,
    pub cache_control: Option<&'static str>,
}

pub struct MockHttpServer {
    base_url: String,
    requests: Arc<AtomicUsize>,
    request_messages: Arc<Mutex<Vec<String>>>,
    shutdown: Option<mpsc::Sender<()>>,
    worker: Option<JoinHandle<()>>,
}

/// The worker checks for shutdown every 10 ms. The larger public bound allows
/// one in-flight request read to hit its 1 s I/O timeout before the worker
/// joins on a contended CI host.
pub const MOCK_HTTP_SHUTDOWN_BOUND: Duration = Duration::from_secs(2);

impl MockHttpServer {
    pub fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    pub fn request_count(&self) -> usize {
        self.requests.load(Ordering::SeqCst)
    }

    pub fn requests(&self) -> Vec<String> {
        self.request_messages.lock().unwrap().clone()
    }

    pub fn shutdown(mut self) {
        self.stop_worker().expect("mock HTTP worker panicked");
    }

    fn stop_worker(&mut self) -> thread::Result<()> {
        if let Some(shutdown) = self.shutdown.take() {
            let _ = shutdown.send(());
        }
        if let Some(worker) = self.worker.take() {
            worker.join()?;
        }
        Ok(())
    }
}

impl Drop for MockHttpServer {
    fn drop(&mut self) {
        let _ = self.stop_worker();
    }
}

pub fn mock_http_server(responses: Vec<MockHttpResponse>) -> MockHttpServer {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let request_count = Arc::clone(&requests);
    let request_messages = Arc::new(Mutex::new(Vec::new()));
    let captured_requests = Arc::clone(&request_messages);
    let (shutdown_tx, shutdown_rx) = mpsc::channel();
    listener.set_nonblocking(true).unwrap();

    let worker = thread::spawn(move || {
        let mut responses = VecDeque::from(responses);
        while !responses.is_empty() {
            if shutdown_rx.try_recv().is_ok() {
                break;
            }
            let (mut stream, _) = match listener.accept() {
                Ok(connection) => connection,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10));
                    continue;
                }
                Err(_) => break,
            };
            let response = responses.pop_front().unwrap();
            // Accepted sockets can inherit the listener's nonblocking mode.
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();

            let mut request = Vec::new();
            let mut buf = [0_u8; 1024];
            while request.len() < 16 * 1024 {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(read) => {
                        request.extend_from_slice(&buf[..read]);
                        if request.windows(4).any(|window| window == b"\r\n\r\n") {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            captured_requests
                .lock()
                .unwrap()
                .push(String::from_utf8_lossy(&request).into_owned());
            request_count.fetch_add(1, Ordering::SeqCst);

            let status_text = match response.status {
                200 => "OK",
                302 => "Found",
                304 => "Not Modified",
                500 => "Internal Server Error",
                _ => "OK",
            };
            let (body, location) =
                if response.status == 302 { ("", Some(response.body)) } else { (response.body, None) };
            let mut headers = format!(
                "HTTP/1.1 {} {}\r\nContent-Length: {}\r\n",
                response.status,
                status_text,
                body.len()
            );
            if let Some(location) = location {
                headers.push_str(&format!("Location: {location}\r\n"));
            }
            if let Some(cache_control) = response.cache_control {
                headers.push_str(&format!("Cache-Control: {cache_control}\r\n"));
            }
            headers.push_str("\r\n");
            let _ = stream.write_all(headers.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        }
    });

    MockHttpServer {
        base_url: format!("http://{addr}"),
        requests,
        request_messages,
        shutdown: Some(shutdown_tx),
        worker: Some(worker),
    }
}

/// Baseline JSON fixture comparison helpers.
///
/// These helpers load the byte-for-byte reference JSON fixtures captured
/// for `md validate refs --json` and `md graph --json` (the public
/// library serde shape pinned during the CLI Atheist feature) and
/// normalize away environment-specific values (temp directory paths and
/// the FNV-1a reference-id hashes that derive from them) so tests can
/// compare the structure of CLI JSON output against the captured
/// baselines without depending on a specific temp-directory location.
///
/// `md validate refs --json` and `md graph --json` share a single
/// library serde contract: `ReferenceValidationReport` serializes via
/// its `Serialize` impl (review-2 finding #2 closed the last
/// CLI-local JSON drift). The baseline fixtures pin that contract.
pub mod baseline {
    use std::path::PathBuf;

    /// Returns the directory holding the baseline JSON fixtures.
    pub fn dir() -> PathBuf {
        let features_dir = biscuit_test_harness::manifest_dir!()
            .join("..")
            .join("features");
        let active = features_dir
            .join("2026-06-17-cli-atheist")
            .join("baseline")
            .join("json");
        if active.exists() {
            return active;
        }

        features_dir
            .join("_completed")
            .join("2026-06-17-cli-atheist")
            .join("baseline")
            .join("json")
    }

    /// Loads and parses a baseline JSON fixture by filename (e.g.
    /// `"validate_refs_local.json"`).
    pub fn load_json(name: &str) -> serde_json::Value {
        let path = dir().join(name);
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("failed to read baseline {}: {}", path.display(), e));
        serde_json::from_str(&content)
            .unwrap_or_else(|e| panic!("failed to parse baseline {}: {}", path.display(), e))
    }

    /// Normalizes a JSON value for byte-for-byte comparison by replacing
    /// environment-specific values with stable placeholders.
    ///
    /// - Every string in `paths_to_redact` is replaced with `<TMP>` (used
    ///   for both the raw temp-dir path and its canonicalized form).
    /// - Any `reference_id`-shaped string (`<16-hex>:<digits>:<digits>`)
    ///   has its hash prefix replaced with `<HASH>` so that
    ///   path-dependent FNV-1a hashes do not affect the comparison.
    pub fn normalize(value: serde_json::Value, paths_to_redact: &[&str]) -> serde_json::Value {
        match value {
            serde_json::Value::String(s) => {
                serde_json::Value::String(normalize_string(&s, paths_to_redact))
            }
            serde_json::Value::Array(items) => serde_json::Value::Array(
                items
                    .into_iter()
                    .map(|v| normalize(v, paths_to_redact))
                    .collect(),
            ),
            serde_json::Value::Object(map) => serde_json::Value::Object(
                map.into_iter()
                    .map(|(k, v)| (k, normalize(v, paths_to_redact)))
                    .collect(),
            ),
            other => other,
        }
    }

    fn normalize_string(s: &str, paths_to_redact: &[&str]) -> String {
        // Reference IDs have the shape `<16-hex>:<digits>:<digits>`. The
        // hex prefix is the FNV-1a hash of the source-file path, which is
        // not stable across temp directories.
        let mut parts = s.splitn(3, ':');
        let (first, second, third) = (parts.next(), parts.next(), parts.next());
        if let (Some(first), Some(second), Some(third)) = (first, second, third)
            && first.len() == 16
            && !first.is_empty()
            && first.bytes().all(|b| b.is_ascii_hexdigit())
            && !second.is_empty()
            && second.bytes().all(|b| b.is_ascii_digit())
            && !third.is_empty()
            && third.bytes().all(|b| b.is_ascii_digit())
        {
            return format!("<HASH>:{second}:{third}");
        }

        let mut result = s.to_string();
        for path in paths_to_redact {
            if !path.is_empty() {
                result = result.replace(path, "<TMP>");
            }
        }
        if result.contains("<TMP>") {
            result = result.replace('\\', "/");
        }
        result
    }

    /// Produces the path strings that must be redacted when comparing
    /// against a baseline: both the raw temp dir and its canonicalized
    /// form (macOS resolves `/tmp` → `/private/tmp`), plus the original
    /// baseline paths used during fixture capture.
    pub fn paths_to_redact(temp_dir: &std::path::Path) -> Vec<String> {
        let mut paths = Vec::new();
        let raw = temp_dir.to_string_lossy().to_string();
        if !raw.is_empty() {
            paths.push(raw);
        }
        if let Ok(canon) = biscuit_file::canonicalize_simplified(temp_dir) {
            let canon_str = canon.to_string_lossy().to_string();
            if !canon_str.is_empty() {
                paths.push(canon_str);
            }
        }
        // The baseline fixtures were captured under `/tmp/dm-baseline`
        // (and its macOS canonical form `/private/tmp/dm-baseline`).
        // Redact both so the baseline side normalizes to `<TMP>` too.
        paths.push("/tmp/dm-baseline".to_string());
        paths.push("/private/tmp/dm-baseline".to_string());

        // Redact longest paths first. `normalize_string` replaces substrings in
        // order, so a shorter path that is a prefix of a longer one (e.g.
        // `/tmp/dm-baseline` inside `/private/tmp/dm-baseline`, or a raw temp
        // dir inside its `/private`-canonicalized form) would otherwise match
        // first and leave a stray `/private` prefix. That artifact happens to
        // align with macOS's canonicalized temp paths, so the mismatch is
        // invisible on macOS but fails on Linux (`<TMP>/x` vs `/private<TMP>/x`).
        paths.sort_by_key(|p| std::cmp::Reverse(p.len()));
        paths
    }
}

pub mod layout {
    use darkmatter::layout::{DarkmatterPage, PageComponent};
    use renderable::layout::{Alignment, Edges, Length, TargetValue, Width};

    /// The page `md` builds for `args`' setters on a 120-column terminal, for a
    /// document with no `style:` of its own.
    pub fn resolved_page(args: &[&str]) -> DarkmatterPage {
        super::style::styled_page("# Doc\n", args, 120)
    }

    pub fn tv_cells(tv: &TargetValue<Length>) -> u16 {
        match tv {
            TargetValue::Universal(Length::Ch(n)) => u16::try_from(*n).unwrap_or(u16::MAX),
            _ => 0,
        }
    }

    pub fn alignment_for(page: &DarkmatterPage, component: PageComponent) -> Alignment {
        page.component_policy(component)
            .map(|p| p.layout.alignment)
            .unwrap_or_default()
    }

    #[derive(Debug, PartialEq)]
    pub enum TestFill {
        Full,
        Pad(Length),
        Indent(Length),
        Max(Length),
        Explicit(Length),
    }

    pub fn fill_for(page: &DarkmatterPage, component: PageComponent) -> TestFill {
        match page.component_policy(component) {
            None => TestFill::Full,
            Some(p) => {
                let l = &p.layout;
                // A style's `padding: 0` lowers to zero cells, the old fill's
                // reset to `Length::Zero`: both are no padding.
                let unpadded = [&l.padding.top, &l.padding.right, &l.padding.bottom, &l.padding.left]
                    .into_iter()
                    .all(is_zero);
                if l.width == Width::Auto && l.max_width.is_none() && (l.padding == Edges::default() || unpadded)
                {
                    TestFill::Full
                } else if l.width == Width::Auto
                    && l.max_width.is_none()
                    && l.padding != Edges::default()
                {
                    if is_zero(&l.padding.top)
                        && is_zero(&l.padding.bottom)
                        && l.padding.left == l.padding.right
                    {
                        TestFill::Pad(tv_length(&l.padding.left))
                    } else {
                        TestFill::Indent(tv_length(&l.padding.left))
                    }
                } else if let Some(max_width) = &l.max_width
                    && l.width == Width::Auto
                {
                    TestFill::Max(tv_length(max_width))
                } else if matches!(l.width, Width::Fixed(_)) {
                    TestFill::Explicit(width_length(&l.width))
                } else {
                    TestFill::Full
                }
            }
        }
    }

    pub fn is_zero(tv: &TargetValue<Length>) -> bool {
        matches!(tv, TargetValue::Universal(Length::Zero | Length::Ch(0)))
    }

    pub fn tv_length(tv: &TargetValue<Length>) -> Length {
        match tv {
            TargetValue::Universal(l) => l.clone(),
            _ => Length::Zero,
        }
    }

    pub fn width_length(w: &Width) -> Length {
        match w {
            Width::Fixed(tv) => tv_length(tv),
            _ => Length::Zero,
        }
    }

    pub fn style_prop_fixture() -> std::path::PathBuf {
        biscuit_test_harness::manifest_dir!()
            .join("..")
            .join("example-docs")
            .join("rendering")
            .join("style-prop.md")
    }
}

// Only the `level2_*` targets (gated on `terminal-tests`) use this module.
#[cfg(feature = "terminal-tests")]
pub mod level2;

/// Prepare command output contracts against the same compiled shipped types as md.
pub fn output_schema(text: &str) -> Result<simplified_schema::SimplifiedSchema, simplified_schema::schema::SimplifiedSchemaError> {
    let documents = [simplified_schema::embedded::EmbeddedDocument { path: "output.yaml", text }];
    let (resolved, _) = darkmatter::markdown::schemas::resolve::prepare_embedded_schema_in(
        "output.yaml", &documents, "",
    ).expect("the output contract resolves against shipped types");
    let mut schema = resolved.json_schema;
    schema["$schema"] = "https://json-schema.org/draft/2020-12/schema".into();
    simplified_schema::SimplifiedSchema::try_from(serde_json::to_string(&schema).unwrap().as_str())
}
