//! Report text rendering: sections, verdict wording, excerpt sanitization,
//! inert escaping, link validation, and the comment cap.

use evidence_client::failure_reports::model::{
    BuildIdentity, CoverageVerdict, Diagnostic, EnvironmentReport, EvidenceCitation, Finding,
    FindingKey, FindingKind, FindingStatus, LatestEvidence, ReportEnvironment, RunEvent,
    SlowMeasurement, Threshold, ThresholdState, UnverifiedWork,
};
use evidence_client::failure_reports::render::{
    ArtifactLink, COMMENT_MAX_BYTES, EXCERPT_MAX_BYTES, EXCERPT_MAX_LINES, Excerpt, RenderContext,
    WithheldReason, comment_body, comment_marker, fix_spec, generated_begin_marker,
    generated_end_marker, inert, job_summary, preview_files, sanitize_excerpt,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::CellKey;

const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const OLDER: &str = "89abcdef0123456789abcdef0123456789abcdef";

fn oid(hex: &str) -> ObjectId {
    ObjectId(hex.to_string())
}

fn cell() -> CellKey {
    CellKey {
        package: "sniff".into(),
        environment: "windows-latest".into(),
        gate: "L1".into(),
    }
}

fn citation(run: u64) -> EvidenceCitation {
    EvidenceCitation {
        run_id: Some(run),
        attempt: Some(1),
        job_id: Some(77),
        commit: Some(oid(OLDER)),
        observation: Some("obs-1".into()),
        key: Some("rb/runs/42/1/ci-post-merge-record.json".into()),
        digest: Some("sha256:abc123".into()),
    }
}

fn threshold() -> Threshold {
    Threshold {
        seconds: 5.0,
        config_blob: oid(OLDER),
        commit: oid(HEAD),
    }
}

fn test_key(kind: FindingKind, test: &str) -> FindingKey {
    FindingKey::Test {
        cell: cell(),
        kind,
        binary: "sniff::l1".into(),
        test: test.into(),
    }
}

fn finding(key: FindingKey, status: FindingStatus) -> Finding {
    Finding {
        impacted_cells: vec![cell()],
        impacted_cells_omitted: 0,
        key,
        status,
        reason: "verified failing attempt".into(),
        diagnostic: None,
        first_observed: vec![citation(42)],
        first_observed_gap: None,
        latest: Some(LatestEvidence {
            citation: citation(43),
            coverage: "whole tier".into(),
            decision: "qualified".into(),
        }),
        duration: None,
        resolved_by: Vec::new(),
        resolved_by_omitted: 0,
    }
}

fn diagnostic(text: &str) -> Diagnostic {
    Diagnostic {
        failure_class: Some("test-panic".into()),
        compiler_code: None,
        text: Some(text.into()),
        source: Some(citation(42)),
    }
}

fn report(findings: Vec<Finding>, verdict: CoverageVerdict) -> EnvironmentReport {
    EnvironmentReport {
        environment: ReportEnvironment::Windows,
        repository: "acme/widgets".into(),
        evaluated_head: oid(HEAD),
        plan_digests: vec!["sha256:plan".into()],
        boundary: None,
        threshold: ThresholdState::Known(threshold()),
        findings,
        unverified: Vec::new(),
        required_cells: 4,
        proven_cells: 4,
        accepted_gaps: 0,
        verdict,
    }
}

fn ctx() -> RenderContext {
    RenderContext {
        repository: "acme/widgets".into(),
        date: "2026-11-23".into(),
        suffix: None,
        artifact: Some(ArtifactLink {
            run_id: 900,
            artifact_id: 901,
            expires: "2026-12-23".into(),
        }),
        secrets: vec!["hunter2-secret-value".into()],
    }
}

fn all_sections() -> EnvironmentReport {
    let mut resolved = finding(
        test_key(FindingKind::TestFailure, "fixed_test"),
        FindingStatus::Resolved,
    );
    resolved.resolved_by = vec!["obs-9".into()];
    let mut report = report(
        vec![
            finding(
                test_key(FindingKind::TestFailure, "broken_test"),
                FindingStatus::Failing,
            ),
            resolved,
            finding(
                test_key(FindingKind::TestFailure, "removed_test"),
                FindingStatus::NoLongerApplicable,
            ),
            finding(
                test_key(FindingKind::TestFailure, "unknown_test"),
                FindingStatus::Unverified,
            ),
        ],
        CoverageVerdict::Active,
    );
    report.unverified.push(UnverifiedWork {
        subject: "runner lost".into(),
        cells: vec![cell()],
        reason: "infrastructure interruption".into(),
        source: Some(citation(44)),
    });
    report
}

fn section<'a>(text: &'a str, heading: &str, next: &str) -> &'a str {
    let start = text
        .find(heading)
        .unwrap_or_else(|| panic!("missing {heading}"));
    let rest = &text[start..];
    let end = rest.find(next).unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn spec_separates_finding_sections() {
    let spec = fix_spec(&all_sections(), &ctx());

    let active = section(&spec, "## Active", "## Resolved");
    let resolved = section(&spec, "## Resolved", "## No longer applicable");
    let removed = section(&spec, "## No longer applicable", "## Unverified");
    let unverified = section(
        &spec,
        "## Unverified",
        "<!-- os-failure-report:v1:generated-end",
    );

    assert!(active.contains("broken\\_test") || active.contains("`broken_test`"));
    assert!(!active.contains("fixed_test"));
    assert!(resolved.contains("`fixed_test`") && resolved.contains("**Resolved by:** `obs-9`"));
    assert!(removed.contains("`removed_test`"));
    assert!(unverified.contains("`unknown_test`"));
    assert!(unverified.contains("runner lost") && unverified.contains("not a test defect"));
}

#[test]
fn spec_frontmatter_is_a_fix_with_date_and_name() {
    let mut context = ctx();
    context.suffix = Some(2);
    let spec = fix_spec(&all_sections(), &context);

    let frontmatter = spec
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map(|(fm, _)| fm);
    let lines: Vec<&str> = frontmatter.expect("frontmatter").lines().collect();

    assert!(lines.contains(&"kind: fix"));
    assert!(lines.contains(&"name: windows-failures-2"));
    assert!(lines.contains(&"date: 2026-11-23"));
    assert!(lines.contains(&"status: draft-spec"));
    // Block YAML: plain `key: value` scalars, or `key:` followed by `  - item`.
    for (index, line) in lines.iter().enumerate() {
        if let Some(item) = line.strip_prefix("  - ") {
            assert!(!item.is_empty() && lines[..index].iter().rev().any(|l| l.ends_with(':')));
        } else {
            let (key, value) = line.split_once(':').expect("key: value");
            assert!(
                key.bytes()
                    .all(|b| b.is_ascii_lowercase() || b == b'-' || b == b'_'),
                "{line}"
            );
            assert!(
                value.is_empty()
                    || (value.starts_with(' ') && !value[1..].contains([':', '#', '{', '[']))
            );
        }
    }
}

#[test]
fn spec_human_notes_are_outside_generated_markers() {
    let spec = fix_spec(&all_sections(), &ctx());
    let begin = spec
        .find(&generated_begin_marker(ReportEnvironment::Windows))
        .expect("begin marker");
    let end = spec
        .find(&generated_end_marker(ReportEnvironment::Windows))
        .expect("end marker");
    let notes = spec
        .find("## Human implementation notes")
        .expect("notes section");

    assert!(begin < end && end < notes);
    assert_eq!(spec.matches("## Human implementation notes").count(), 1);
}

#[test]
fn green_only_for_fully_proven_green() {
    let green = comment_body(&report(Vec::new(), CoverageVerdict::Green), &ctx());
    assert!(green.contains("is green:"));

    for verdict in [
        CoverageVerdict::ScopeClear,
        CoverageVerdict::Active,
        CoverageVerdict::Incomplete,
    ] {
        let text = comment_body(&report(Vec::new(), verdict), &ctx());
        assert!(
            !text.contains("green"),
            "{verdict:?} rendered a green claim"
        );
    }
}

#[test]
fn accepted_gap_never_renders_green() {
    let mut gapped = report(Vec::new(), CoverageVerdict::Green);
    gapped.proven_cells = 3;
    gapped.accepted_gaps = 1;

    let text = comment_body(&gapped, &ctx());

    assert!(!text.contains("green"));
    assert!(text.contains("no active findings in the evaluated scope"));
    assert!(text.contains("3 of 4 required cells proven by verified evidence, 1 covered only by accepted capability gap"));
}

#[test]
fn scope_clear_uses_scoped_wording_with_counts() {
    let mut scoped = report(Vec::new(), CoverageVerdict::ScopeClear);
    scoped.proven_cells = 2;

    let text = fix_spec(&scoped, &ctx());

    assert!(text.contains("no active findings in the evaluated scope"));
    assert!(text.contains("Required coverage is not fully proven: 2 of 4 required cells proven"));
    assert!(!text.contains("green"));
}

#[test]
fn incomplete_makes_no_clean_claim() {
    let text = comment_body(&report(Vec::new(), CoverageVerdict::Incomplete), &ctx());

    assert!(text.contains("Coverage was not read completely"));
    assert!(text.contains("makes no claim"));
    assert!(!text.contains("no active findings"));
}

#[test]
fn active_verdict_shows_counts() {
    let text = comment_body(&all_sections(), &ctx());

    assert!(text.contains("1 active finding on Windows"));
    assert!(text.contains("- Active: 1 (failing 1, conflicting 0, slow 0)"));
    assert!(text.contains("- Unverified: 1 finding, 1 work item"));
}

#[test]
fn failure_and_slow_on_one_test_show_diagnostic_once() {
    let shared = diagnostic("assertion failed: unique-marker-text");
    let mut failing = finding(
        test_key(FindingKind::TestFailure, "both_test"),
        FindingStatus::Failing,
    );
    failing.diagnostic = Some(shared.clone());
    let mut slow = finding(
        test_key(FindingKind::SlowTest, "both_test"),
        FindingStatus::Slow,
    );
    slow.diagnostic = Some(shared);
    slow.duration = Some(SlowMeasurement {
        seconds: 6.25,
        threshold: threshold(),
        outcome: "failed".into(),
        reclassified: None,
    });

    let spec = fix_spec(
        &report(vec![failing, slow], CoverageVerdict::Active),
        &ctx(),
    );

    assert_eq!(spec.matches("unique-marker-text").count(), 1);
    assert!(spec.contains("shown under the test failure finding for the same test"));
    assert!(spec.contains("measured 6.25 s, threshold 5 s, outcome failed"));
    assert!(spec.contains("Slow test: `both_test`") && spec.contains("Test failure: `both_test`"));
}

#[test]
fn excerpt_strips_ansi_csi_osc_and_controls() {
    let raw = "\u{1b}[31mred\u{1b}[0m \u{1b}]8;;https://evil.example/\u{7}link\u{1b}]8;;\u{7} \
               \u{1b}]0;title\u{1b}\\done\u{0}\u{8}\u{202e}x\ttab";

    let Excerpt::Text { text, truncated } = sanitize_excerpt(raw, &[]) else {
        panic!("withheld")
    };

    assert_eq!(text, "red link donex\ttab");
    assert!(!truncated);
}

#[test]
fn excerpt_normalizes_line_endings() {
    let Excerpt::Text { text, .. } = sanitize_excerpt("one\r\ntwo\rthree\n", &[]) else {
        panic!("withheld")
    };

    assert_eq!(text, "one\ntwo\nthree");
}

#[test]
fn excerpt_caps_lines() {
    let raw: String = (1..=30).map(|n| format!("line {n}\n")).collect();

    let Excerpt::Text { text, truncated } = sanitize_excerpt(&raw, &[]) else {
        panic!("withheld")
    };

    assert!(truncated);
    assert_eq!(text.lines().count(), EXCERPT_MAX_LINES);
    assert!(text.ends_with("line 20"));
}

#[test]
fn excerpt_caps_bytes_on_a_char_boundary() {
    let raw = "é😀".repeat(1000);

    let Excerpt::Text { text, truncated } = sanitize_excerpt(&raw, &[]) else {
        panic!("withheld")
    };

    assert!(truncated);
    assert!(text.len() <= EXCERPT_MAX_BYTES && text.len() > EXCERPT_MAX_BYTES - 4);
    assert!(raw.starts_with(&text));
}

#[test]
fn truncated_diagnostic_is_marked_in_the_spec() {
    let mut failing = finding(
        test_key(FindingKind::TestFailure, "long_test"),
        FindingStatus::Failing,
    );
    failing.diagnostic = Some(diagnostic(&"é".repeat(5000)));

    let spec = fix_spec(&report(vec![failing], CoverageVerdict::Active), &ctx());

    assert!(spec.contains("Excerpt truncated to 20 lines and 4 KiB"));
}

#[test]
fn excerpt_redacts_secrets_tokens_queries_and_headers() {
    let raw = "context hunter2-secret-value here\n\
               token ghp_abcdefghijklmnopqrstuvwxyz0123456789 used\n\
               key AKIAABCDEFGHIJKLMNOP seen\n\
               Authorization: Basic dXNlcjpwYXNz\n\
               proxy-authorization: secret-proxy\n\
               auth Bearer eyJhbGciOiJIUzI1NiJ9.payload.sig ok\n\
               fetch https://user:pw@bucket.r2.example/key?X-Amz-Signature=deadbeef&X-Amz-Credential=c failed\n\
               -----BEGIN RSA PRIVATE KEY-----\nMIIEow\n-----END RSA PRIVATE KEY-----\n\
               plenty of ordinary words keep this excerpt publishable for the reader here\n\
               more ordinary words so redaction does not dominate the excerpt text at all";

    let raw = format!(
        "{raw}\n{}",
        "ordinary diagnostic prose that dominates the excerpt\n".repeat(6)
    );

    let excerpt = sanitize_excerpt(&raw, &["hunter2-secret-value".into()]);

    let Excerpt::Text { text, .. } = excerpt else {
        panic!("withheld: {excerpt:?}")
    };

    for leaked in [
        "hunter2",
        "ghp_",
        "AKIAABCD",
        "dXNlcjpwYXNz",
        "secret-proxy",
        "eyJhbGci",
        "user:pw",
        "deadbeef",
        "MIIEow",
    ] {
        assert!(!text.contains(leaked), "{leaked} survived: {text}");
    }
    assert!(text.contains("https://[REDACTED]@bucket.r2.example/key?[REDACTED] failed"));
    assert!(text.contains("[REDACTED PRIVATE KEY]"));
}

#[test]
fn unsafe_excerpt_is_withheld_and_summarized_with_class_and_source() {
    assert_eq!(
        sanitize_excerpt("\u{1b}[31m\u{1b}[0m\u{7}", &[]),
        Excerpt::Withheld(WithheldReason::Empty)
    );
    assert_eq!(
        sanitize_excerpt("ghp_abcdefghijklmnopqrstuvwxyz0123456789", &[]),
        Excerpt::Withheld(WithheldReason::MostlyRedacted)
    );

    let mut failing = finding(
        test_key(FindingKind::TestFailure, "secret_test"),
        FindingStatus::Failing,
    );
    failing.diagnostic = Some(diagnostic("ghp_abcdefghijklmnopqrstuvwxyz0123456789"));
    let spec = fix_spec(&report(vec![failing], CoverageVerdict::Active), &ctx());

    assert!(spec.contains("Excerpt withheld"));
    assert!(spec.contains("Failure class `test-panic`"));
    assert!(spec.contains("https://github.com/acme/widgets/actions/runs/42/attempts/1"));
    assert!(!spec.contains("ghp_"));
}

#[test]
fn inert_escapes_markdown_html_expressions_and_mentions() {
    let text = inert(
        "a|b <script>x</script> ${{ secrets.X }} {{ x }} $(id) `code` @user #12 & https://x.example",
    );

    assert!(text.contains("a\\|b"));
    assert!(text.contains("&lt;script&gt;") && !text.contains('<'));
    assert!(!text.contains("${{") && !text.contains("{{") && !text.contains("$("));
    assert!(text.contains("\\`code\\`"));
    assert!(!text.contains("@user") && text.contains("@\u{2060}user"));
    assert!(!text.contains("#12"));
    assert!(text.contains("&amp;"));
    assert!(!text.contains("https://"));
    assert!(inert("::file x.md").starts_with("\\::"));
    assert!(!inert("line\nbreak").contains('\n'));
}

#[test]
fn evidence_strings_render_inert_in_the_spec() {
    let hostile = "evil | <script> ${{ secrets.X }} {{ x }} @user #12";
    let mut failing = finding(
        test_key(FindingKind::TestFailure, hostile),
        FindingStatus::Failing,
    );
    failing.reason = "::file /etc/passwd".into();
    failing.diagnostic = Some(diagnostic("{{ ctx.x }}\n::file x\n``` fence"));

    let spec = fix_spec(&report(vec![failing], CoverageVerdict::Active), &ctx());

    assert!(!spec.contains("<script>"));
    assert!(!spec.contains("${{") && !spec.contains("{{"));
    assert!(!spec.contains("@user") && !spec.contains("#12"));
    assert!(!spec.lines().any(|line| line.trim_start().starts_with("::")));
    assert!(
        spec.contains("````text\n"),
        "fence is longer than the content's backtick run"
    );
}

#[test]
fn links_come_only_from_validated_identifiers() {
    let good = fix_spec(&all_sections(), &ctx());
    assert!(good.contains(&format!("https://github.com/acme/widgets/commit/{HEAD}")));
    assert!(good.contains("https://github.com/acme/widgets/actions/runs/42/job/77"));
    assert!(good.contains("key `rb/runs/42/1/ci-post-merge-record.json`"));

    let mut bad_repo = all_sections();
    bad_repo.repository = "acme/widgets/../evil?x=1".into();
    assert!(!fix_spec(&bad_repo, &ctx()).contains("https://"));

    let mut bad_commit = report(Vec::new(), CoverageVerdict::Green);
    bad_commit.evaluated_head = oid("not-a-commit](https://evil.example)");
    let text = comment_body(&bad_commit, &ctx());
    assert!(!text.contains("/commit/not"));
    assert!(!text.contains("https://evil.example"));
    assert!(text.contains("not a valid object ID"));
}

#[test]
fn comment_is_marked_and_links_artifact() {
    let text = comment_body(&all_sections(), &ctx());

    assert!(text.starts_with(&comment_marker(ReportEnvironment::Windows)));
    assert!(text.starts_with("<!-- os-failure-report:v1:windows-latest -->"));
    assert!(text.contains("https://github.com/acme/widgets/actions/runs/900/artifacts/901"));
    assert!(text.contains("expires 2026-12-23"));
    assert!(text.contains(&format!(
        "evidence-client failure-report preview --head {HEAD} --environment windows-latest"
    )));
}

#[test]
fn comment_overflow_keeps_counts_coverage_and_artifact_link() {
    let findings: Vec<Finding> = (0..40)
        .map(|n| {
            let mut failing = finding(
                test_key(FindingKind::TestFailure, &format!("big_{n}")),
                FindingStatus::Failing,
            );
            failing.diagnostic = Some(diagnostic(&format!("{n} {}", "x".repeat(4000))));
            failing
        })
        .collect();
    let big = report(findings, CoverageVerdict::Active);

    let text = comment_body(&big, &ctx());

    assert!(text.len() <= COMMENT_MAX_BYTES);
    assert!(text.contains("- Active: 40 (failing 40"));
    assert!(text.contains("- Required coverage: 4 of 4"));
    assert!(text.contains("actions/runs/900/artifacts/901"));
    assert!(text.contains("Finding details are omitted"));
    assert!(
        fix_spec(&big, &ctx()).len() > COMMENT_MAX_BYTES,
        "the spec keeps the complete report"
    );
}

#[test]
fn job_summary_lists_environments_and_run_events() {
    let mut wsl = report(Vec::new(), CoverageVerdict::Incomplete);
    wsl.environment = ReportEnvironment::Wsl2;
    let events = [RunEvent {
        subject: "ingestion @bot".into(),
        detail: "run without a plan".into(),
        source: Some(citation(55)),
    }];

    let text = job_summary(&[all_sections(), wsl], &events, &ctx());

    assert!(
        text.contains("## Windows (`windows-latest`)") && text.contains("## WSL2 (`wsl2-ubuntu`)")
    );
    assert!(text.contains("## Run events"));
    assert!(text.contains("ingestion @\u{2060}bot") && text.contains("run without a plan"));
    assert!(text.contains("actions/runs/55/attempts/1"));
}

#[test]
fn preview_files_cover_spec_comment_and_summary() {
    let report = all_sections();
    let files = preview_files(&report, &ctx());
    let paths: Vec<&str> = files.iter().map(|(path, _)| path.as_str()).collect();

    assert_eq!(
        paths,
        [
            "windows-latest/spec.md",
            "windows-latest/comment.md",
            "windows-latest/summary.md"
        ]
    );
    assert_eq!(files[0].1, fix_spec(&report, &ctx()));
}

#[test]
fn build_findings_show_producer_identity_and_impacted_cells() {
    let build = FindingKey::Build(BuildIdentity {
        producer: "ubuntu-latest".into(),
        package: "sniff".into(),
        target: "x86_64-unknown-linux-gnu".into(),
        profile: "ci".into(),
        stage: "archive".into(),
    });
    let mut failing = finding(build, FindingStatus::Failing);
    failing.impacted_cells.push(CellKey {
        package: "sniff-cli".into(),
        ..cell()
    });

    let spec = fix_spec(&report(vec![failing], CoverageVerdict::Active), &ctx());

    assert!(
        spec.contains(
            "producer `ubuntu-latest`, package `sniff`, target `x86_64-unknown-linux-gnu`"
        )
    );
    assert!(spec.contains("**Impacted cells:** `sniff` / `windows-latest` / `L1`; `sniff-cli`"));
}
