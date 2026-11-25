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
             --all-environments, --proven-event, --deleted, --renamed-from, or a file list"
        );
        assert_eq!(recovery("api-failure").validate(), Ok(()));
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
            usage(parse(&["--plan-generation", "12"], &inputs)),
            "argument --plan-generation: invalid choice: 12 (choose from 10, 11)"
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
