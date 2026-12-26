//! L1: the production report forge against a loopback GitHub fake: the
//! exact mutation requests and the token each carries, complete pagination,
//! the mapping of GitHub's answers to `ForgeError`, and the inputs refused
//! before anything is sent.

use std::future::Future;
use std::time::Duration;

use base64::Engine as _;
use evidence_client::failure_reports::{ForgeError, ReportForge};
use evidence_client::git_inputs::ObjectId;
use evidence_client::github::{GitHubReportForge, ReportForgeOptions, ReportForgeSettings};
use serde_json::{Value, json};

use crate::common::s3_fake::{Recorded, Reply, S3Fake};

const APP_TOKEN: &str = "app-installation-token";
const WORKFLOW_TOKEN: &str = "workflow-token";
const HEAD: &str = "1111111111111111111111111111111111111111";
const WRITTEN: &str = "2222222222222222222222222222222222222222";

fn forge(fake: &S3Fake, app: bool) -> GitHubReportForge {
    let settings = ReportForgeSettings {
        api: fake.endpoint(),
        repository: "owner/repo".into(),
        repository_id: 77,
        workflow_token: WORKFLOW_TOKEN.into(),
        app_token: app.then(|| APP_TOKEN.into()),
    };
    let options = ReportForgeOptions { allow_http: true, timeout: Duration::from_secs(2), retry_delay: Duration::ZERO };
    GitHubReportForge::new(settings, &options).expect("a forge")
}

fn block_on<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime").block_on(future)
}

fn reply(status: u16, body: &Value) -> Reply {
    Reply::status(status).header("Content-Type", "application/json").body(body.to_string())
}

fn head() -> ObjectId {
    ObjectId(HEAD.into())
}

fn body(request: &Recorded) -> Value {
    serde_json::from_slice(&request.body).expect("a JSON request body")
}

fn bearer(request: &Recorded) -> &str {
    request.header("authorization").and_then(|value| value.strip_prefix("Bearer ")).expect("a bearer token")
}

fn pull(number: u64, head_ref: &str) -> Value {
    json!({
        "number": number, "state": "open", "merged_at": null, "draft": true,
        "user": {"login": "os-failure-reports[bot]"},
        "head": {"ref": head_ref, "sha": HEAD, "repo": {"full_name": "owner/repo"}},
        "base": {"ref": "main"}, "title": "Windows failures", "body": "fixed text",
    })
}

fn comment(id: u64, body: &str) -> Value {
    json!({"id": id, "user": {"login": "github-actions[bot]", "id": 41_898_282}, "body": body})
}

#[test]
fn a_spec_commit_is_one_signed_addition_against_the_expected_head_with_the_app_token() {
    let fake = S3Fake::start();
    fake.reply([reply(200, &json!({"data": {"createCommitOnBranch": {"commit": {"oid": WRITTEN}}}}))]);

    let written = block_on(forge(&fake, true).commit_on_branch(
        "ci/os-failures/windows/2026-11-23",
        &head(),
        "fixes/2026-11-23-windows-failures/spec.md",
        b"---\nname: windows-failures\n---\n",
        "fix(2026-11-23-windows-failures): report failures",
    ));

    assert_eq!(written, Ok(ObjectId(WRITTEN.into())));
    let requests = fake.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!((requests[0].method.as_str(), requests[0].path.as_str()), ("POST", "/graphql"));
    assert_eq!(bearer(&requests[0]), APP_TOKEN);
    let sent = body(&requests[0]);
    assert!(sent["query"].as_str().expect("a query").contains("createCommitOnBranch"));
    let input = &sent["variables"]["input"];
    assert_eq!(input["expectedHeadOid"], HEAD);
    assert_eq!(input["branch"], json!({"repositoryNameWithOwner": "owner/repo", "branchName": "ci/os-failures/windows/2026-11-23"}));
    assert_eq!(input["message"]["headline"], "fix(2026-11-23-windows-failures): report failures");
    let changes = input["fileChanges"].as_object().expect("file changes");
    assert_eq!(changes.keys().collect::<Vec<_>>(), ["additions"], "no deletions");
    let additions = changes["additions"].as_array().expect("additions");
    assert_eq!(additions.len(), 1);
    assert_eq!(additions[0]["path"], "fixes/2026-11-23-windows-failures/spec.md");
    let contents = base64::engine::general_purpose::STANDARD.decode(additions[0]["contents"].as_str().expect("base64")).expect("decodes");
    assert_eq!(contents, b"---\nname: windows-failures\n---\n");
}

#[test]
fn refs_and_drafts_are_created_with_the_app_token_and_checked_against_the_response() {
    let fake = S3Fake::start();
    fake.reply([
        reply(201, &json!({"ref": "refs/heads/ci/report-state", "object": {"type": "commit", "sha": HEAD}})),
        reply(201, &pull(12, "ci/os-failures/wsl2/2026-11-23-2")),
    ]);
    let forge = forge(&fake, true);

    let created = block_on(forge.create_ref("ci/report-state", &head()));
    let draft = block_on(forge.create_draft("ci/os-failures/wsl2/2026-11-23-2", "main", "WSL2 failures on main", "fixed text"));

    assert_eq!(created, Ok(()));
    assert_eq!(draft, Ok(12));
    let requests = fake.requests();
    assert_eq!((requests[0].method.as_str(), requests[0].path.as_str()), ("POST", "/repos/owner/repo/git/refs"));
    assert_eq!(body(&requests[0]), json!({"ref": "refs/heads/ci/report-state", "sha": HEAD}));
    assert_eq!((requests[1].method.as_str(), requests[1].path.as_str()), ("POST", "/repos/owner/repo/pulls"));
    assert_eq!(body(&requests[1])["draft"], true);
    assert_eq!(body(&requests[1])["head"], "ci/os-failures/wsl2/2026-11-23-2");
    assert!(requests.iter().all(|request| bearer(request) == APP_TOKEN));
}

#[test]
fn the_marked_comment_is_created_and_edited_with_the_workflow_token_only() {
    let fake = S3Fake::start();
    fake.reply([reply(201, &comment(9, "first")), reply(200, &comment(9, "second"))]);
    let forge = forge(&fake, true);

    assert_eq!(block_on(forge.create_comment(5, "first")), Ok(9));
    assert_eq!(block_on(forge.update_comment(9, "second")), Ok(()));

    let requests = fake.requests();
    assert_eq!((requests[0].method.as_str(), requests[0].path.as_str()), ("POST", "/repos/owner/repo/issues/5/comments"));
    assert_eq!((requests[1].method.as_str(), requests[1].path.as_str()), ("PATCH", "/repos/owner/repo/issues/comments/9"));
    assert_eq!(body(&requests[1]), json!({"body": "second"}));
    assert!(requests.iter().all(|request| bearer(request) == WORKFLOW_TOKEN), "the App token never reaches a comment");
}

#[test]
fn reads_carry_the_workflow_token_and_check_the_exact_ref() {
    let fake = S3Fake::start();
    fake.reply([
        reply(200, &json!({"ref": "refs/heads/ci/report-state", "object": {"type": "commit", "sha": HEAD}})),
        reply(200, &json!({"ref": "refs/heads/ci/report-state-old", "object": {"type": "commit", "sha": HEAD}})),
        Reply::status(404),
    ]);
    let forge = forge(&fake, true);

    assert_eq!(block_on(forge.branch_head("ci/report-state")), Ok(Some(head())));
    assert!(matches!(block_on(forge.branch_head("ci/report-state")), Err(ForgeError::Unavailable(_))), "another ref is not this one");
    assert_eq!(block_on(forge.branch_head("ci/report-state")), Ok(None));

    let requests = fake.requests();
    assert_eq!(requests[0].path, "/repos/owner/repo/git/ref/heads/ci/report-state");
    assert!(requests.iter().all(|request| bearer(request) == WORKFLOW_TOKEN));
}

#[test]
fn a_commit_is_read_with_its_signature_author_parents_and_changed_paths() {
    let fake = S3Fake::start();
    fake.reply([reply(200, &json!({
        "sha": WRITTEN,
        "commit": {"message": "os-failure-report(windows-latest): reserve", "verification": {"verified": true}},
        "author": {"login": "os-failure-reports[bot]"},
        "parents": [{"sha": HEAD}],
        "files": [{"filename": "windows-latest.json"}],
    }))]);

    let facts = block_on(forge(&fake, false).commit(&ObjectId(WRITTEN.into()))).expect("read").expect("present");

    assert!(facts.verified);
    assert_eq!(facts.author_login.as_deref(), Some("os-failure-reports[bot]"));
    assert_eq!(facts.parents, [head()]);
    assert_eq!(facts.changed_paths, ["windows-latest.json"]);
}

#[test]
fn every_page_of_a_listing_is_read_including_repository_id_links() {
    let fake = S3Fake::start();
    let next = format!("<{}/repositories/77/issues/5/comments?per_page=100&page=2>; rel=\"next\"", fake.endpoint());
    fake.reply([
        reply(200, &json!([comment(1, "a")])).header("Link", &next),
        reply(200, &json!([comment(2, "b")])),
    ]);

    let comments = block_on(forge(&fake, false).comments(5)).expect("every page");

    assert_eq!(comments.iter().map(|comment| comment.id).collect::<Vec<_>>(), [1, 2]);
    let requests = fake.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[1].query.contains("page=2") && requests[1].path == "/repos/owner/repo/issues/5/comments", "{:?}", requests[1]);
}

#[test]
fn a_pagination_link_to_another_origin_or_endpoint_is_refused() {
    for link in ["<https://evil.example/repos/owner/repo/issues/5/comments?per_page=100&page=2>; rel=\"next\"", "</repos/owner/other/issues/5/comments?per_page=100&page=2>; rel=\"next\""] {
        let fake = S3Fake::start();
        let link = link.replacen("</", &format!("<{}/", fake.endpoint()), 1);
        fake.reply([reply(200, &json!([comment(1, "a")])).header("Link", &link)]);

        let listed = block_on(forge(&fake, false).comments(5));

        assert!(matches!(listed, Err(ForgeError::Unavailable(_))), "{link}: {listed:?}");
        assert_eq!(fake.requests().len(), 1, "the foreign target is never fetched");
    }
}

#[test]
fn github_answers_map_to_conflict_refused_unavailable_and_uncertain() {
    let message = |text: &str| json!({"message": text});
    let graphql_error = |kind: &str| json!({"data": {"createCommitOnBranch": null}, "errors": [{"type": kind, "message": "no"}]});
    let cases: Vec<(Reply, &str)> = vec![
        (reply(422, &message("Reference already exists")), "conflict"),
        (reply(409, &message("Conflict")), "conflict"),
        (reply(403, &message("Resource not accessible by integration")), "refused"),
        (reply(422, &message("Validation Failed")), "refused"),
        (reply(429, &message("slow down")), "unavailable"),
        (reply(502, &message("Bad gateway")), "uncertain"),
        (Reply::hang_up(), "uncertain"),
    ];
    for (answer, expected) in cases {
        let fake = S3Fake::start();
        fake.reply([answer]);

        let result = block_on(forge(&fake, true).create_ref("ci/report-state", &head()));

        let kind = match &result {
            Err(ForgeError::Conflict(_)) => "conflict",
            Err(ForgeError::Refused(_)) => "refused",
            Err(ForgeError::Unavailable(_)) => "unavailable",
            Err(ForgeError::Uncertain(_)) => "uncertain",
            Ok(()) => "ok",
        };
        assert_eq!(kind, expected, "{result:?}");
        assert_eq!(fake.requests().len(), 1, "a write is never retried");
    }
    for (kind, expected) in [("STALE_DATA", true), ("FORBIDDEN", false)] {
        let fake = S3Fake::start();
        fake.reply([reply(200, &graphql_error(kind))]);

        let result = block_on(forge(&fake, true).commit_on_branch("ci/report-state", &head(), "windows-latest.json", b"{}", "state"));

        assert_eq!(matches!(result, Err(ForgeError::Conflict(_))), expected, "{kind}: {result:?}");
        assert_eq!(matches!(result, Err(ForgeError::Refused(_))), !expected, "{kind}: {result:?}");
    }
}

#[test]
fn a_read_is_retried_once_and_then_unavailable() {
    let fake = S3Fake::start();
    fake.reply([Reply::status(503), Reply::hang_up(), Reply::status(500), reply(200, &pull(3, "x"))]);
    let forge = forge(&fake, false);

    assert!(matches!(block_on(forge.pull_request(3)), Err(ForgeError::Unavailable(_))));
    assert!(matches!(block_on(forge.pull_request(3)), Ok(Some(_))), "the retry after a lost response is read");
    assert_eq!(fake.requests().len(), 4);
}

#[test]
fn malicious_names_oversize_comments_and_missing_tokens_are_refused_before_sending() {
    let fake = S3Fake::start();
    let with_app = forge(&fake, true);
    let without_app = forge(&fake, false);
    let refused = |result: Result<(), ForgeError>| matches!(result, Err(ForgeError::Refused(_)));

    for branch in ["../../heads/main", "ci/report-state/../main", "ci/report-state\n", "ci/report-state?x=1", "ci%2Freport-state", ""] {
        assert!(refused(block_on(with_app.branch_head(branch)).map(|_| ())), "{branch:?}");
        assert!(refused(block_on(with_app.create_ref(branch, &head()))), "{branch:?}");
    }
    for path in ["../windows-latest.json", "/windows-latest.json", ".git/config", "a//b"] {
        assert!(refused(block_on(with_app.file_at(&head(), path)).map(|_| ())), "{path:?}");
        assert!(refused(block_on(with_app.commit_on_branch("ci/report-state", &head(), path, b"{}", "x")).map(|_| ())), "{path:?}");
    }
    assert!(refused(block_on(with_app.create_comment(5, &"x".repeat(65_537))).map(|_| ())));
    assert!(refused(block_on(with_app.update_comment(9, &"x".repeat(65_537)))));
    assert!(refused(block_on(without_app.create_ref("ci/report-state", &head()))), "an App write needs the App token");

    assert!(fake.requests().is_empty(), "{:?}", fake.requests());
}

#[test]
fn a_plain_http_api_is_refused_outside_tests() {
    let settings = ReportForgeSettings {
        api: "http://api.github.com".into(),
        repository: "owner/repo".into(),
        repository_id: 77,
        workflow_token: WORKFLOW_TOKEN.into(),
        app_token: None,
    };

    let built = GitHubReportForge::new(settings, &ReportForgeOptions::default());

    assert!(matches!(built, Err(evidence_client::EvidenceError::InvalidInput(_))), "{built:?}");
}

#[test]
fn pull_requests_into_main_are_listed_on_every_page_without_forks() {
    let fake = S3Fake::start();
    let next = format!("<{}/repositories/77/pulls?base=main&state=all&per_page=100&page=2>; rel=\"next\"", fake.endpoint());
    let mut fork = pull(3, "ci/os-failures/windows/2026-11-20");
    fork["head"]["repo"] = json!({"full_name": "someone/fork"});
    let mut closed = pull(2, "ci/os-failures/windows/2026-11-21");
    closed["state"] = json!("closed");
    fake.reply([
        reply(200, &json!([pull(1, "ci/os-failures/windows/2026-11-22"), fork])).header("Link", &next),
        reply(200, &json!([closed])),
    ]);

    let pulls = block_on(forge(&fake, false).pull_requests_into("main")).expect("every page");

    assert_eq!(pulls.iter().map(|pull| pull.number).collect::<Vec<_>>(), [1, 2]);
    let requests = fake.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].path, "/repos/owner/repo/pulls");
    assert!(requests[0].query.contains("base=main") && requests[0].query.contains("state=all"), "{:?}", requests[0]);
    assert!(requests.iter().all(|request| bearer(request) == WORKFLOW_TOKEN));
}

#[test]
fn a_pull_request_listing_with_a_wrong_base_or_malformed_entry_is_unavailable() {
    let mut other_base = pull(1, "ci/os-failures/windows/2026-11-22");
    other_base["base"]["ref"] = json!("release");
    let mut no_author = pull(1, "ci/os-failures/windows/2026-11-22");
    no_author.as_object_mut().expect("object").remove("user");
    let mut null_state = pull(1, "ci/os-failures/windows/2026-11-22");
    null_state["state"] = Value::Null;
    let mut bad_merged = pull(1, "ci/os-failures/windows/2026-11-22");
    bad_merged["merged_at"] = json!(7);
    for (label, entry) in [("wrong base", other_base), ("no author", no_author), ("null state", null_state), ("numeric merged_at", bad_merged)] {
        let fake = S3Fake::start();
        fake.reply([reply(200, &json!([entry]))]);

        let listed = block_on(forge(&fake, false).pull_requests_into("main"));

        assert!(matches!(listed, Err(ForgeError::Unavailable(_))), "{label}: {listed:?}");
    }
    let fake = S3Fake::start();
    fake.reply([reply(200, &json!({"not": "a list"}))]);
    assert!(matches!(block_on(forge(&fake, false).pull_requests_into("main")), Err(ForgeError::Unavailable(_))));
}
