//! L1 tests for `ci_planner::selection`.

/// The request's own inputs: `parse_args`' combination checks, the argument
/// parser, and each reader's robustness matrix (absent, null, wrong type, and
/// empty for every load-bearing field; duplicate keys; trailing content).
mod request_validation {
    use std::collections::BTreeMap;

    use ci_planner::PlanError;
    use ci_planner::doc::{Json, Object, compact, identity};
    use ci_planner::obj;
    use ci_planner::request::{ApplyRequest, ArgumentInputs, Invocation, Request, SelectRequest, Surface, parse_legacy_argv};
    use ci_planner::selection::readers;
    use evidence_client::plan_contract::PolicyDate;

    const HEAD: &str = "8c245898a84726505d2cbe2fda2f3f3f2fccd374";
    const BASE: &str = "27900815b17bb6e14c912a875a51a044df891863";

    fn today() -> PolicyDate {
        PolicyDate::parse("2026-11-25").expect("a date")
    }

    fn usage(result: ci_planner::error::Result<impl std::fmt::Debug>) -> String {
        match result {
            Err(PlanError::Usage(message)) => message,
            other => panic!("expected a usage error, got {other:?}"),
        }
    }

    fn runtime(result: ci_planner::error::Result<impl std::fmt::Debug>) -> String {
        match result {
            Err(PlanError::Runtime(message)) => message,
            other => panic!("expected a runtime error, got {other:?}"),
        }
    }

    /// `{prefix}[Errno 2] {the OS's text}: '{path}'`; the OS text differs on
    /// Windows.
    #[track_caller]
    fn assert_missing(message: &str, prefix: &str, path: &str) {
        let rest = message.strip_prefix(prefix).unwrap_or_else(|| panic!("{message:?} lacks {prefix:?}"));
        assert!(rest.starts_with("[Errno 2] ") && rest.ends_with(&format!(": '{path}'")), "{message:?}");
    }

    fn bytes(value: impl Into<Json>) -> Vec<u8> {
        compact(&value.into()).into_bytes()
    }

    /// Argument files held in memory; any other path is missing.
    #[derive(Default)]
    struct Memory(BTreeMap<String, Vec<u8>>);

    impl Memory {
        fn with(mut self, path: &str, data: impl Into<Vec<u8>>) -> Self {
            self.0.insert(path.to_owned(), data.into());
            self
        }
    }

    impl ArgumentInputs for Memory {
        fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
            self.0
                .get(path)
                .cloned()
                .ok_or_else(|| std::io::Error::from_raw_os_error(2))
        }

        fn read_stdin(&self) -> std::io::Result<Vec<u8>> {
            self.read("-")
        }

        fn prohibitions(&self, _directory: &str, _today: PolicyDate) -> ci_planner::error::Result<Object> {
            Ok(obj! { "wsl2-ubuntu" => obj! { "owner" => "o" } })
        }
    }

    fn parse(argv: &[&str], inputs: &Memory) -> ci_planner::error::Result<Invocation> {
        let argv: Vec<String> = argv.iter().map(|part| (*part).to_owned()).collect();
        parse_legacy_argv(&argv, Surface::Legacy, today(), inputs)
    }

    fn select_of(invocation: Invocation) -> SelectRequest {
        match invocation.request {
            Request::Select(request) => request,
            Request::Apply(_) => panic!("expected a selection"),
        }
    }

    // -----------------------------------------------------------------------
    // Combination checks
    // -----------------------------------------------------------------------

    #[test]
    fn an_empty_request_is_valid() {
        assert_eq!(SelectRequest::default().validate(), Ok(()));
        assert_eq!(ApplyRequest::default().validate(), Ok(()));
    }

    #[test]
    fn environment_refuses_repeats_exclusions_and_a_partial_workspace() {
        let mut request = SelectRequest {
            all: true,
            resolved_plan: true,
            environments: vec!["wsl2-ubuntu".into(), "windows-latest".into(), "wsl2-ubuntu".into()],
            ..SelectRequest::default()
        };
        assert_eq!(usage(request.validate()), "--environment repeats wsl2-ubuntu");
        request.environments = vec!["windows-latest".into()];
        assert_eq!(request.validate(), Ok(()));
        request.event = Some("push".into());
        request.files = vec!["a.rs".into()];
        assert_eq!(usage(request.validate()), "--environment cannot be combined with --event, a file list");
        let request = SelectRequest { environments: vec!["windows-latest".into()], all: true, ..SelectRequest::default() };
        assert_eq!(
            usage(request.validate()),
            "--environment selects the full workspace: it requires --all and --resolved-plan"
        );
    }

    #[test]
    fn release_comparison_and_guard_require_one_another_and_a_fresh_plan() {
        let request = SelectRequest { release_comparison: Some(Vec::new()), ..SelectRequest::default() };
        assert_eq!(usage(request.validate()), "--release-comparison and --release-guard require one another");
        let request = SelectRequest { release_guard: Some("release-guard".into()), ..SelectRequest::default() };
        assert_eq!(usage(request.validate()), "--release-comparison and --release-guard require one another");
        let request = SelectRequest {
            release_comparison: Some(Vec::new()),
            release_guard: Some("release-guard".into()),
            release_packages: Some(Vec::new()),
            ..SelectRequest::default()
        };
        assert_eq!(usage(request.validate()), "--release-comparison applies only to a fresh event plan");
    }

    #[test]
    fn failure_inputs_require_apply_and_exclude_each_other() {
        let inputs = Memory::default();
        assert_eq!(usage(parse(&["--failure-decision", "d"], &inputs)), "--failure-decision requires --apply-to");
        assert_eq!(usage(parse(&["--blocking-evidence", "b"], &inputs)), "--blocking-evidence requires --apply-to");
        assert_eq!(
            usage(parse(&["--apply-to", "p", "--failure-decision", "d", "--blocking-evidence", "b"], &inputs)),
            "--blocking-evidence and --failure-decision are alternative failure inputs"
        );
        let request = ApplyRequest { failure_decision: Some(Vec::new()), blocking_evidence: Some(Vec::new()), ..ApplyRequest::default() };
        assert_eq!(
            usage(request.validate()),
            "--blocking-evidence and --failure-decision are alternative failure inputs"
        );
    }

    #[test]
    fn release_packages_combine_only_with_revisions_and_outputs() {
        let request = SelectRequest { release_packages: Some(Vec::new()), all: true, ..SelectRequest::default() };
        assert_eq!(
            usage(request.validate()),
            "--release-packages-file selects its packages by name on every environment: it combines only with \
             --base, --head, --plan-out, and --resolved-plan"
        );
        let request = SelectRequest {
            release_packages: Some(Vec::new()),
            constraints: Some("store".into()),
            ..SelectRequest::default()
        };
        assert!(usage(request.validate()).starts_with("--release-packages-file selects"));
        let request = SelectRequest {
            release_packages: Some(Vec::new()),
            resolved_plan: true,
            base: BASE.into(),
            head: HEAD.into(),
            ..SelectRequest::default()
        };
        assert_eq!(request.validate(), Ok(()));
    }

    #[test]
    fn anchors_derive_every_diff_themselves() {
        let request = SelectRequest { anchors: Some(Vec::new()), deleted: vec!["a".into()], ..SelectRequest::default() };
        assert_eq!(
            usage(request.validate()),
            "--anchors derives every diff itself: it cannot be combined with --apply-to, --all, \
             --all-environments, --proven-event, --deleted, --renamed-from, or a file list"
        );
        let request = SelectRequest { anchors: Some(Vec::new()), event: Some("push".into()), ..SelectRequest::default() };
        assert_eq!(request.validate(), Ok(()));
    }

    #[test]
    fn full_recovery_anchors_need_a_known_reason_an_event_and_no_diff() {
        let recovery = |reason: &str| SelectRequest {
            full_recovery_anchors: Some(reason.into()),
            event: Some("push".into()),
            ..SelectRequest::default()
        };
        let request = SelectRequest { anchors: Some(Vec::new()), ..recovery("api-failure") };
        assert_eq!(
            usage(request.validate()),
            "--full-recovery-anchors replaces the anchor document: it excludes --anchors"
        );
        assert_eq!(
            usage(recovery("guess").validate()),
            "--full-recovery-anchors 'guess' is not a full-scope fallback reason; expected one of \
             bootstrap-no-run, api-failure, search-exhausted, policy-uncertified, no-qualifying-ancestor"
        );
        let request = SelectRequest { event: None, ..recovery("api-failure") };
        assert_eq!(
            usage(request.validate()),
            "--full-recovery-anchors plans the environments an event schedules: it requires --event"
        );
        let request = SelectRequest { all: true, ..recovery("api-failure") };
        assert_eq!(
            usage(request.validate()),
            "--full-recovery-anchors derives every diff itself: it cannot be combined with --apply-to, --all, \
             --all-environments, --deleted, --renamed-from, or a file list"
        );
        assert_eq!(recovery("api-failure").validate(), Ok(()));
        let request = SelectRequest { proven_event: Some("pull_request".into()), ..recovery("policy-uncertified") };
        assert_eq!(request.validate(), Ok(()));
    }

    #[test]
    fn artifact_repo_needs_anchors() {
        let request = SelectRequest { artifact_repo: Some("o/n".into()), ..SelectRequest::default() };
        assert_eq!(
            usage(request.validate()),
            "--artifact-repo probes inherited coverage and needs --anchors or --full-recovery-anchors"
        );
    }

    #[test]
    fn apply_performs_no_selection() {
        assert_eq!(
            usage(parse(&["--apply-to", "p", "--constraints", "store"], &Memory::default())),
            "--apply-to applies evidence to a carried plan and performs no selection: it cannot be combined \
             with --all, --constraints, --event, --all-environments, --proven-event, --deleted, \
             --renamed-from, or a file list"
        );
    }

    // -----------------------------------------------------------------------
    // The argument parser
    // -----------------------------------------------------------------------

    #[test]
    fn the_parser_builds_a_selection_with_the_reference_defaults() {
        let request = select_of(parse(&["--event", "push", "--resolved-plan", "--", "a.rs", "-b.rs"], &Memory::default()).expect("parse"));
        assert_eq!(request.base, ci_planner::NULL_OID);
        assert_eq!(request.head, ci_planner::NULL_OID);
        assert_eq!(request.event.as_deref(), Some("push"));
        assert_eq!(request.files, ["a.rs", "-b.rs"]);
        assert_eq!(request.today, Some(today()));
        assert!(request.resolved_plan);
    }

    #[test]
    fn the_arguments_file_tail_is_appended_after_every_other_argument() {
        let tail = b"--deleted\0gone.rs\0--renamed-from\0old.rs\0--\0new file.rs\0--x.rs\0".to_vec();
        let inputs = Memory::default().with("tail", tail);
        let invocation = parse(&["--arguments-file", "tail", "--event", "pull_request", "--plan-out", "plan.json"], &inputs).expect("parse");
        assert_eq!(invocation.plan_out.as_deref(), Some("plan.json"));
        let request = select_of(invocation);
        assert_eq!(request.deleted, ["gone.rs"]);
        assert_eq!(request.renamed_from, ["old.rs"]);
        assert_eq!(request.files, ["new file.rs", "--x.rs"]);
        assert_eq!(runtime(parse(&["--arguments-file"], &inputs)), "affected_scope: --arguments-file needs a path");
        assert_missing(&runtime(parse(&["--arguments-file", "absent"], &inputs)), "", "absent");
    }

    #[test]
    fn the_parser_refuses_what_argparse_refuses() {
        let inputs = Memory::default();
        assert_eq!(
            usage(parse(&["--event", "merge"], &inputs)),
            "argument --event: invalid choice: 'merge' (choose from 'pull_request', 'push', 'schedule', 'workflow_dispatch')"
        );
        assert_eq!(
            usage(parse(&["--plan-generation", "16"], &inputs)),
            "argument --plan-generation: invalid choice: 16 (choose from 10, 11, 12, 13, 14, 15)"
        );
        assert_eq!(
            usage(parse(&["--plan-generation", "ten"], &inputs)),
            "argument --plan-generation: invalid int value: 'ten'"
        );
        assert_eq!(usage(parse(&["--base"], &inputs)), "argument --base: expected one argument");
        assert_eq!(usage(parse(&["--base", "--all"], &inputs)), "argument --base: expected one argument");
        assert_eq!(usage(parse(&["--all=yes"], &inputs)), "argument --all: ignored explicit argument 'yes'");
        assert_eq!(usage(parse(&["a.rs", "--all", "b.rs"], &inputs)), "unrecognized arguments: b.rs");
        assert_eq!(usage(parse(&["--frobnicate"], &inputs)), "unrecognized arguments: --frobnicate");
        let request = select_of(parse(&["--plan-generation=11", "--base=x", "--base", "y"], &inputs).expect("parse"));
        assert_eq!(request.plan_generation, Some(11));
        assert_eq!(request.base, "y");
    }

    #[test]
    fn surfaces_restrict_the_legacy_flags() {
        let inputs = Memory::default().with("plan.json", b"{}".to_vec()).with("cells.json", b"[]".to_vec());
        let argv = |parts: &[&str]| parts.iter().map(|part| (*part).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            usage(parse_legacy_argv(&argv(&["--accepted-cells", "cells.json"]), Surface::Select, today(), &inputs)),
            "unrecognized arguments: --accepted-cells"
        );
        assert_eq!(
            usage(parse_legacy_argv(&argv(&["--accepted-cells", "cells.json"]), Surface::Apply, today(), &inputs)),
            "the following arguments are required: --selection"
        );
        let invocation = parse_legacy_argv(
            &argv(&["--selection", "plan.json", "--context", "context.json", "--accepted-cells", "cells.json"]),
            Surface::Apply,
            today(),
            &inputs,
        )
        .expect("parse");
        assert_eq!(invocation.context.as_deref(), Some("context.json"));
        let Request::Apply(request) = invocation.request else { panic!("expected an application") };
        assert_eq!(request.plan, b"{}");
        assert_eq!(request.accepted_cells.as_deref(), Some(&b"[]"[..]));
    }

    #[test]
    fn the_parser_reads_named_files_and_reports_unreadable_ones() {
        let inputs = Memory::default().with("anchors.json", b"{}".to_vec());
        let request = select_of(parse(&["--anchors", "anchors.json", "--event", "push", "--constraints", "store"], &inputs).expect("parse"));
        assert_eq!(request.anchors.as_deref(), Some(&b"{}"[..]));
        assert_eq!(request.constraints.as_deref(), Some("store"));
        assert!(request.prohibitions.contains("wsl2-ubuntu"));
        assert_missing(
            &runtime(parse(&["--release-packages-file", "absent.json"], &inputs)),
            "release packages file absent.json: unreadable: ",
            "absent.json",
        );
        assert_missing(&runtime(parse(&["--evidence-rejections", "absent.json"], &inputs)), "", "absent.json");
    }

    // -----------------------------------------------------------------------
    // read_release_packages
    // -----------------------------------------------------------------------

    fn release_document() -> Object {
        obj! { "kind" => "release_packages", "schema_version" => 1u64, "packages" => ci_planner::doc::strings(["sniff", "darkmatter"]) }
    }

    fn release_error(document: impl Into<Json>) -> String {
        let message = runtime(readers::read_release_packages("r.json", &bytes(document)));
        message.strip_prefix("release packages file r.json: ").expect("located").to_owned()
    }

    #[test]
    fn release_packages_accept_names_in_document_order_and_an_empty_list() {
        assert_eq!(readers::read_release_packages("r.json", &bytes(release_document())), Ok(vec!["sniff".into(), "darkmatter".into()]));
        let mut empty = release_document();
        empty.insert("packages", Json::Array(Vec::new()));
        assert_eq!(readers::read_release_packages("r.json", &bytes(empty)), Ok(Vec::new()));
    }

    #[test]
    fn release_packages_refuse_each_invalid_field() {
        assert_eq!(release_error(Json::Array(Vec::new())), "must be an object, found list");
        assert_eq!(release_error(release_document().without("packages")), "missing fields ['packages'], unknown fields []");
        let mut extra = release_document();
        extra.insert("extra", true);
        assert_eq!(release_error(extra), "missing fields [], unknown fields ['extra']");
        for (value, rendered) in [(Json::Null, "None"), (Json::uint(1), "1"), (Json::string(""), "''")] {
            let mut document = release_document();
            document.insert("kind", value);
            assert_eq!(release_error(document), format!("kind is {rendered}, expected 'release_packages'"));
        }
        for (value, rendered) in [(Json::Null, "None"), (Json::string("1"), "'1'"), (Json::Bool(true), "True")] {
            let mut document = release_document();
            document.insert("schema_version", value);
            assert_eq!(release_error(document), format!("schema_version is {rendered}, expected 1"));
        }
        let as_float = br#"{"kind":"release_packages","schema_version":1.0,"packages":[]}"#;
        assert_eq!(
            runtime(readers::read_release_packages("r.json", as_float)),
            "release packages file r.json: schema_version is 1.0, expected 1"
        );
        for (value, found) in [(Json::Null, "NoneType"), (Json::string("sniff"), "str")] {
            let mut document = release_document();
            document.insert("packages", value);
            assert_eq!(release_error(document), format!("packages must be a list, found {found}"));
        }
        for (items, message) in [
            (vec![Json::string("")], "packages[0] must be a non-empty string, found ''"),
            (vec![Json::Null], "packages[0] must be a non-empty string, found None"),
            (vec![Json::string("a"), Json::string("a")], "packages[1] repeats 'a'"),
        ] {
            let mut document = release_document();
            document.insert("packages", Json::Array(items));
            assert_eq!(release_error(document), message);
        }
    }

    #[test]
    fn release_packages_refuse_bad_bytes() {
        let read = |data: &[u8]| runtime(readers::read_release_packages("r.json", data));
        assert_eq!(read(b"\xff"), "release packages file r.json: unreadable: 'utf-8' codec can't decode byte 0xff in position 0: invalid start byte");
        assert_eq!(read("\u{feff}{}".as_bytes()), "release packages file r.json: starts with a byte-order mark");
        assert_eq!(read(br#"{"kind":1,"kind":2}"#), "release packages file r.json: invalid JSON: duplicate key 'kind'");
        assert!(read(b"{} {}").starts_with("release packages file r.json: invalid JSON: "));
        assert!(read(b"").starts_with("release packages file r.json: invalid JSON: "));
    }

    // -----------------------------------------------------------------------
    // read_accepted_cells and read_evidence_rejections
    // -----------------------------------------------------------------------

    #[test]
    fn accepted_cells_need_every_cell_key_present() {
        let cell = obj! { "package" => "sniff", "environment" => "ubuntu-latest", "gate" => "test", "outcome" => "pass" };
        let entries = readers::read_accepted_cells(&bytes(Json::Array(vec![Json::Object(cell.clone())]))).expect("valid");
        assert_eq!(entries, [Json::Object(cell.clone())]);
        assert_eq!(readers::read_accepted_cells(b"[]"), Ok(Vec::new()));
        // The reference tests key presence only: a null value is present.
        let mut null_gate = cell.clone();
        null_gate.insert("gate", Json::Null);
        assert!(readers::read_accepted_cells(&bytes(Json::Array(vec![Json::Object(null_gate)]))).is_ok());
        assert_eq!(
            runtime(readers::read_accepted_cells(&bytes(Json::Array(vec![Json::Object(cell.without("gate"))])))),
            "accepted cell {'package': 'sniff', 'environment': 'ubuntu-latest', 'outcome': 'pass'} is missing ['gate']"
        );
        assert_eq!(
            runtime(readers::read_accepted_cells(b"[null]")),
            "accepted cell None is missing ['environment', 'gate', 'package']"
        );
        assert_eq!(runtime(readers::read_accepted_cells(b"[1]")), "'int' object is not iterable");
        assert_eq!(runtime(readers::read_accepted_cells(b"{}")), "accepted cells must be a JSON list, got dict");
        assert_eq!(runtime(readers::read_accepted_cells(b"null")), "accepted cells must be a JSON list, got NoneType");
        assert_eq!(runtime(readers::read_accepted_cells(br#"[{"gate":1,"gate":2}]"#)), "duplicate key 'gate'");
        assert!(readers::read_accepted_cells(b"[] x").is_err());
    }

    #[test]
    fn evidence_rejections_are_a_list_of_strings() {
        assert_eq!(readers::read_evidence_rejections(br#"["stale-head"]"#), Ok(vec!["stale-head".to_owned()]));
        assert_eq!(readers::read_evidence_rejections(b"[]"), Ok(Vec::new()));
        for invalid in [&b"{}"[..], b"null", b"[1]", b"[null]", b"\"x\""] {
            assert_eq!(
                runtime(readers::read_evidence_rejections(invalid)),
                "evidence rejections must be a JSON list of strings"
            );
        }
        assert!(readers::read_evidence_rejections(b"[] []").is_err());
    }

    // -----------------------------------------------------------------------
    // read_known_failures
    // -----------------------------------------------------------------------

    const PLAN_TEXT: &str = r#"{"event":"push","head":"8c245898a84726505d2cbe2fda2f3f3f2fccd374"}"#;

    fn plan() -> Json {
        evidence_client::canonical::load_strict(PLAN_TEXT.as_bytes(), 1 << 20).expect("plan")
    }

    fn failure() -> Object {
        obj! {
            "package" => "sniff", "environment" => "wsl2-ubuntu", "gate" => "test",
            "origin" => "local", "reason" => "timed out", "outcome" => "fail",
            "evidence" => obj! { "ref" => "r2:runs/1", "observation" => "o1", "commit" => HEAD },
        }
    }

    fn decision(failures: Vec<Json>) -> Object {
        obj! {
            "kind" => "decision", "schema_version" => 1u64, "scope" => "main", "head" => HEAD,
            "plan_sha256" => identity(PLAN_TEXT), "known_failures" => Json::Array(failures),
        }
    }

    fn known(document: impl Into<Json>) -> ci_planner::error::Result<Vec<Json>> {
        readers::read_known_failures("d.json", &bytes(document), PLAN_TEXT, &plan())
    }

    #[test]
    fn known_failures_bind_to_this_exact_main_plan() {
        assert_eq!(known(decision(vec![Json::Object(failure())])), Ok(vec![Json::Object(failure())]));
        assert_eq!(known(decision(Vec::new())), Ok(Vec::new()));
        let refused = "d.json: known failures require a decision for this exact main plan";
        for (key, value) in [
            ("kind", Some(Json::string("receipt"))),
            ("kind", None),
            ("schema_version", Some(Json::string("1"))),
            ("schema_version", Some(Json::Null)),
            ("scope", Some(Json::string("pr"))),
            ("head", Some(Json::string(BASE))),
            ("head", None),
            ("plan_sha256", Some(Json::string(&identity("{}")))),
        ] {
            let mut document = decision(Vec::new());
            match value {
                Some(value) => {
                    document.insert(key, value);
                }
                None => {
                    document.remove(key);
                }
            }
            assert_eq!(runtime(known(document)), refused, "{key}");
        }
        assert_eq!(runtime(known(Json::Array(Vec::new()))), refused);
        let pull_request = r#"{"event":"pull_request","head":"8c245898a84726505d2cbe2fda2f3f3f2fccd374"}"#;
        let carried = evidence_client::canonical::load_strict(pull_request.as_bytes(), 1 << 20).expect("plan");
        let mut document = decision(Vec::new());
        document.insert("plan_sha256", identity(pull_request));
        assert_eq!(runtime(readers::read_known_failures("d.json", &bytes(document), pull_request, &carried)), refused);
    }

    #[test]
    fn known_failures_refuse_each_invalid_failure() {
        for value in [None, Some(Json::Null), Some(Json::Object(Object::new()))] {
            let mut document = decision(Vec::new());
            match value {
                Some(value) => document.insert("known_failures", value),
                None => document.remove("known_failures").map(|_| &mut document).expect("present"),
            };
            assert_eq!(runtime(known(document)), "d.json: /known_failures must be a list");
        }
        let label = "malformed-receipt: d.json /known_failures/0";
        for (key, value, message) in [
            ("package", None, format!("{label} /package must be a nonempty string")),
            ("package", Some(Json::Null), format!("{label} /package must be a nonempty string")),
            ("package", Some(Json::string(" \t")), format!("{label} /package must be a nonempty string")),
            ("origin", Some(Json::string("hosted")), format!("{label} must name a verified off-run failure")),
            ("outcome", Some(Json::string("pass")), format!("{label} must name a verified off-run failure")),
            (
                "evidence",
                Some(Json::Object(obj! { "ref" => "notes:x", "observation" => "o", "commit" => HEAD })),
                format!("{label} /evidence must cite an R2 or inbox observation at a full commit"),
            ),
        ] {
            let mut entry = failure();
            match value {
                Some(value) => {
                    entry.insert(key, value);
                }
                None => {
                    entry.remove(key);
                }
            }
            assert_eq!(runtime(known(decision(vec![Json::Object(entry)]))), message, "{key}");
        }
        assert_eq!(
            runtime(known(decision(vec![Json::uint(1)]))),
            format!("{label} known failure evidence must be an object")
        );
        assert_eq!(
            runtime(known(decision(vec![Json::Object(failure()), Json::Object(failure())]))),
            "d.json: /known_failures/1 repeats ('sniff', 'wsl2-ubuntu', 'test')"
        );
    }

    // -----------------------------------------------------------------------
    // read_blocking_evidence
    // -----------------------------------------------------------------------

    /// A real resolved plan (the documents pull request's) and its first
    /// cell's key.
    fn carried_plan(corpus: &std::path::Path) -> (Json, [String; 3]) {
        let data = std::fs::read(corpus.join("blobs/3cd380d331914e3b1d8d5a6323b0468bb4fbd476291d8ea2888554c9697f87a9"))
            .expect("read the carried plan");
        let plan = evidence_client::plan_contract::load_document(&data).expect("load the carried plan");
        let cell = plan.as_object().and_then(|plan| plan.get("cells")).and_then(Json::as_array).expect("cells")[0]
            .as_object()
            .expect("a cell")
            .clone();
        let key = ["package", "environment", "gate"].map(|name| cell.get(name).and_then(Json::as_str).expect("key").to_owned());
        (plan, key)
    }

    fn blocking(key: &[String; 3]) -> Object {
        obj! {
            "package" => key[0].as_str(), "environment" => key[1].as_str(), "gate" => key[2].as_str(),
            "kind" => "failure", "reason" => "failed on its anchor",
            "references" => Json::Array(vec![Json::Object(obj! { "identifier" => "obs-1", "source" => "r2" })]),
        }
    }

    #[test]
    fn blocking_evidence_names_unaccepted_cells_of_the_plan() {
        let corpus = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
        let (plan, key) = carried_plan(&corpus);
        let read = |entries: Vec<Json>, accepted: &[Json]| {
            readers::read_blocking_evidence("b.json", &bytes(Json::Array(entries)), &plan, accepted, today())
        };
        let entry = Json::Object(blocking(&key));
        assert_eq!(read(vec![entry.clone()], &[]), Ok(vec![entry.clone()]));
        assert_eq!(read(Vec::new(), &[]), Ok(Vec::new()));
        let cell = key.join("/");
        assert_eq!(
            runtime(read(vec![entry.clone(), entry.clone()], &[])),
            format!("b.json /1 repeats {cell}; entries are sorted and unique by package, environment, gate")
        );
        let mut elsewhere = blocking(&key);
        elsewhere.insert("package", "zz-not-planned");
        assert_eq!(
            runtime(read(vec![Json::Object(elsewhere)], &[])),
            format!("b.json /0 names zz-not-planned/{}/{}, which is not a cell of the plan", key[1], key[2])
        );
        let mut pass = blocking(&key);
        pass.insert("outcome", "pass");
        assert_eq!(
            runtime(read(vec![entry.clone()], &[Json::Object(pass)])),
            format!("b.json /0 blocks {cell}, which the accepted cells also pass")
        );
        assert_eq!(
            runtime(readers::read_blocking_evidence("b.json", b"{}", &plan, &[], today())),
            "b.json: blocking evidence must be a JSON list, got dict"
        );
        assert!(
            runtime(readers::read_blocking_evidence("b.json", b"[]", &Json::Object(Object::new()), &[], today()))
                .starts_with("the plan to apply evidence to is invalid: ")
        );
    }

    #[test]
    fn blocking_evidence_refuses_each_invalid_member() {
        let corpus = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
        let (plan, key) = carried_plan(&corpus);
        let read = |entry: Json| runtime(readers::read_blocking_evidence("b.json", &bytes(Json::Array(vec![entry])), &plan, &[], today()));
        assert_eq!(read(Json::uint(1)), "b.json /0 must be an object, got int");
        for (member, value, message) in [
            ("package", None, "b.json /0/package must be a nonempty string"),
            ("reason", Some(Json::string("")), "b.json /0/reason must be a nonempty string"),
            ("kind", Some(Json::string("maybe")), "b.json /0/kind must be one of failure, conflict, got 'maybe'"),
            ("kind", None, "b.json /0/kind must be one of failure, conflict, got None"),
            ("references", Some(Json::Array(Vec::new())), "b.json /0/references must be a nonempty list"),
            ("references", Some(Json::Null), "b.json /0/references must be a nonempty list"),
            ("references", Some(Json::Array(vec![Json::Object(obj! { "identifier" => "i" })])), "b.json /0/references/0/source must be a nonempty string"),
            ("extra", Some(Json::Bool(true)), "b.json /0/extra is not a blocking-evidence member"),
        ] {
            let mut entry = blocking(&key);
            match value {
                Some(value) => {
                    entry.insert(member, value);
                }
                None => {
                    entry.remove(member);
                }
            }
            assert_eq!(read(Json::Object(entry)), message, "{member}");
        }
        let doubled = Json::Array(vec![
            Json::Object(obj! { "identifier" => "i", "source" => "s" }),
            Json::Object(obj! { "identifier" => "i", "source" => "s" }),
        ]);
        let mut entry = blocking(&key);
        entry.insert("references", doubled);
        assert_eq!(read(Json::Object(entry)), "b.json /0/references/1 repeats an earlier reference");
    }

    // -----------------------------------------------------------------------
    // read_release_comparison
    // -----------------------------------------------------------------------

    fn verified() -> Object {
        obj! {
            "schema_version" => 1u64, "head" => HEAD, "outcome" => "verified", "reason" => "verified",
            "pr" => 7u64, "base" => BASE, "base_tree" => BASE, "head_tree" => HEAD,
            "packages" => ci_planner::doc::strings(["darkmatter", "sniff"]),
        }
    }

    fn comparison_error(document: Object) -> String {
        runtime(readers::read_release_comparison(&bytes(document), HEAD))
    }

    #[test]
    fn release_comparisons_accept_each_outcome_shape() {
        assert_eq!(readers::read_release_comparison(&bytes(verified()), HEAD), Ok(verified()));
        let ordinary = obj! { "schema_version" => 1u64, "head" => HEAD, "outcome" => "ordinary", "reason" => "ordinary-change" };
        assert!(readers::read_release_comparison(&bytes(ordinary), HEAD).is_ok());
        let unavailable = obj! { "schema_version" => 1u64, "head" => HEAD, "outcome" => "unavailable", "reason" => "stale-base", "pr" => 3u64 };
        assert!(readers::read_release_comparison(&bytes(unavailable), HEAD).is_ok());
    }

    #[test]
    fn release_comparisons_refuse_each_invalid_field() {
        let with = |key: &str, value: Json| {
            let mut document = verified();
            document.insert(key, value);
            document
        };
        assert_eq!(comparison_error(with("pr", Json::Null)), "release comparison.pr: is null; an optional field is omitted, never null");
        assert_eq!(comparison_error(with("extra", Json::uint(1))), "release comparison.extra: is not a field of this document");
        assert_eq!(comparison_error(verified().without("head")), "release comparison.head: is absent");
        assert_eq!(comparison_error(with("schema_version", Json::string("1"))), "schema_version: must be an integer, found str");
        assert_eq!(comparison_error(with("schema_version", Json::uint(2))), "release comparison.schema_version must be 1");
        assert_eq!(comparison_error(with("head", Json::string(BASE))), "release comparison.head is not the planned head");
        assert_eq!(comparison_error(with("head", Json::string(""))), "head: must not be empty");
        assert_eq!(comparison_error(with("head", Json::uint(1))), "head: must be a string, found int");
        assert_eq!(comparison_error(with("head", Json::string("abc"))), "head: must be a full 40-digit commit SHA, found 'abc'");
        assert_eq!(
            comparison_error(with("outcome", Json::string("maybe"))),
            "release comparison.outcome: must be one of ['ordinary', 'verified', 'unavailable'], found 'maybe'"
        );
        assert_eq!(
            comparison_error(with("reason", Json::string("ordinary-change"))),
            "release comparison.reason: must be one of ['verified'], found 'ordinary-change'"
        );
        assert_eq!(comparison_error(verified().without("base")), "release comparison is verified and lacks base");
        assert_eq!(comparison_error(with("pr", Json::uint(0))), "release comparison.pr: must be positive, found 0");
        assert_eq!(comparison_error(with("pr", Json::string("7"))), "release comparison.pr: must be an integer, found str");
        assert_eq!(comparison_error(with("base_tree", Json::string(""))), "base_tree: must not be empty");
        assert_eq!(comparison_error(with("packages", Json::string("sniff"))), "release comparison.packages: must be a list, found str");
        assert_eq!(
            comparison_error(with("packages", ci_planner::doc::strings([""]))),
            "release comparison.packages[0]: must be a non-empty string, found ''"
        );
        for packages in [Json::Array(Vec::new()), ci_planner::doc::strings(["sniff", "darkmatter"]), ci_planner::doc::strings(["a", "a"])] {
            assert_eq!(comparison_error(with("packages", packages)), "release comparison.packages must be a non-empty, sorted set of names");
        }
        let ordinary = obj! { "schema_version" => 1u64, "head" => HEAD, "outcome" => "ordinary", "reason" => "ordinary-change", "pr" => 1u64 };
        assert_eq!(comparison_error(ordinary), "release comparison is ordinary and carries pr");
        let unavailable = obj! { "schema_version" => 1u64, "head" => HEAD, "outcome" => "unavailable", "reason" => "stale-base", "base" => BASE };
        assert_eq!(comparison_error(unavailable), "release comparison is unavailable and carries more than its pull request");
        assert_eq!(
            runtime(readers::read_release_comparison(b"[]", HEAD)),
            "release comparison: must be an object, found list"
        );
        assert_eq!(runtime(readers::read_release_comparison(br#"{"pr":1,"pr":2}"#, HEAD)), "duplicate key 'pr'");
        assert!(readers::read_release_comparison(b"{} 1", HEAD).is_err());
    }

    // -----------------------------------------------------------------------
    // read_prohibitions
    // -----------------------------------------------------------------------

    fn record(environment: Option<Json>, expiry: &str) -> Object {
        let mut record = obj! { "reason" => "already run", "owner" => "ken", "expiry" => expiry };
        if let Some(environment) = environment {
            record.insert("environment", environment);
        }
        record
    }

    fn store(records: &[(&str, Vec<u8>)]) -> tempfile::TempDir {
        let directory = tempfile::tempdir().expect("create a store");
        for (path, data) in records {
            let target = directory.path().join(path);
            std::fs::create_dir_all(target.parent().expect("a parent")).expect("create a store directory");
            std::fs::write(target, data).expect("write a record");
        }
        directory
    }

    #[test]
    fn prohibitions_bind_active_and_readable_malformed_records() {
        let directory = store(&[
            ("a.json", bytes(record(Some(Json::string("wsl2-ubuntu")), "2026-11-25"))),
            ("b.json", bytes(record(Some(Json::string("windows-latest")), "2026-11-24"))),
            ("repo/c.json", {
                let mut malformed = record(Some(Json::string("macos-latest")), "2026-12-01");
                malformed.insert("branchh", "main");
                bytes(malformed)
            }),
            ("repo/d.json", bytes(record(Some(Json::string("")), "2026-12-01"))),
            ("repo/e.json", bytes(record(Some(Json::Null), "2026-12-01"))),
            ("repo/f.json", bytes(record(None, "2026-12-01"))),
            ("repo/g.json", b"{not json".to_vec()),
            ("repo/h.txt", bytes(record(Some(Json::string("ubuntu-latest")), "2026-12-01"))),
        ]);
        let prohibitions = readers::read_prohibitions(directory.path(), today()).expect("load the store");
        let expected = obj! {
            "wsl2-ubuntu" => obj! { "owner" => "ken", "reason" => "already run", "expiry" => "2026-11-25", "source" => "a.json" },
            "macos-latest" => obj! { "owner" => "ken", "reason" => "already run", "expiry" => "2026-12-01", "source" => "c.json" },
        };
        assert_eq!(prohibitions, expected);
    }

    #[test]
    fn a_malformed_record_keeps_whatever_fields_it_has() {
        let mut malformed = record(Some(Json::string("wsl2-ubuntu")), "next week");
        malformed.remove("reason");
        malformed.insert("owner", Json::uint(7));
        let directory = store(&[("x.json", bytes(malformed))]);
        let prohibitions = readers::read_prohibitions(directory.path(), today()).expect("load the store");
        let expected = obj! {
            "wsl2-ubuntu" => obj! { "owner" => 7u64, "reason" => "", "expiry" => "next week", "source" => "x.json" },
        };
        assert_eq!(prohibitions, expected);
    }

    #[test]
    fn a_later_record_replaces_an_earlier_one_in_place() {
        let directory = store(&[
            ("a.json", bytes(record(Some(Json::string("wsl2-ubuntu")), "2026-12-01"))),
            ("b.json", bytes(record(Some(Json::string("windows-latest")), "2026-12-01"))),
            ("c.json", bytes(record(Some(Json::string("wsl2-ubuntu")), "2026-12-02"))),
        ]);
        let prohibitions = readers::read_prohibitions(directory.path(), today()).expect("load the store");
        let names: Vec<String> = prohibitions.keys().map(|key| key.to_string_lossy()).collect();
        assert_eq!(names, ["wsl2-ubuntu", "windows-latest"]);
        let source = prohibitions.get("wsl2-ubuntu").and_then(Json::as_object).and_then(|entry| entry.get("source"));
        assert_eq!(source.and_then(Json::as_str), Some("c.json"));
    }

    #[test]
    fn a_missing_store_binds_nothing_and_an_unreadable_one_fails() {
        let directory = tempfile::tempdir().expect("create a store");
        assert_eq!(readers::read_prohibitions(&directory.path().join("absent"), today()), Ok(Object::new()));
        std::fs::write(directory.path().join("file"), b"").expect("write a file");
        assert_eq!(readers::read_prohibitions(&directory.path().join("file"), today()), Ok(Object::new()));
        std::fs::create_dir(directory.path().join("record.json")).expect("create a directory record");
        let message = runtime(readers::read_prohibitions(directory.path(), today()));
        assert!(message.starts_with("cannot read the constraint store at "), "{message}");
        assert!(message.contains("record.json"), "{message}");
    }

    // -----------------------------------------------------------------------
    // Python renderings
    // -----------------------------------------------------------------------

    #[test]
    fn values_render_as_python_repr_and_type_names() {
        let value = evidence_client::canonical::load_strict(br#"{"a":[1,2.5,1e16,true,null,"it's"]}"#, 1 << 10).expect("load");
        assert_eq!(readers::repr(Some(&value)), r#"{'a': [1, 2.5, 1e+16, True, None, "it's"]}"#);
        assert_eq!(readers::type_name(&value), "dict");
        assert_eq!(readers::type_name_of(None), "NoneType");
    }
}

/// `package_cells` and the evidence rules that resolve a cell's execution;
/// the guard owner's and the test-input selections; the per-package closure
/// facts. Ports the unit-level assertions of `CheckCellTests`,
/// `DependentCheckSchedulingTests`, `DependentSeamTests`,
/// `CompanionAttachmentTests`, `L2BackendAxisTests`, `GatesFalseScopeTests`,
/// `NonPropagationTests`, `TestInputSelectionTests`, and
/// `ReportingCommandEvidenceTests`.
mod cells {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    use ci_planner::discovery::{DependencyKind, MemberGraph, Packages};
    use ci_planner::doc::{Json, Object, ObjectExt};
    use ci_planner::inputs::Reference;
    use ci_planner::obj;
    use ci_planner::selection::cells::{
        Accepted, Members, Overlay, accepted_passes, archive_guard_lint_reason, archive_guard_only_selection,
        cell_evidence, check_arguments, closure_directories, dependent_seam, dependent_seam_reason, feature_args,
        gap_record, mark_known_failure, native_closure, never_reusable, non_gating_package_record, package_cells,
        project_cell, seam_native, select_test_inputs, test_input_only_cells, uncovered_target_kinds,
        whole_environment_evidence,
    };
    use evidence_client::plan_contract::{REPORTING_PLAN_SCHEMA_VERSION, RESOLVED_PLAN_SCHEMA_VERSION};
    use evidence_client::plan_contract::selectors::Selector;

    pub(crate) const COMPATIBLE: u32 = RESOLVED_PLAN_SCHEMA_VERSION;
    pub(crate) const REPORTING: u32 = REPORTING_PLAN_SCHEMA_VERSION;

    pub(crate) fn json(text: &str) -> Json {
        evidence_client::canonical::load_strict(text.as_bytes(), 1 << 20).expect("fixture JSON")
    }

    pub(crate) fn object(text: &str) -> Object {
        json(text).as_object().cloned().expect("a fixture object")
    }

    pub(crate) fn kinds(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    /// `environments_for_tests`: the four environments, Linux producing for
    /// WSL2, with no GUI backend declared.
    pub(crate) fn environments_for_tests() -> Vec<Object> {
        let producer = |host: &str, arch: &str, abi: &str, libc: &str, executes: &str| {
            format!(
                r#"{{"host": "{host}", "target": "{host}", "profile": "test", "rustflags": "", "cargo_config": [],
                "linker": "cc", "archive_format": "tar.zst", "nextest": "latest", "executes": {executes},
                "runtime": {{"arch": "{arch}", "abi": "{abi}", "libc": "{libc}", "native_libraries": []}}}}"#
            )
        };
        let events = r#"["pull_request", "push", "schedule", "workflow_dispatch"]"#;
        let text = format!(
            r#"[
            {{"name": "ubuntu-latest", "runner": "ubuntu-latest", "native_key": "ubuntu-latest", "events": {events},
              "capabilities": {{"tmux": true, "headless_browser": true, "node_pnpm": true, "cargo_toolchain": true,
                                "archive_only": false}},
              "build": {ubuntu}}},
            {{"name": "windows-latest", "runner": "windows-latest", "native_key": "windows-latest", "events": {events},
              "capabilities": {{"tmux": {{"available": false, "reason": "no Windows port", "owner": "@yankeeinlondon",
                                          "expiry": "2027-01-31"}},
                                "headless_browser": false, "node_pnpm": false, "cargo_toolchain": true,
                                "archive_only": false}},
              "build": {windows}}},
            {{"name": "macos-latest", "runner": "macos-latest", "native_key": "macos-latest", "events": {events},
              "capabilities": {{"tmux": true, "headless_browser": false, "node_pnpm": false, "cargo_toolchain": true,
                                "archive_only": false}},
              "build": {macos}}},
            {{"name": "wsl2-ubuntu", "runner": "windows-latest", "native_key": "ubuntu-latest", "events": {events},
              "capabilities": {{"tmux": {{"available": false, "reason": "archive-only leg", "owner": "@yankeeinlondon",
                                          "expiry": "2026-12-31"}},
                                "headless_browser": false, "node_pnpm": false, "cargo_toolchain": false,
                                "archive_only": true}},
              "build": {{"nextest": "latest",
                         "runtime": {{"arch": "x86_64", "abi": "gnu", "libc": "glibc", "native_libraries": []}}}}}}
            ]"#,
            ubuntu = producer("x86_64-unknown-linux-gnu", "x86_64", "gnu", "glibc", r#"["ubuntu-latest", "wsl2-ubuntu"]"#),
            windows = producer("x86_64-pc-windows-msvc", "x86_64", "msvc", "msvc", r#"["windows-latest"]"#),
            macos = producer("aarch64-apple-darwin", "aarch64", "darwin", "libSystem", r#"["macos-latest"]"#),
        );
        json(&text).as_array().expect("a list").iter().map(|item| item.as_object().cloned().expect("an object")).collect()
    }

    pub(crate) fn only(environments: &[Object], names: &[&str]) -> Vec<Object> {
        environments.iter().filter(|entry| names.contains(&entry.str_of("name").unwrap_or_default())).cloned().collect()
    }

    /// `CheckCellTests.ARGUMENTS`, as `package_ci_policy` shapes a record.
    pub(crate) fn policy_record(package: &str) -> Object {
        let mut record = object(
            r#"{"gates": true, "tiers": ["L1"], "l2_backends": [], "features": [], "all_features": false,
                "l1_include_slow": false, "companion_suites": [], "requires_toolchain": false, "native": {},
                "archive_includes": [], "sidecars": [], "source_inputs": [], "unimplemented": null,
                "runner_tools": []}"#,
        );
        record.insert("package", package);
        record
    }

    fn with(mut record: Object, key: &str, value: Json) -> Object {
        record.insert(key, value);
        record
    }

    fn cells_of(record: &Object, target_kinds: &[&str], overlay: &Overlay<'_>, dependents: &[&str]) -> Vec<Object> {
        package_cells(record, "a", &kinds(target_kinds), &environments_for_tests(), overlay, &kinds(dependents), COMPATIBLE)
            .expect("cells")
    }

    pub(crate) fn by_key(cells: &[Object]) -> BTreeMap<(String, String), Object> {
        cells
            .iter()
            .map(|cell| {
                let part = |name: &str| cell.str_of(name).expect("a key member").to_owned();
                ((part("environment"), part("gate")), cell.clone())
            })
            .collect()
    }

    fn key(environment: &str, gate: &str) -> (String, String) {
        (environment.to_owned(), gate.to_owned())
    }

    fn checks(cells: &[Object]) -> Vec<Object> {
        cells.iter().filter(|cell| cell.str_of("gate") == Some("check")).cloned().collect()
    }

    fn names(entries: Option<&[Json]>) -> Vec<String> {
        entries
            .unwrap_or_default()
            .iter()
            .filter_map(|entry| entry.as_object().and_then(|entry| entry.str_of("name")).map(str::to_owned))
            .collect()
    }

    fn accepted(entries: &[(&str, &str, &str, Object)]) -> Accepted {
        entries
            .iter()
            .map(|(package, environment, gate, entry)| {
                (((*package).to_owned(), (*environment).to_owned(), (*gate).to_owned()), entry.clone())
            })
            .collect()
    }

    fn constraint() -> Object {
        object(r#"{"owner": "ken", "reason": "do not touch Windows for this branch", "expiry": "2099-01-01", "source": "current.json"}"#)
    }

    // CheckCellTests ---------------------------------------------------------

    #[test]
    fn an_example_target_is_checked_on_every_toolchain_host() {
        let checks = checks(&cells_of(&policy_record("a"), &["lib", "example"], &Overlay::default(), &[]));
        let hosts: Vec<&str> = checks.iter().filter_map(|cell| cell.str_of("environment")).collect();
        assert_eq!(hosts, ["ubuntu-latest", "windows-latest", "macos-latest"]);
        assert!(checks.iter().all(|cell| cell.strings_of("target_kinds") == Some(kinds(&["example"]))));
        let cell = &checks[0];
        assert_eq!(cell.str_of("compile_coverage_from"), Some("check"));
        assert_eq!(cell.str_of("execution"), Some("execute"));
        assert_eq!(
            cell.str_of("selection_reason"),
            Some(
                "example target(s) are compiled by no test gate; checked on ubuntu-latest, which also stands \
                 for wsl2-ubuntu (archive built here, never compiles)"
            )
        );
        assert!(!cell.contains("profile"), "a check runs no archive");
    }

    #[test]
    fn a_plan_of_windows_alone_lints_and_checks_there() {
        let environments = only(&environments_for_tests(), &["windows-latest"]);
        let cells = package_cells(&policy_record("a"), "a", &kinds(&["lib", "example"]), &environments, &Overlay::default(), &[], COMPATIBLE)
            .expect("cells");
        let gates: Vec<&str> = cells.iter().filter_map(|cell| cell.str_of("gate")).collect();
        assert_eq!(gates, ["lint", "check", "L1"]);
    }

    #[test]
    fn check_arguments_carry_exactly_the_uncovered_selectors() {
        for (declared, expected) in [
            (&["lib", "example"][..], "-p a --examples"),
            (&["lib", "bench"][..], "-p a --benches"),
            (&["lib", "bin", "test", "example", "bench"][..], "-p a --examples --benches"),
            (&["lib", "bin", "test"][..], "-p a"),
        ] {
            let rendered = check_arguments("a", &kinds(declared), "");
            assert_eq!(rendered, expected, "{declared:?}");
            for banned in ["--all-targets", "--lib", "--bins", "--tests"] {
                assert!(!rendered.contains(banned), "{rendered}");
            }
        }
        assert_eq!(check_arguments("a", &kinds(&["lib", "bench"]), "--features x"), "-p a --benches --features x");
        assert_eq!(uncovered_target_kinds(&kinds(&["bench", "lib", "example"])), kinds(&["example", "bench"]));
    }

    #[test]
    fn l1_only_kinds_get_no_check_cell_and_no_selector() {
        assert!(checks(&cells_of(&policy_record("a"), &["lib", "bin", "test"], &Overlay::default(), &[])).is_empty());
        assert_eq!(check_arguments("a", &kinds(&["lib", "bin", "test"]), ""), "-p a");
    }

    #[test]
    fn a_reused_l1_reuses_the_check_of_its_own_host() {
        let evidence = object(r#"{"origin": "local", "evidence": "refs/notes/ci-local/ubuntu-latest"}"#);
        let macos = object(r#"{"origin": "local", "evidence": "refs/notes/ci-local/macos-latest"}"#);
        let accepted = accepted(&[("a", "ubuntu-latest", "L1", evidence), ("a", "macos-latest", "L1", macos)]);
        let overlay = Overlay { accepted: Some(&accepted), ..Overlay::default() };
        let cells = by_key(&cells_of(&policy_record("a"), &["lib", "example"], &overlay, &[]));
        assert_eq!(cells[&key("ubuntu-latest", "L1")].str_of("execution"), Some("reuse"));
        let check = &cells[&key("ubuntu-latest", "check")];
        assert_eq!(check.str_of("execution"), Some("reuse"));
        assert_eq!(check.str_of("origin"), Some("local"));
        let proof = check.object_of("evidence").expect("evidence");
        assert_eq!(proof.str_of("covered_by"), Some("L1"));
        assert_eq!(proof.str_of("evidence"), Some("refs/notes/ci-local/ubuntu-latest"));
        assert_eq!(proof.str_of("measurements"), Some("compile-only; covered by the passing L1 on ubuntu-latest"));
        assert!(!proof.contains("counts"), "test counts are not a check measurement");
        assert_eq!(cells[&key("macos-latest", "L1")].str_of("execution"), Some("reuse"));
        assert_eq!(cells[&key("macos-latest", "check")].str_of("execution"), Some("reuse"));
        assert_eq!(cells[&key("windows-latest", "check")].str_of("execution"), Some("execute"));
    }

    #[test]
    fn a_whole_environment_acceptance_does_not_satisfy_a_check() {
        let whole = whole_environment_evidence(&kinds(&["ubuntu-latest"]));
        assert_eq!(
            whole.object_of("ubuntu-latest"),
            Some(&object(r#"{"origin": "local", "evidence": "refs/notes/ci-local/ubuntu-latest"}"#))
        );
        let overlay = Overlay { whole_environments: Some(&whole), ..Overlay::default() };
        let cells = by_key(&cells_of(&policy_record("a"), &["lib", "example"], &overlay, &[]));
        assert_eq!(cells[&key("ubuntu-latest", "L1")].str_of("execution"), Some("reuse"));
        assert_eq!(cells[&key("ubuntu-latest", "check")].str_of("execution"), Some("execute"));
    }

    #[test]
    fn a_check_that_compiles_dependents_is_never_reused() {
        let evidence = object(r#"{"origin": "local", "evidence": "refs/notes/ci-local/ubuntu-latest"}"#);
        let accepted = accepted(&[("a", "ubuntu-latest", "L1", evidence)]);
        let overlay = Overlay { accepted: Some(&accepted), ..Overlay::default() };
        let cells = by_key(&cells_of(&policy_record("a"), &["lib", "example"], &overlay, &["b"]));
        let check = &cells[&key("ubuntu-latest", "check")];
        assert_eq!(check.bool_of("reusable"), Some(false));
        assert_eq!(check.str_of("execution"), Some("execute"));
        assert_eq!(check.strings_of("dependents"), Some(kinds(&["b"])));
        assert!(check.str_of("selection_reason").expect("a reason").ends_with(&format!("; {}", dependent_seam_reason("a", &kinds(&["b"])))));
        for (generation, never) in [(13, true), (14, true), (15, false)] {
            assert_eq!(never_reusable(check, generation), Ok(never), "generation {generation}");
        }
    }

    #[test]
    fn a_prohibited_check_environment_turns_the_check_cell_prohibited() {
        let prohibited = obj! { "ubuntu-latest" => constraint() };
        let overlay = Overlay { prohibitions: Some(&prohibited), ..Overlay::default() };
        let checked = checks(&cells_of(&policy_record("a"), &["lib", "bench"], &overlay, &[]));
        assert_eq!(checked.len(), 3);
        assert_eq!(checked[0].str_of("state"), Some("prohibited"));
        assert_eq!(checked[0].str_of("execution"), Some("omit"));
        assert_eq!(checked[0].str_of("origin"), Some("none"));
        assert_eq!(checked[0].object_of("prohibition"), Some(&constraint()));
        let elsewhere = obj! { "windows-latest" => constraint() };
        let overlay = Overlay { prohibitions: Some(&elsewhere), ..Overlay::default() };
        let checked = checks(&cells_of(&policy_record("a"), &["lib", "bench"], &overlay, &[]));
        assert_eq!(checked.iter().filter_map(|cell| cell.str_of("execution")).collect::<Vec<_>>(), ["execute", "omit", "execute"]);
    }

    // DependentCheckSchedulingTests (cell placement) -------------------------

    #[test]
    fn a_dependents_only_check_runs_on_every_scheduled_toolchain_host() {
        let record = policy_record("alpha-core");
        let unscheduled = only(&environments_for_tests(), &["windows-latest", "wsl2-ubuntu"]);
        let cells = package_cells(&record, "alpha", &kinds(&["lib"]), &unscheduled, &Overlay::default(), &kinds(&["beta-app"]), COMPATIBLE)
            .expect("cells");
        let hosts: Vec<String> = checks(&cells).iter().filter_map(|cell| cell.str_of("environment").map(str::to_owned)).collect();
        assert_eq!(hosts, ["windows-latest"], "the guest has no toolchain");

        let cells = package_cells(&record, "alpha", &kinds(&["lib"]), &environments_for_tests(), &Overlay::default(), &kinds(&["beta-app"]), COMPATIBLE)
            .expect("cells");
        let checked = checks(&cells);
        assert_eq!(checked.len(), 3);
        let check = &checked[0];
        assert_eq!(check.str_of("environment"), Some("ubuntu-latest"));
        assert_eq!(check.strings_of("target_kinds"), Some(Vec::new()));
        assert_eq!(check.strings_of("dependents"), Some(kinds(&["beta-app"])));
        assert_eq!(check.bool_of("reusable"), Some(false));
        assert_eq!(
            check.str_of("selection_reason"),
            Some(
                "no target kind of alpha-core needs a check; also compiles 1 unchanged dependent(s) against \
                 alpha-core's public API: beta-app; checked on ubuntu-latest"
            )
        );
    }

    #[test]
    fn dependents_are_sorted_into_the_seam_and_its_reason() {
        let cells = cells_of(&policy_record("a"), &["lib", "example"], &Overlay::default(), &["zeta", "beta"]);
        let check = &checks(&cells)[0];
        assert_eq!(check.strings_of("dependents"), Some(kinds(&["beta", "zeta"])));
        assert_eq!(
            dependent_seam_reason("a", &kinds(&["beta", "zeta"])),
            "also compiles 2 unchanged dependent(s) against a's public API: beta, zeta"
        );
        assert!(check.str_of("selection_reason").expect("a reason").contains("; also compiles 2 unchanged"));
    }

    // DependentSeamTests (seam and native parts) -----------------------------

    struct Workspace {
        packages: Packages,
        graph: MemberGraph,
        policy: Object,
    }

    /// `alpha-core` (lib) ← `beta-app` (bin, test) and ← `gamma-tool` (lib,
    /// example); `alpha-core` normal-depends on `zlib-sys`; `beta-app`
    /// dev-depends on `gamma-tool`.
    fn workspace() -> Workspace {
        let member = |name: &str, directory: &str, targets: &[&str]| {
            let targets: Vec<Json> = targets
                .iter()
                .map(|kind| Json::Object(obj! { "kind" => ci_planner::doc::strings([*kind]), "name" => name }))
                .collect();
            obj! {
                "id" => format!("{name}-id"),
                "name" => name,
                "manifest_path" => format!("/ws/{directory}/Cargo.toml"),
                "targets" => targets,
            }
        };
        let mut packages = Packages::new();
        for (name, directory, targets) in [
            ("alpha-core", "alpha/lib", &["lib"][..]),
            ("beta-app", "beta/app", &["bin", "test"][..]),
            ("gamma-tool", "gamma/tool", &["lib", "example"][..]),
            ("zlib-sys", "vendor/zlib-sys", &["lib"][..]),
        ] {
            packages.insert(format!("{name}-id"), member(name, directory, targets));
        }
        let edge = |kind: DependencyKind| BTreeSet::from([kind]);
        let mut graph = MemberGraph::new();
        graph.insert("alpha-core-id".into(), BTreeMap::from([("zlib-sys-id".into(), edge(DependencyKind::Normal))]));
        graph.insert(
            "beta-app-id".into(),
            BTreeMap::from([
                ("alpha-core-id".into(), edge(DependencyKind::Normal)),
                ("gamma-tool-id".into(), edge(DependencyKind::Dev)),
            ]),
        );
        graph.insert("gamma-tool-id".into(), BTreeMap::from([("alpha-core-id".into(), edge(DependencyKind::Normal))]));
        graph.insert("zlib-sys-id".into(), BTreeMap::new());
        let mut policy = Object::new();
        for name in ["alpha-core", "beta-app", "gamma-tool", "zlib-sys"] {
            policy.insert(name, policy_record(name));
        }
        let native = |text: &str| json(text);
        policy.get_mut("zlib-sys").and_then(Json::as_object_mut).expect("a record").insert(
            "native",
            native(r#"{"ubuntu-latest": ["zlib1g-dev", "pkg-config"], "macos-latest": ["zlib"]}"#),
        );
        policy.get_mut("gamma-tool").and_then(Json::as_object_mut).expect("a record").insert(
            "native",
            native(r#"{"ubuntu-latest": ["pkg-config", "libssl-dev"]}"#),
        );
        Workspace { packages, graph, policy }
    }

    fn members(workspace: &Workspace) -> Members<'_> {
        Members::new(Path::new("/ws"), &workspace.packages, &workspace.graph, &workspace.policy).expect("members")
    }

    #[test]
    fn a_seam_compiles_every_dependent_with_the_union_of_their_selectors() {
        let workspace = workspace();
        let members = members(&workspace);
        let seam = dependent_seam(&kinds(&["gamma-tool", "beta-app"]), &members, 14).expect("a seam").expect("dependents");
        assert_eq!(seam.strings_of("dependents"), Some(kinds(&["beta-app", "gamma-tool"])));
        assert_eq!(seam.str_of("check_args"), Some("-p beta-app -p gamma-tool --lib --bins --tests"));
        let inputs = seam.strings_of("input_paths").expect("the dependents' files");
        for dependent in ["beta-app", "gamma-tool"] {
            let own = closure_directories(&format!("{dependent}-id"), &members).expect("a closure");
            assert!(own.iter().all(|directory| inputs.contains(directory)), "{dependent}: {inputs:?}");
        }
        let earlier = dependent_seam(&kinds(&["beta-app"]), &members, 13).expect("a seam").expect("dependents");
        assert!(!earlier.contains("input_paths"), "a generation that never reuses the check");
        let single = dependent_seam(&kinds(&["beta-app"]), &members, 14).expect("a seam").expect("dependents");
        assert_eq!(single.str_of("check_args"), Some("-p beta-app --bins --tests"), "no selector is a no-op");
        assert_eq!(dependent_seam(&[], &members, 14), Ok(None));
        assert!(dependent_seam(&kinds(&["absent"]), &members, 14).is_err());
    }

    #[test]
    fn native_closures_merge_each_members_prerequisites_sorted() {
        let workspace = workspace();
        let members = members(&workspace);
        let closure = native_closure("beta-app-id", &members).expect("a closure");
        assert_eq!(closure.strings_of("ubuntu-latest"), Some(kinds(&["libssl-dev", "pkg-config", "zlib1g-dev"])));
        assert_eq!(closure.strings_of("macos-latest"), Some(kinds(&["zlib"])));
        assert_eq!(native_closure("zlib-sys-id", &members).expect("a closure").len(), 2);
        assert_eq!(
            seam_native(&kinds(&["gamma-tool"]), &members),
            Ok(kinds(&["libssl-dev", "pkg-config", "zlib1g-dev"])),
            "the dependents host installs the whole closure of every compiled dependent"
        );
        assert_eq!(
            closure_directories("beta-app-id", &members),
            Ok(kinds(&["alpha/lib", "beta/app", "gamma/tool", "vendor/zlib-sys"]))
        );
        assert_eq!(
            closure_directories("gamma-tool-id", &members),
            Ok(kinds(&["alpha/lib", "gamma/tool", "vendor/zlib-sys"])),
            "a dependency's dev-dependency is not built"
        );
    }

    // CompanionAttachmentTests -----------------------------------------------

    fn companion_cells(suites: &[&str]) -> BTreeMap<(String, String), Object> {
        let record = with(policy_record("homelab-server"), "companion_suites", ci_planner::doc::strings(suites));
        by_key(&cells_of(&record, &["lib"], &Overlay::default(), &[]))
    }

    #[test]
    fn only_the_declaring_environments_cell_loses_its_reuse() {
        let cells = companion_cells(&["homelab-frontend"]);
        let hosting = &cells[&key("ubuntu-latest", "L1")];
        assert_eq!(hosting.bool_of("reusable"), Some(false));
        assert_eq!(names(hosting.array_of("companions")), ["homelab-frontend"]);
        assert_eq!(hosting.bool_of("requires_node"), Some(true));
        for environment in ["macos-latest", "windows-latest", "wsl2-ubuntu"] {
            let elsewhere = &cells[&key(environment, "L1")];
            assert_eq!(elsewhere.bool_of("reusable"), Some(true), "{environment}");
            assert!(!elsewhere.contains("companions"), "{environment}");
            assert!(!elsewhere.contains("requires_node"), "{environment} has no node_pnpm");
        }
    }

    #[test]
    fn a_package_with_no_companion_keeps_every_cell_reusable() {
        let cells = companion_cells(&[]);
        for environment in ["ubuntu-latest", "macos-latest", "windows-latest", "wsl2-ubuntu"] {
            let cell = &cells[&key(environment, "L1")];
            assert_eq!(cell.bool_of("reusable"), Some(true), "{environment}");
            assert_eq!(cell.str_of("profile"), Some("ci"));
            assert!(!cell.contains("requires_node"), "no suite needs Node");
        }
        assert_eq!(cells[&key("wsl2-ubuntu", "L1")].str_of("compile_coverage_from"), Some("ubuntu-latest archive build"));
        assert_eq!(cells[&key("ubuntu-latest", "lint")].bool_of("reusable"), Some(true));
        assert!(!cells[&key("ubuntu-latest", "lint")].contains("profile"));
    }

    #[test]
    fn the_lint_cell_carries_only_the_suites_that_lint() {
        let cells = companion_cells(&["homelab-frontend"]);
        let lint = &cells[&key("ubuntu-latest", "lint")];
        let companions = lint.array_of("companions").expect("companions");
        assert_eq!(names(Some(companions)), ["homelab-frontend"]);
        let first = companions[0].as_object().expect("a companion");
        assert_eq!(first.str_of("recipe"), Some("cd homelab && just lint-frontend"));
        assert_eq!(first.get("counts"), Some(&Json::Null));
        assert_eq!(first.str_of("counts_reason"), Some("a lint gate reports no test counts"));
    }

    #[test]
    fn a_test_only_companion_leaves_the_lint_cell_empty() {
        let cells = companion_cells(&["test_schema.py"]);
        assert_eq!(names(cells[&key("ubuntu-latest", "L1")].array_of("companions")), ["test_schema.py"]);
        assert!(!cells[&key("ubuntu-latest", "lint")].contains("companions"));
        assert!(!cells[&key("ubuntu-latest", "L1")].contains("requires_node"), "a Python suite provisions no Node");
    }

    #[test]
    fn a_node_runner_tool_provisions_node_only_where_it_is_hosted() {
        let record = with(policy_record("web"), "runner_tools", ci_planner::doc::strings(["pnpm-10"]));
        let cells = by_key(&cells_of(&record, &["lib"], &Overlay::default(), &[]));
        assert_eq!(cells[&key("ubuntu-latest", "L1")].bool_of("requires_node"), Some(true));
        assert!(!cells[&key("macos-latest", "L1")].contains("requires_node"));
        assert!(!cells[&key("ubuntu-latest", "lint")].contains("requires_node"), "only a build gate provisions it");
    }

    // L2BackendAxisTests -----------------------------------------------------

    fn with_gui(mut environments: Vec<Object>, hosts_wezterm: &str) -> Vec<Object> {
        for environment in &mut environments {
            let name = environment.str_of("name").unwrap_or_default().to_owned();
            let capabilities = environment.get_mut("capabilities").and_then(Json::as_object_mut).expect("capabilities");
            capabilities.insert("wezterm", name == hosts_wezterm);
            capabilities.insert("kitty", false);
        }
        environments
    }

    #[test]
    fn a_mixed_backend_package_requires_only_what_each_environment_hosts() {
        let record = with(
            with(policy_record("a"), "tiers", ci_planner::doc::strings(["L2"])),
            "l2_backends",
            ci_planner::doc::strings(["wezterm", "tmux", "kitty"]),
        );
        let environments = with_gui(environments_for_tests(), "macos-latest");
        let cells = by_key(
            &package_cells(&record, "a", &kinds(&["lib"]), &environments, &Overlay::default(), &[], COMPATIBLE).expect("cells"),
        );
        assert_eq!(cells[&key("ubuntu-latest", "L2")].strings_of("backends"), Some(kinds(&["tmux"])));
        assert_eq!(cells[&key("macos-latest", "L2")].strings_of("backends"), Some(kinds(&["tmux", "wezterm"])));
        let windows = &cells[&key("windows-latest", "L2")];
        assert_eq!(windows.str_of("execution"), Some("omit"));
        assert_eq!(windows.str_of("state"), Some("accepted-gap"), "tmux is a governed gap there");
        assert!(!windows.contains("backends"), "a gap requires nothing");
        let gap = windows.object_of("gap").expect("a gap");
        assert_eq!(gap.str_of("capability"), Some("tmux"));
        assert_eq!(gap.str_of("owner"), Some("@yankeeinlondon"));
        assert_eq!(
            cells[&key("ubuntu-latest", "L2")].str_of("selection_reason"),
            Some("a declares the L2 tier with backend(s) wezterm, tmux, kitty")
        );
    }

    #[test]
    fn a_backend_no_environment_hosts_executes_nowhere_with_an_ungoverned_gap() {
        let record = with(
            with(policy_record("a"), "tiers", ci_planner::doc::strings(["L1", "L2"])),
            "l2_backends",
            ci_planner::doc::strings(["kitty"]),
        );
        let environments = with_gui(environments_for_tests(), "nowhere");
        let cells = package_cells(&record, "a", &kinds(&["lib"]), &environments, &Overlay::default(), &[], COMPATIBLE).expect("cells");
        for cell in cells.iter().filter(|cell| cell.str_of("gate") == Some("L2")) {
            assert_eq!(cell.str_of("execution"), Some("omit"));
            assert_eq!(cell.str_of("state"), Some("pending"), "an ungoverned gap is never accepted");
            assert_eq!(cell.bool_of("reusable"), Some(false));
            assert_eq!(
                cell.object_of("gap"),
                Some(&obj! { "capability" => "kitty", "governed" => false, "policy" => ".github/ci/environments.json" })
            );
        }
        assert!(cells.iter().any(|cell| cell.str_of("execution") == Some("execute")), "the other cells still execute");
    }

    #[test]
    fn a_toolchain_suite_is_a_gap_on_the_archive_guest() {
        let record = with(policy_record("a"), "requires_toolchain", Json::Bool(true));
        let cells = by_key(&cells_of(&record, &["lib"], &Overlay::default(), &[]));
        let guest = &cells[&key("wsl2-ubuntu", "L1")];
        assert_eq!(guest.str_of("execution"), Some("omit"));
        assert_eq!(guest.object_of("gap").and_then(|gap| gap.str_of("capability")), Some("cargo_toolchain"));
        assert!(!guest.contains("profile"));
        assert_eq!(cells[&key("ubuntu-latest", "L1")].str_of("execution"), Some("execute"));
    }

    #[test]
    fn a_browser_tier_executes_only_where_a_headless_browser_is_hosted() {
        let record = with(policy_record("a"), "tiers", ci_planner::doc::strings(["browser"]));
        let cells = by_key(&cells_of(&record, &["lib"], &Overlay::default(), &[]));
        assert_eq!(cells[&key("ubuntu-latest", "browser")].str_of("execution"), Some("execute"));
        assert_eq!(cells[&key("ubuntu-latest", "browser")].str_of("profile"), Some("ci"));
        let macos = &cells[&key("macos-latest", "browser")];
        assert_eq!(macos.str_of("execution"), Some("omit"));
        assert_eq!(macos.object_of("gap").and_then(|gap| gap.bool_of("governed")), Some(false));
    }

    #[test]
    fn a_gap_record_takes_the_first_governed_capability() {
        let windows = &environments_for_tests()[1];
        let gap = gap_record(windows, &kinds(&["headless_browser", "tmux"])).expect("a gap");
        assert_eq!(
            gap,
            object(
                r#"{"capability": "tmux", "governed": true, "policy": ".github/ci/environments.json",
                    "owner": "@yankeeinlondon", "reason": "no Windows port", "expiry": "2027-01-31"}"#
            )
        );
        assert_eq!(gap_record(windows, &[]).expect("a gap").str_of("capability"), Some(""));
        assert!(gap_record(windows, &kinds(&["kitty"])).is_err(), "an undeclared capability is the reference's KeyError");
    }

    // GatesFalseScopeTests / NonPropagationTests (cell parts) ----------------

    #[test]
    fn a_gates_false_package_launches_nothing_and_carries_its_exclusion() {
        let exclusion = object(r#"{"exclusion_class": "capability", "owner": "ken", "reason": "no runner", "expiry": null}"#);
        let record = with(with(policy_record("quiet"), "gates", Json::Bool(false)), "exclusion", Json::Object(exclusion.clone()));
        let shaped = non_gating_package_record(&record, "quiet", "source change in quiet/src/lib.rs").expect("a record");
        assert_eq!(shaped.str_of("selection_reason"), Some("source change in quiet/src/lib.rs; gates = false, so it launches nothing"));
        assert_eq!(shaped.strings_of("gates"), Some(Vec::new()));
        assert_eq!(shaped.object_of("native"), Some(&Object::new()));
        assert_eq!(shaped.object_of("exclusion"), Some(&exclusion));
        let names: Vec<String> = shaped.keys().map(|key| key.to_string_lossy()).collect();
        assert_eq!(
            names,
            [
                "package", "area", "selection_reason", "gates", "targets", "tiers", "test_args", "check_args",
                "l2_backends", "runner_tools", "companion_suites", "archive_includes", "sidecars", "l1_include_slow",
                "native", "exclusion"
            ]
        );
    }

    #[test]
    fn a_seam_dependent_brings_no_tier_tool_or_companion_into_the_check() {
        let record = with(
            with(policy_record("a"), "companion_suites", ci_planner::doc::strings(["homelab-frontend"])),
            "runner_tools",
            ci_planner::doc::strings(["node-22"]),
        );
        let check = checks(&cells_of(&record, &["lib"], &Overlay::default(), &["b"])).remove(0);
        assert!(!check.contains("companions"));
        assert!(!check.contains("requires_node"));
        assert!(!check.contains("profile"));
        let mut lint = record.clone();
        lint.insert("tiers", Json::Array(Vec::new()));
        let gates: Vec<String> = cells_of(&lint, &["lib"], &Overlay::default(), &[])
            .iter()
            .filter_map(|cell| cell.str_of("gate").map(str::to_owned))
            .collect();
        assert_eq!(gates, ["lint"; 3], "a package with no tier owns only its lint, on each toolchain host");
    }

    #[test]
    fn feature_arguments_follow_the_declared_contract() {
        assert_eq!(feature_args(&policy_record("a")), Ok(String::new()));
        let features = with(policy_record("a"), "features", ci_planner::doc::strings(["x", "y"]));
        assert_eq!(feature_args(&features), Ok("--features x,y".to_owned()));
        assert_eq!(feature_args(&with(features, "all_features", Json::Bool(true))), Ok("--all-features".to_owned()));
    }

    // Evidence rules (TestInputSelectionTests, ReportingCommandEvidenceTests)

    fn l1_cell(filter: Option<&str>) -> Object {
        let mut cell = cells_of(&policy_record("reader"), &["lib"], &Overlay::default(), &[])
            .into_iter()
            .find(|cell| cell.str_of("environment") == Some("ubuntu-latest") && cell.str_of("gate") == Some("L1"))
            .expect("an L1 cell");
        if let Some(filter) = filter {
            cell.insert("test_filter", filter);
        }
        cell
    }

    fn pass(origin: &str, filter: Option<&str>) -> Accepted {
        let mut entry = obj! { "package" => "reader", "environment" => "ubuntu-latest", "gate" => "L1", "origin" => origin, "outcome" => "pass" };
        if let Some(filter) = filter {
            entry.insert("test_filter", filter);
        }
        accepted(&[("reader", "ubuntu-latest", "L1", entry)])
    }

    #[test]
    fn a_narrowed_cell_takes_only_evidence_with_its_filter() {
        let narrowed = l1_cell(Some("(test(=a))"));
        assert!(cell_evidence(&narrowed, &pass("local", Some("(test(=a))")), None, COMPATIBLE).expect("evidence").is_some());
        assert_eq!(cell_evidence(&narrowed, &pass("local", Some("(test(=b))")), None, COMPATIBLE), Ok(None));
        let earlier_commit = pass("prior-local", Some("(test(=a))"));
        assert!(cell_evidence(&narrowed, &earlier_commit, None, COMPATIBLE).expect("evidence").is_some());
        assert_eq!(cell_evidence(&narrowed, &earlier_commit, None, 12), Ok(None), "an earlier generation needs the exact tree");
        assert_eq!(cell_evidence(&narrowed, &pass("local", None), None, COMPATIBLE), Ok(None));
        let whole = whole_environment_evidence(&kinds(&["ubuntu-latest"]));
        assert_eq!(cell_evidence(&narrowed, &Accepted::new(), Some(&whole), COMPATIBLE), Ok(None));
        let plain = l1_cell(None);
        assert_eq!(cell_evidence(&plain, &pass("local", Some("(test(=a))")), None, COMPATIBLE), Ok(None));
        assert!(cell_evidence(&plain, &pass("prior-local", None), None, COMPATIBLE).expect("evidence").is_some());
    }

    /// The same tests run for another reason answer another question. A record
    /// without a kind predates the second one, so it is `test-input`.
    #[test]
    fn a_narrowed_cell_takes_only_evidence_of_its_own_kind() {
        let of_kind = |kind: Option<&str>| {
            let (mut cell, mut accepted) = (l1_cell(Some("(test(=a))")), pass("local", Some("(test(=a))")));
            if let Some(kind) = kind {
                cell.insert("filter_kind", kind);
                accepted.values_mut().for_each(|entry| {
                    entry.insert("filter_kind", kind);
                });
            }
            (cell, accepted)
        };
        let kinds = [None, Some("test-input"), Some("test-code")];
        for wanted in kinds {
            for ran in kinds {
                let same = wanted.unwrap_or("test-input") == ran.unwrap_or("test-input");
                let found = cell_evidence(&of_kind(wanted).0, &of_kind(ran).1, None, COMPATIBLE).expect("evidence");
                assert_eq!(found.is_some(), same, "{ran:?} for {wanted:?}");
            }
            assert_eq!(cell_evidence(&l1_cell(None), &of_kind(wanted).1, None, COMPATIBLE), Ok(None), "{wanted:?} for a whole tier");
        }
    }

    #[test]
    fn the_reporting_generation_takes_lint_and_check_from_the_verifier() {
        let record = policy_record("a");
        let before = by_key(&package_cells(&record, "a", &kinds(&["lib", "example"]), &environments_for_tests(), &Overlay::default(), &[], 12).expect("cells"));
        assert_eq!(before[&key("ubuntu-latest", "lint")].bool_of("reusable"), Some(false), "no note carried a lint yet");
        let old = by_key(&package_cells(&record, "a", &kinds(&["lib", "example"]), &environments_for_tests(), &Overlay::default(), &[], COMPATIBLE).expect("cells"));
        let new = by_key(&package_cells(&record, "a", &kinds(&["lib", "example"]), &environments_for_tests(), &Overlay::default(), &[], REPORTING).expect("cells"));
        assert_eq!(old[&key("ubuntu-latest", "lint")].bool_of("reusable"), Some(true), "from a note's lint");
        assert_eq!(new[&key("ubuntu-latest", "lint")].bool_of("reusable"), Some(true));
        let l1 = obj! { "origin" => "local" };
        let lint = obj! { "origin" => "local", "outcome" => "pass" };
        let evidence = accepted(&[("a", "ubuntu-latest", "L1", l1), ("a", "ubuntu-latest", "lint", lint)]);
        let check = &new[&key("ubuntu-latest", "check")];
        assert_eq!(cell_evidence(check, &evidence, None, REPORTING), Ok(None), "no L1 substitution from the reporting generation");
        let substituted = cell_evidence(check, &evidence, None, COMPATIBLE).expect("evidence").expect("an L1 stand-in");
        assert_eq!(substituted.str_of("covered_by"), Some("L1"));
        assert!(!substituted.contains("evidence"), "an L1 entry without a locator links none");
        assert!(cell_evidence(&new[&key("ubuntu-latest", "lint")], &evidence, None, REPORTING).expect("evidence").is_some());
        let whole = whole_environment_evidence(&kinds(&["ubuntu-latest"]));
        assert_eq!(cell_evidence(&new[&key("ubuntu-latest", "lint")], &Accepted::new(), Some(&whole), REPORTING), Ok(None));
    }

    #[test]
    fn evidence_beats_a_prohibition_and_a_prohibition_sheds_the_execution_inputs() {
        let mut cell = l1_cell(Some("(test(=a))"));
        cell.insert("requires_node", true);
        let prohibitions = obj! { "ubuntu-latest" => constraint() };
        let mut prohibited = cell.clone();
        project_cell(&mut prohibited, &Overlay { prohibitions: Some(&prohibitions), ..Overlay::default() }, COMPATIBLE).expect("projected");
        assert_eq!(prohibited.str_of("state"), Some("prohibited"));
        for shed in ["profile", "requires_node", "backends", "test_filter"] {
            assert!(!prohibited.contains(shed), "{shed}");
        }
        let evidence = pass("local", Some("(test(=a))"));
        let overlay = Overlay { accepted: Some(&evidence), prohibitions: Some(&prohibitions), ..Overlay::default() };
        project_cell(&mut cell, &overlay, COMPATIBLE).expect("projected");
        assert_eq!(cell.str_of("state"), Some("reused"));
        assert_eq!(cell.str_of("execution"), Some("reuse"));
        assert!(!cell.contains("prohibition") && !cell.contains("profile") && !cell.contains("requires_node"));
        assert_eq!(cell.str_of("test_filter"), Some("(test(=a))"), "a reused cell keeps the filter its evidence names");
    }

    #[test]
    fn a_known_failure_carries_its_disposition_and_sheds_its_evidence() {
        let mut cell = l1_cell(None);
        cell.insert("evidence", obj! { "origin" => "local" });
        let blocking = object(r#"{"kind": "failure", "reason": "a later failure", "references": []}"#);
        mark_known_failure(&mut cell, &blocking).expect("marked");
        assert_eq!(cell.str_of("execution"), Some("omit"));
        assert_eq!(cell.str_of("origin"), Some("local"));
        assert_eq!(cell.str_of("state"), Some("known-failure"));
        assert_eq!(cell.str_of("failure_reason"), Some("a later failure"));
        assert_eq!(cell.object_of("blocking_evidence"), Some(&blocking));
        assert!(!cell.contains("evidence") && !cell.contains("profile"));
        assert!(mark_known_failure(&mut l1_cell(None), &Object::new()).is_err());
    }

    #[test]
    fn accepted_passes_keep_only_passing_object_entries() {
        let entries = json(
            r#"[{"package": "a", "environment": "e", "gate": "L1", "outcome": "pass", "n": 1},
                {"package": "a", "environment": "e", "gate": "L2", "outcome": "fail"},
                {"package": "a", "environment": "e", "gate": "L1", "outcome": "pass", "n": 2}]"#,
        );
        let passes = accepted_passes(entries.as_array().expect("a list")).expect("passes");
        assert_eq!(passes.len(), 1);
        assert_eq!(passes.values().next().and_then(|entry| entry.get("n")), Some(&Json::uint(2)), "the last repeat wins");
        let listed = json(r#"[["package", "environment", "gate"]]"#);
        assert_eq!(
            accepted_passes(listed.as_array().expect("a list")),
            Err(ci_planner::PlanError::runtime("'list' object has no attribute 'get'"))
        );
    }

    // The archive-path guard owner -------------------------------------------

    #[test]
    fn the_guard_owner_gets_one_guard_only_lint_cell() {
        let record = with(policy_record("test-toolkit"), "companion_suites", ci_planner::doc::strings(["test_schema.py"]));
        let reason = archive_guard_lint_reason("changed path a/b.rs", "test-toolkit", &[]);
        assert_eq!(
            reason,
            "archive-path guard selected by changed path a/b.rs; this lint cell runs the guard alone and no other \
             test-toolkit work"
        );
        let (shaped, cells) = archive_guard_only_selection(
            &record, "tools", &environments_for_tests(), &reason, Object::new(), &kinds(&["tools/test-toolkit"]), COMPATIBLE, &[],
        )
        .expect("a selection");
        assert_eq!(cells.len(), 1);
        let cell = &cells[0];
        assert_eq!((cell.str_of("environment"), cell.str_of("gate")), (Some("ubuntu-latest"), Some("lint")));
        assert_eq!(cell.bool_of("companions_only"), Some(true));
        assert_eq!(cell.bool_of("reusable"), Some(true));
        assert_eq!(cell.str_of("selection_reason"), Some(reason.as_str()));
        assert_eq!(names(cell.array_of("companions")), ["archive-path-guard"]);
        assert_eq!(shaped.strings_of("gates"), Some(kinds(&["lint"])));
        assert_eq!(shaped.str_of("check_args"), Some("-p test-toolkit"));
        assert_eq!(shaped.strings_of("companion_suites"), Some(kinds(&["archive-path-guard"])));
        assert_eq!(shaped.strings_of("input_paths"), Some(kinds(&["tools/test-toolkit"])));

        let (_, cells) = archive_guard_only_selection(
            &record, "tools", &environments_for_tests(), &reason, Object::new(), &[], REPORTING, &[],
        )
        .expect("a selection");
        assert_eq!(cells[0].bool_of("reusable"), Some(true), "a reporting plan too");
        let (_, none) = archive_guard_only_selection(
            &record, "tools", &only(&environments_for_tests(), &["macos-latest"]), &reason, Object::new(), &[], COMPATIBLE, &[],
        )
        .expect("a selection");
        assert!(none.is_empty(), "without the lint host there is no guard cell");
    }

    #[test]
    fn a_guard_owner_held_out_of_a_seam_runs_clippy_over_its_targets() {
        let record = policy_record("test-toolkit");
        let reason = archive_guard_lint_reason("changed path a/b.rs", "test-toolkit", &kinds(&["alpha", "beta"]));
        assert_eq!(
            reason,
            "archive-path guard selected by changed path a/b.rs; this lint cell runs the guard and Clippy over \
             test-toolkit's targets, which compiles it against alpha, beta as an unchanged direct dependent, and no \
             other test-toolkit work"
        );
        let (shaped, cells) = archive_guard_only_selection(
            &record, "tools", &environments_for_tests(), &reason, Object::new(), &[], COMPATIBLE, &kinds(&["lib", "example"]),
        )
        .expect("a selection");
        assert!(cells.iter().all(|cell| cell.str_of("gate") == Some("lint")), "Clippy's --all-targets compiles the example: no check cell");
        assert_eq!(cells.len(), 3);
        assert!(!cells[0].contains("companions_only"));
        assert_eq!(cells[0].strings_of("target_kinds"), Some(kinds(&["lib", "example"])));
        assert_eq!(shaped.strings_of("targets"), Some(kinds(&["lib", "example"])));
        assert_eq!(shaped.str_of("check_args"), Some("-p test-toolkit --examples"));
    }

    // TestInputSelectionTests (cell parts) -----------------------------------

    fn reference(package: &str, path: &str, unit: Option<&str>, product: bool) -> Reference {
        Reference {
            path: path.to_owned(),
            package: package.to_owned(),
            source: format!("{package}/tests/l1.rs"),
            line: 1,
            embedded: false,
            product,
            unit: unit.map(selector),
            whole_tier: false,
        }
    }

    /// `binary` or `binary!test`.
    fn selector(text: &str) -> Selector {
        match text.split_once('!') {
            Some((binary, test)) => Selector::exact(binary, test),
            None => Selector::binary(text),
        }
    }

    #[test]
    fn a_read_document_schedules_one_narrowed_l1_cell_per_environment() {
        let record = with(policy_record("reader"), "companion_suites", ci_planner::doc::strings(["homelab-frontend"]));
        let cells = test_input_only_cells(&record, "reader", &kinds(&["lib", "example"]), &environments_for_tests(), "why", &[selector("reader::l1!t")], COMPATIBLE)
            .expect("cells");
        let environments: Vec<&str> = cells.iter().filter_map(|cell| cell.str_of("environment")).collect();
        assert_eq!(environments, ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"]);
        assert!(cells.iter().all(|cell| cell.str_of("gate") == Some("L1") && cell.get("selectors") == cells[0].get("selectors")));
        let cell = &cells[0];
        assert_eq!(cell.str_of("test_filter"), Some("(binary_id(=reader::l1) & test(=t))"));
        assert_eq!(cell.str_of("filter_kind"), Some("test-input"));
        assert_eq!(cell.str_of("selection_reason"), Some("why"));
        assert_eq!(cell.strings_of("target_kinds"), Some(kinds(&["lib"])));
        assert!(!cell.contains("companions"), "a narrowed cell runs no companion");
        assert_eq!(cell.bool_of("reusable"), Some(true));
        let earlier = test_input_only_cells(&record, "reader", &kinds(&["lib"]), &only(&environments_for_tests(), &["macos-latest"]), "why", &[selector("reader::l1!t")], 12);
        assert_eq!(earlier, Ok(Vec::new()), "a plan before version 14 runs readers on Linux alone");
    }

    #[test]
    fn select_test_inputs_adds_a_record_or_extends_the_one_the_plan_holds() {
        let workspace = workspace();
        let members = members(&workspace);
        let references = [
            reference("beta-app", "docs/b.md", Some("beta-app::l1!reads_b"), false),
            reference("beta-app", "docs/a.md", Some("beta-app::l1!reads_a"), false),
            reference("gamma-tool", "docs/a.md", Some("gamma-tool!g"), false),
            reference("gamma-tool", "docs/c.md", None, false),
            reference("alpha-core", "docs/a.md", Some("alpha-core!covered"), false),
            reference("zlib-sys", "docs/embedded.md", Some("never"), true),
        ];
        let mut records = vec![
            obj! { "package" => "alpha-core", "gates" => ci_planner::doc::strings(["lint", "L1"]) },
            obj! {
                "package" => "gamma-tool", "selection_reason" => "archive-path guard selected by x",
                "gates" => ci_planner::doc::strings(["lint"]), "tiers" => Json::Array(Vec::new()), "test_args" => "",
            },
        ];
        let mut cells = Vec::new();
        let selected = select_test_inputs(&references, &mut records, &mut cells, &members, &environments_for_tests(), COMPATIBLE).expect("selected");
        assert_eq!(selected.into_keys().collect::<Vec<_>>(), ["beta-app-id", "gamma-tool-id"]);
        assert_eq!(cells.len(), 2 * environments_for_tests().len());
        let filters: Vec<(&str, &str)> = cells
            .iter()
            .filter(|cell| cell.str_of("environment") == Some("ubuntu-latest"))
            .map(|cell| (cell.str_of("package").expect("package"), cell.str_of("test_filter").expect("a filter")))
            .collect();
        assert_eq!(
            filters,
            [
                ("beta-app", "(binary_id(=beta-app::l1) & test(=reads_a)) | (binary_id(=beta-app::l1) & test(=reads_b))"),
                ("gamma-tool", "(binary_id(=gamma-tool) & test(=g))"),
            ]
        );
        let stated: Vec<Json> = ["beta-app::l1!reads_a", "beta-app::l1!reads_b"].map(|text| selector(text).to_json()).into();
        assert_eq!(cells[0].array_of("selectors"), Some(&stated[..]));
        assert_eq!(
            cells[0].str_of("selection_reason"),
            Some("test input docs/a.md changed (and 1 more); runs only the 2 test unit(s) of beta-app that read it")
        );
        let gamma = &records[1];
        assert_eq!(gamma.strings_of("gates"), Some(kinds(&["lint", "L1"])));
        assert_eq!(gamma.strings_of("tiers"), Some(kinds(&["L1"])));
        assert_eq!(
            gamma.str_of("selection_reason"),
            Some(
                "archive-path guard selected by x; test input docs/a.md changed; runs only the 1 test unit(s) of \
                 gamma-tool that read it"
            )
        );
        let beta = &records[2];
        assert_eq!(beta.str_of("area"), Some("beta"));
        assert_eq!(beta.strings_of("targets"), Some(kinds(&["bin", "test"])));
        assert_eq!(beta.str_of("check_args"), Some("-p beta-app"));
        assert_eq!(beta.strings_of("companion_suites"), Some(Vec::new()));
        assert_eq!(beta.strings_of("input_paths"), Some(kinds(&["alpha/lib", "beta/app", "gamma/tool", "vendor/zlib-sys"])));
        assert_eq!(records.len(), 3, "a package whose plan runs L1 already needs nothing");
    }

    #[test]
    fn a_plan_of_an_earlier_generation_keeps_the_filter_text_it_always_had() {
        for generation in [10, 12] {
            let cells = test_input_only_cells(
                &policy_record("reader"), "reader", &kinds(&["lib"]), &environments_for_tests(), "why",
                &[selector("reader"), selector("reader::l1!t")], generation,
            )
            .expect("cells");
            assert_eq!(cells[0].str_of("test_filter"), Some("(binary_id(reader)) | (binary_id(reader::l1) & test(=t))"));
            assert!(!cells[0].contains("filter_kind") && !cells[0].contains("selectors"), "{generation}");
        }
    }

    #[test]
    fn a_filter_no_command_line_can_carry_leaves_the_whole_tier() {
        let units: Vec<Selector> = (0..600).map(|n| Selector::binary(format!("reader::{n:0>40}"))).collect();
        let cells = test_input_only_cells(
            &policy_record("reader"), "reader", &kinds(&["lib"]), &environments_for_tests(), "why", &units, COMPATIBLE,
        )
        .expect("cells");
        assert_eq!(cells[0].str_of("execution"), Some("execute"));
        assert!(!cells[0].contains("test_filter") && !cells[0].contains("filter_kind"), "{:?}", cells[0]);
        assert_eq!(cells[0].str_of("selection_reason"), Some("why; a 16384-byte filter cannot name them, so the whole tier runs"));

        let units: Vec<Selector> = (0..600).map(|n| Selector::exact("reader::l1", format!("{n:0>40}"))).collect();
        let cells = test_input_only_cells(
            &policy_record("reader"), "reader", &kinds(&["lib"]), &environments_for_tests(), "why", &units, COMPATIBLE,
        )
        .expect("cells");
        assert_eq!(cells[0].str_of("test_filter"), Some("(binary_id(=reader::l1))"));
        assert_eq!(cells[0].str_of("selection_reason"), Some("why; a 16384-byte filter cannot name them, so every test of their binaries runs"));
    }

    #[test]
    fn a_gates_false_or_l1_less_reader_is_not_selected() {
        let mut workspace = workspace();
        let quiet = workspace.policy.get_mut("beta-app").and_then(Json::as_object_mut).expect("a record");
        quiet.insert("gates", false);
        let browser = workspace.policy.get_mut("gamma-tool").and_then(Json::as_object_mut).expect("a record");
        browser.insert("tiers", ci_planner::doc::strings(["browser"]));
        let members = members(&workspace);
        let references = [
            reference("beta-app", "docs/a.md", Some("t1"), false),
            reference("gamma-tool", "docs/a.md", Some("t2"), false),
        ];
        let (mut records, mut cells) = (Vec::new(), Vec::new());
        let selected = select_test_inputs(&references, &mut records, &mut cells, &members, &environments_for_tests(), COMPATIBLE).expect("selected");
        assert!(selected.is_empty() && records.is_empty() && cells.is_empty());
    }
}

/// Build records and requirement rows. Ports `BuildDerivationTests` and the
/// row and record parts of the reporting-generation tests.
mod builds {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};

    use ci_planner::doc::{Json, Object, ObjectExt, strings};
    use ci_planner::error::Result;
    use ci_planner::host::{Entry, EntryKind, Workspace};
    use ci_planner::obj;
    use ci_planner::selection::builds::{
        BuildInputs, archive_demand, build_identity, compatibility_reason, derive_build_records, fresh_output_guards,
        prune_build_records, reporting_only_records, requirement_row,
    };
    use ci_planner::selection::cells::{Accepted, Overlay, package_cells};

    use super::cells::{COMPATIBLE, environments_for_tests, kinds, object, only, policy_record};

    /// A checkout holding only the build key's inputs; any other read is
    /// recorded, so a derivation with no demand can prove it read nothing.
    struct BuildInputsWorkspace {
        root: PathBuf,
        files: BTreeMap<&'static str, &'static str>,
        reads: std::cell::RefCell<Vec<String>>,
    }

    impl BuildInputsWorkspace {
        fn new() -> Self {
            Self {
                root: PathBuf::from("/ws"),
                files: BTreeMap::from([
                    ("rust-toolchain.toml", "[toolchain]\nchannel = \"1.91.0\"\n"),
                    ("Cargo.lock", "version = 4\n"),
                ]),
                reads: std::cell::RefCell::new(Vec::new()),
            }
        }
    }

    impl Workspace for BuildInputsWorkspace {
        fn root(&self) -> &Path {
            &self.root
        }
        fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
            self.reads.borrow_mut().push(path.to_owned());
            Ok(self.files.get(path).map(|text| text.as_bytes().to_vec()))
        }
        fn list(&self, _path: &str) -> Result<Option<Vec<Entry>>> {
            Ok(None)
        }
        fn kind(&self, path: &str) -> Result<EntryKind> {
            Ok(if self.files.contains_key(path) { EntryKind::File } else { EntryKind::Missing })
        }
        fn read_external(&self, _path: &Path) -> Result<Option<Vec<u8>>> {
            Ok(None)
        }
    }

    /// The plan's package record for `package_cells`' policy record.
    fn package_record(package: &str, includes: &[&str], sidecars: &[&str]) -> Object {
        obj! {
            "package" => package,
            "targets" => strings(["lib", "example"]),
            "test_args" => "",
            "check_args" => format!("-p {package} --examples"),
            "runner_tools" => strings(["node-22"]),
            "native" => object(r#"{"ubuntu-latest": ["zlib", "cmake"], "macos-latest": ["brew-zlib"]}"#),
            "archive_includes" => strings(includes),
            "sidecars" => strings(sidecars),
        }
    }

    fn selected(packages: &[&str], overlay: &Overlay<'_>) -> Vec<Object> {
        packages
            .iter()
            .flat_map(|package| {
                package_cells(&policy_record(package), "a", &kinds(&["lib"]), &environments_for_tests(), overlay, &[], COMPATIBLE)
                    .expect("cells")
            })
            .collect()
    }

    fn derive(cells: &mut [Object], records: &[Object]) -> Vec<Object> {
        derive_build_records(cells, records, &environments_for_tests(), &BuildInputsWorkspace::new(), "head").expect("builds")
    }

    fn producers(builds: &[Object]) -> Vec<(String, String)> {
        builds
            .iter()
            .map(|record| (record.str_of("package").expect("a package").to_owned(), record.str_of("producer").expect("a producer").to_owned()))
            .collect()
    }

    #[test]
    fn each_executing_test_cell_consumes_its_producers_archive() {
        let mut cells = selected(&["alpha-core"], &Overlay::default());
        let builds = derive(&mut cells, &[package_record("alpha-core", &[], &[])]);
        assert_eq!(
            producers(&builds),
            [
                ("alpha-core".to_owned(), "macos-latest".to_owned()),
                ("alpha-core".to_owned(), "ubuntu-latest".to_owned()),
                ("alpha-core".to_owned(), "windows-latest".to_owned()),
            ]
        );
        let linux = &builds[1];
        let key = linux.str_of("key").expect("a key");
        assert_eq!(key.len(), 16);
        assert_eq!(linux.str_of("artifact"), Some(format!("build-alpha-core-ubuntu-latest-{key}").as_str()));
        assert_eq!(linux.strings_of("compatible_environments"), Some(kinds(&["ubuntu-latest", "wsl2-ubuntu"])));
        assert_eq!(
            linux.str_of("compatibility_reason"),
            Some(
                "x86_64-unknown-linux-gnu archive produced on ubuntu-latest (x86_64/gnu/glibc); also executable in \
                 wsl2-ubuntu — same architecture, ABI, and libc, hosted by ubuntu-latest"
            )
        );
        assert_eq!(
            linux.get("consumers"),
            Some(&ci_planner::doc::Json::Array(vec![
                Json::Object(obj! { "environment" => "ubuntu-latest", "gate" => "L1" }),
                Json::Object(obj! { "environment" => "wsl2-ubuntu", "gate" => "L1" }),
            ]))
        );
        assert!(builds[2].str_of("compatibility_reason").expect("a reason").ends_with("; consumed only by its own producer environment"));
        let wsl = cells.iter().find(|cell| cell.str_of("environment") == Some("wsl2-ubuntu")).expect("a guest cell");
        assert_eq!(wsl.str_of("build"), Some(key));
        assert_eq!(wsl.keys().last().map(|name| name.to_string_lossy()), Some("build".to_owned()));
        assert!(cells.iter().filter(|cell| cell.str_of("gate") == Some("lint")).all(|cell| !cell.contains("build")));
        let identity = linux.object_of("identity").expect("an identity");
        assert_eq!(identity.str_of("rust"), Some("1.91.0"));
        assert_eq!(identity.str_of("lockfile"), Some(biscuit_hash::planned_build_key("version = 4\n").as_str()));
        assert_eq!(identity.str_of("source_commit"), Some("head"));
        assert_eq!(identity.strings_of("target_kinds"), Some(kinds(&["lib"])), "the L1 kinds of the record's targets");
        assert_eq!(identity.strings_of("native"), Some(kinds(&["cmake", "zlib"])));
    }

    #[test]
    fn declared_includes_and_sidecars_are_sorted_into_the_key_and_split_it() {
        let record = package_record("alpha-core", &["tools/probe{EXE_SUFFIX}", "examples/first"], &["harness-broker", "darkmatter-md-fixture"]);
        let contract = environments_for_tests()[0].object_of("build").cloned().expect("a contract");
        let inputs = BuildInputs { producer: "ubuntu-latest", source_commit: "h", lockfile: "l", rust: "r" };
        let identity = build_identity(&record, &contract, &kinds(&["lib", "bin", "example"]), &inputs).expect("an identity");
        assert_eq!(identity.strings_of("archive_includes"), Some(kinds(&["examples/first", "tools/probe{EXE_SUFFIX}"])));
        assert_eq!(identity.strings_of("sidecars"), Some(kinds(&["darkmatter-md-fixture", "harness-broker"])));
        assert_eq!(identity.strings_of("target_kinds"), Some(kinds(&["lib", "bin"])));
        let names: Vec<String> = identity.keys().map(|key| key.to_string_lossy()).collect();
        assert_eq!(
            names,
            [
                "source_commit", "lockfile", "rust", "nextest", "host", "target", "profile", "rustflags", "cargo_config",
                "linker", "archive_format", "package", "target_kinds", "features", "native", "archive_includes", "sidecars"
            ]
        );
        let key = |includes: &[&str]| {
            let mut cells = selected(&["alpha-core"], &Overlay::default());
            derive(&mut cells, &[package_record("alpha-core", includes, &[])])[1].str_of("key").map(str::to_owned)
        };
        assert_ne!(key(&[]), key(&["examples/first"]));
        assert_eq!(key(&["b", "a"]), key(&["a", "b"]), "the same set in another order keeps its key");
    }

    #[test]
    fn a_satisfied_prohibited_or_gap_cell_demands_no_build_and_reads_nothing_without_demand() {
        let constraint = object(r#"{"owner": "ken", "reason": "no macOS", "expiry": "2099-01-01", "source": "macos.toml"}"#);
        let prohibitions = obj! { "macos-latest" => constraint };
        let mut accepted = Accepted::new();
        for environment in ["windows-latest", "ubuntu-latest", "wsl2-ubuntu"] {
            accepted.insert(("alpha-core".into(), environment.into(), "L1".into()), obj! { "origin" => "local" });
        }
        let mut cells = selected(&["alpha-core"], &Overlay { prohibitions: Some(&prohibitions), ..Overlay::default() });
        let builds = derive(&mut cells, &[package_record("alpha-core", &[], &[])]);
        assert!(!producers(&builds).iter().any(|(_, producer)| producer == "macos-latest"));
        assert!(producers(&builds).iter().any(|(_, producer)| producer == "ubuntu-latest"));

        let mut cells = selected(&["alpha-core"], &Overlay { accepted: Some(&accepted), prohibitions: Some(&prohibitions), ..Overlay::default() });
        let workspace = BuildInputsWorkspace::new();
        let builds = derive_build_records(&mut cells, &[], &environments_for_tests(), &workspace, "head").expect("builds");
        assert!(builds.is_empty(), "an all-reused plan derives no build");
        assert!(workspace.reads.borrow().is_empty(), "no demand reads no build input");
        assert!(cells.iter().all(|cell| !cell.contains("build")));
    }

    #[test]
    fn a_demanding_cell_without_a_package_record_is_the_references_key_error() {
        let mut cells = selected(&["alpha-core"], &Overlay::default());
        let result = derive_build_records(&mut cells, &[], &environments_for_tests(), &BuildInputsWorkspace::new(), "head");
        assert_eq!(result, Err(ci_planner::PlanError::runtime("KeyError: 'alpha-core'")));
        let mut lost = selected(&["alpha-core"], &Overlay::default());
        let result = derive_build_records(&mut lost, &[], &only(&environments_for_tests(), &["wsl2-ubuntu"]), &BuildInputsWorkspace::new(), "head");
        assert_eq!(
            result,
            Err(ci_planner::PlanError::runtime("no environment in the plan's table declares it executes 'ubuntu-latest'"))
        );
    }

    #[test]
    fn two_selected_packages_get_one_key_each_per_producer() {
        let mut cells = selected(&["beta-app", "alpha-core"], &Overlay::default());
        let records = [package_record("alpha-core", &[], &[]), package_record("beta-app", &[], &[])];
        let builds = derive(&mut cells, &records);
        let linux: Vec<&Object> = builds.iter().filter(|record| record.str_of("producer") == Some("ubuntu-latest")).collect();
        assert_eq!(linux.iter().filter_map(|record| record.str_of("package")).collect::<Vec<_>>(), ["alpha-core", "beta-app"]);
        assert_ne!(linux[0].str_of("key"), linux[1].str_of("key"));
        assert_eq!(builds.len(), 6);
    }

    #[test]
    fn prune_is_idempotent_and_removes_only_satisfied_demand() {
        let mut cells = selected(&["alpha-core"], &Overlay::default());
        let builds = derive(&mut cells, &[package_record("alpha-core", &[], &[])]);
        let once = prune_build_records(&builds, &mut cells).expect("pruned");
        assert_eq!(once, builds);
        assert_eq!(prune_build_records(&once, &mut cells).expect("pruned"), once);

        let guest = cells.iter_mut().find(|cell| cell.str_of("environment") == Some("wsl2-ubuntu")).expect("a guest cell");
        guest.insert("execution", "reuse");
        let macos = |cell: &&mut Object| cell.str_of("environment") == Some("macos-latest") && cell.str_of("gate") == Some("L1");
        let macos = cells.iter_mut().find(macos).expect("a macOS cell");
        macos.insert("execution", "omit");
        let pruned = prune_build_records(&builds, &mut cells).expect("pruned");
        assert_eq!(pruned.iter().filter_map(|record| record.str_of("producer")).collect::<Vec<_>>(), ["ubuntu-latest", "windows-latest"]);
        assert_eq!(
            pruned[0].get("consumers"),
            Some(&Json::Array(vec![Json::Object(obj! { "environment" => "ubuntu-latest", "gate" => "L1" })]))
        );
        assert!(cells.iter().filter(|cell| cell.str_of("execution") != Some("execute")).all(|cell| !cell.contains("build")));
    }

    #[test]
    fn archive_demand_lists_executing_test_cells_in_cell_order() {
        let cells = selected(&["alpha-core"], &Overlay::default());
        let demand = archive_demand(&cells, &environments_for_tests()).expect("demand");
        let environments: Vec<(&str, &str)> = demand
            .iter()
            .map(|(index, producer)| (cells[*index].str_of("environment").expect("an environment"), producer.as_str()))
            .collect();
        assert_eq!(
            environments,
            [
                ("ubuntu-latest", "ubuntu-latest"),
                ("windows-latest", "windows-latest"),
                ("macos-latest", "macos-latest"),
                ("wsl2-ubuntu", "ubuntu-latest"),
            ]
        );
    }

    #[test]
    fn the_fresh_output_guard_runs_once_per_producer_that_compiles_schematic() {
        let cells = selected(&["schematic-gen", "alpha-core"], &Overlay::default());
        assert!(fresh_output_guards(&cells, &[package_record("alpha-core", &[], &[])], &environments_for_tests()).expect("guards").is_empty());
        let guards = fresh_output_guards(&cells, &[package_record("schematic-gen", &[], &[])], &environments_for_tests()).expect("guards");
        let expected = [
            obj! { "producer" => "macos-latest", "native" => strings(["brew-zlib"]) },
            obj! { "producer" => "ubuntu-latest", "native" => strings(["cmake", "zlib"]) },
            obj! { "producer" => "windows-latest", "native" => Json::Array(Vec::new()) },
        ];
        assert_eq!(guards, expected);
    }

    #[test]
    fn a_requirement_row_keeps_what_covering_the_cell_takes() {
        let cell_of = |environment: &str| -> Object {
            let mine = |cell: &Object| cell.str_of("environment") == Some(environment) && cell.str_of("gate") == Some("L1");
            selected(&["alpha-core"], &Overlay::default()).into_iter().find(mine).expect("an L1 cell")
        };
        let mut cell = cell_of("ubuntu-latest");
        cell.insert("test_filter", "(t)");
        cell.insert("build", "0000000000000000");
        let record = package_record("alpha-core", &[], &[]);
        let row = requirement_row(&cell, &record, &environments_for_tests()[0]).expect("a row");
        let expected = object(
            r#"{"package": "alpha-core", "area": "a", "environment": "ubuntu-latest", "gate": "L1",
                "coverage": {"mode": "native-or-archive", "target_kinds": ["lib"], "features": "",
                             "invocation": {"check_args": "-p alpha-core --examples", "runner_tools": ["node-22"]},
                             "companions": [], "gap": null, "profile": "ci", "test_filter": "(t)"}}"#,
        );
        assert_eq!(row, expected);
        let guest = cell_of("wsl2-ubuntu");
        let row = requirement_row(&guest, &record, &environments_for_tests()[3]).expect("a row");
        assert_eq!(row.object_of("coverage").and_then(|coverage| coverage.str_of("mode")), Some("archive"));
        let mut check = obj! { "package" => "alpha-core", "area" => "a", "environment" => "ubuntu-latest", "gate" => "check",
                               "target_kinds" => Json::Array(Vec::new()), "companions_only" => true };
        check.insert("dependents", strings(["z", "b"]));
        let coverage = requirement_row(&check, &record, &environments_for_tests()[0]).expect("a row");
        let coverage = coverage.object_of("coverage").expect("coverage");
        assert_eq!(coverage.str_of("mode"), Some("native"));
        assert_eq!(coverage.strings_of("dependents"), Some(kinds(&["b", "z"])));
        assert_eq!(coverage.bool_of("companions_only"), Some(true));
        assert!(!coverage.contains("profile"));
        let l2 = obj! { "package" => "alpha-core", "area" => "a", "environment" => "ubuntu-latest", "gate" => "L2",
                        "target_kinds" => Json::Array(Vec::new()) };
        let row = requirement_row(&l2, &record, &environments_for_tests()[0]).expect("a row");
        assert_eq!(row.object_of("coverage").and_then(|coverage| coverage.strings_of("backends")), Some(Vec::new()));
        let names: Vec<String> = compatibility_reason("p", &object(r#"{"target": "t", "runtime": {"arch": "a", "abi": "b", "libc": "c"}}"#), &[])
            .into_iter()
            .collect();
        assert_eq!(names, ["t archive produced on p (a/b/c); consumed only by its own producer environment"]);
    }

    #[test]
    fn a_package_with_only_deferred_requirements_is_carried_for_reporting_only() {
        let dispatch = [
            obj! { "package" => "held", "gates" => strings(["lint"]) },
            obj! { "package" => "idle", "gates" => Json::Array(Vec::new()) },
        ];
        let wide = [
            obj! { "package" => "zeta", "gates" => strings(["lint", "L1"]), "area" => "z" },
            obj! { "package" => "held", "gates" => strings(["lint", "L1"]) },
            obj! { "package" => "idle", "gates" => strings(["L1"]) },
            obj! { "package" => "alpha", "gates" => strings(["L1"]) },
        ];
        let deferred = [
            obj! { "package" => "zeta", "gate" => "L2" },
            obj! { "package" => "zeta", "gate" => "L1" },
            obj! { "package" => "held", "gate" => "L1" },
            obj! { "package" => "idle", "gate" => "L1" },
        ];
        let records = reporting_only_records(&dispatch, &wide, &deferred).expect("records");
        assert_eq!(
            records,
            [
                obj! { "package" => "idle", "gates" => strings(["L1"]), "reporting_only" => true },
                obj! { "package" => "zeta", "gates" => strings(["L1", "L2"]), "area" => "z", "reporting_only" => true },
            ]
        );
    }
}

/// The event split. Ports the scheduling parts of `EventSchedulingTests`
/// and `PostMergeSchedulingTests`, and the seed's explicit selection.
mod schedule {
    use ci_planner::doc::{Json, Object, ObjectExt, strings};
    use ci_planner::host::FsWorkspace;
    use ci_planner::obj;
    use ci_planner::policy::load_environments;
    use ci_planner::selection::schedule::{Schedule, environment_events, producing_environments, schedule_environments};
    use ci_planner::tables::EVENT_NAMES;
    use evidence_client::plan_contract::PolicyDate;

    use super::cells::{environments_for_tests, kinds};

    /// The nightly-only Windows and WSL2 events the shipped table had before
    /// they moved to post-merge runs.
    fn shipped_events() -> Vec<Object> {
        let mut environments = environments_for_tests();
        for environment in &mut environments {
            let events: &[&str] = match environment.str_of("name") {
                Some("ubuntu-latest" | "macos-latest") => &["pull_request", "push", "workflow_dispatch"],
                _ => &["schedule", "workflow_dispatch"],
            };
            environment.insert("events", strings(events));
        }
        environments
    }

    fn names(environments: &[Object]) -> Vec<String> {
        environments.iter().filter_map(|entry| entry.str_of("name").map(str::to_owned)).collect()
    }

    fn split(environments: &[Object], event: Option<&str>) -> Schedule {
        schedule_environments(environments, event, false, None, None).expect("a schedule")
    }

    #[test]
    fn each_event_schedules_its_environments_and_defers_the_rest() {
        for (event, scheduled, deferred) in [
            ("pull_request", &["ubuntu-latest", "macos-latest"][..], &["windows-latest", "wsl2-ubuntu"][..]),
            ("push", &["ubuntu-latest", "macos-latest"][..], &["windows-latest", "wsl2-ubuntu"][..]),
            ("schedule", &["windows-latest", "wsl2-ubuntu"][..], &["ubuntu-latest", "macos-latest"][..]),
            ("workflow_dispatch", &["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"][..], &[][..]),
        ] {
            let schedule = split(&shipped_events(), Some(event));
            assert_eq!(names(&schedule.scheduled), kinds(scheduled), "{event}");
            assert_eq!(names(&schedule.deferred), kinds(deferred), "{event}");
            assert!(schedule.proven.is_empty());
            for entry in &schedule.deferred {
                assert!(!entry.strings_of("events").expect("events").iter().any(|name| name == event));
            }
        }
        assert_eq!(
            split(&shipped_events(), Some("pull_request")).deferred[0],
            obj! { "name" => "windows-latest", "events" => strings(["schedule", "workflow_dispatch"]) }
        );
    }

    #[test]
    fn no_event_or_every_environment_schedules_the_whole_table() {
        for schedule in [
            split(&shipped_events(), None),
            schedule_environments(&shipped_events(), Some("pull_request"), true, None, None).expect("a schedule"),
        ] {
            assert_eq!(schedule.scheduled.len(), 4);
            assert!(schedule.deferred.is_empty() && schedule.proven.is_empty());
        }
    }

    #[test]
    fn a_record_without_events_is_scheduled_on_every_event() {
        let mut environments = environments_for_tests();
        for environment in &mut environments {
            environment.remove("events");
        }
        environments[1].insert("events", Json::Array(Vec::new()));
        for event in EVENT_NAMES {
            let schedule = split(&environments, Some(event));
            assert_eq!(schedule.scheduled.len(), 4, "{event}");
            assert!(schedule.deferred.is_empty());
        }
        assert_eq!(environment_events(&environments[1]), kinds(EVENT_NAMES));
    }

    #[test]
    fn an_unknown_event_is_refused() {
        let expected = "expected one of ['pull_request', 'push', 'schedule', 'workflow_dispatch']";
        assert_eq!(
            schedule_environments(&shipped_events(), Some("nightly"), false, None, None),
            Err(ci_planner::PlanError::runtime(format!("unknown event 'nightly'; {expected}")))
        );
        assert_eq!(
            schedule_environments(&shipped_events(), Some("push"), false, Some("merge"), None),
            Err(ci_planner::PlanError::runtime(format!("unknown proven event 'merge'; {expected}")))
        );
    }

    #[test]
    fn a_proven_event_drops_what_it_validated_and_plans_the_rest() {
        let schedule = schedule_environments(&shipped_events(), Some("push"), false, Some("pull_request"), None).expect("a schedule");
        assert!(schedule.scheduled.is_empty());
        assert_eq!(names(&schedule.deferred), kinds(&["windows-latest", "wsl2-ubuntu"]));
        assert_eq!(
            schedule.proven,
            [
                obj! { "name" => "ubuntu-latest", "event" => "pull_request" },
                obj! { "name" => "macos-latest", "event" => "pull_request" },
            ]
        );
    }

    #[test]
    fn an_explicit_selection_schedules_exactly_the_named_environments() {
        let selected = kinds(&["wsl2-ubuntu", "windows-latest"]);
        let schedule = schedule_environments(&shipped_events(), None, false, None, Some(&selected)).expect("a schedule");
        assert_eq!(names(&schedule.scheduled), kinds(&["windows-latest", "wsl2-ubuntu"]), "table order");
        assert_eq!(names(&schedule.deferred), kinds(&["ubuntu-latest", "macos-latest"]));
        assert!(schedule.proven.is_empty());
        let refuse = |event: Option<&str>, all: bool, proven: Option<&str>, selected: &[&str]| {
            match schedule_environments(&shipped_events(), event, all, proven, Some(&kinds(selected))) {
                Err(ci_planner::PlanError::Runtime(message)) => message,
                other => panic!("expected a refusal, got {other:?}"),
            }
        };
        let beside = "an explicit environment selection takes no event, all-environments, or proven-event input";
        assert_eq!(refuse(Some("push"), false, None, &["wsl2-ubuntu"]), beside);
        assert_eq!(refuse(None, true, None, &["wsl2-ubuntu"]), beside);
        assert_eq!(refuse(None, false, Some("push"), &["wsl2-ubuntu"]), beside);
        assert_eq!(
            refuse(None, false, None, &["linux"]),
            "--environment 'linux' is not in the environment table; expected one of ['ubuntu-latest', \
             'windows-latest', 'macos-latest', 'wsl2-ubuntu']"
        );
        assert_eq!(
            refuse(None, false, None, &["wsl2-ubuntu", "macos-latest", "wsl2-ubuntu", "macos-latest"]),
            "--environment repeats ['macos-latest', 'wsl2-ubuntu']"
        );
        assert_eq!(refuse(None, false, None, &[]), "an explicit environment selection names no environment");
    }

    #[test]
    fn a_scheduled_guest_brings_its_producer_and_no_guest_brings_none() {
        let table = shipped_events();
        let nightly = split(&table, Some("schedule"));
        let producing = producing_environments(&table, &nightly.scheduled).expect("producers");
        assert_eq!(producing.len(), 1);
        assert_eq!(producing[0].0.str_of("name"), Some("ubuntu-latest"));
        assert_eq!(producing[0].1, kinds(&["wsl2-ubuntu"]));
        for event in ["pull_request", "push", "workflow_dispatch"] {
            let schedule = split(&table, Some(event));
            assert!(producing_environments(&table, &schedule.scheduled).expect("producers").is_empty(), "{event}");
        }
    }

    #[test]
    fn the_shipped_table_plans_windows_and_wsl2_after_merge_with_one_archive_owner() {
        let repository = FsWorkspace::new(biscuit_test_harness::manifest_dir!().join("../.."));
        let today = PolicyDate::parse("2026-11-25").expect("a date");
        let table = load_environments(&repository, ".github/ci/environments.json", today).expect("the shipped table");
        let pull_request = split(&table, Some("pull_request"));
        assert_eq!(names(&pull_request.scheduled), kinds(&["ubuntu-latest", "macos-latest"]));
        assert_eq!(names(&pull_request.deferred), kinds(&["windows-latest", "wsl2-ubuntu"]));
        let labeled = schedule_environments(&table, Some("pull_request"), true, None, None).expect("a schedule");
        assert_eq!(labeled.scheduled.len(), 4, "the ci:all-os label plans every environment");
        for event in ["push", "workflow_dispatch"] {
            let schedule = split(&table, Some(event));
            assert_eq!(names(&schedule.scheduled), kinds(&["ubuntu-latest", "windows-latest", "wsl2-ubuntu"]), "{event}");
            assert_eq!(names(&schedule.deferred), kinds(&["macos-latest"]), "{event}: no hosted macOS after a merge");
            assert!(producing_environments(&table, &schedule.scheduled).expect("producers").is_empty());
        }
        let proven = schedule_environments(&table, Some("push"), false, Some("pull_request"), None).expect("a schedule");
        assert_eq!(names(&proven.scheduled), kinds(&["windows-latest", "wsl2-ubuntu"]));
        let producing = producing_environments(&table, &proven.scheduled).expect("producers");
        assert_eq!(
            producing.iter().map(|(environment, guests)| (environment.str_of("name"), guests.clone())).collect::<Vec<_>>(),
            [(Some("ubuntu-latest"), kinds(&["wsl2-ubuntu"]))],
            "one Linux owner compiles the WSL2 archive"
        );
    }
}

pub(crate) mod scope {
    //! `calculate_scope` and `select` end to end over an in-memory checkout:
    //! ports of `AffectedScopeTests`, `EventSchedulingTests`,
    //! `PostMergeSchedulingTests`, `DependentCheckSchedulingTests`,
    //! `DependentSeamTests`, `AreaDriftFlagTests`, `GatesFalseScopeTests`,
    //! `NonPropagationTests`, `BuildDerivationTests` (plan level),
    //! `TestInputSelectionTests` (plan level), `ReportingNarrowedInputTests`,
    //! `ApplyAcceptedCellsTests` and `ReportingCommandEvidence` (apply equals
    //! resolve), `BlockingEvidenceOverlayTests` (audit kept),
    //! `SeedEnvironmentSelectionTests`, and `ArchiveGuardOnlyCellTests`
    //! (synthetic shape).

    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::{Path, PathBuf};

    use ci_planner::PlanError;
    use ci_planner::apply::{AppliedEvidence, apply_accepted_cells};
    use ci_planner::doc::{Json, Object, ObjectExt, strings};
    use ci_planner::error::Result;
    use ci_planner::host::{Entry, EntryKind, Output, Revision, SourceTree, Tools, Workspace};
    use ci_planner::obj;
    use ci_planner::projection::legacy_scope_document;
    use ci_planner::request::SelectRequest;
    use ci_planner::selection::scope::{ScopeInputs, calculate_scope};
    use evidence_client::git_inputs::routes::{GitTreeView, Refinement};
    use evidence_client::plan_contract::{PolicyDate, REPORTING_PLAN_SCHEMA_VERSION};

    pub(crate) const ROOT: &str = "/ws";
    pub(crate) const HEAD: &str = "9af0c0e158103177cd37d5745503e468d36a8e44";
    pub(crate) const BASE: &str = "0fcf848a84b4a2ad407281d27b93f6c99686692b";

    pub(crate) fn today() -> PolicyDate {
        PolicyDate::parse("2026-11-25").expect("a policy date")
    }

    /// The shipped table with macOS also scheduled after a merge, for tests of
    /// planning rules that need every environment. The shipped schedule itself
    /// is asserted by `the_shipped_table_plans_windows_and_wsl2_after_merge_with_one_archive_owner`.
    pub(crate) fn every_environment_after_merge() -> String {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let shipped = r#""events": ["pull_request"]"#;
        assert_eq!(table.matches(shipped).count(), 1, "only macOS is scheduled by pull requests alone");
        table.replace(shipped, r#""events": ["pull_request", "push", "workflow_dispatch"]"#)
    }

    pub(crate) fn read(path: PathBuf) -> String {
        std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    /// One workspace member: its directory, target kinds, member
    /// dependencies `(name, kind)`, and `[package.metadata.ci]`.
    #[derive(Clone)]
    pub(crate) struct Member {
        pub name: &'static str,
        pub directory: &'static str,
        pub kinds: Vec<&'static str>,
        pub dependencies: Vec<(&'static str, Option<&'static str>)>,
        pub ci: Option<Json>,
    }

    pub(crate) fn member(name: &'static str, directory: &'static str, kinds: &[&'static str]) -> Member {
        Member { name, directory, kinds: kinds.to_vec(), dependencies: Vec::new(), ci: None }
    }

    impl Member {
        pub(crate) fn depends_on(mut self, name: &'static str) -> Self {
            self.dependencies.push((name, None));
            self
        }

        pub(crate) fn ci(mut self, text: &str) -> Self {
            self.ci = Some(super::cells::json(text));
            self
        }
    }

    /// `alpha-core` (lib) and `beta-app` (bin) depending on it: the
    /// `a816f1447` shape.
    pub(crate) fn pair() -> Vec<Member> {
        vec![member("alpha-core", "alpha/lib", &["lib"]), member("beta-app", "beta/app", &["bin"]).depends_on("alpha-core")]
    }

    fn source_of(member: &Member, kind: &str) -> String {
        match kind {
            "lib" => "src/lib.rs".to_owned(),
            "bin" => "src/main.rs".to_owned(),
            "example" => "examples/demo.rs".to_owned(),
            _ => format!("tests/{}.rs", member.name.replace('-', "_")),
        }
    }

    fn metadata(members: &[Member]) -> Vec<u8> {
        let id = |member: &Member| format!("path+file://{ROOT}/{}#{}@0.1.0", member.directory, member.name);
        let packages: Vec<Json> = members
            .iter()
            .map(|member| {
                let targets: Vec<Json> = member
                    .kinds
                    .iter()
                    .map(|kind| {
                        Json::Object(obj! {
                            "kind" => strings([*kind]),
                            "crate_types" => strings([if *kind == "lib" { "lib" } else { "bin" }]),
                            "name" => member.name.replace('-', "_"),
                            "src_path" => format!("{ROOT}/{}/{}", member.directory, source_of(member, kind)),
                            "edition" => "2024",
                            "doc" => true,
                            "doctest" => *kind == "lib",
                            "test" => true,
                        })
                    })
                    .collect();
                let dependencies: Vec<Json> = member
                    .dependencies
                    .iter()
                    .map(|(name, kind)| {
                        let target = members.iter().find(|other| other.name == *name).expect("a member dependency");
                        Json::Object(obj! {
                            "name" => *name,
                            "source" => Json::Null,
                            "req" => "*",
                            "kind" => kind.map_or(Json::Null, Json::string),
                            "rename" => Json::Null,
                            "optional" => false,
                            "uses_default_features" => true,
                            "features" => Json::Array(Vec::new()),
                            "target" => Json::Null,
                            "registry" => Json::Null,
                            "path" => format!("{ROOT}/{}", target.directory),
                        })
                    })
                    .collect();
                let ci = member.ci.clone().map_or(Json::Null, |ci| Json::Object(obj! { "ci" => ci }));
                Json::Object(obj! {
                    "name" => member.name,
                    "version" => "0.1.0",
                    "id" => id(member),
                    "source" => Json::Null,
                    "dependencies" => dependencies,
                    "targets" => targets,
                    "features" => Object::new(),
                    "manifest_path" => format!("{ROOT}/{}/Cargo.toml", member.directory),
                    "metadata" => ci,
                    "edition" => "2024",
                })
            })
            .collect();
        let ids: Vec<String> = members.iter().map(id).collect();
        let document = obj! {
            "packages" => packages,
            "workspace_members" => strings(&ids),
            "resolve" => Json::Null,
            "target_directory" => format!("{ROOT}/target"),
            "version" => 1u64,
            "workspace_root" => ROOT,
            "metadata" => Json::Null,
        };
        ci_planner::doc::compact(&Json::Object(document)).into_bytes()
    }

    /// An in-memory checkout and every tool the planner runs, answered from
    /// stubs. A call nothing answers fails the call.
    pub(crate) struct Fixture {
        root: PathBuf,
        pub files: BTreeMap<String, Vec<u8>>,
        metadata: Vec<u8>,
        /// `git diff --name-status -z BASE HEAD` answers.
        pub diffs: BTreeMap<(String, String), Output>,
        /// `(base, head)` pairs `git merge-base --is-ancestor` admits.
        pub ancestors: BTreeSet<(String, String)>,
        /// Committed blobs `git cat-file --batch` answers, by path; their
        /// paths are also what `git ls-tree` lists.
        pub committed: BTreeMap<String, String>,
        /// Other `git` answers by exact arguments.
        pub git: Vec<(Vec<String>, Output)>,
        /// `Tools::run` answers by argument prefix (program first).
        pub runs: Vec<(Vec<String>, Output)>,
        pub env: BTreeMap<String, String>,
        /// What `Tools::refined_inputs` answers for every package.
        pub refinement: Option<std::result::Result<Refinement, String>>,
        pub calls: RefCell<Vec<Vec<String>>>,
    }

    pub(crate) fn output(status: i32, stdout: &str) -> Output {
        Output { status, stdout: stdout.as_bytes().to_vec(), stderr: Vec::new() }
    }

    /// The `-z` name-status stream of `(status, path)` records.
    pub(crate) fn name_status(records: &[(&str, &str)]) -> Output {
        let mut stdout = Vec::new();
        for (status, path) in records {
            for part in [status, path] {
                stdout.extend_from_slice(part.as_bytes());
                stdout.push(0);
            }
        }
        Output { status: 0, stdout, stderr: Vec::new() }
    }

    impl Fixture {
        pub(crate) fn new(table: &str, members: &[Member]) -> Self {
            let mut files = BTreeMap::new();
            let directories: Vec<String> = members.iter().map(|member| format!("\"{}\"", member.directory)).collect();
            files.insert(
                "Cargo.toml".to_owned(),
                format!("[workspace]\nresolver = \"3\"\nmembers = [{}]\n", directories.join(", ")).into_bytes(),
            );
            files.insert("Cargo.lock".to_owned(), b"version = 4\n".to_vec());
            files.insert("rust-toolchain.toml".to_owned(), b"[toolchain]\nchannel = \"1.98.1\"\n".to_vec());
            files.insert(".github/ci/environments.json".to_owned(), table.as_bytes().to_vec());
            for member in members {
                files.insert(format!("{}/Cargo.toml", member.directory), b"[package]\n".to_vec());
                for kind in &member.kinds {
                    files.insert(format!("{}/{}", member.directory, source_of(member, kind)), Vec::new());
                }
            }
            Self {
                root: PathBuf::from(ROOT),
                files,
                metadata: metadata(members),
                diffs: BTreeMap::new(),
                ancestors: BTreeSet::new(),
                committed: BTreeMap::new(),
                git: Vec::new(),
                runs: Vec::new(),
                // A Cargo home nothing reads: no source replacement applies.
                env: BTreeMap::from([("CARGO_HOME".to_owned(), "/cargo-home".to_owned())]),
                refinement: None,
                calls: RefCell::new(Vec::new()),
            }
        }

        pub(crate) fn file(mut self, path: &str, text: &str) -> Self {
            self.files.insert(path.to_owned(), text.as_bytes().to_vec());
            self
        }

        pub(crate) fn authority(mut self, authority: &str) -> Self {
            self.env.insert("BISCUIT_CI_EVIDENCE_AUTHORITY".to_owned(), authority.to_owned());
            self
        }

        pub(crate) fn answer_run(mut self, prefix: &[&str], answer: Output) -> Self {
            self.runs.push((prefix.iter().map(|part| (*part).to_owned()).collect(), answer));
            self
        }

        pub(crate) fn diff(mut self, base: &str, head: &str, answer: Output) -> Self {
            self.diffs.insert((base.to_owned(), head.to_owned()), answer);
            self
        }

        pub(crate) fn calls_of(&self, program: &str) -> Vec<Vec<String>> {
            self.calls.borrow().iter().filter(|call| call[0] == program).cloned().collect()
        }

        fn record(&self, call: Vec<String>) {
            self.calls.borrow_mut().push(call);
        }

        /// The workspace facts `select` reads before `calculate_scope`.
        pub(crate) fn facts(&self) -> (Object, Vec<Object>, Object) {
            let metadata = ci_planner::discovery::load_metadata(self, self).expect("metadata");
            let table = ci_planner::policy::load_environments(self, ".github/ci/environments.json", today()).expect("table");
            let labels: BTreeSet<String> = table.iter().filter_map(|entry| entry.str_of("runner").map(str::to_owned)).collect();
            let packages = ci_planner::discovery::workspace_packages(&metadata).expect("packages");
            let policy =
                ci_planner::policy::package_ci_policy(packages.iter().map(|(_, record)| record), &labels, self, today())
                    .expect("policy");
            (metadata, table, policy)
        }

        /// `calculate_scope` over this checkout, with its diagnostics.
        pub(crate) fn scope(&self, inputs: &ScopeInputs) -> Result<(Object, Vec<String>)> {
            let (metadata, table, policy) = self.facts();
            let mut diagnostics = Vec::new();
            let scope = calculate_scope(inputs, today(), &metadata, &table, &policy, self, self, &mut diagnostics)?;
            Ok((scope.plan, diagnostics))
        }

        pub(crate) fn plan(&self, inputs: &ScopeInputs) -> Object {
            self.scope(inputs).expect("a plan").0
        }

        pub(crate) fn select(&self, request: &SelectRequest) -> Result<ci_planner::Outcome> {
            ci_planner::select(request, self, self)
        }
    }

    impl Workspace for Fixture {
        fn root(&self) -> &Path {
            &self.root
        }

        fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
            Ok(self.files.get(path).cloned())
        }

        fn list(&self, path: &str) -> Result<Option<Vec<Entry>>> {
            let prefix = if path == "." { String::new() } else { format!("{path}/") };
            let mut entries = BTreeSet::new();
            for file in self.files.keys() {
                let Some(rest) = file.strip_prefix(&prefix) else { continue };
                entries.insert(match rest.split_once('/') {
                    Some((directory, _)) => Entry::new(directory, EntryKind::Dir),
                    None => Entry::new(rest, EntryKind::File),
                });
            }
            Ok((!entries.is_empty() || path == ".").then(|| entries.into_iter().collect()))
        }

        fn kind(&self, path: &str) -> Result<EntryKind> {
            let prefix = format!("{path}/");
            Ok(if self.files.contains_key(path) {
                EntryKind::File
            } else if path == "." || self.files.keys().any(|file| file.starts_with(&prefix)) {
                EntryKind::Dir
            } else {
                EntryKind::Missing
            })
        }

        fn read_external(&self, _path: &Path) -> Result<Option<Vec<u8>>> {
            Ok(None)
        }
    }

    impl Tools for Fixture {
        /// The checkout, on both sides: these tests name what changed.
        fn source_tree(&self, _root: &Path, _revision: Revision<'_>) -> Result<Option<SourceTree>> {
            SourceTree::index(GitTreeView::of_files(self.files.clone()))
        }

        fn files(&self, _root: &Path, _revision: Revision<'_>) -> Result<Option<GitTreeView<'static>>> {
            Ok(Some(GitTreeView::of_files(self.files.clone())))
        }

        fn refined_inputs(&self, _root: &Path, commit: &str, package: &str, input_paths: &[String]) -> Result<Option<Refinement>> {
            self.record(["refined_inputs", commit, package].into_iter().map(str::to_owned).chain(input_paths.iter().cloned()).collect());
            match &self.refinement {
                Some(Ok(refinement)) => Ok(Some(refinement.clone())),
                Some(Err(why)) => Err(PlanError::runtime(why.clone())),
                None => Ok(None),
            }
        }

        fn cargo_metadata(&self, _root: &Path) -> Result<Output> {
            Ok(Output { status: 0, stdout: self.metadata.clone(), stderr: Vec::new() })
        }

        fn git_name_status(&self, _root: &Path, base: &str, head: &str) -> Result<Output> {
            self.record(vec!["git".into(), "diff".into(), base.into(), head.into()]);
            self.diffs
                .get(&(base.to_owned(), head.to_owned()))
                .cloned()
                .ok_or_else(|| PlanError::runtime(format!("no diff for {base}..{head}")))
        }

        fn git(&self, _root: &Path, args: &[&str], stdin: &[u8]) -> Result<Output> {
            self.record(std::iter::once("git").chain(args.iter().copied()).map(str::to_owned).collect());
            match args {
                ["merge-base", "--is-ancestor", base, head] => {
                    let admitted = self.ancestors.contains(&((*base).to_owned(), (*head).to_owned()));
                    Ok(output(if admitted { 0 } else { 1 }, ""))
                }
                ["ls-tree", "-rz", "--name-only", _] => {
                    let listing: String = self.committed.keys().map(|path| format!("{path}\0")).collect();
                    Ok(output(0, &listing))
                }
                ["cat-file", "--batch"] => {
                    let mut answer = String::new();
                    for line in String::from_utf8_lossy(stdin).lines() {
                        let path = line.split_once(':').map_or(line, |(_, path)| path);
                        match self.committed.get(path) {
                            Some(text) => answer.push_str(&format!("{} blob {}\n{text}\n", "0".repeat(40), text.len())),
                            None => answer.push_str(&format!("{line} missing\n")),
                        }
                    }
                    Ok(output(0, &answer))
                }
                _ => self
                    .git
                    .iter()
                    .find(|(wanted, _)| wanted.iter().map(String::as_str).eq(args.iter().copied()))
                    .map(|(_, answer)| answer.clone())
                    .ok_or_else(|| PlanError::runtime(format!("no git answer for {args:?}"))),
            }
        }

        fn run(&self, _root: &Path, program: &str, args: &[String]) -> Result<Output> {
            let call: Vec<String> = std::iter::once(program.to_owned()).chain(args.iter().cloned()).collect();
            self.record(call.clone());
            self.runs
                .iter()
                .find(|(prefix, _)| prefix.len() <= call.len() && prefix.iter().zip(&call).all(|(want, got)| want == got))
                .map(|(_, answer)| answer.clone())
                .ok_or_else(|| PlanError::runtime(format!("no answer for {call:?}")))
        }

        fn env(&self, name: &str) -> Option<String> {
            self.env.get(name).cloned()
        }
    }

    pub(crate) fn owned(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    /// Every ordinary companion suite the shipped registry registers to
    /// `owner`. A fixture member that is a registered owner claims them all,
    /// because planning refuses a snapshot whose present owner leaves one
    /// unclaimed.
    pub(crate) fn registered_companions(owner: &str) -> Vec<String> {
        ci_planner::tables::suite_registry()
            .iter()
            .filter_map(|(name, entry)| {
                let entry = entry.as_object()?;
                (entry.str_of("owner") == Some(owner) && entry.str_of("kind") == Some("companion"))
                    .then(|| ci_planner::doc::key_text(name))
            })
            .collect()
    }

    /// The root recipe the `distribution` companion names, which a checkout
    /// whose member claims it must hold.
    pub(crate) const DISTRIBUTION_RECIPE: (&str, &str) = ("justfile", "distribution-test:\n");

    /// `suites` as a `companion-suites` value.
    pub(crate) fn suite_list<S: AsRef<str>>(suites: &[S]) -> String {
        let quoted: Vec<String> = suites.iter().map(|suite| format!("\"{}\"", suite.as_ref())).collect();
        format!("[{}]", quoted.join(", "))
    }

    pub(crate) fn inputs(files: &[&str], event: Option<&str>) -> ScopeInputs {
        ScopeInputs {
            files: owned(files),
            base: BASE.to_owned(),
            head: HEAD.to_owned(),
            event: event.map(str::to_owned),
            ..ScopeInputs::default()
        }
    }

    pub(crate) fn request(files: &[&str], event: Option<&str>) -> SelectRequest {
        SelectRequest {
            today: Some(today()),
            base: BASE.to_owned(),
            head: HEAD.to_owned(),
            event: event.map(str::to_owned),
            files: owned(files),
            ..SelectRequest::default()
        }
    }

    pub(crate) fn list<'a>(plan: &'a Object, key: &str) -> Vec<&'a Object> {
        plan.array_of(key).unwrap_or_default().iter().filter_map(Json::as_object).collect()
    }

    pub(crate) fn names(plan: &Object, key: &str) -> Vec<String> {
        list(plan, key).iter().filter_map(|entry| entry.str_of("name").map(str::to_owned)).collect()
    }

    pub(crate) fn texts(plan: &Object, key: &str) -> Vec<String> {
        plan.strings_of(key).unwrap_or_default()
    }

    /// `(package, environment, gate)` of every cell, in plan order.
    pub(crate) fn cell_keys(plan: &Object) -> Vec<(String, String, String)> {
        list(plan, "cells")
            .iter()
            .map(|cell| {
                let part = |name: &str| cell.str_of(name).unwrap_or_default().to_owned();
                (part("package"), part("environment"), part("gate"))
            })
            .collect()
    }

    pub(crate) fn cell<'a>(plan: &'a Object, package: &str, environment: &str, gate: &str) -> Option<&'a Object> {
        list(plan, "cells").into_iter().find(|cell| {
            cell.str_of("package") == Some(package)
                && cell.str_of("environment") == Some(environment)
                && cell.str_of("gate") == Some(gate)
        })
    }

    pub(crate) fn record<'a>(plan: &'a Object, package: &str) -> Option<&'a Object> {
        list(plan, "packages").into_iter().find(|entry| entry.str_of("package") == Some(package))
    }

    fn cell_environments(plan: &Object) -> BTreeSet<String> {
        cell_keys(plan).into_iter().map(|(_, environment, _)| environment).collect()
    }

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    const LIBRARY: &str = "alpha/lib/src/lib.rs";

    #[test]
    fn a_non_source_path_selects_nothing() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        for path in [
            "README.md",
            "alpha/lib/README.md",
            "Cargo.lock",
            "Cargo.toml",
            "alpha/lib/Cargo.toml",
            "justfile",
            "alpha/justfile",
            "alpha/lib/config.toml",
            "docs/guide.md",
            ".editorconfig",
        ] {
            let plan = fixture.plan(&inputs(&[path], Some("pull_request")));
            assert!(list(&plan, "packages").is_empty(), "{path} selected a package");
            assert!(list(&plan, "cells").is_empty(), "{path} selected a cell");
            assert!(texts(&plan, "preflight_os").is_empty(), "{path} bootstraps a preflight");
        }
    }

    #[test]
    fn a_source_change_selects_its_own_package_and_reports_its_unchanged_dependent() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&inputs(&[LIBRARY], Some("pull_request")));
        assert_eq!(texts(&plan, "source_packages"), owned(&["alpha-core"]));
        assert_eq!(texts(&plan, "reverse_dependencies"), owned(&["beta-app"]));
        assert!(record(&plan, "beta-app").is_none(), "a reported dependent holds no record");
        let alpha = record(&plan, "alpha-core").expect("alpha-core's record");
        assert_eq!(alpha.str_of("selection_reason"), Some("source change in alpha/lib/src/lib.rs"));
        assert_eq!(plan.str_of("change_class"), Some("package"));
    }

    #[test]
    fn the_preflight_spans_every_planned_runner_only_for_a_package_change() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let documentation = fixture.plan(&inputs(&["docs/guide.md"], Some("pull_request")));
        assert!(texts(&documentation, "preflight_os").is_empty());
        assert_eq!(documentation.str_of("change_class"), Some("documentation"));
        let package = fixture.plan(&inputs(&[LIBRARY], Some("push")));
        assert_eq!(set(&["ubuntu-latest", "windows-latest"]), texts(&package, "preflight_os").into_iter().collect());
    }

    #[test]
    fn a_pull_request_defers_windows_and_wsl2_with_no_cell_build_or_preflight_there() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&inputs(&[LIBRARY], Some("pull_request")));
        assert_eq!(names(&plan, "environments"), owned(&["ubuntu-latest", "macos-latest"]));
        assert_eq!(names(&plan, "deferred_environments"), owned(&["windows-latest", "wsl2-ubuntu"]));
        assert_eq!(cell_environments(&plan), set(&["macos-latest", "ubuntu-latest"]));
        let producers: BTreeSet<String> =
            list(&plan, "builds").iter().filter_map(|build| build.str_of("producer").map(str::to_owned)).collect();
        assert_eq!(producers, set(&["macos-latest", "ubuntu-latest"]));
        assert!(!texts(&plan, "preflight_os").contains(&"windows-latest".to_owned()));
        assert_eq!(plan.str_of("event"), Some("pull_request"));
    }

    #[test]
    fn a_plan_without_an_event_schedules_every_environment_and_records_no_event() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let plan = fixture.plan(&inputs(&[LIBRARY], None));
        assert!(!plan.contains("event"), "absent rather than null");
        assert!(!plan.contains("deferred_environments"));
        assert_eq!(names(&plan, "environments").len(), 4);
        assert_eq!(plan, fixture.plan(&inputs(&[LIBRARY], None)), "the plan is deterministic");
    }

    #[test]
    fn the_all_os_label_plans_every_environment_for_a_pull_request() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut labeled = inputs(&[LIBRARY], Some("pull_request"));
        labeled.all_environments = true;
        let plan = Fixture::new(&table, &pair()).plan(&labeled);
        assert!(!plan.contains("deferred_environments"));
        assert_eq!(cell_environments(&plan), set(&["macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu"]));
    }

    #[test]
    fn an_event_that_schedules_nothing_plans_no_cell() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&inputs(&[LIBRARY], Some("schedule")));
        assert!(list(&plan, "cells").is_empty());
        assert_eq!(names(&plan, "deferred_environments").len(), 4);
    }

    #[test]
    fn a_proven_pull_request_leaves_the_push_windows_and_wsl2_with_linux_as_producer_only() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut proven = inputs(&[LIBRARY], Some("push"));
        proven.proven_event = Some("pull_request".to_owned());
        let plan = Fixture::new(&table, &pair()).plan(&proven);
        assert_eq!(names(&plan, "proven_environments"), owned(&["macos-latest"]));
        assert_eq!(cell_environments(&plan), set(&["windows-latest", "wsl2-ubuntu"]));
        let producing = list(&plan, "producing_environments");
        assert_eq!(producing.len(), 1);
        assert_eq!(producing[0].str_of("name"), Some("ubuntu-latest"));
        assert_eq!(producing[0].strings_of("for"), Some(owned(&["wsl2-ubuntu"])));
        assert!(names(&plan, "environments").contains(&"ubuntu-latest".to_owned()), "the producer stays in the table");
    }

    #[test]
    fn full_scope_preflights_only_scheduled_runners() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut full = inputs(&[], Some("pull_request"));
        full.force_all = true;
        let plan = Fixture::new(&table, &pair()).plan(&full);
        assert_eq!(texts(&plan, "preflight_os").into_iter().collect::<BTreeSet<_>>(), set(&["macos-latest", "ubuntu-latest"]));
        assert_eq!(texts(&plan, "full_scope_gates"), owned(&["lint", "check", "test"]));
        assert_eq!(plan.object_of("change_inventory").and_then(|inventory| inventory.bool_of("diff_available")), Some(false));
    }

    #[test]
    fn a_push_plans_windows_and_wsl2_cells() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&inputs(&[LIBRARY], Some("push")));
        assert!(cell(&plan, "alpha-core", "windows-latest", "L1").is_some());
        assert!(cell(&plan, "alpha-core", "wsl2-ubuntu", "L1").is_some());
    }

    #[test]
    fn a_recheck_dispatch_plans_one_linux_archive_owner_for_wsl2() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&inputs(&[LIBRARY], Some("workflow_dispatch")));
        let linux: Vec<&Object> = list(&plan, "builds")
            .into_iter()
            .filter(|build| build.str_of("package") == Some("alpha-core") && build.str_of("producer") == Some("ubuntu-latest"))
            .collect();
        assert_eq!(linux.len(), 1, "one archive serves Linux and WSL2");
        let consumers: Vec<String> = list(linux[0], "consumers")
            .iter()
            .map(|consumer| consumer.str_of("environment").unwrap_or_default().to_owned())
            .collect();
        assert_eq!(consumers, owned(&["ubuntu-latest", "wsl2-ubuntu"]));
    }

    fn dependent_checks(plan: &Object) -> Vec<&Object> {
        list(plan, "cells").into_iter().filter(|cell| cell.str_of("gate") == Some("check") && cell.contains("dependents")).collect()
    }

    #[test]
    fn a_proven_push_plans_no_linux_dependents_check() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut proven = inputs(&[LIBRARY], Some("push"));
        proven.proven_event = Some("pull_request".to_owned());
        let plan = Fixture::new(&table, &pair()).plan(&proven);
        let hosts: Vec<&str> = dependent_checks(&plan).iter().filter_map(|check| check.str_of("environment")).collect();
        assert_eq!(hosts, ["windows-latest"], "Linux only produces for WSL2");
        assert_eq!(texts(&plan, "reverse_dependencies"), owned(&["beta-app"]));
    }

    #[test]
    fn an_unproven_push_compiles_the_consumer_once_per_toolchain_host() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&inputs(&[LIBRARY], Some("push")));
        let checks = dependent_checks(&plan);
        let hosts: Vec<&str> = checks.iter().filter_map(|check| check.str_of("environment")).collect();
        assert_eq!(hosts, ["ubuntu-latest", "windows-latest"]);
        assert_eq!(checks[0].strings_of("dependents"), Some(owned(&["beta-app"])));
        assert_eq!(checks[0].bool_of("reusable"), Some(false), "a seam check is never reusable");
    }

    #[test]
    fn the_seam_is_attributed_on_the_changed_packages_record_and_check() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&inputs(&[LIBRARY], Some("pull_request")));
        let seam = record(&plan, "alpha-core").and_then(|entry| entry.object_of("dependent_seam")).expect("a seam");
        assert_eq!(seam.strings_of("dependents"), Some(owned(&["beta-app"])));
        assert!(seam.str_of("check_args").is_some_and(|args| args.contains("beta-app")), "{seam:?}");
        let check = dependent_checks(&plan)[0];
        let reason = ci_planner::selection::cells::dependent_seam_reason("alpha-core", &owned(&["beta-app"]));
        assert!(check.str_of("selection_reason").is_some_and(|text| text.contains(&reason)));
    }

    #[test]
    fn a_full_scope_plan_attributes_no_seam() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut full = inputs(&[], Some("push"));
        full.force_all = true;
        let plan = Fixture::new(&table, &pair()).plan(&full);
        assert!(list(&plan, "packages").iter().all(|entry| !entry.contains("dependent_seam")));
        assert!(texts(&plan, "reverse_dependencies").is_empty());
        assert!(dependent_checks(&plan).is_empty());
    }

    #[test]
    fn manifests_and_area_authorities_set_the_area_drift_flag() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        for (path, drift) in [
            ("alpha/lib/Cargo.toml", true),
            ("Cargo.toml", true),
            ("sniff/docs/topic.md", true),
            ("scripts/ci/test_resolved_plan.py", true),
            ("ci-planner/lib/src/policy/toolchain.rs", true),
            ("./alpha\\lib\\Cargo.toml", true),
            ("README.md", false),
            (".github/ci/sidecars.json", false),
        ] {
            let plan = fixture.plan(&inputs(&[path], Some("pull_request")));
            let flags = plan.object_of("flags").expect("flags");
            assert_eq!(flags.bool_of("area_drift"), Some(drift), "{path}");
        }
    }

    #[test]
    fn area_flags_follow_only_source_changes() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let members = vec![member("sniff", "sniff/lib", &["lib"])];
        let fixture = Fixture::new(&table, &members);
        let source = fixture.plan(&inputs(&["sniff/lib/src/lib.rs"], Some("pull_request")));
        assert_eq!(source.object_of("flags").and_then(|flags| flags.bool_of("sniff")), Some(true));
        let documentation = fixture.plan(&inputs(&["sniff/lib/README.md"], Some("pull_request")));
        assert_eq!(documentation.object_of("flags").and_then(|flags| flags.bool_of("sniff")), Some(false));
    }

    const GATES_FALSE: &str = r#"{"gates": false, "exclusion-class": "promotion-pending", "owner": "@yankeeinlondon",
        "reason": "not yet promoted"}"#;

    #[test]
    fn a_gates_false_package_is_selected_and_launches_nothing() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let members = vec![member("alpha-core", "alpha/lib", &["lib"]).ci(GATES_FALSE)];
        let plan = Fixture::new(&table, &members).plan(&inputs(&[LIBRARY], Some("push")));
        let alpha = record(&plan, "alpha-core").expect("a record");
        assert_eq!(alpha.strings_of("gates"), Some(Vec::new()));
        assert!(alpha.contains("exclusion"));
        assert!(list(&plan, "cells").is_empty());
        let legacy = legacy_scope_document(&plan).expect("a projection");
        assert_eq!(legacy.strings_of("scheduled_areas"), Some(Vec::new()), "no fan-out for a non-gating package");
    }

    #[test]
    fn a_gates_false_dependent_is_never_compiled_in_a_seam() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let members = vec![
            member("alpha-core", "alpha/lib", &["lib"]),
            member("beta-app", "beta/app", &["bin"]).depends_on("alpha-core").ci(GATES_FALSE),
        ];
        let plan = Fixture::new(&table, &members).plan(&inputs(&[LIBRARY], Some("push")));
        assert!(dependent_checks(&plan).is_empty());
        assert!(record(&plan, "alpha-core").is_some_and(|entry| !entry.contains("dependent_seam")));
    }

    #[test]
    fn tiers_tools_and_companions_do_not_propagate_to_dependents() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let members = vec![
            member("alpha-core", "alpha/lib", &["lib"]).ci(r#"{"tests": {"tiers": ["L1", "browser"], "runner-tools": ["node-22"]}}"#),
            member("beta-app", "beta/app", &["bin"]).depends_on("alpha-core"),
        ];
        let plan = Fixture::new(&table, &members).plan(&inputs(&[LIBRARY], Some("push")));
        assert!(cell(&plan, "alpha-core", "ubuntu-latest", "browser").is_some());
        assert!(cell_keys(&plan).iter().all(|(package, _, _)| package == "alpha-core"), "beta-app owns no cell");
        let check = dependent_checks(&plan)[0];
        assert!(!check.contains("companions") && !check.contains("backends"));
        let seam = record(&plan, "alpha-core").and_then(|entry| entry.object_of("dependent_seam")).expect("a seam");
        assert_eq!(seam.strings_of("native"), Some(Vec::new()));
    }

    #[test]
    fn only_demanded_build_owners_are_scheduled() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut proven = inputs(&[LIBRARY], Some("push"));
        proven.proven_event = Some("pull_request".to_owned());
        let plan = Fixture::new(&table, &pair()).plan(&proven);
        let producers: BTreeSet<String> =
            list(&plan, "builds").iter().filter_map(|build| build.str_of("producer").map(str::to_owned)).collect();
        assert_eq!(producers, set(&["ubuntu-latest", "windows-latest"]), "no macOS archive is demanded");
        for executing in list(&plan, "cells").iter().filter(|cell| cell.str_of("gate") == Some("L1")) {
            assert!(executing.contains("build"), "{executing:?}");
        }
    }

    #[test]
    fn a_package_record_keeps_its_declared_includes_while_the_build_key_sorts_them() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let members = vec![
            member("alpha-core", "alpha/lib", &["lib"]).ci(r#"{"tests": {"archive-includes": ["z/data.bin", "a/data.bin"]}}"#),
        ];
        let plan = Fixture::new(&table, &members).plan(&inputs(&[LIBRARY], Some("pull_request")));
        let alpha = record(&plan, "alpha-core").expect("a record");
        assert_eq!(alpha.strings_of("archive_includes"), Some(owned(&["z/data.bin", "a/data.bin"])));
        let build = list(&plan, "builds")[0];
        let identity = build.object_of("identity").expect("an identity");
        assert_eq!(identity.strings_of("archive_includes"), Some(owned(&["a/data.bin", "z/data.bin"])));
    }

    fn reader_fixture(table: &str) -> Fixture {
        let members = vec![member("alpha-core", "alpha/lib", &["lib", "test"])];
        Fixture::new(table, &members).file(
            "alpha/lib/tests/alpha_core.rs",
            "#[test]\nfn fixture_parses() {\n    let _ = include_str!(\"../fixtures/page.md\");\n}\n",
        )
    }

    #[test]
    fn a_document_a_test_reads_schedules_the_same_test_on_every_environment() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = reader_fixture(&table).plan(&inputs(&["alpha/lib/fixtures/page.md"], Some("push")));
        let planned = ["ubuntu-latest", "windows-latest", "wsl2-ubuntu"];
        assert_eq!(cell_keys(&plan), planned.map(|environment| ("alpha-core".to_owned(), environment.to_owned(), "L1".to_owned())));
        for environment in planned {
            let narrowed = cell(&plan, "alpha-core", environment, "L1").expect("the narrowed cell");
            assert!(narrowed.str_of("test_filter").is_some_and(|filter| filter.contains("fixture_parses")), "{narrowed:?}");
        }
        assert!(texts(&plan, "source_packages").is_empty());
        let areas = list(&plan, "areas");
        assert!(areas[0].str_of("selection_reason").is_some_and(|reason| reason.starts_with("changed test input")));
    }

    #[test]
    fn a_narrowed_requirement_keeps_its_filter_in_the_reporting_generation() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut reporting = inputs(&["alpha/lib/fixtures/page.md"], Some("push"));
        reporting.plan_generation = REPORTING_PLAN_SCHEMA_VERSION;
        let plan = reader_fixture(&table).plan(&reporting);
        let rows = list(&plan, "reporting_requirements");
        assert_eq!(rows.len(), 3);
        for row in rows {
            assert!(ci_planner::doc::compact(&Json::Object(row.clone())).contains("fixture_parses"), "{row:?}");
        }
        assert_eq!(plan.str_of("rust_toolchain"), Some("1.98.1"));
    }

    #[test]
    fn a_plan_states_the_refined_inputs_of_every_package_at_its_head() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut fixture = Fixture::new(&table, &pair());
        let refinement = Refinement { exclusions: owned(&["alpha/lib/tests/a.rs"]), additions: owned(&["shared/b.rs"]) };
        fixture.refinement = Some(Ok(refinement));
        let request = inputs(&[LIBRARY], Some("pull_request"));
        let plan = fixture.plan(&request);
        let packages = list(&plan, "packages");
        assert!(!packages.is_empty());
        for package in packages.iter().copied() {
            assert_eq!(texts(package, "input_exclusions"), ["alpha/lib/tests/a.rs"]);
            assert_eq!(texts(package, "input_additions"), ["shared/b.rs"]);
            let mut asked = owned(&["refined_inputs", &request.head, package.str_of("package").unwrap()]);
            asked.extend(texts(package, "input_paths"));
            assert!(fixture.calls_of("refined_inputs").contains(&asked), "{asked:?}");
        }

        // The build keys and closures are the unrefined plan's.
        let unrefined = Fixture::new(&table, &pair()).plan(&request);
        for (stated, plain) in packages.iter().zip(list(&unrefined, "packages")) {
            assert!(!plain.contains("input_exclusions") && !plain.contains("input_additions"), "{plain:?}");
            let mut stated = (*stated).clone();
            stated.remove("input_exclusions");
            stated.remove("input_additions");
            assert_eq!(&stated, plain);
        }
        assert_eq!(plan.get("cells"), unrefined.get("cells"));
        assert_eq!(plan.get("builds"), unrefined.get("builds"));

        // The predecessor generation never carries them.
        let mut predecessor = request.clone();
        predecessor.plan_generation = 12;
        assert!(list(&fixture.plan(&predecessor), "packages").iter().all(|package| !package.contains("input_exclusions")));
    }

    #[test]
    fn inputs_that_cannot_be_refined_are_reported_and_leave_the_plan_whole() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut fixture = Fixture::new(&table, &pair());
        fixture.refinement = Some(Err("the pack is damaged".to_owned()));
        let (plan, diagnostics) = fixture.scope(&inputs(&[LIBRARY], Some("pull_request"))).expect("a plan");
        assert!(list(&plan, "packages").iter().all(|package| !package.contains("input_exclusions")));
        assert!(diagnostics.iter().any(|line| line.contains("are not refined") && line.contains("the pack is damaged")), "{diagnostics:?}");
    }

    fn passes(plan: &Object, wanted: &dyn Fn(&Object) -> bool) -> Vec<Json> {
        list(plan, "cells")
            .into_iter()
            .filter(|cell| wanted(cell))
            .map(|cell| {
                Json::Object(obj! {
                    "package" => cell.get("package").cloned().unwrap_or(Json::Null),
                    "environment" => cell.get("environment").cloned().unwrap_or(Json::Null),
                    "gate" => cell.get("gate").cloned().unwrap_or(Json::Null),
                    "outcome" => "pass",
                    "origin" => "local",
                    "evidence" => "refs/notes/ci-local/receipt",
                })
            })
            .collect()
    }

    fn apply_equals_resolve(generation: u32, wanted: &dyn Fn(&Object) -> bool) {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let mut plain = inputs(&[LIBRARY], Some("pull_request"));
        plain.plan_generation = generation;
        let resolved = fixture.plan(&plain);
        let accepted = passes(&resolved, wanted);
        assert!(!accepted.is_empty(), "the fixture reuses something");
        let mut with_evidence = plain.clone();
        with_evidence.accepted_cells = accepted.clone();
        let evidence = AppliedEvidence { accepted_cells: &accepted, ..AppliedEvidence::default() };
        let applied = apply_accepted_cells(&Json::Object(resolved), &evidence, None, today()).expect("applied");
        let resolved = Json::Object(fixture.plan(&with_evidence));
        assert_eq!(ci_planner::doc::canonical(&applied), ci_planner::doc::canonical(&resolved));
    }

    #[test]
    fn applying_evidence_equals_resolving_with_it() {
        apply_equals_resolve(evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION, &|cell| {
            cell.str_of("gate") == Some("L1") && cell.str_of("environment") == Some("macos-latest")
        });
    }

    #[test]
    fn applying_lint_evidence_equals_resolving_with_it() {
        for generation in [evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION, REPORTING_PLAN_SCHEMA_VERSION] {
            apply_equals_resolve(generation, &|cell| cell.str_of("gate") == Some("lint"));
        }
    }

    #[test]
    fn an_area_whose_cells_all_failed_keeps_its_audit() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&inputs(&[LIBRARY], Some("pull_request")));
        let blocking: Vec<Json> = list(&plan, "cells")
            .iter()
            .filter(|cell| cell.bool_of("reusable") == Some(true))
            .map(|cell| {
                Json::Object(obj! {
                    "package" => cell.get("package").cloned().unwrap_or(Json::Null),
                    "environment" => cell.get("environment").cloned().unwrap_or(Json::Null),
                    "gate" => cell.get("gate").cloned().unwrap_or(Json::Null),
                    "kind" => "failure",
                    "reason" => "failure: a qualifying run failed at these inputs",
                    "references" => Json::Array(Vec::new()),
                })
            })
            .collect();
        let evidence = AppliedEvidence { blocking_evidence: &blocking, ..AppliedEvidence::default() };
        let applied = apply_accepted_cells(&Json::Object(plan), &evidence, None, today()).expect("applied");
        let applied = applied.as_object().expect("an object");
        let failed: Vec<&Object> = list(applied, "cells").into_iter().filter(|cell| cell.str_of("state") == Some("known-failure")).collect();
        assert_eq!(failed.len(), blocking.len());
        let legacy = legacy_scope_document(applied).expect("a projection");
        assert_eq!(legacy.strings_of("scheduled_areas"), Some(owned(&["alpha"])), "the area still fans out for its audit");
    }

    #[test]
    fn an_explicit_environment_selection_bears_cells_only_there() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut seed = inputs(&[], None);
        seed.force_all = true;
        seed.selected_environments = Some(owned(&["windows-latest", "wsl2-ubuntu"]));
        let plan = Fixture::new(&table, &pair()).plan(&seed);
        assert!(!plan.contains("event"));
        assert_eq!(cell_environments(&plan), set(&["windows-latest", "wsl2-ubuntu"]));
        assert_eq!(names(&plan, "deferred_environments"), owned(&["macos-latest"]));
        assert_eq!(names(&plan, "producing_environments"), owned(&["ubuntu-latest"]));
    }

    #[test]
    fn an_explicit_environment_selection_refuses_bad_names_and_anchors() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let refused = |selected: &[&str], groups: bool| {
            let mut seed = inputs(&[], None);
            seed.force_all = true;
            seed.selected_environments = Some(owned(selected));
            seed.coverage_groups = groups.then(Vec::new);
            fixture.scope(&seed).expect_err("refused").to_string()
        };
        assert_eq!(refused(&["windows-latest", "windows-latest"], false), "--environment repeats ['windows-latest']");
        assert!(refused(&["solaris"], false).starts_with("--environment 'solaris' is not in the environment table"));
        assert_eq!(refused(&[], false), "an explicit environment selection names no environment");
        assert_eq!(refused(&["windows-latest"], true), "an explicit environment selection takes no coverage anchors");
    }

    #[test]
    fn a_selection_request_refuses_an_environment_without_the_full_workspace() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut seed = request(&[], None);
        seed.environments = owned(&["windows-latest"]);
        let error = Fixture::new(&table, &pair()).select(&seed).expect_err("refused");
        assert!(matches!(error, PlanError::Usage(_)), "{error:?}");
    }

    /// `test-toolkit`, claiming the companions the registry gives it, beside
    /// `alpha-core`.
    fn guarded(table: &str, depends: bool) -> Fixture {
        let mut owner = member("test-toolkit", "tools/test-toolkit", &["lib"]).ci(&format!(
            r#"{{"tests": {{"tiers": ["L1"], "companion-suites": {}}}}}"#,
            suite_list(&registered_companions("test-toolkit"))
        ));
        if depends {
            owner = owner.depends_on("alpha-core");
        }
        Fixture::new(table, &[member("alpha-core", "alpha/lib", &["lib"]), owner])
            .file("tools/test-toolkit/justfile", "archive-path-guard:\n")
    }

    #[test]
    fn a_rust_change_outside_the_guard_owner_selects_one_guard_only_linux_lint_cell() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = guarded(&table, false).plan(&inputs(&[LIBRARY], Some("pull_request")));
        let owned_cells: Vec<_> = cell_keys(&plan).into_iter().filter(|(package, _, _)| package == "test-toolkit").collect();
        assert_eq!(owned_cells, [("test-toolkit".to_owned(), "ubuntu-latest".to_owned(), "lint".to_owned())]);
        let lint = cell(&plan, "test-toolkit", "ubuntu-latest", "lint").expect("the guard cell");
        assert_eq!(lint.bool_of("companions_only"), Some(true));
        assert_eq!(lint.bool_of("reusable"), Some(true), "a pass on this exact tree proves it");
        assert!(lint.str_of("selection_reason").is_some_and(|reason| reason
            .starts_with("archive-path guard selected by changed path alpha/lib/src/lib.rs")));
        let owner = record(&plan, "test-toolkit").expect("the owner's record");
        assert_eq!(owner.strings_of("gates"), Some(owned(&["lint"])));
        assert_eq!(owner.strings_of("targets"), Some(Vec::new()));
        assert!(!texts(&plan, "source_packages").contains(&"test-toolkit".to_owned()));
    }

    #[test]
    fn a_guard_owner_that_depends_on_the_change_runs_clippy_over_its_targets_instead_of_a_seam() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = guarded(&table, true).plan(&inputs(&[LIBRARY], Some("pull_request")));
        let lint = cell(&plan, "test-toolkit", "ubuntu-latest", "lint").expect("the guard cell");
        assert!(!lint.contains("companions_only"));
        assert_eq!(lint.strings_of("target_kinds"), Some(owned(&["lib"])));
        assert!(lint.str_of("selection_reason").is_some_and(|reason| reason.contains("compiles it against alpha-core")));
        assert!(record(&plan, "alpha-core").is_some_and(|entry| !entry.contains("dependent_seam")));
        assert!(texts(&plan, "reverse_dependencies").is_empty(), "the owner holds a record");
    }

    #[test]
    fn a_release_or_reporting_generation_outside_the_readable_set_is_refused() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut unknown = inputs(&[LIBRARY], None);
        unknown.plan_generation = 3;
        let error = Fixture::new(&table, &pair()).scope(&unknown).expect_err("refused").to_string();
        assert!(error.starts_with("the planner writes resolved plan versions ["), "{error}");
        assert!(error.ends_with("not 3"), "{error}");
    }

    #[test]
    fn select_prints_the_legacy_projection_unless_the_resolved_plan_is_asked_for() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let legacy = fixture.select(&request(&[LIBRARY], Some("pull_request"))).expect("an outcome");
        let plan = legacy.plan.as_object().expect("a plan");
        assert_eq!(legacy.stdout, Json::Object(legacy_scope_document(plan).expect("a projection")));
        let mut resolved = request(&[LIBRARY], Some("pull_request"));
        resolved.resolved_plan = true;
        let printed = fixture.select(&resolved).expect("an outcome");
        assert_eq!(printed.stdout, printed.plan);
        assert_eq!(printed.plan, legacy.plan);
    }
}

mod anchors {
    //! Coverage anchors through `select`: ports of `CoverageAnchorTests`,
    //! `FullRecoveryAnchorTests`, `InheritedProbeTests`,
    //! `InheritedBlockersAuthorityTests`, `InheritedCoverageEvidenceTests`,
    //! `QueueCarryForwardTests`, `SelectedDependentReconciliationTests`,
    //! `ReopenedDependentReconciliationTests`, and `ReportingAnchorTests`.

    use std::collections::BTreeSet;

    use ci_planner::doc::{Json, Object, ObjectExt};
    use ci_planner::obj;
    use ci_planner::request::SelectRequest;
    use ci_planner::selection::anchors::{evidence_authority, full_recovery_anchor_input, inherited_blockers};
    use evidence_client::plan_contract::REPORTING_PLAN_SCHEMA_VERSION;

    use super::scope::{
        every_environment_after_merge,
        BASE, Fixture, HEAD, cell, list, name_status, output, owned, pair, record, request, texts,
    };

    const ANCHOR: &str = "27900815b17bb6e14c912a875a51a044df891863";
    const CLIENT: &str = "/opt/evidence-client";
    const LIBRARY: &str = "alpha/lib/src/lib.rs";
    const ENVIRONMENTS: [&str; 4] = ["macos-latest", "ubuntu-latest", "windows-latest", "wsl2-ubuntu"];

    fn full(environment: &str) -> Json {
        Json::Object(obj! {
            "environment" => environment,
            "mode" => "full",
            "anchor" => Json::Null,
            "reason" => "bootstrap-no-run",
            "source" => obj! { "kind" => "none", "run_id" => Json::Null, "head" => Json::Null },
            "covered_cells" => Json::Null,
        })
    }

    fn certified(environment: &str, covered: Vec<Json>) -> Json {
        Json::Object(obj! {
            "environment" => environment,
            "mode" => "incremental",
            "anchor" => ANCHOR,
            "reason" => "certified-ancestor",
            "source" => obj! { "kind" => "nightly-certified", "run_id" => 7u64, "head" => ANCHOR },
            "covered_cells" => covered,
        })
    }

    fn document(entries: Vec<Json>) -> Vec<u8> {
        ci_planner::doc::compact(&Json::Object(obj! { "schema_version" => 1u64, "anchors" => entries })).into_bytes()
    }

    /// Every environment `full` except `windows-latest`, anchored as given.
    fn windows_anchored(covered: Vec<Json>) -> Vec<u8> {
        document(
            ENVIRONMENTS
                .iter()
                .map(|name| if *name == "windows-latest" { certified(name, covered.clone()) } else { full(name) })
                .collect(),
        )
    }

    fn anchored(anchors: Vec<u8>) -> SelectRequest {
        SelectRequest { anchors: Some(anchors), resolved_plan: true, ..request(&[], Some("push")) }
    }

    /// The checkout with `ANCHOR..HEAD` changing `changed`, whose evidence
    /// client answers `verify` with `blocked`.
    fn fixture(table: &str, changed: &[&str], blocked: &str) -> Fixture {
        let records: Vec<(&str, &str)> = changed.iter().map(|path| ("M", *path)).collect();
        let decision = format!(r#"{{"kind": "decision", "accepted": [], "rejections": [], "blocked": {blocked}}}"#);
        let mut fixture = Fixture::new(table, &pair())
            .authority("r2")
            .diff(ANCHOR, HEAD, name_status(&records))
            .answer_run(&[CLIENT, "verify"], output(0, &decision));
        fixture.env.insert("BISCUIT_EVIDENCE_CLIENT".to_owned(), CLIENT.to_owned());
        fixture
    }

    fn plan_of(fixture: &Fixture, anchors: Vec<u8>) -> (Object, Vec<String>) {
        let outcome = fixture.select(&anchored(anchors)).expect("a plan");
        (outcome.plan.as_object().cloned().expect("an object"), outcome.diagnostics)
    }

    fn row<'a>(plan: &'a Object, environment: &str) -> &'a Object {
        list(plan, "coverage_anchors")
            .into_iter()
            .find(|row| row.str_of("environment") == Some(environment))
            .unwrap_or_else(|| panic!("no anchor row for {environment}"))
    }

    fn pairs(row: &Object, key: &str) -> Vec<(String, String)> {
        list(row, key)
            .iter()
            .map(|cell| (cell.str_of("package").unwrap_or_default().to_owned(), cell.str_of("gate").unwrap_or_default().to_owned()))
            .collect()
    }

    /// What windows-latest must prove now, as an anchor covering nothing
    /// reports it.
    fn required(table: &str) -> Vec<Json> {
        let (plan, _) = plan_of(&fixture(table, &[], "[]"), windows_anchored(Vec::new()));
        row(&plan, "windows-latest").array_of("required_cells").expect("required cells").to_vec()
    }

    #[test]
    fn an_invalid_anchor_document_stops_planning_with_its_located_reasons() {
        let table = every_environment_after_merge();
        let fixture = fixture(&table, &[], "[]");
        for (anchors, expected) in [
            (
                r#"{"schema_version": 1, "anchors": []}"#,
                "invalid anchor input: malformed-receipt: anchor input anchors must be a non-empty list",
            ),
            (
                r#"{"schema_version": 2, "anchors": []}"#,
                "invalid anchor input: unknown-schema-version: anchor input is version 2, this tool reads 1",
            ),
        ] {
            let error = fixture.select(&anchored(anchors.as_bytes().to_vec())).expect_err("refused");
            assert_eq!(error.to_string(), expected);
        }
    }

    #[test]
    fn a_certified_anchor_without_coverage_is_refused() {
        let table = every_environment_after_merge();
        let mut entry = certified("windows-latest", Vec::new());
        if let Json::Object(entry) = &mut entry {
            entry.insert("covered_cells", Json::Null);
        }
        let anchors = document(ENVIRONMENTS.iter().map(|name| if *name == "windows-latest" { entry.clone() } else { full(name) }).collect());
        let error = fixture(&table, &[], "[]").select(&anchored(anchors)).expect_err("refused").to_string();
        assert!(error.contains("'windows-latest' covered_cells is required for reason 'certified-ancestor'"), "{error}");
    }

    #[test]
    fn every_scheduled_environment_needs_exactly_one_anchor() {
        let table = every_environment_after_merge();
        let error = fixture(&table, &[], "[]").select(&anchored(document(vec![full("windows-latest")]))).expect_err("refused");
        assert_eq!(
            error.to_string(),
            "coverage anchors name ['windows-latest'], but this event schedules ['macos-latest', 'ubuntu-latest', \
             'windows-latest', 'wsl2-ubuntu']; every scheduled environment needs exactly one anchor"
        );
    }

    #[test]
    fn full_anchors_select_the_whole_workspace_and_record_what_each_environment_requires() {
        let table = every_environment_after_merge();
        let (plan, _) = plan_of(&fixture(&table, &[], "[]"), document(ENVIRONMENTS.iter().map(|name| full(name)).collect()));
        let rows = list(&plan, "coverage_anchors");
        assert_eq!(rows.iter().filter_map(|row| row.str_of("environment")).collect::<Vec<_>>(), ENVIRONMENTS);
        for row in rows {
            assert!(!row.contains("covered_cells"), "a row carries no input coverage");
            assert!(pairs(row, "inherited_cells").is_empty() && pairs(row, "policy_delta").is_empty());
            assert!(!list(row, "required_cells").is_empty());
            let source = row.object_of("source").expect("a source");
            for digest in evidence_client::plan_contract::fields::ANCHOR_SOURCE_DIGESTS {
                assert_eq!(source.get(digest), Some(&Json::Null), "an input without digests records them as null");
            }
        }
        assert!(record(&plan, "alpha-core").is_some() && record(&plan, "beta-app").is_some());
    }

    #[test]
    fn an_anchor_covering_nothing_selects_every_required_cell_as_policy_delta() {
        let table = every_environment_after_merge();
        let (plan, _) = plan_of(&fixture(&table, &[], "[]"), windows_anchored(Vec::new()));
        let windows = row(&plan, "windows-latest");
        let delta = pairs(windows, "policy_delta");
        assert_eq!(delta, pairs(windows, "required_cells"));
        let (package, gate) = &delta[0];
        let selected = cell(&plan, package, "windows-latest", gate).expect("the delta cell");
        assert_eq!(
            selected.str_of("selection_reason"),
            Some(format!("current policy requires {gate} on windows-latest, which the anchor's certification does not cover").as_str())
        );
    }

    #[test]
    fn a_certified_anchor_matching_every_contract_inherits_the_unchanged_cells() {
        let table = every_environment_after_merge();
        let fixture = fixture(&table, &[], "[]");
        let (plan, _) = plan_of(&fixture, windows_anchored(required(&table)));
        let windows = row(&plan, "windows-latest");
        assert!(pairs(windows, "policy_delta").is_empty());
        assert_eq!(pairs(windows, "inherited_cells"), pairs(windows, "required_cells"));
        assert!(list(&plan, "cells").iter().all(|cell| cell.str_of("environment") != Some("windows-latest")));
        let probe = windows.object_of("inherited_probe").expect("a probe");
        assert!(!probe.array_of("cells").unwrap_or_default().is_empty(), "{probe:?}");
    }

    #[test]
    fn the_client_is_asked_to_verify_the_inherited_candidates_at_the_planned_head() {
        let table = every_environment_after_merge();
        let fixture = fixture(&table, &[], "[]");
        plan_of(&fixture, windows_anchored(required(&table)));
        let calls = fixture.calls_of(CLIENT);
        let verify = calls.last().expect("a verify call");
        assert_eq!(verify[1], "verify");
        assert_eq!(verify[2], "--plan");
        assert!(verify[3].ends_with("plan.json") && verify[3].contains("inherited-plan-"), "{verify:?}");
        assert_eq!(verify[4..], owned(&["--base", ci_planner::NULL_OID, "--head", HEAD, "--repo", "/ws", "--output", "json"]));
    }

    #[test]
    fn a_changed_contract_is_selected_as_a_policy_change() {
        let table = every_environment_after_merge();
        let mut covered = required(&table);
        let Json::Object(first) = &mut covered[0] else { panic!("a contract cell") };
        first.insert("contract", "0".repeat(64));
        let (package, gate) = (first.str_of("package").unwrap_or_default().to_owned(), first.str_of("gate").unwrap_or_default().to_owned());
        let (plan, _) = plan_of(&fixture(&table, &[], "[]"), windows_anchored(covered));
        assert_eq!(pairs(row(&plan, "windows-latest"), "policy_delta"), [(package.clone(), gate.clone())]);
        let selected = cell(&plan, &package, "windows-latest", &gate).expect("the changed cell");
        assert_eq!(
            selected.str_of("selection_reason"),
            Some(format!("current policy changed what {gate} on windows-latest must prove since the anchor's certification").as_str())
        );
    }

    #[test]
    fn the_diff_since_the_anchor_selects_what_changed_and_inherits_the_rest() {
        let table = every_environment_after_merge();
        let fixture = fixture(&table, &[LIBRARY], "[]");
        let (plan, _) = plan_of(&fixture, windows_anchored(required(&table)));
        assert!(fixture.calls_of("git").iter().any(|call| call[1..] == owned(&["diff", ANCHOR, HEAD])));
        assert!(cell(&plan, "alpha-core", "windows-latest", "L1").is_some());
        let inherited = pairs(row(&plan, "windows-latest"), "inherited_cells");
        assert!(inherited.iter().all(|(package, _)| package == "beta-app"), "{inherited:?}");
        assert!(!inherited.is_empty());
    }

    fn reopened_reason(authority: &str) -> (Object, Vec<String>) {
        let table = every_environment_after_merge();
        let anchors = windows_anchored(required(&table));
        plan_of(&fixture(&table, &[], "[]").authority(authority), anchors)
    }

    #[test]
    fn a_paused_or_notes_authority_reopens_every_inherited_cell() {
        for (authority, why) in [
            ("paused", "nothing readable: the evidence authority is paused, so the inherited cell runs"),
            ("notes", "nothing readable: the notes evidence reader is retired, so the inherited cell runs"),
        ] {
            let (plan, _) = reopened_reason(authority);
            let windows = row(&plan, "windows-latest");
            assert!(pairs(windows, "inherited_cells").is_empty(), "{authority}");
            assert_eq!(pairs(windows, "reopened_cells"), pairs(windows, "required_cells"), "{authority}");
            let (package, gate) = &pairs(windows, "reopened_cells")[0];
            let reopened = cell(&plan, package, "windows-latest", gate).expect("a reopened cell");
            assert_eq!(
                reopened.str_of("selection_reason"),
                Some(format!("the anchor's certification covers {gate} on windows-latest, but published evidence shows {why}").as_str())
            );
        }
    }

    #[test]
    fn the_client_reopens_only_the_plans_own_blocked_cells() {
        let table = every_environment_after_merge();
        let covered = required(&table);
        let first = covered[0].as_object().expect("a cell");
        let (package, gate) = (first.str_of("package").unwrap_or_default(), first.str_of("gate").unwrap_or_default());
        let blocked = format!(
            r#"[{{"package": "{package}", "environment": "windows-latest", "gate": "{gate}", "reason": "failure: it failed"}},
                {{"package": "elsewhere", "environment": "windows-latest", "gate": "L1", "reason": "failure: foreign"}}]"#
        );
        let (plan, _) = plan_of(&fixture(&table, &[], &blocked), windows_anchored(covered.clone()));
        let windows = row(&plan, "windows-latest");
        assert_eq!(pairs(windows, "reopened_cells"), [(package.to_owned(), gate.to_owned())]);
        assert_eq!(pairs(windows, "inherited_cells").len(), covered.len() - 1);
        assert!(cell(&plan, "elsewhere", "windows-latest", "L1").is_none());
    }

    #[test]
    fn a_failing_client_reopens_everything_and_says_why() {
        let table = every_environment_after_merge();
        let anchors = windows_anchored(required(&table));
        let mut fixture = fixture(&table, &[], "[]");
        fixture.runs.clear();
        fixture.runs.push((owned(&[CLIENT, "verify"]), ci_planner::host::Output { status: 3, stdout: Vec::new(), stderr: b"boom\n".to_vec() }));
        let (plan, diagnostics) = plan_of(&fixture, anchors);
        assert_eq!(diagnostics, ["affected_scope: inherited coverage is not confirmed: evidence-client verify exited 3: boom"]);
        let windows = row(&plan, "windows-latest");
        assert_eq!(pairs(windows, "reopened_cells"), pairs(windows, "required_cells"));
        let (package, gate) = &pairs(windows, "reopened_cells")[0];
        let reason = cell(&plan, package, "windows-latest", gate).and_then(|cell| cell.str_of("selection_reason")).unwrap_or_default();
        assert!(reason.ends_with("nothing readable: evidence-client could not verify it (evidence-client verify exited 3: boom)"), "{reason}");
    }

    #[test]
    fn a_client_answer_that_is_no_decision_reopens_everything() {
        let table = every_environment_after_merge();
        let anchors = windows_anchored(required(&table));
        let mut fixture = fixture(&table, &[], "[]");
        fixture.runs.clear();
        fixture.runs.push((owned(&[CLIENT, "verify"]), output(0, r#"{"kind": "decision", "accepted": [], "rejections": [1], "blocked": []}"#)));
        let (_, diagnostics) = plan_of(&fixture, anchors);
        assert_eq!(diagnostics, ["affected_scope: inherited coverage is not confirmed: the decision's `rejections` is not a list of strings"]);
    }

    #[test]
    fn no_candidate_asks_nothing() {
        let table = every_environment_after_merge();
        let fixture = Fixture::new(&table, &pair());
        let mut diagnostics = Vec::new();
        let plan = obj! { "cells" => Json::Array(Vec::new()) };
        let blocked = inherited_blockers(&[], HEAD, &fixture, &fixture, &plan, &mut diagnostics).expect("nothing");
        assert!(blocked.is_empty() && diagnostics.is_empty());
        assert!(fixture.calls.borrow().is_empty(), "no authority was read");
    }

    fn cutover(reading: &str) -> String {
        let mut fixture = Fixture::new("[]", &pair()).answer_run(&[CLIENT, "operator", "cutover"], output(0, reading));
        fixture.env.insert("BISCUIT_EVIDENCE_CLIENT".to_owned(), CLIENT.to_owned());
        evidence_authority(&fixture, &fixture).expect("an authority")
    }

    #[test]
    fn the_authority_variable_wins_and_an_unknown_name_falls_back_to_the_client() {
        let fixture = Fixture::new("[]", &pair()).authority("paused");
        assert_eq!(evidence_authority(&fixture, &fixture).expect("an authority"), "paused");
        let mut pinned = Fixture::new("[]", &pair()).authority("bogus").file(".github/ci/evidence-client-pin.json", "{}");
        pinned.env.remove("BISCUIT_EVIDENCE_CLIENT");
        assert_eq!(evidence_authority(&pinned, &pinned).expect("an authority"), "paused", "a pinned client is never run unverified");
        assert!(pinned.calls.borrow().is_empty());
    }

    #[test]
    fn the_cutover_reading_decides_the_authority_only_when_it_is_consistent() {
        let commit = "a".repeat(40);
        let reading = |fields: &str| {
            format!(r#"{{"kind": "cutover_reading", "schema_version": 1, "repository_id": 1131837348, "reason": "set", {fields}}}"#)
        };
        assert_eq!(cutover(&reading(&format!(r#""authority": "r2", "source": "canonical_main", "commit": "{commit}""#))), "r2");
        assert_eq!(cutover(&reading(&format!(r#""authority": "notes", "source": "local_cache", "commit": "{commit}""#))), "notes");
        assert_eq!(cutover(&reading(r#""authority": "r2", "source": "canonical_main", "commit": "abc""#)), "paused");
        assert_eq!(cutover(&reading(r#""authority": "r2", "source": "unavailable""#)), "paused");
        assert_eq!(cutover(&reading(r#""authority": "s3", "source": "unavailable""#)), "paused");
        let other = format!(
            r#"{{"kind": "cutover_reading", "schema_version": 1, "repository_id": 7, "reason": "set", "authority": "r2",
                "source": "canonical_main", "commit": "{commit}"}}"#
        );
        assert_eq!(cutover(&other), "paused");
        assert_eq!(cutover("not json"), "paused");
    }

    #[test]
    fn full_recovery_names_one_full_anchor_per_scheduled_environment() {
        let table = every_environment_after_merge();
        let environments = ci_planner::policy::load_environments(&Fixture::new(&table, &pair()), ".github/ci/environments.json", super::scope::today())
            .expect("a table");
        let input = full_recovery_anchor_input(&environments, Some("pull_request"), None, "bootstrap-no-run").expect("an input");
        let anchors = input.as_object().and_then(|input| input.array_of("anchors")).expect("anchors");
        let named: Vec<&str> = anchors.iter().filter_map(|entry| entry.as_object()?.str_of("environment")).collect();
        assert_eq!(named, ["ubuntu-latest", "macos-latest"]);
        assert!(evidence_client::plan_contract::validate_anchor_input(&input).is_empty());
        let error = full_recovery_anchor_input(&environments, None, None, "because").expect_err("refused").to_string();
        assert!(error.starts_with("--full-recovery-anchors reason 'because' is not a full-scope fallback reason"), "{error}");
    }

    #[test]
    fn a_full_recovery_request_equals_its_explicit_full_anchors() {
        let table = every_environment_after_merge();
        let fixture = fixture(&table, &[], "[]");
        let recovery = SelectRequest {
            full_recovery_anchors: Some("bootstrap-no-run".to_owned()),
            resolved_plan: true,
            ..request(&[], Some("push"))
        };
        let recovered = fixture.select(&recovery).expect("a plan");
        let (explicit, _) = plan_of(&fixture, document(ENVIRONMENTS.iter().map(|name| full(name)).collect()));
        assert_eq!(recovered.plan, Json::Object(explicit));
    }

    #[test]
    fn a_full_recovery_push_omits_the_environments_its_pull_request_proved() {
        let table = super::scope::read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = fixture(&table, &[], "[]");
        let recovery = |proven: Option<&str>| {
            let request = SelectRequest {
                full_recovery_anchors: Some("policy-uncertified".to_owned()),
                proven_event: proven.map(str::to_owned),
                resolved_plan: true,
                ..request(&[], Some("push"))
            };
            fixture.select(&request).expect("a plan").plan.as_object().cloned().expect("an object")
        };
        let whole = recovery(None);
        let proven = recovery(Some("pull_request"));
        let environments = |plan: &Object| -> BTreeSet<String> {
            list(plan, "cells").iter().filter_map(|cell| cell.str_of("environment").map(str::to_owned)).collect()
        };
        let named = |names: &[&str]| -> BTreeSet<String> { names.iter().map(|name| (*name).to_owned()).collect() };
        assert_eq!(environments(&whole), named(&["ubuntu-latest", "windows-latest", "wsl2-ubuntu"]));
        assert_eq!(environments(&proven), named(&["windows-latest", "wsl2-ubuntu"]));
        let anchored: Vec<&str> = list(&proven, "coverage_anchors").iter().filter_map(|row| row.str_of("environment")).collect();
        assert_eq!(anchored, ["windows-latest", "wsl2-ubuntu"], "no fallback stands for a proven environment");
        let kept = |plan: &Object| -> Vec<(String, String, String)> {
            list(plan, "cells")
                .iter()
                .filter(|cell| cell.str_of("environment") != Some("ubuntu-latest"))
                .map(|cell| {
                    let text = |name: &str| cell.str_of(name).unwrap_or_default().to_owned();
                    (text("package"), text("environment"), text("gate"))
                })
                .collect()
        };
        assert_eq!(kept(&whole), kept(&proven), "the other environments' work is unchanged");
    }

    #[test]
    fn a_package_the_anchor_selects_is_compiled_by_its_own_lint_cell_not_as_a_dependent() {
        let table = every_environment_after_merge();
        let fixture = fixture(&table, &[LIBRARY], "[]");
        let ubuntu_required = {
            let anchors = document(ENVIRONMENTS.iter().map(|name| if *name == "ubuntu-latest" { certified(name, Vec::new()) } else { full(name) }).collect());
            let (plan, _) = plan_of(&fixture, anchors);
            row(&plan, "ubuntu-latest").array_of("required_cells").expect("required").to_vec()
        };
        let anchors = document(
            ENVIRONMENTS
                .iter()
                .map(|name| match *name {
                    "windows-latest" => certified(name, Vec::new()),
                    "ubuntu-latest" => certified(name, ubuntu_required.clone()),
                    _ => full(name),
                })
                .collect(),
        );
        let (plan, _) = plan_of(&fixture, anchors);
        assert!(record(&plan, "beta-app").is_some(), "windows' policy delta selects beta-app");
        assert!(!texts(&plan, "reverse_dependencies").contains(&"beta-app".to_owned()));
        assert!(list(&plan, "packages").iter().all(|entry| !entry.contains("dependent_seam")));
        assert!(list(&plan, "cells").iter().all(|cell| !cell.strings_of("dependents").unwrap_or_default().contains(&"beta-app".to_owned())));
        assert!(cell(&plan, "beta-app", "ubuntu-latest", "lint").is_some(), "the consumer compile moved to beta-app's lint");
        let inherited = pairs(row(&plan, "ubuntu-latest"), "inherited_cells");
        assert!(!inherited.contains(&("beta-app".to_owned(), "lint".to_owned())), "selected, never also inherited");
    }

    #[test]
    fn a_reporting_plan_lists_a_reopened_cell_among_its_requirements() {
        let table = every_environment_after_merge();
        let anchors = windows_anchored(required(&table));
        let reporting = SelectRequest { plan_generation: Some(REPORTING_PLAN_SCHEMA_VERSION), ..anchored(anchors) };
        let outcome = fixture(&table, &[], "[]").authority("paused").select(&reporting).expect("a plan");
        let plan = outcome.plan.as_object().expect("an object");
        let reopened = pairs(row(plan, "windows-latest"), "reopened_cells");
        assert!(!reopened.is_empty());
        let rows: BTreeSet<(String, String)> = list(plan, "reporting_requirements")
            .iter()
            .filter(|row| row.str_of("environment") == Some("windows-latest"))
            .map(|row| (row.str_of("package").unwrap_or_default().to_owned(), row.str_of("gate").unwrap_or_default().to_owned()))
            .collect();
        assert!(reopened.iter().all(|key| rows.contains(key)), "{rows:?}");
    }

    #[test]
    fn an_anchored_request_reads_no_direct_range() {
        let table = every_environment_after_merge();
        let fixture = fixture(&table, &[], "[]");
        plan_of(&fixture, windows_anchored(Vec::new()));
        assert!(!fixture.calls_of("git").iter().any(|call| call.contains(&BASE.to_owned())));
    }
}

mod release {
    //! Release readiness and release comparisons: ports of `ReleasePlanTests`
    //! (scope level), `ReleaseComparisonTests` and `ReleaseDiffTests`, and
    //! the robustness cases for malformed release inputs.

    use ci_planner::PlanError;
    use ci_planner::diff::ChangedPaths;
    use ci_planner::doc::{Json, Object, ObjectExt};
    use ci_planner::obj;
    use ci_planner::request::SelectRequest;
    use ci_planner::selection::anchors::Group;
    use ci_planner::selection::release::{ComparisonRequest, Narrowed, release_comparison, release_diff};
    use ci_planner::selection::scope::ScopeInputs;

    use super::scope::{BASE, Fixture, HEAD, Member, list, member, name_status, output, owned, pair, read, record, request, texts};

    const GUARD: &str = "/opt/release-guard";
    const BASE_TREE: &str = "1111111111111111111111111111111111111111";
    const HEAD_TREE: &str = "2222222222222222222222222222222222222222";
    const TESTED: &str = "3333333333333333333333333333333333333333";

    fn release_inputs(packages: &[&str], eligible: &[&str]) -> ScopeInputs {
        ScopeInputs {
            release_packages: Some(owned(packages)),
            release_eligible: eligible.iter().map(|name| (*name).to_owned()).collect(),
            ..ScopeInputs::default()
        }
    }

    #[test]
    fn a_release_plan_selects_its_eligible_candidates_by_name() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let plan = Fixture::new(&table, &pair()).plan(&release_inputs(&["beta-app", "alpha-core"], &["alpha-core"]));
        let scope = plan.object_of("release_scope").expect("a release scope");
        assert_eq!(scope.strings_of("packages"), Some(owned(&["alpha-core"])));
        let ineligible = list(scope, "ineligible_packages");
        assert_eq!(ineligible.len(), 1);
        assert_eq!(ineligible[0].str_of("package"), Some("beta-app"));
        assert_eq!(ineligible[0].str_of("reason"), Some("not enabled for release in release-plz.toml"));
        assert_eq!(scope.strings_of("environments_without_cells"), Some(Vec::new()));
        let alpha = record(&plan, "alpha-core").expect("a record");
        assert_eq!(alpha.str_of("selection_reason"), Some("release candidate named by the release package list"));
        let inventory = plan.object_of("change_inventory").expect("an inventory");
        assert_eq!(inventory.bool_of("diff_available"), Some(false));
        assert!(record(&plan, "beta-app").is_none());
    }

    #[test]
    fn a_release_plan_refuses_unknown_packages_and_any_other_input() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let error = fixture.scope(&release_inputs(&["gamma"], &[])).expect_err("refused").to_string();
        assert_eq!(error, "release packages name ['gamma'], which are not workspace members");
        let refusal = "a release-readiness plan selects its packages by name: it takes no diff, event, evidence, \
                       constraint, or anchor input";
        let mut with_files = release_inputs(&["alpha-core"], &["alpha-core"]);
        with_files.files = owned(&["alpha/lib/src/lib.rs"]);
        let mut with_event = release_inputs(&["alpha-core"], &["alpha-core"]);
        with_event.event = Some("push".to_owned());
        let mut with_evidence = release_inputs(&["alpha-core"], &["alpha-core"]);
        with_evidence.accepted_environments = owned(&["macos-latest"]);
        for inputs in [with_files, with_event, with_evidence] {
            assert_eq!(fixture.scope(&inputs).expect_err("refused").to_string(), refusal);
        }
    }

    #[test]
    fn a_malformed_release_packages_file_stops_the_request_with_its_location() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        for (bytes, expected) in [
            (r#"{"kind": "release_packages", "schema_version": 1}"#, "missing fields ['packages'], unknown fields []"),
            (r#"{"kind": "release_packages", "schema_version": 1, "packages": ["a", "a"]}"#, "packages[1] repeats 'a'"),
            ("[]", "must be an object, found list"),
        ] {
            let releasing = SelectRequest {
                release_packages: Some(bytes.as_bytes().to_vec()),
                release_packages_source: Some("release.json".to_owned()),
                ..request(&[], None)
            };
            let error = fixture.select(&releasing).expect_err("refused");
            assert_eq!(error.to_string(), format!("release packages file release.json: {expected}"));
        }
    }

    #[test]
    fn a_malformed_request_emits_nothing() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let mut both = request(&[], Some("push"));
        both.all = true;
        both.environments = owned(&["solaris"]);
        both.files = owned(&["alpha/lib/src/lib.rs"]);
        let error = fixture.select(&both).expect_err("refused");
        assert!(matches!(error, PlanError::Usage(_)), "{error:?}");
        assert!(fixture.calls.borrow().is_empty(), "nothing ran before the request was refused");
    }

    fn comparison(outcome: &str, extra: &str) -> Vec<u8> {
        let reason = if outcome == "unavailable" { "stale-base" } else if outcome == "ordinary" { "ordinary-change" } else { "verified" };
        format!(r#"{{"schema_version": 1, "head": "{HEAD}", "outcome": "{outcome}", "reason": "{reason}"{extra}}}"#).into_bytes()
    }

    fn verified(packages: &str) -> Vec<u8> {
        comparison(
            "verified",
            &format!(r#", "pr": 12, "base": "{BASE}", "base_tree": "{BASE_TREE}", "head_tree": "{HEAD_TREE}", "packages": {packages}"#),
        )
    }

    fn verdict(outcome: &str) -> String {
        let packages = if outcome == "conforming" {
            r#"[{"name": "alpha-core", "manifest": "alpha/lib/Cargo.toml", "changelog": "alpha/lib/CHANGELOG.md", "from": "0.1.0", "to": "0.2.0"}]"#
        } else {
            "[]"
        };
        let violations = if outcome == "conforming" { "[]" } else { r#"[{"path": "x.rs", "code": "unreleased", "detail": "changed"}]"# };
        format!(
            r#"{{"schema_version": 1, "base": "{BASE}", "base_tree": "{BASE_TREE}", "head": "{HEAD}", "head_tree": "{HEAD_TREE}",
                "outcome": "{outcome}", "packages": {packages}, "paths": ["alpha/lib/Cargo.toml"], "violations": {violations}}}"#
        )
    }

    /// The checkout whose guard answers `verdict` with `status`, and whose
    /// committed tree holds `committed`.
    fn guarded(members: &[Member], verdict: &str, status: i32, committed: &[(&str, &str)]) -> Fixture {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut fixture = Fixture::new(&table, members).answer_run(&[GUARD, "check"], output(status, verdict));
        fixture.git.push((
            owned(&["rev-parse", &format!("{BASE}^{{tree}}"), &format!("{HEAD}^{{tree}}")]),
            output(0, &format!("{BASE_TREE}\n{HEAD_TREE}\n")),
        ));
        for (path, text) in committed {
            fixture.committed.insert((*path).to_owned(), (*text).to_owned());
        }
        fixture
    }

    fn compare(fixture: &Fixture, document: &[u8], event: Option<&str>, base: &str) -> (Option<Object>, Vec<String>) {
        let (metadata, _, policy) = fixture.facts();
        let packages = ci_planner::discovery::workspace_packages(&metadata).expect("packages");
        let request = ComparisonRequest { comparison: document, guard: GUARD, base, head: HEAD, event };
        let mut diagnostics = Vec::new();
        let result = release_comparison(&request, fixture, fixture, &packages, &policy, &mut diagnostics).expect("a result");
        (result, diagnostics)
    }

    fn settled(fixture: &Fixture, document: &[u8]) -> Object {
        compare(fixture, document, Some("pull_request"), BASE).0.expect("a comparison")
    }

    #[test]
    fn an_ordinary_comparison_records_nothing() {
        let fixture = guarded(&pair(), "", 0, &[]);
        assert_eq!(compare(&fixture, &comparison("ordinary", ""), Some("push"), BASE), (None, Vec::new()));
        assert!(fixture.calls_of(GUARD).is_empty());
    }

    #[test]
    fn a_forge_unavailable_comparison_keeps_its_reason_and_pull_request() {
        let fixture = guarded(&pair(), "", 0, &[]);
        let result = settled(&fixture, &comparison("unavailable", r#", "pr": 4"#));
        assert_eq!(result.str_of("outcome"), Some("unavailable"));
        assert_eq!(result.str_of("reason"), Some("stale-base"));
        assert_eq!(result.get("pr"), Some(&Json::from(4u64)));
        assert!(fixture.calls_of(GUARD).is_empty());
    }

    #[test]
    fn a_malformed_comparison_is_unavailable_with_its_located_reason() {
        let fixture = guarded(&pair(), "", 0, &[]);
        for (document, why) in [
            (comparison("verified", ""), "release comparison is verified and lacks base, base_tree, head_tree, packages, pr"),
            (br#"{"schema_version": 1}"#.to_vec(), "release comparison.head: is absent"),
            (comparison("ordinary", r#", "pr": 1"#), "release comparison is ordinary and carries pr"),
        ] {
            let (result, diagnostics) = compare(&fixture, &document, Some("pull_request"), BASE);
            let result = result.expect("a comparison");
            assert_eq!(result.str_of("outcome"), Some("unavailable"));
            assert_eq!(result.str_of("reason"), Some("comparison-unavailable"));
            assert!(!result.contains("verdict"));
            assert_eq!(diagnostics, [format!("release comparison: {why}")]);
        }
    }

    #[test]
    fn a_conforming_verdict_whose_changelog_no_code_reads_is_conforming() {
        let fixture = guarded(&pair(), &verdict("conforming"), 0, &[("alpha/lib/CHANGELOG.md", "# Changes\n"), ("alpha/lib/src/lib.rs", "")]);
        let result = settled(&fixture, &verified(r#"["alpha-core"]"#));
        assert_eq!(result.str_of("outcome"), Some("conforming"));
        assert_eq!(result.str_of("reason"), Some("verified"));
        assert_eq!(result.str_of("base"), Some(BASE));
        assert_eq!(result.object_of("verdict").and_then(|verdict| verdict.str_of("outcome")), Some("conforming"));
        assert_eq!(fixture.calls_of(GUARD), [owned(&[GUARD, "check", "--repo", "/ws", "--base", BASE, "--head", HEAD])]);
    }

    #[test]
    fn a_changelog_a_committed_test_reads_rejects_the_release() {
        let members = vec![member("alpha-core", "alpha/lib", &["lib", "test"])];
        let test = "#[test]\nfn changelog_lists_the_release() {\n    let _ = include_str!(\"../CHANGELOG.md\");\n}\n";
        let fixture = guarded(&members, &verdict("conforming"), 0, &[("alpha/lib/CHANGELOG.md", "# Changes\n"), ("alpha/lib/tests/alpha_core.rs", test)]);
        let result = settled(&fixture, &verified(r#"["alpha-core"]"#));
        assert_eq!(result.str_of("outcome"), Some("rejected"));
        assert_eq!(result.str_of("reason"), Some("changelog-input"));
        assert_eq!(result.str_of("path"), Some("alpha/lib/CHANGELOG.md"));
    }

    /// The compiler follows more spellings than the search for test inputs.
    #[test]
    fn a_changelog_only_the_compiled_routes_show_rejects_the_release() {
        const CHANGELOG: &str = "alpha/lib/CHANGELOG.md";
        const MANIFEST: &str = "[package]\nname = \"alpha-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
        for (case, library, notes, read) in [
            ("an included file", "include!(\"notes.in\");\n", "pub const LOG: &str = include_str!(\"../CHANGELOG.md\");\n", true),
            ("the package's directory", "pub const LOG: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/CHANGELOG.md\"));\n", "", true),
            ("nothing", "", "", false),
        ] {
            let committed = [(CHANGELOG, "# Changes\n"), ("alpha/lib/src/lib.rs", library), ("alpha/lib/src/notes.in", notes)];
            let mut fixture = guarded(&pair(), &verdict("conforming"), 0, &committed);
            fixture.files.extend(committed.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec())));
            fixture.files.insert("Cargo.toml".to_owned(), b"[workspace]\nmembers = [\"alpha/lib\"]\n".to_vec());
            fixture.files.insert("alpha/lib/Cargo.toml".to_owned(), MANIFEST.as_bytes().to_vec());
            let result = settled(&fixture, &verified(r#"["alpha-core"]"#));
            assert_eq!(result.str_of("reason"), Some(if read { "changelog-input" } else { "verified" }), "{case}");
            assert_eq!(result.str_of("path"), read.then_some(CHANGELOG), "{case}");
        }
    }

    #[test]
    fn a_rejecting_guard_or_a_different_package_set_rejects_the_release() {
        let rejected = settled(&guarded(&pair(), &verdict("rejected"), 1, &[]), &verified(r#"["alpha-core"]"#));
        assert_eq!((rejected.str_of("outcome"), rejected.str_of("reason")), (Some("rejected"), Some("guard-rejected")));
        assert!(rejected.contains("verdict"));
        let selection = settled(&guarded(&pair(), &verdict("conforming"), 0, &[]), &verified(r#"["beta-app"]"#));
        assert_eq!((selection.str_of("outcome"), selection.str_of("reason")), (Some("rejected"), Some("package-selection")));
    }

    #[test]
    fn a_comparison_that_cannot_be_verified_is_unavailable_without_its_verdict() {
        let diagnosed = |fixture: &Fixture, document: &[u8], event: Option<&str>, base: &str| {
            let (result, diagnostics) = compare(fixture, document, event, base);
            let result = result.expect("a comparison");
            assert_eq!(result.str_of("outcome"), Some("unavailable"));
            assert!(!result.contains("verdict"));
            diagnostics
        };
        let conforming = guarded(&pair(), &verdict("conforming"), 0, &[]);
        let document = verified(r#"["alpha-core"]"#);
        assert_eq!(
            diagnosed(&conforming, &document, Some("schedule"), BASE),
            ["release comparison: a release comparison does not apply to event 'schedule'"]
        );
        assert_eq!(
            diagnosed(&conforming, &document, None, BASE),
            ["release comparison: a release comparison does not apply to event None"]
        );
        assert_eq!(
            diagnosed(&conforming, &document, Some("pull_request"), TESTED),
            ["release comparison: the comparison's base is not the pull request's base"]
        );
        let wrong_status = guarded(&pair(), &verdict("conforming"), 1, &[]);
        assert_eq!(diagnosed(&wrong_status, &document, Some("push"), BASE), ["release comparison: release-guard: exit 1 disagrees with conforming"]);
        let silent = guarded(&pair(), "", 0, &[]);
        assert_eq!(
            diagnosed(&silent, &document, Some("push"), BASE),
            ["release comparison: release-guard: invalid JSON: Expecting value: line 1 column 1 (char 0)"]
        );
        let other_trees = verified(r#"["alpha-core"]"#);
        let other_trees = String::from_utf8(other_trees).expect("text").replace(HEAD_TREE, &"4".repeat(40));
        assert_eq!(
            diagnosed(&conforming, other_trees.as_bytes(), Some("push"), BASE),
            ["release comparison: the guard and the forge comparison cite different trees"]
        );
    }

    fn narrowed_by(event: Option<&str>, base: &str, force_all: bool) -> (Narrowed, ChangedPaths, Fixture) {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let mut fixture = Fixture::new(&table, &pair()).diff(BASE, TESTED, name_status(&[("M", "alpha/lib/src/lib.rs")]));
        fixture.ancestors.insert((BASE.to_owned(), TESTED.to_owned()));
        let comparison = obj! { "outcome" => "conforming", "base" => TESTED };
        let mut changes = ChangedPaths { changed: owned(&["beta/app/src/main.rs"]), ..ChangedPaths::default() };
        let narrowed =
            release_diff(Some(&comparison), force_all, event, base, &mut changes, None, std::path::Path::new("/ws"), &fixture)
                .expect("narrowed");
        (narrowed, changes, fixture)
    }

    #[test]
    fn a_conforming_pull_request_owes_nothing_before_its_base() {
        let (narrowed, changes, _) = narrowed_by(Some("pull_request"), BASE, false);
        assert_eq!(narrowed, Narrowed::All);
        assert!(changes.changed.is_empty());
    }

    #[test]
    fn a_conforming_push_owes_the_diff_up_to_the_tested_base() {
        let (narrowed, changes, _) = narrowed_by(Some("push"), BASE, false);
        assert_eq!(narrowed, Narrowed::All);
        assert_eq!(changes.changed, owned(&["alpha/lib/src/lib.rs"]));
    }

    #[test]
    fn a_push_from_an_unrelated_base_a_full_run_or_another_event_keeps_its_selection() {
        for (event, base, force_all) in
            [(Some("push"), TESTED, false), (Some("push"), ci_planner::NULL_OID, false), (Some("push"), BASE, true), (Some("schedule"), BASE, false)]
        {
            let (narrowed, changes, _) = narrowed_by(event, base, force_all);
            assert_eq!(narrowed, Narrowed::Environments(Vec::new()), "{event:?} {base}");
            assert_eq!(changes.changed, owned(&["beta/app/src/main.rs"]));
        }
    }

    #[test]
    fn a_non_conforming_comparison_narrows_nothing() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let fixture = Fixture::new(&table, &pair());
        let rejected = obj! { "outcome" => "rejected", "base" => TESTED };
        let mut changes = ChangedPaths::default();
        for comparison in [None, Some(&rejected)] {
            let narrowed = release_diff(comparison, false, Some("push"), BASE, &mut changes, None, std::path::Path::new("/ws"), &fixture)
                .expect("nothing");
            assert_eq!(narrowed, Narrowed::Environments(Vec::new()));
        }
        assert!(fixture.calls.borrow().is_empty());
    }

    #[test]
    fn only_incremental_groups_anchored_before_the_tested_base_are_narrowed() {
        let table = read(biscuit_test_harness::manifest_dir!().join("../../.github/ci/environments.json"));
        let early = "5555555555555555555555555555555555555555";
        let unrelated = "6666666666666666666666666666666666666666";
        let mut fixture = Fixture::new(&table, &pair()).diff(early, TESTED, name_status(&[("D", "old.rs")]));
        fixture.ancestors.insert((early.to_owned(), TESTED.to_owned()));
        let group = |environment: &str, anchor: Option<&str>| Group {
            environments: owned(&[environment]),
            anchors: obj! { environment => obj! { "anchor" => anchor.map_or(Json::Null, Json::string) } },
            full: anchor.is_none(),
            files: owned(&["alpha/lib/src/lib.rs"]),
            ..Group::default()
        };
        let mut groups = vec![group("macos-latest", None), group("ubuntu-latest", Some(early)), group("windows-latest", Some(unrelated))];
        let comparison = obj! { "outcome" => "conforming", "base" => TESTED };
        let narrowed = release_diff(
            Some(&comparison),
            false,
            Some("workflow_dispatch"),
            BASE,
            &mut ChangedPaths::default(),
            Some(&mut groups),
            std::path::Path::new("/ws"),
            &fixture,
        )
        .expect("narrowed");
        assert_eq!(narrowed, Narrowed::Environments(owned(&["ubuntu-latest"])));
        assert_eq!((groups[1].files.clone(), groups[1].deleted.clone()), (owned(&["old.rs"]), owned(&["old.rs"])));
        assert_eq!(groups[1].inventory, Some((owned(&["alpha/lib/src/lib.rs"]), Vec::new())), "the inventory stays untrimmed");
        assert_eq!(groups[2].files, owned(&["alpha/lib/src/lib.rs"]));
        assert!(groups[2].inventory.is_none());
        let mut pull = groups.clone();
        let untouched = release_diff(
            Some(&comparison),
            false,
            Some("pull_request"),
            BASE,
            &mut ChangedPaths::default(),
            Some(&mut pull),
            std::path::Path::new("/ws"),
            &fixture,
        )
        .expect("nothing");
        assert_eq!(untouched, Narrowed::Environments(Vec::new()));
    }

    #[test]
    fn a_conforming_pull_request_plans_nothing_and_records_where_it_applied() {
        let mut fixture = guarded(&pair(), &verdict("conforming"), 0, &[("alpha/lib/CHANGELOG.md", "# Changes\n")]);
        fixture = fixture.diff(BASE, HEAD, name_status(&[("M", "alpha/lib/Cargo.toml"), ("M", "alpha/lib/CHANGELOG.md")]));
        let releasing = SelectRequest {
            release_comparison: Some(verified(r#"["alpha-core"]"#)),
            release_guard: Some(GUARD.to_owned()),
            resolved_plan: true,
            ..request(&["alpha/lib/src/lib.rs"], Some("pull_request"))
        };
        let outcome = fixture.select(&releasing).expect("a plan");
        let plan = outcome.plan.as_object().expect("an object");
        assert!(list(plan, "cells").is_empty(), "the release owes nothing before its base");
        let recorded = plan.object_of("release_comparison").expect("a comparison");
        assert_eq!(recorded.str_of("outcome"), Some("conforming"));
        assert_eq!(recorded.strings_of("applied_environments"), Some(owned(&["macos-latest", "ubuntu-latest"])));
        let inventory = plan.object_of("change_inventory").expect("an inventory");
        let total = inventory.object_of("counts").and_then(|counts| counts.get("total").cloned());
        assert_eq!(total, Some(Json::from(2u64)), "the inventory keeps the base..head diff, untrimmed");
        assert!(fixture.calls_of("git").iter().any(|call| call[1..] == owned(&["diff", BASE, HEAD])));
        assert!(texts(plan, "source_packages").is_empty());
    }
}
