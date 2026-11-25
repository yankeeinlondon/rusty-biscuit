//! The failure reports' input readers: the slow threshold from
//! `.config/nextest.toml` and Nextest's JUnit report.
//!
//! Each group starts from one unedited fixture shaped like the real file and
//! changes one field or shape per case; a control proves the fixture itself
//! reads.

use evidence_client::failure_reports::junit::{JunitErrorKind, TestCase, TestOutcome, parse_nextest_report};
use evidence_client::failure_reports::threshold::{default_slow_period, is_slow, threshold_at};
use evidence_client::failure_reports::{Threshold, ThresholdState};
use evidence_client::git_inputs::ObjectId;

// ---------------------------------------------------------------------------
// threshold

/// An excerpt of the repository's `.config/nextest.toml`: a setup script, the
/// default profile, a per-test override, and a CI profile with a longer
/// period that must not decide the threshold.
const CONFIG: &str = r#"experimental = ["setup-scripts"]

[scripts.setup.build-ci-build]
command = 'just _ci_build_for_tests'

[profile.default]
test-threads = -2
retries = 0
slow-timeout = { period = "5s", terminate-after = 6 }
final-status-level = "slow"
junit = { path = "test-results.xml" }

[[profile.default.overrides]]
filter = 'binary_id(claudine-cli::l1) & test(/^sequence_budget::/)'
slow-timeout = { period = "30s", terminate-after = 3 }

[profile.ci]
slow-timeout = { period = "30s", terminate-after = 3 }
"#;

const TIMEOUT_LINE: &str = r#"slow-timeout = { period = "5s", terminate-after = 6 }"#;

fn config_with(from: &str, to: &str) -> String {
    assert!(CONFIG.contains(from), "the fixture contains {from:?}");
    CONFIG.replacen(from, to, 1)
}

/// Everything before the first profile: a configuration with none.
fn config_without_profiles() -> String {
    CONFIG[..CONFIG.find("[profile.default]").expect("the fixture has a default profile")].to_owned()
}

enum Expect {
    Seconds(f64),
    /// A located error at this TOML path.
    At(&'static str),
    /// Not valid TOML: located by byte offset.
    Syntax,
}

fn check_threshold(config: impl AsRef<str>, expect: Expect) {
    let result = default_slow_period(config.as_ref());
    match expect {
        Expect::Seconds(seconds) => assert_eq!(result, Ok(seconds)),
        Expect::At(location) => {
            let error = result.expect_err("the threshold is refused");
            assert_eq!(error.location, location, "{error}");
            assert!(!error.reason.is_empty());
        }
        Expect::Syntax => {
            let error = result.expect_err("the document is refused");
            assert!(error.location.starts_with("byte "), "{error}");
        }
    }
}

macro_rules! threshold_cases {
    ($($name:ident: $config:expr => $expect:expr;)*) => {
        $(
            #[test]
            fn $name() {
                check_threshold($config, $expect);
            }
        )*
    };
}

threshold_cases! {
    threshold_control_reads_the_default_inline_table: CONFIG => Expect::Seconds(5.0);
    threshold_reads_a_duration_string: config_with(TIMEOUT_LINE, r#"slow-timeout = "7s""#) => Expect::Seconds(7.0);
    threshold_reads_a_standard_table: config_with(TIMEOUT_LINE, "").replacen(
        "[[profile.default.overrides]]",
        "[profile.default.slow-timeout]\nperiod = \"8s\"\nterminate-after = 6\n\n[[profile.default.overrides]]",
        1,
    ) => Expect::Seconds(8.0);
    threshold_reads_a_dotted_key_table: config_with(TIMEOUT_LINE, r#"slow-timeout.period = "9s""#) => Expect::Seconds(9.0);
    threshold_reads_milliseconds: config_with(r#"period = "5s""#, r#"period = "2500ms""#) => Expect::Seconds(2.5);
    threshold_reads_a_bare_number_as_seconds: config_with(r#"period = "5s""#, r#"period = "5""#) => Expect::Seconds(5.0);
    threshold_reads_m_as_minutes: config_with(r#"period = "5s""#, r#"period = "2m""#) => Expect::Seconds(120.0);
    threshold_reads_min_as_minutes: config_with(r#"period = "5s""#, r#"period = "1min""#) => Expect::Seconds(60.0);
    threshold_reads_hours: config_with(r#"period = "5s""#, r#"period = "1h""#) => Expect::Seconds(3600.0);
    threshold_refuses_an_unknown_unit: config_with(r#"period = "5s""#, r#"period = "5fortnights""#)
        => Expect::At("profile.default.slow-timeout.period");
    threshold_refuses_a_negative_period: config_with(r#"period = "5s""#, r#"period = "-5s""#)
        => Expect::At("profile.default.slow-timeout.period");
    threshold_refuses_a_nonfinite_period: config_with(r#"period = "5s""#, &format!("period = \"{}s\"", "9".repeat(400)))
        => Expect::At("profile.default.slow-timeout.period");
    threshold_refuses_a_missing_profile_table: config_without_profiles() => Expect::At("profile");
    threshold_refuses_a_mistyped_profile: format!("profile = 5\n{}", config_without_profiles()) => Expect::At("profile");
    threshold_refuses_a_missing_default_profile: CONFIG.replace("profile.default", "profile.local")
        => Expect::At("profile.default");
    threshold_refuses_a_mistyped_default_profile: format!("profile = {{ default = \"fast\" }}\n{}", config_without_profiles())
        => Expect::At("profile.default");
    threshold_refuses_a_missing_slow_timeout: config_with(TIMEOUT_LINE, "") => Expect::At("profile.default.slow-timeout");
    threshold_refuses_an_empty_slow_timeout: config_with(TIMEOUT_LINE, r#"slow-timeout = """#)
        => Expect::At("profile.default.slow-timeout");
    threshold_refuses_a_mistyped_slow_timeout: config_with(TIMEOUT_LINE, "slow-timeout = 5")
        => Expect::At("profile.default.slow-timeout");
    threshold_refuses_a_missing_period: config_with(TIMEOUT_LINE, "slow-timeout = { terminate-after = 6 }")
        => Expect::At("profile.default.slow-timeout.period");
    threshold_refuses_an_empty_period: config_with(r#"period = "5s""#, r#"period = """#)
        => Expect::At("profile.default.slow-timeout.period");
    threshold_refuses_a_mistyped_period: config_with(r#"period = "5s""#, "period = 5")
        => Expect::At("profile.default.slow-timeout.period");
    threshold_refuses_a_duplicate_key: config_with(TIMEOUT_LINE, &format!("{TIMEOUT_LINE}\nslow-timeout = \"1s\""))
        => Expect::Syntax;
    threshold_refuses_a_duplicate_profile_table: CONFIG.to_owned() + "\n[profile.default]\nretries = 1\n" => Expect::Syntax;
    threshold_refuses_trailing_invalid_toml: CONFIG.to_owned() + "slow-timeout = \n" => Expect::Syntax;
}

fn object_id(digit: char) -> ObjectId {
    ObjectId(digit.to_string().repeat(40))
}

#[test]
fn threshold_at_a_commit_cites_the_blob_and_commit() {
    let state = threshold_at(CONFIG, object_id('a'), object_id('b'));
    assert_eq!(
        state,
        ThresholdState::Known(Threshold { seconds: 5.0, config_blob: object_id('a'), commit: object_id('b') })
    );
}

#[test]
fn threshold_at_a_commit_without_one_is_unavailable_at_the_file_and_field() {
    let state = threshold_at(&config_with(r#"period = "5s""#, "period = 5"), object_id('a'), object_id('b'));
    let ThresholdState::Unavailable { location, reason } = state else { panic!("expected unavailable, got {state:?}") };
    assert_eq!(location, ".config/nextest.toml: profile.default.slow-timeout.period");
    assert_eq!(reason, "expected a string, found integer");
}

fn five_seconds() -> Threshold {
    Threshold { seconds: 5.0, config_blob: object_id('a'), commit: object_id('b') }
}

#[test]
fn a_duration_equal_to_the_threshold_is_slow() {
    assert!(is_slow(5.0, &five_seconds()));
}

#[test]
fn a_duration_just_below_the_threshold_is_not_slow() {
    assert!(!is_slow(4.999, &five_seconds()));
}

#[test]
fn a_duration_just_above_the_threshold_is_slow() {
    assert!(is_slow(5.0001, &five_seconds()));
}

// ---------------------------------------------------------------------------
// JUnit

/// Shaped like a real `cargo nextest run` report: a setup script's suite,
/// then two binaries with a fast pass, a failure with its timing, a pass at
/// exactly 5 s, and a skipped case.
const REPORT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuites name="nextest-run" tests="5" skipped="1" failures="1" errors="0" uuid="3fb2561f-f556-4c90-9abd-fed31e43dc26" timestamp="2026-11-23T00:42:18.246-08:00" time="12.450">
    <testsuite name="@setup-script:build-ci-build" tests="1" skipped="0" errors="0" failures="0">
        <properties>
            <property name="command" value="just"/>
            <property name="args" value="_ci_build_for_tests"/>
        </properties>
        <testcase name="build-ci-build" classname="@setup-script:build-ci-build" timestamp="2026-11-23T00:42:18.247-08:00" time="0.572">
            <system-out>(stdout not captured)</system-out>
            <system-err>(stderr not captured)</system-err>
        </testcase>
    </testsuite>
    <testsuite name="repo-deps::bin/ci-build" tests="2" skipped="0" errors="0" failures="1">
        <testcase name="archive::tests::a_dynamic_library_include_is_spelled_for_the_producers_own_platform" classname="repo-deps::bin/ci-build" timestamp="2026-11-23T00:42:22.505-08:00" time="0.013"/>
        <testcase name="archive::tests::a_tampered_fixture_archive_is_refused" classname="repo-deps::bin/ci-build" timestamp="2026-11-23T00:42:22.505-08:00" time="6.204">
            <failure message="thread 'archive::tests::a_tampered_fixture_archive_is_refused' panicked at scripts/ci-build/archive.rs:812:9" type="test failure with exit code 101">assertion `left == right` failed
  left: 0
 right: 3</failure>
            <system-out></system-out>
            <system-err>thread 'archive::tests::a_tampered_fixture_archive_is_refused' panicked at scripts/ci-build/archive.rs:812:9:
assertion `left == right` failed</system-err>
        </testcase>
    </testsuite>
    <testsuite name="evidence-client::l1" tests="2" skipped="1" errors="0" failures="0">
        <testcase name="hosted::a_completed_run_is_ingested" classname="evidence-client::l1" timestamp="2026-11-23T00:42:23.001-08:00" time="5.000"/>
        <testcase name="real_conditional_writes::real_r2_round_trip" classname="evidence-client::l1" timestamp="2026-11-23T00:42:23.001-08:00" time="0.000">
            <skipped/>
        </testcase>
    </testsuite>
</testsuites>
"#;

const FAST: &str = "archive::tests::a_dynamic_library_include_is_spelled_for_the_producers_own_platform";
const FAILED: &str = "archive::tests::a_tampered_fixture_archive_is_refused";
const FAST_TIME: &str = r#"time="0.013""#;

fn report_with(from: &str, to: &str) -> String {
    assert!(REPORT.contains(from), "the fixture contains {from:?}");
    REPORT.replacen(from, to, 1)
}

fn case<'a>(cases: &'a [TestCase], name: &str) -> &'a TestCase {
    cases.iter().find(|case| case.name == name).unwrap_or_else(|| panic!("no case {name}"))
}

#[test]
fn junit_control_reads_every_test_case_and_no_setup_script() {
    let report = parse_nextest_report(REPORT.as_bytes()).expect("the fixture reads");
    assert_eq!(report.name, "nextest-run");
    let identities: Vec<(&str, &str, TestOutcome, Option<f64>)> = report
        .cases
        .iter()
        .map(|case| (case.binary.as_str(), case.name.as_str(), case.outcome, case.duration))
        .collect();
    assert_eq!(
        identities,
        [
            ("repo-deps::bin/ci-build", FAST, TestOutcome::Passed, Some(0.013)),
            ("repo-deps::bin/ci-build", FAILED, TestOutcome::Failed, Some(6.204)),
            ("evidence-client::l1", "hosted::a_completed_run_is_ingested", TestOutcome::Passed, Some(5.0)),
            ("evidence-client::l1", "real_conditional_writes::real_r2_round_trip", TestOutcome::Skipped, None),
        ]
    );
}

#[test]
fn junit_a_failed_test_keeps_its_timing_and_diagnostic() {
    let report = parse_nextest_report(REPORT.as_bytes()).expect("the fixture reads");
    let failed = case(&report.cases, FAILED);
    assert_eq!(failed.duration, Some(6.204));
    assert_eq!(
        failed.failure.as_deref(),
        Some(
            "thread 'archive::tests::a_tampered_fixture_archive_is_refused' panicked at \
             scripts/ci-build/archive.rs:812:9\nassertion `left == right` failed\n  left: 0\n right: 3"
        )
    );
    assert_eq!(case(&report.cases, FAST).failure, None);
}

#[test]
fn junit_cases_at_or_over_the_threshold_are_slow_whatever_their_outcome() {
    let report = parse_nextest_report(REPORT.as_bytes()).expect("the fixture reads");
    let ThresholdState::Known(threshold) = threshold_at(CONFIG, object_id('a'), object_id('b')) else {
        panic!("the config fixture has a threshold")
    };
    let slow: Vec<&str> = report
        .cases
        .iter()
        .filter(|case| case.duration.is_some_and(|seconds| is_slow(seconds, &threshold)))
        .map(|case| case.name.as_str())
        .collect();
    assert_eq!(slow, [FAILED, "hosted::a_completed_run_is_ingested"]);
}

#[test]
fn junit_a_skipped_case_has_no_duration_even_with_a_time() {
    let report = parse_nextest_report(report_with(r#"time="0.000""#, r#"time="1.500""#).as_bytes()).expect("reads");
    let skipped = case(&report.cases, "real_conditional_writes::real_r2_round_trip");
    assert_eq!((skipped.outcome, skipped.duration), (TestOutcome::Skipped, None));
}

#[test]
fn junit_an_error_element_fails_the_case() {
    let report = parse_nextest_report(report_with("<failure ", "<error ").replacen("</failure>", "</error>", 1).as_bytes())
        .expect("reads");
    assert_eq!(case(&report.cases, FAILED).outcome, TestOutcome::Failed);
}

#[test]
fn junit_a_flaky_failure_leaves_a_passed_case_passed() {
    let report = parse_nextest_report(
        report_with(
            r#"time="5.000"/>"#,
            r#"time="5.000"><flakyFailure message="first attempt" type="test failure">once</flakyFailure></testcase>"#,
        )
        .as_bytes(),
    )
    .expect("reads");
    let flaky = case(&report.cases, "hosted::a_completed_run_is_ingested");
    assert_eq!((flaky.outcome, flaky.failure.as_deref()), (TestOutcome::Passed, None));
}

#[test]
fn junit_escaped_names_are_decoded() {
    let report =
        parse_nextest_report(report_with(FAST, "tests::generic&lt;T&gt;_&amp;_&#x41;").as_bytes()).expect("reads");
    assert_eq!(report.cases[0].name, "tests::generic<T>_&_A");
}

#[test]
fn junit_a_cdata_diagnostic_is_read_verbatim() {
    let report = parse_nextest_report(
        report_with("assertion `left == right` failed\n  left: 0\n right: 3</failure>", "<![CDATA[panicked: <left> & <right>]]></failure>")
            .as_bytes(),
    )
    .expect("reads");
    let failure = case(&report.cases, FAILED).failure.as_deref().expect("a diagnostic");
    assert!(failure.ends_with("\npanicked: <left> & <right>"), "{failure}");
}

#[test]
fn junit_an_empty_self_closed_report_has_no_cases() {
    let empty = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"nextest-run\" tests=\"0\" failures=\"0\" errors=\"0\" time=\"0.001\"/>\n";
    let report = parse_nextest_report(empty.as_bytes()).expect("an empty run reads");
    assert_eq!((report.name.as_str(), report.cases.len()), ("nextest-run", 0));
}

#[test]
fn junit_a_report_of_only_setup_scripts_has_no_cases() {
    let start = REPORT.find("    <testsuite name=\"repo-deps").expect("the fixture has a binary");
    let end = REPORT.find("</testsuites>").expect("the fixture closes");
    let only_setup = format!("{}{}", &REPORT[..start], &REPORT[end..]);
    assert_eq!(parse_nextest_report(only_setup.as_bytes()).expect("reads").cases, []);
}

macro_rules! unknown_time {
    ($($name:ident: $time:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let report = parse_nextest_report(report_with(FAST_TIME, $time).as_bytes()).expect("the report still reads");
                let fast = case(&report.cases, FAST);
                assert_eq!((fast.outcome, fast.duration), (TestOutcome::Passed, None));
            }
        )*
    };
}

unknown_time! {
    junit_a_missing_time_is_unknown: "";
    junit_an_empty_time_is_unknown: r#"time="""#;
    junit_a_negative_time_is_unknown: r#"time="-0.5""#;
    junit_a_nonnumeric_time_is_unknown: r#"time="fast""#;
    junit_a_nan_time_is_unknown: r#"time="NaN""#;
    junit_an_infinite_time_is_unknown: r#"time="inf""#;
}

#[test]
fn junit_a_zero_time_is_a_known_duration() {
    let report = parse_nextest_report(report_with(FAST_TIME, r#"time="0""#).as_bytes()).expect("reads");
    assert_eq!(case(&report.cases, FAST).duration, Some(0.0));
}

fn refused(report: impl AsRef<str>) -> evidence_client::failure_reports::junit::JunitError {
    parse_nextest_report(report.as_ref().as_bytes()).expect_err("the report is refused")
}

macro_rules! refused_reports {
    ($($name:ident: $report:expr => $kind:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let error = refused($report);
                assert_eq!(error.kind, $kind, "{error}");
            }
        )*
    };
}

refused_reports! {
    junit_refuses_a_duplicate_attribute: report_with(FAST_TIME, r#"time="0.013" time="0.014""#) => JunitErrorKind::Malformed;
    junit_refuses_a_duplicate_attribute_it_does_not_read: report_with(FAST_TIME, r#"time="0.013" timestamp="x""#)
        => JunitErrorKind::Malformed;
    junit_refuses_a_duplicate_test_in_one_binary: report_with(FAILED, FAST) => JunitErrorKind::DuplicateIdentity;
    junit_refuses_a_duplicate_binary: report_with(r#"<testsuite name="evidence-client::l1""#, r#"<testsuite name="repo-deps::bin/ci-build""#)
        => JunitErrorKind::DuplicateIdentity;
    junit_refuses_a_report_without_its_root_end: report_with("</testsuites>\n", "") => JunitErrorKind::Truncated;
    junit_refuses_trailing_text: REPORT.to_owned() + "garbage\n" => JunitErrorKind::TrailingContent;
    junit_refuses_a_second_root: REPORT.to_owned() + "<testsuites name=\"nextest-run\"/>\n" => JunitErrorKind::TrailingContent;
    junit_refuses_a_testcase_directly_in_the_root: report_with(
        "    <testsuite name=\"@setup-script",
        "    <testcase name=\"stray\" classname=\"x\" time=\"0.1\"/>\n    <testsuite name=\"@setup-script",
    ) => JunitErrorKind::Nesting;
    junit_refuses_a_testcase_inside_a_testcase: report_with(
        "<system-out></system-out>",
        "<testcase name=\"nested\" time=\"0.1\"/>",
    ) => JunitErrorKind::Nesting;
    junit_refuses_a_root_other_than_testsuites: report_with("<testsuites ", "<testrun ").replacen("</testsuites>", "</testrun>", 1)
        => JunitErrorKind::Nesting;
    junit_refuses_a_testcase_without_a_name: report_with(&format!("name=\"{FAST}\" "), "") => JunitErrorKind::MissingName;
    junit_refuses_a_suite_with_an_empty_name: report_with(r#"name="evidence-client::l1""#, r#"name="""#)
        => JunitErrorKind::MissingName;
    junit_refuses_a_dtd: report_with("<testsuites ", "<!DOCTYPE testsuites>\n<testsuites ") => JunitErrorKind::Malformed;
    junit_refuses_a_mismatched_end_tag: report_with("</testsuite>\n    <testsuite name=\"evidence", "</testcase>\n    <testsuite name=\"evidence")
        => JunitErrorKind::Malformed;
    junit_refuses_an_empty_document: "" => JunitErrorKind::Truncated;
}

#[test]
fn junit_a_report_cut_mid_element_is_refused() {
    let cut = &REPORT[..REPORT.find(FAILED).expect("the fixture names the failure")];
    assert!(parse_nextest_report(cut.as_bytes()).is_err());
}

#[test]
fn junit_a_refusal_names_its_byte_offset_and_element_path() {
    let report = report_with(FAILED, FAST);
    let error = refused(&report);
    assert_eq!(error.path, "testsuites/testsuite[repo-deps::bin/ci-build]");
    let offset = usize::try_from(error.offset).expect("fits");
    assert!(report[..offset].ends_with('>'), "the offset ends the duplicate's start tag: {error}");
    assert!(report[..offset].contains(&format!("name=\"{FAST}\" classname=\"repo-deps::bin/ci-build\" timestamp")));
}
