//! `permissions.network: ask` at every remote read dispatch (F2, L1).
//!
//! Each cell writes a home whose `.darkmatter.yaml` sets `network` to
//! `allow`, `ask`, or `deny`, composes a document in a work folder beside it,
//! and counts the requests a loopback responder receives:
//!
//! - `allow` fetches, in a real run and a dry run alike;
//! - `deny` refuses with no request, in both;
//! - `ask` in a dry run sends nothing and records one
//!   [`DeferralReason::NetworkNeedsApproval`], leaving what depends on the
//!   read as written; in a real run a composition read refuses with its typed
//!   approval error (composition has no prompt), and a schema slot, which
//!   can ask, needs approval where nothing asks.
//!
//! The readers covered are `load_data`, a remote `::file` and `::code`, a
//! `prologue`, and a schema slot. A dry run writes no persistent cache under
//! any setting, and a real run writes none under `ask` or `deny`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use darkmatter::config::network::NetworkPermission;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::passive::{Deferral, DeferralReason, DeferredConstruct};
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, RequestSnapshot};

const NETWORK_DENIED: &str = "dm.schema.slot_network_denied";
const APPROVAL_REQUIRED: &str = "dm.schema.slot_approval_required";
const TRANSCLUSION_NEEDS_APPROVAL: &str = "dm.transclusion.remote_needs_approval";

/// A loopback HTTP responder serving fixed routes and counting every request
/// by path for the rest of the process.
pub(crate) struct Responder {
    base: String,
    hits: Arc<Mutex<HashMap<String, usize>>>,
}

impl Responder {
    pub(crate) fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let base = format!("http://127.0.0.1:{}", listener.local_addr().expect("address").port());
        let hits = Arc::new(Mutex::new(HashMap::new()));
        let counter = Arc::clone(&hits);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(&stream);
                let mut request_line = String::new();
                if reader.read_line(&mut request_line).is_err() {
                    continue;
                }
                let mut header = String::new();
                while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
                    header.clear();
                }
                let route = request_line.split_whitespace().nth(1).unwrap_or_default().to_string();
                *counter.lock().unwrap().entry(route.clone()).or_default() += 1;
                let body = match route.as_str() {
                    "/data.json" => "[\"a\", \"b\"]",
                    "/child.md" => "Remote child.",
                    "/guarded.md" => "Guarded child.\n\n::shell echo guarded-child\n",
                    "/snippet.rs" => "fn remote() {}",
                    "/os.yaml" => "- macOS\n- Linux\n",
                    "/facts.md" => "---\ntitle: Remote facts\n---\nRemote body.\n",
                    "/target.md" => "---\npath: ./local.md\n---\nTarget.\n",
                    _ => "",
                };
                let status = if route == "/broken.md" { "500 Internal Server Error" } else { "200 OK" };
                let response = format!(
                    "HTTP/1.1 {status}\r\nCache-Control: max-age=3600\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = (&stream).write_all(response.as_bytes());
            }
        });
        Self { base, hits }
    }

    pub(crate) fn url(&self, route: &str) -> String {
        format!("{}{route}", self.base)
    }

    pub(crate) fn requests(&self) -> usize {
        self.hits.lock().unwrap().values().sum()
    }
}

/// A home whose `.darkmatter.yaml` sets `network`, and a work folder beside
/// it, under one temporary directory.
struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new(network: &str) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical temp dir");
        std::fs::create_dir_all(root.join("home")).expect("home");
        std::fs::create_dir_all(root.join("work")).expect("work");
        std::fs::write(root.join("home/.darkmatter.yaml"), format!("permissions:\n  network: {network}\n")).expect("config");
        Self { _dir: dir, root }
    }

    fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.root.join("work").join(name);
        std::fs::write(&path, text).expect("write");
        path
    }

    fn request(&self, path: &Path, dry_run: bool) -> ComposeRequest {
        let snapshot = RequestSnapshot::new(self.root.join("work")).with_home(Some(self.root.join("home")));
        let options = ComposeOptions::new()
            .with_source_file(path)
            .with_allow_remote_transclusion(true)
            .with_cache_root(self.cache());
        let options = if dry_run { options.with_dry_run() } else { options };
        ComposeRequest::prepare(options, &snapshot).expect("a request")
    }

    /// `text` composed as `work/doc.md`: the body, or the failure's codes
    /// and text, and the dry run's deferrals.
    fn compose(&self, text: &str, dry_run: bool) -> Composed {
        let path = self.write("doc.md", text);
        let request = self.request(&path, dry_run);
        let session = request.options().passive_session().cloned();
        let outcome = Markdown::try_from(path.as_path()).expect("markdown").compose_with(&request);
        Composed {
            outcome: outcome.map(|(composed, _)| composed.content().to_string()).map_err(|error| {
                let codes = error_diagnostics(&error).into_iter().map(|diagnostic| diagnostic.code).collect();
                (codes, error.to_string())
            }),
            deferrals: session.map(|session| session.deferrals()).unwrap_or_default(),
        }
    }
}

struct Composed {
    outcome: Result<String, (Vec<String>, String)>,
    deferrals: Vec<Deferral>,
}

impl Composed {
    fn body(&self) -> &str {
        self.outcome.as_ref().unwrap_or_else(|(codes, error)| panic!("composition failed: {error} ({codes:?})"))
    }

    fn failure(&self) -> &(Vec<String>, String) {
        self.outcome.as_ref().expect_err("composition refused the read")
    }

    /// The deferrals that name network approval for `url`.
    fn approvals(&self, url: &str) -> Vec<&Deferral> {
        self.deferrals
            .iter()
            .filter(|deferral| deferral.reason == DeferralReason::NetworkNeedsApproval { url: url.to_string() })
            .collect()
    }
}

#[test]
fn the_network_setting_reads_allow_ask_and_deny_and_refuses_anything_else() {
    for (setting, expected) in [("allow", Some(NetworkPermission::Allow)), ("ask", Some(NetworkPermission::Ask)), ("deny", Some(NetworkPermission::Deny)), ("sometimes", None)] {
        let fixture = Fixture::new(setting);
        let request = fixture.request(&fixture.write("doc.md", "Body.\n"), false);

        let permission = NetworkPermission::from_snapshot(Some(request.config_snapshot()));

        match expected {
            Some(expected) => assert_eq!(permission, expected, "{setting}"),
            None => assert!(permission.config_error().is_some(), "{setting}: {permission:?}"),
        }
    }
}

/// `load_data` with a URL: the same decision in every body reader that
/// fetches through the request's remote runtime.
#[test]
fn load_data_fetches_on_allow_refuses_on_deny_and_defers_on_ask() {
    for (setting, dry_run) in [("allow", true), ("allow", false), ("deny", true), ("deny", false), ("ask", true), ("ask", false)] {
        let server = Responder::start();
        let fixture = Fixture::new(setting);
        let url = server.url("/data.json");
        let document = format!("Before.\n\nData {{{{ load_data('{url}', 'string[]') }}}}.\n");

        let run = fixture.compose(&document, dry_run);

        let cell = format!("{setting}, dry run {dry_run}");
        match (setting, dry_run) {
            ("allow", _) => {
                assert!(run.body().contains("Data [\"a\",\"b\"]."), "{cell}: {}", run.body());
                assert_eq!(server.requests(), 1, "{cell}");
            }
            ("deny", _) => {
                assert!(run.failure().1.contains("remote read denied for host '127.0.0.1'"), "{cell}: {:?}", run.failure());
                assert_eq!(server.requests(), 0, "{cell}");
            }
            ("ask", true) => {
                assert!(run.body().contains("Before.") && run.body().contains(&format!("Data {{{{ load_data('{url}', 'string[]') }}}}.")), "{cell}: {}", run.body());
                assert_eq!(run.approvals(&url).len(), 1, "{cell}: {:?}", run.deferrals);
                assert_eq!(run.deferrals.len(), 1, "{cell}: {:?}", run.deferrals);
                assert_eq!(server.requests(), 0, "{cell}");
            }
            _ => {
                let (_, error) = run.failure();
                assert!(error.contains("needs approval") && error.contains("`permissions.network` is `ask`"), "{cell}: {error}");
                assert_eq!(server.requests(), 0, "{cell}");
            }
        }
        if dry_run || setting != "allow" {
            assert!(!fixture.cache().exists(), "{cell}: the remote cache was written");
        }
    }
}

/// Remote directives and sections share the network decision. A deferral
/// retains a section's key so a host can tell which contribution is unknown.
#[test]
fn remote_transclusion_fetches_on_allow_refuses_on_deny_and_defers_on_ask() {
    let documents = [
        ("/child.md", "Before.\n\n::file {url}\n", "Remote child.", None),
        ("/snippet.rs", "Before.\n\n::code {url}\n", "fn remote() {}", None),
        ("/child.md", "---\nprologue: {url}\n---\nBody.\n", "Remote child.", Some("prologue")),
        ("/child.md", "---\nepilogue: {url}\n---\nBody.\n", "Remote child.", Some("epilogue")),
    ];
    for (route, template, fetched, key) in documents {
        for (setting, dry_run) in [("allow", true), ("deny", true), ("deny", false), ("ask", true), ("ask", false)] {
            let server = Responder::start();
            let fixture = Fixture::new(setting);
            let url = server.url(route);
            let document = template.replace("{url}", &url);

            let run = fixture.compose(&document, dry_run);

            let cell = format!("{template:?}, {setting}, dry run {dry_run}");
            match (setting, dry_run) {
                ("allow", _) => {
                    assert!(run.body().contains(fetched), "{cell}: {}", run.body());
                    assert_eq!(server.requests(), 1, "{cell}");
                }
                ("deny", _) => {
                    assert!(run.failure().1.contains("remote read denied for host '127.0.0.1'"), "{cell}: {:?}", run.failure());
                    assert_eq!(server.requests(), 0, "{cell}");
                }
                ("ask", true) => {
                    assert!(!run.body().contains(fetched), "{cell}: {}", run.body());
                    if let Some(directive) = document.lines().find(|line| line.starts_with("::")) {
                        assert!(run.body().contains(directive), "{cell}: {}", run.body());
                    }
                    let approvals = run.approvals(&url);
                    assert_eq!(approvals.len(), 1, "{cell}: {:?}", run.deferrals);
                    assert_eq!(approvals[0].construct, DeferredConstruct::Transclusion, "{cell}");
                    assert_eq!(approvals[0].key.as_deref(), key, "{cell}");
                    assert_eq!(server.requests(), 0, "{cell}");
                }
                _ => {
                    let (codes, error) = run.failure();
                    assert!(codes.iter().any(|code| code == TRANSCLUSION_NEEDS_APPROVAL), "{cell}: {codes:?} {error}");
                    assert_eq!(server.requests(), 0, "{cell}");
                }
            }
            if dry_run || setting != "allow" {
                assert!(!fixture.cache().exists(), "{cell}: the remote cache was written");
            }
        }
    }
}

/// A schema slot whose enum reads the responder: `allow` fetches once,
/// `deny` is its typed refusal alone, and `ask` is only the deferral in a
/// dry run and an approval to give where nothing asks in a real run.
#[test]
fn a_schema_slot_fetches_on_allow_refuses_on_deny_and_defers_on_ask() {
    for (setting, dry_run) in [("allow", true), ("deny", true), ("deny", false), ("ask", true), ("ask", false)] {
        let server = Responder::start();
        let fixture = Fixture::new(setting);
        let url = server.url("/os.yaml");
        fixture.write(
            "schema.yaml",
            &format!("kind: schema\n$schema:\n    os: \"enum({{{{ load_data(\\\"{url}\\\", \\\"string[]\\\") }}}})\"\n"),
        );

        let run = fixture.compose("---\n$schema: ./schema.yaml\nos: macOS\n---\n\nBody.\n", dry_run);

        let cell = format!("{setting}, dry run {dry_run}");
        match (setting, dry_run) {
            ("allow", _) => {
                assert!(run.body().contains("Body."), "{cell}");
                assert!(run.deferrals.is_empty(), "{cell}: {:?}", run.deferrals);
                assert_eq!(server.requests(), 1, "{cell}");
            }
            ("deny", _) => {
                let (codes, error) = run.failure();
                assert!(codes.iter().any(|code| code == NETWORK_DENIED), "{cell}: {codes:?} {error}");
                assert!(!codes.iter().any(|code| code == APPROVAL_REQUIRED), "{cell}: {codes:?}");
                assert!(run.deferrals.is_empty(), "{cell}: {:?}", run.deferrals);
                assert_eq!(server.requests(), 0, "{cell}");
            }
            ("ask", true) => {
                assert!(run.body().contains("Body."), "{cell}");
                let approvals = run.approvals(&url);
                assert_eq!(approvals.len(), 1, "{cell}: {:?}", run.deferrals);
                assert_eq!(approvals[0].construct, DeferredConstruct::SchemaTemplate, "{cell}");
                assert_eq!(run.deferrals.len(), 1, "{cell}: {:?}", run.deferrals);
                assert_eq!(server.requests(), 0, "{cell}");
            }
            _ => {
                let (codes, error) = run.failure();
                assert!(codes.iter().any(|code| code == APPROVAL_REQUIRED), "{cell}: {codes:?} {error}");
                assert_eq!(server.requests(), 0, "{cell}");
            }
        }
        if dry_run || setting != "allow" {
            assert!(!fixture.cache().exists(), "{cell}: the remote cache was written");
        }
    }
}

/// Approval discovery under the request's runtime, then composition with the
/// graph it found, as `md compose` runs them: the composed body or the
/// failure's codes and text with the dry run's deferrals, the approval set,
/// and the composition's warning messages.
fn discover_then_compose(
    request: &ComposeRequest,
    path: &Path,
) -> (Composed, Vec<String>, Vec<darkmatter::markdown::compose::ComposeWarning>) {
    let markdown = Markdown::try_from(path).expect("markdown");
    let session = request.options().passive_session().cloned();
    let report = markdown.compose_preflight(request).expect("discovery never fails on a remote read");
    let approvals = report.approval_set();
    let request = request.clone().map_options(|options| options.with_preflight_graph(report.preflight_graph));
    let mut warnings = Vec::new();
    let outcome = markdown.compose_with(&request).map(|(composed, report)| {
        warnings = report.warnings;
        composed.content().to_string()
    });
    let composed = Composed {
        outcome: outcome.map_err(|error| {
            let codes = error_diagnostics(&error).into_iter().map(|diagnostic| diagnostic.code).collect();
            (codes, error.to_string())
        }),
        deferrals: session.map(|session| session.deferrals()).unwrap_or_default(),
    };
    (composed, approvals, warnings)
}

/// An allowed remote child behind a false guard is still inspected by
/// approval discovery, so its command is offered, but discovery and
/// composition share the request's runtime and request it once, and
/// composition leaves it out.
#[test]
fn network_approval_a_false_guarded_remote_child_is_requested_once_and_offered_for_approval() {
    for directive in ["::url {url} when=\"false\"", "::file {url} when=\"false\"", "::block when=\"false\"\n::url {url}\n::end-block"] {
        let server = Responder::start();
        let fixture = Fixture::new("allow");
        let url = server.url("/guarded.md");
        let path = fixture.write("doc.md", &format!("Before.\n\n{}\n\nAfter.\n", directive.replace("{url}", &url)));

        let (run, approvals, _) = discover_then_compose(&fixture.request(&path, false), &path);

        assert!(approvals.iter().any(|command| command == "echo guarded-child"), "{directive}: {approvals:?}");
        assert_eq!(run.body().split_whitespace().collect::<Vec<_>>(), ["Before.", "After."], "{directive}");
        assert_eq!(server.requests(), 1, "{directive}");
    }
}

/// A remote child discovery cannot fetch does not stop the run. Behind a
/// false guard nothing reports it, and the body around it stays: the
/// constant guard's own warning is the only one.
#[test]
fn network_approval_a_failed_fetch_under_a_false_guard_leaves_the_body_intact() {
    let schema = "---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\n";
    for directive in ["::url {url} when=\"false\"", "::file {url} when=\"false\"", "::map names\n::url {url} when=\"false\"\n::end-map"] {
        let server = Responder::start();
        let fixture = Fixture::new("allow");
        let url = server.url("/broken.md");
        let path = fixture.write("doc.md", &format!("{schema}Before.\n\n{}\n\nAfter.\n", directive.replace("{url}", &url)));

        let (run, _, warnings) = discover_then_compose(&fixture.request(&path, false), &path);

        assert_eq!(run.body().split_whitespace().collect::<Vec<_>>(), ["Before.", "After."], "{directive}");
        let owner = if directive.contains("::file") { "file" } else { "url" };
        let codes: Vec<_> = warnings
            .iter()
            .map(|warning| {
                let event = darkmatter::markdown::compose::report_diagnostics::warning_diagnostic(warning).user_event();
                event.map(|event| (event.facts().classification.as_str().to_string(), event.facts().detail().clone()))
            })
            .collect();
        assert_eq!(
            codes,
            [Some(("condition/always-false".to_string(), serde_json::json!({"directive": owner, "certain": true})))],
            "{directive}: {warnings:?}"
        );
        assert!(warnings.iter().all(|warning| !warning.message.contains(&url)), "{directive}: {warnings:?}");
        assert!(server.requests() >= 1, "{directive}: discovery reads an allowed child");
    }
}

/// A reached remote child whose fetch fails keeps the network failure it
/// had, at the inclusion: a repeated copy discovery could not read is
/// matched by its site, not refused as a target discovery never found.
#[test]
fn network_approval_a_reached_failed_fetch_keeps_its_network_diagnostic() {
    let schema = "---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\n";
    for directive in ["::url {url} when=\"true\"", "::file {url}", "::map names\n::url {url} when=\"true\"\n::end-map"] {
        let server = Responder::start();
        let fixture = Fixture::new("allow");
        let url = server.url("/broken.md");
        let path = fixture.write("doc.md", &format!("{schema}Before.\n\n{}\n\nAfter.\n", directive.replace("{url}", &url)));

        let (run, _, _) = discover_then_compose(&fixture.request(&path, false), &path);

        let (codes, error) = run.failure();
        assert!(error.contains(&format!("Remote fetch failed for {url}")), "{directive}: {error} ({codes:?})");
        assert!(!error.contains("pre-flight"), "{directive}: {error}");
    }
}

/// A host the run denies or that still needs an approval is never
/// contacted, by discovery or by composition, under either guard. A reached
/// one keeps its refusal, or in a dry run its passive reason; an inactive
/// one is left out without either.
#[test]
fn network_approval_a_denied_or_pending_host_receives_no_request_from_discovery() {
    for (setting, dry_run) in [("deny", false), ("deny", true), ("ask", false), ("ask", true)] {
        for guard in ["true", "false"] {
            let server = Responder::start();
            let fixture = Fixture::new(setting);
            let url = server.url("/guarded.md");
            let directive = format!("::url {url} when=\"{guard}\"");
            let path = fixture.write("doc.md", &format!("Before.\n\n{directive}\n\nAfter.\n"));

            let (run, approvals, _) = discover_then_compose(&fixture.request(&path, dry_run), &path);

            let cell = format!("{setting}, dry run {dry_run}, when={guard}");
            assert!(approvals.is_empty(), "{cell}: {approvals:?}");
            assert_eq!(server.requests(), 0, "{cell}");
            match (setting, dry_run, guard) {
                (_, _, "false") => {
                    assert_eq!(run.body().split_whitespace().collect::<Vec<_>>(), ["Before.", "After."], "{cell}");
                    assert!(run.deferrals.is_empty(), "{cell}: {:?}", run.deferrals);
                }
                ("ask", true, _) => {
                    assert!(run.body().contains(&directive), "{cell}: {}", run.body());
                    assert_eq!(run.approvals(&url).len(), 1, "{cell}: {:?}", run.deferrals);
                }
                ("ask", false, _) => {
                    let (codes, error) = run.failure();
                    assert!(codes.iter().any(|code| code == TRANSCLUSION_NEEDS_APPROVAL), "{cell}: {codes:?} {error}");
                }
                _ => assert!(run.failure().1.contains("remote read denied for host '127.0.0.1'"), "{cell}: {:?}", run.failure()),
            }
        }
    }
}

/// Composition alone, with no approval walk before it, reads no remote
/// `::code` target and no URL a Markdown target expression reads while the
/// guard around them is false; with a true guard it reads each once. A
/// reference check alone reads neither while the guard is false.
#[test]
fn network_approval_an_inactive_remote_code_or_target_expression_is_never_fetched() {
    use darkmatter::markdown::reference::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
    let cases = [
        ("/snippet.rs", "::code {url} when=\"{guard}\"", "fn remote() {}", ["composition", "reference check"].as_slice()),
        ("/target.md", "::file \"{{ frontmatter('{url}', 'path') }}\" when=\"{guard}\"", "Local child.", ["composition", "reference check"].as_slice()),
    ];
    for (route, template, included, passes) in cases {
        for guard in ["false", "true"] {
            for &pass in passes {
                let server = Responder::start();
                let fixture = Fixture::new("allow");
                fixture.write("local.md", "Local child.\n");
                let url = server.url(route);
                let directive = template.replace("{url}", &url).replace("{guard}", guard);
                let path = fixture.write("doc.md", &format!("Before.\n\n{directive}\n\nAfter.\n"));
                let request = fixture.request(&path, false);
                let markdown = Markdown::try_from(path.as_path()).expect("markdown");

                let cell = format!("{directive}, {pass}");
                if pass == "composition" {
                    let (composed, _) = markdown.compose_with(&request).unwrap_or_else(|error| panic!("{cell}: {error}"));
                    assert_eq!(composed.content().contains(included), guard == "true", "{cell}: {}", composed.content());
                } else {
                    let check = request.clone().map_options(ComposeOptions::for_reference_check);
                    markdown
                        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&check)))
                        .unwrap_or_else(|error| panic!("{cell}: {error}"));
                }
                let expected = usize::from(guard == "true" && pass == "composition");
                if guard == "false" {
                    assert_eq!(server.requests(), 0, "{cell}");
                } else {
                    assert!(server.requests() >= expected && server.requests() <= 1, "{cell}: {}", server.requests());
                }
            }
        }
    }
}

/// One prepared request carries one fetch runtime through discovery and
/// composition, and through a change to its options that keeps what it
/// fetches under. Changing the remote-read settings gives the request a new
/// runtime, and a separately prepared request under another policy shares
/// nothing with it.
#[test]
fn network_approval_one_request_shares_its_runtime_until_its_fetch_policy_changes() {
    let server = Responder::start();
    let fixture = Fixture::new("allow");
    let url = server.url("/child.md");
    let path = fixture.write("doc.md", &format!("Before.\n\n::url {url}\n"));
    let snapshot = RequestSnapshot::new(fixture.root.join("work")).with_home(Some(fixture.root.join("home")));
    // No transport cache, so a second runtime has to request the child again.
    let options = ComposeOptions::new().with_source_file(&path).with_allow_remote_transclusion(true);
    let request = ComposeRequest::prepare(options, &snapshot).expect("a request");
    let compose = |request: &ComposeRequest| {
        let markdown = Markdown::try_from(path.as_path()).expect("markdown");
        markdown.compose_with(request).map(|(composed, _)| composed.content().to_string())
    };

    let (run, _, _) = discover_then_compose(&request, &path);
    assert!(run.body().contains("Remote child."), "{}", run.body());
    assert_eq!(server.requests(), 1, "discovery and composition fetch once");

    let approved = request.clone().map_options(|options| options.with_allow_shell_timeout(true));
    assert!(compose(&approved).expect("composed").contains("Remote child."));
    assert_eq!(server.requests(), 1, "a change that keeps the fetch settings keeps the runtime");

    let refreshed = request.clone().map_options(|options| {
        options.with_remote_read_config(darkmatter::markdown::compose::RemoteReadConfig { refresh: true, ..Default::default() })
    });
    assert!(compose(&refreshed).expect("composed").contains("Remote child."));
    assert_eq!(server.requests(), 2, "new fetch settings fetch through a new runtime");

    let denied = Fixture::new("deny");
    let snapshot = RequestSnapshot::new(denied.root.join("work")).with_home(Some(denied.root.join("home")));
    let other = ComposeRequest::prepare(
        ComposeOptions::new().with_source_file(&path).with_allow_remote_transclusion(true),
        &snapshot,
    )
    .expect("a request");
    let refused = compose(&other).expect_err("the other policy refuses the host");
    assert!(refused.to_string().contains("remote read denied for host '127.0.0.1'"), "{refused}");
    assert_eq!(server.requests(), 2, "a separately prepared request reuses nothing");
}
