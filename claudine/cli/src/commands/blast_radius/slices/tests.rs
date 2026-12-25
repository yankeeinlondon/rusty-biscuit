use std::collections::VecDeque;
use std::ffi::OsString;

use darkmatter::blast_radius::{
    PackageRef, Proof, RunKind, SourceLocation, UnplacedReason, Witness,
};
use serde_json::{Value, json};

use super::listing::Case;
use super::*;

/// The checkout root the frozen listing's `@WORKSPACE@` stands for.
fn root() -> PathBuf {
    PathBuf::from(if cfg!(windows) { r"C:\ws" } else { "/ws" })
}

/// A real `cargo nextest list --message-format json` (nextest 0.9.140) of a
/// two-package workspace: `alpha` and `beta` both have a `tests/integration.rs`
/// (binary `integration`), `alpha`'s lib has the family `tests::family::case_N`
/// beside `tests::family_sibling` and an ignored test, `alpha_only` is outside
/// the filter, and `beta`'s lib and `unbuilt` test binary are skipped.
fn fixture() -> String {
    let text = include_str!("../../../../tests/fixtures/blast_radius/nextest-list.json");
    let root = root().to_str().expect("UTF-8 root").replace('\\', "\\\\");
    text.replace("@WORKSPACE@", &root)
}

/// The fixture with exactly one occurrence of `from` replaced.
fn edited(from: &str, to: &str) -> String {
    let text = fixture();
    assert_eq!(
        text.matches(from).count(),
        1,
        "`{from}` must occur once in the fixture"
    );
    text.replacen(from, to, 1)
}

/// The fixture with one structural edit. Keys stay unique, so duplicate-key
/// cells use [`edited`] instead.
fn mutated(edit: impl FnOnce(&mut Value)) -> String {
    let mut document: Value = serde_json::from_str(&fixture()).expect("fixture is JSON");
    edit(&mut document);
    document.to_string()
}

/// The fixture with the value of `alpha`'s case `name` replaced by raw JSON.
fn with_case_value(name: &str, value: &str) -> String {
    let text = fixture();
    let key = format!("\"{name}\": ");
    let start = text.find(&key).expect("case") + key.len();
    let close = "\n        }";
    let end = start + text[start..].find(close).expect("case end") + close.len();
    format!("{}{value}{}", &text[..start], &text[end..])
}

fn rejected(text: &str) -> ListingError {
    decode_listing(text).expect_err("listing must be rejected")
}

fn selector(
    package: &str,
    kind: &str,
    binary: &str,
    test: Option<&str>,
    name_match: NameMatch,
) -> Selector {
    Selector::Nextest(NextestSelector {
        package: Some(package.to_owned()),
        target_kind: Some(kind.to_owned()),
        target_name: Some(binary.to_owned()),
        test_name: test.map(str::to_owned),
        name_match: Some(name_match),
        filter: None,
    })
}

fn candidate(
    selector: Selector,
    distance: Option<usize>,
    proof: Proof,
    witness: WitnessKind,
) -> TestCandidate {
    TestCandidate {
        distance,
        proof,
        selector,
        source: SourceLocation {
            path: "src/lib.rs".to_owned(),
            range: None,
        },
        evidence: vec![Witness {
            kind: witness,
            steps: Vec::new(),
        }],
    }
}

fn exact(package: &str, kind: &str, binary: &str, test: &str) -> TestCandidate {
    candidate(
        selector(package, kind, binary, Some(test), NameMatch::Exact),
        Some(1),
        Proof::Established,
        WitnessKind::Reference,
    )
}

fn family(package: &str, kind: &str, binary: &str, test: &str, distance: usize) -> TestCandidate {
    candidate(
        selector(package, kind, binary, Some(test), NameMatch::Family),
        Some(distance),
        Proof::Established,
        WitnessKind::Reference,
    )
}

fn entry(
    package: &str,
    launch_directory: Option<&str>,
    candidates: Vec<TestCandidate>,
) -> BracketEntry {
    BracketEntry {
        bracket: Bracket::ChangedSymbols,
        run: RunKind::Narrowed,
        status: RunStatus::Proposed,
        package: PackageRef {
            manifest: format!("{package}/Cargo.toml"),
            name: package.to_owned(),
            area: None,
        },
        launch_directory: launch_directory.map(str::to_owned),
        seam: None,
        candidates,
        uses: Vec::new(),
        reason: None,
    }
}

fn request<'a>(entries: &'a [BracketEntry], root: &'a Path, limit: u32) -> SliceRequest<'a> {
    SliceRequest {
        repo_root: root,
        entries,
        limit: NonZeroU32::new(limit).expect("positive limit"),
    }
}

fn fixture_listings() -> BTreeMap<String, AreaListing> {
    BTreeMap::from([(
        "ws".to_owned(),
        AreaListing::Listed(decode_listing(&fixture()).expect("fixture decodes")),
    )])
}

/// A listed suite with `count` matching cases `prefix::case_N` in package
/// `package`'s lib.
fn generated_suite(package: &str, prefix: &str, count: usize) -> Suite {
    Suite {
        binary_id: package.to_owned(),
        binary_name: package.to_owned(),
        kind: "lib".to_owned(),
        package_name: package.to_owned(),
        cwd: root().join(package).to_str().expect("UTF-8").to_owned(),
        status: SuiteStatus::Listed,
        cases: (1..=count)
            .map(|n| Case {
                name: format!("{prefix}::case_{n}"),
                ignored: false,
                filter_match: FilterMatch::Matches,
            })
            .collect(),
    }
}

fn selected_tests(plan: &SlicePlan) -> Vec<(String, String)> {
    plan.areas
        .iter()
        .flat_map(|area| area.filters.iter())
        .flat_map(|filter| filter.cases.iter())
        .map(|case| (case.binary_id.clone(), case.test.clone()))
        .collect()
}

/// `total_reached`, `selected`, `overflow`, and `cutoff_rank`.
fn budget_counts(plan: &SlicePlan) -> (usize, usize, usize, Option<usize>) {
    (
        plan.total_reached,
        plan.selected,
        plan.overflow,
        plan.cutoff_rank,
    )
}

/// Each launch directory with the sum of its filters' expected counts.
fn area_counts(plan: &SlicePlan) -> Vec<(&str, usize)> {
    plan.areas
        .iter()
        .map(|area| {
            let count = area.filters.iter().map(|filter| filter.expect_count).sum();
            (area.launch_directory.as_str(), count)
        })
        .collect()
}

// Decoder

#[test]
fn captured_listing_decodes() {
    let listing = decode_listing(&fixture()).expect("fixture decodes");

    let ids: Vec<_> = listing
        .suites
        .iter()
        .map(|suite| (suite.binary_id.as_str(), suite.status))
        .collect();
    assert_eq!(
        ids,
        [
            ("alpha", SuiteStatus::Listed),
            ("alpha::integration", SuiteStatus::Listed),
            ("beta", SuiteStatus::Skipped),
            ("beta::integration", SuiteStatus::Listed),
            ("beta::unbuilt", SuiteStatus::Skipped),
        ]
    );
    let alpha = &listing.suites[0];
    assert_eq!(Path::new(&alpha.cwd), root().join("alpha"));
    assert_eq!(
        (
            alpha.kind.as_str(),
            alpha.binary_name.as_str(),
            alpha.package_name.as_str()
        ),
        ("lib", "alpha", "alpha")
    );
    assert_eq!(alpha.cases.len(), 6);
    let ignored = alpha
        .cases
        .iter()
        .find(|case| case.name == "tests::unit_ignored")
        .expect("ignored case");
    assert!(ignored.ignored);
    assert_eq!(ignored.filter_match, FilterMatch::Mismatch);
    let outside = &listing.suites[1]
        .cases
        .iter()
        .find(|case| case.name == "alpha_only")
        .expect("alpha_only");
    assert_eq!(
        (outside.ignored, outside.filter_match),
        (false, FilterMatch::Mismatch)
    );
    assert_eq!(
        listing.suites[1].binary_name, listing.suites[3].binary_name,
        "the fixture has a binary-name collision"
    );
}

#[test]
fn unicode_escapes_are_decoded() {
    let listing = decode_listing(&edited(
        r#""tests::unit_one": {"#,
        r#""tests::unit_\u006fne": {"#,
    ))
    .expect("decodes");

    assert!(
        listing.suites[0]
            .cases
            .iter()
            .any(|case| case.name == "tests::unit_one")
    );
}

#[test]
fn unknown_metadata_is_accepted() {
    let text = edited(
        r#""test-count": 9,"#,
        r#""test-count": 9, "future": [1, {"a": null}, "b"],"#,
    )
    .replacen(
        r#""kind": "lib","#,
        r#""kind": "lib", "notes": {"x": [true, 1.5]},"#,
        1,
    )
    .replacen(
        r#""ignored": false,"#,
        r#""ignored": false, "future-case": null,"#,
        1,
    );

    let listing = decode_listing(&text).expect("decodes");

    assert_eq!(listing.suites.len(), 5);
}

#[test]
fn listed_suite_with_no_cases_is_valid() {
    let text = mutated(|doc| doc["rust-suites"]["alpha::integration"]["testcases"] = json!({}));

    let listing = decode_listing(&text).expect("decodes");

    let suite = listing
        .suites
        .iter()
        .find(|suite| suite.binary_id == "alpha::integration")
        .expect("suite");
    assert_eq!(suite.status, SuiteStatus::Listed);
    assert!(suite.cases.is_empty());
}

#[test]
fn skipped_suite_may_omit_testcases() {
    let text = mutated(|doc| {
        doc["rust-suites"]["beta"]
            .as_object_mut()
            .expect("suite")
            .remove("testcases");
    });

    let listing = decode_listing(&text).expect("decodes");

    assert_eq!(listing.suites[2].status, SuiteStatus::Skipped);
    assert!(listing.suites[2].cases.is_empty());
}

#[test]
fn malformed_and_trailing_documents_are_rejected() {
    let text = fixture();

    assert_eq!(rejected(&text[..text.len() / 2]).reason(), "malformed_json");
    assert_eq!(
        rejected(&format!("{text}{{}}")).reason(),
        "trailing_content"
    );
    assert_eq!(
        rejected(&format!("{text} garbage")).reason(),
        "trailing_content"
    );
    assert!(
        decode_listing(&format!("{text}\n\n")).is_ok(),
        "trailing whitespace is not content"
    );
}

#[test]
fn top_level_must_be_an_object_with_rust_suites() {
    assert_eq!(
        rejected("[]"),
        ListingError::WrongType {
            location: String::new(),
            expected: "an object"
        }
    );
    assert_eq!(
        rejected("{}"),
        ListingError::MissingField {
            location: "/rust-suites".to_owned()
        }
    );
    assert_eq!(
        rejected(r#"{"rust-suites": null}"#),
        ListingError::NullField {
            location: "/rust-suites".to_owned()
        }
    );
    assert_eq!(
        rejected(r#"{"rust-suites": []}"#),
        ListingError::WrongType {
            location: "/rust-suites".to_owned(),
            expected: "an object"
        }
    );
}

#[test]
fn duplicate_keys_are_rejected_in_every_read_map() {
    let duplicate = |location: &str, key: &str| ListingError::DuplicateKey {
        location: location.to_owned(),
        key: key.to_owned(),
    };
    let cells = [
        (
            edited(
                r#""test-count": 9,"#,
                r#""rust-suites": {}, "test-count": 9,"#,
            ),
            duplicate("", "rust-suites"),
        ),
        (
            edited(
                r#""rust-suites": {"#,
                r#""rust-suites": { "beta::unbuilt": {"binary-id": "beta::unbuilt"},"#,
            ),
            duplicate("/rust-suites", "beta::unbuilt"),
        ),
        (
            edited(
                r#""binary-id": "alpha","#,
                r#""binary-id": "alpha", "cwd": "elsewhere","#,
            ),
            duplicate("/rust-suites/alpha", "cwd"),
        ),
        (
            edited(
                r#""tests::unit_one": {"#,
                r#""tests::unit_one": {}, "tests::unit_one": {"#,
            ),
            duplicate("/rust-suites/alpha/testcases", "tests::unit_one"),
        ),
        (
            with_case_value(
                "tests::unit_one",
                r#"{"ignored": true, "ignored": false, "filter-match": {"status": "matches"}}"#,
            ),
            duplicate("/rust-suites/alpha/testcases/tests::unit_one", "ignored"),
        ),
        (
            with_case_value(
                "tests::unit_one",
                r#"{"ignored": false, "filter-match": {"status": "mismatch", "status": "matches"}}"#,
            ),
            duplicate(
                "/rust-suites/alpha/testcases/tests::unit_one/filter-match",
                "status",
            ),
        ),
    ];
    for (text, expected) in cells {
        assert_eq!(rejected(&text), expected);
    }
}

#[test]
fn wrong_types_are_rejected_whole_one_and_every() {
    let wrong = |location: &str, expected: &'static str| ListingError::WrongType {
        location: location.to_owned(),
        expected,
    };

    let whole = mutated(|doc| doc["rust-suites"]["beta"]["testcases"] = json!([]));
    assert_eq!(
        rejected(&whole),
        wrong("/rust-suites/beta/testcases", "an object")
    );

    let case = with_case_value("tests::unit_one", "1");
    assert_eq!(
        rejected(&case),
        wrong("/rust-suites/alpha/testcases/tests::unit_one", "an object")
    );

    let one = mutated(|doc| {
        doc["rust-suites"]["alpha"]["testcases"]["tests::unit_one"]["ignored"] = json!("false")
    });
    assert_eq!(
        rejected(&one),
        wrong(
            "/rust-suites/alpha/testcases/tests::unit_one/ignored",
            "a boolean"
        )
    );

    let kind = mutated(|doc| doc["rust-suites"]["beta::unbuilt"]["kind"] = json!(7));
    assert_eq!(
        rejected(&kind),
        wrong("/rust-suites/beta::unbuilt/kind", "a string")
    );

    let every_case = mutated(|doc| {
        for suite in doc["rust-suites"]
            .as_object_mut()
            .expect("suites")
            .values_mut()
        {
            for case in suite["testcases"]
                .as_object_mut()
                .expect("cases")
                .values_mut()
            {
                case["ignored"] = json!(0);
            }
        }
    });
    assert_eq!(
        rejected(&every_case),
        wrong(
            "/rust-suites/alpha/testcases/tests::family::case_1/ignored",
            "a boolean"
        )
    );

    let every_status = mutated(|doc| {
        for suite in doc["rust-suites"]
            .as_object_mut()
            .expect("suites")
            .values_mut()
        {
            suite["status"] = json!(["listed"]);
        }
    });
    assert_eq!(
        rejected(&every_status),
        wrong("/rust-suites/alpha/status", "a string")
    );
}

#[test]
fn absent_and_null_fields_are_distinguished() {
    let missing = |location: &str| ListingError::MissingField {
        location: location.to_owned(),
    };
    let null = |location: &str| ListingError::NullField {
        location: location.to_owned(),
    };
    let remove = |suite: &'static str, field: &'static str| {
        mutated(move |doc| {
            doc["rust-suites"][suite]
                .as_object_mut()
                .expect("suite")
                .remove(field);
        })
    };

    for field in [
        "binary-id",
        "binary-name",
        "kind",
        "package-name",
        "cwd",
        "status",
    ] {
        assert_eq!(
            rejected(&remove("beta::unbuilt", field)),
            missing(&format!("/rust-suites/beta::unbuilt/{field}"))
        );
        let nulled = mutated(|doc| doc["rust-suites"]["beta::unbuilt"][field] = Value::Null);
        assert_eq!(
            rejected(&nulled),
            null(&format!("/rust-suites/beta::unbuilt/{field}"))
        );
    }
    assert_eq!(
        rejected(&remove("alpha", "testcases")),
        missing("/rust-suites/alpha/testcases")
    );
    let nulled = mutated(|doc| doc["rust-suites"]["beta"]["testcases"] = Value::Null);
    assert_eq!(rejected(&nulled), null("/rust-suites/beta/testcases"));

    let case = "/rust-suites/alpha/testcases/tests::unit_one";
    assert_eq!(
        rejected(&with_case_value("tests::unit_one", r#"{"ignored": false}"#)),
        missing(&format!("{case}/filter-match"))
    );
    assert_eq!(
        rejected(&with_case_value(
            "tests::unit_one",
            r#"{"ignored": null, "filter-match": {"status": "matches"}}"#
        )),
        null(&format!("{case}/ignored"))
    );
    assert_eq!(
        rejected(&with_case_value(
            "tests::unit_one",
            r#"{"ignored": false, "filter-match": null}"#
        )),
        null(&format!("{case}/filter-match"))
    );
    assert_eq!(
        rejected(&with_case_value(
            "tests::unit_one",
            r#"{"ignored": false, "filter-match": {}}"#
        )),
        missing(&format!("{case}/filter-match/status"))
    );
    assert_eq!(
        rejected(&with_case_value("tests::unit_one", "null")),
        null(case)
    );
}

#[test]
fn unknown_status_values_are_rejected() {
    let suite = mutated(|doc| doc["rust-suites"]["beta"]["status"] = json!("pending"));
    assert_eq!(
        rejected(&suite),
        ListingError::UnknownValue {
            location: "/rust-suites/beta/status".to_owned(),
            value: "pending".to_owned()
        }
    );

    let error = rejected(&with_case_value(
        "tests::unit_one",
        r#"{"ignored": false, "filter-match": {"status": "maybe"}}"#,
    ));
    assert_eq!(error.reason(), "unknown_value");
    assert_eq!(
        error.location(),
        Some("/rust-suites/alpha/testcases/tests::unit_one/filter-match/status")
    );
}

#[test]
fn conflicting_binary_identities_are_rejected() {
    let renamed =
        mutated(|doc| doc["rust-suites"]["beta::unbuilt"]["binary-id"] = json!("beta::other"));
    assert_eq!(
        rejected(&renamed),
        ListingError::ConflictingIdentity {
            location: "/rust-suites/beta::unbuilt/binary-id".to_owned()
        }
    );
    let other_package =
        mutated(|doc| doc["rust-suites"]["beta::unbuilt"]["package-name"] = json!("alpha"));
    assert_eq!(
        rejected(&other_package).reason(),
        "conflicting_binary_identity"
    );
    let prefix_only =
        mutated(|doc| doc["rust-suites"]["beta::unbuilt"]["package-name"] = json!("bet"));
    assert_eq!(
        rejected(&prefix_only).reason(),
        "conflicting_binary_identity"
    );

    let listing = decode_listing(&fixture()).expect("fixture");
    let mut moved = listing.clone();
    moved.suites[0].cwd.push_str("-moved");
    assert_eq!(
        merge_listings(vec![listing, moved])
            .expect_err("conflict")
            .reason(),
        "conflicting_binary_identity"
    );
}

#[test]
fn listing_invalid_carries_code_and_detail() {
    let invalid = ListingInvalid {
        launch_directory: "claudine".to_owned(),
        error: rejected("{"),
    };

    let json = serde_json::to_value(&invalid).expect("serializes");

    assert_eq!(invalid.code(), "blast-radius/listing-invalid");
    assert_eq!(json["code"], "blast-radius/listing-invalid");
    assert_eq!(json["launch_directory"], "claudine");
    assert_eq!(json["reason"], "malformed_json");
    assert!(json["location"].is_null());
}

// Allocation

#[test]
fn matches_exact_family_and_whole_binary_by_identity() {
    let entries = [
        entry(
            "alpha",
            Some("ws"),
            vec![family("alpha", "lib", "alpha", "tests::family", 1)],
        ),
        entry(
            "beta",
            Some("ws"),
            vec![exact("beta", "test", "integration", "shared_name")],
        ),
        entry(
            "alpha",
            Some("ws"),
            vec![candidate(
                selector("alpha", "test", "integration", None, NameMatch::WholeBinary),
                Some(2),
                Proof::NameOnly,
                WitnessKind::Reference,
            )],
        ),
    ];

    let plan = allocate(request(&entries, &root(), 200), &fixture_listings());

    assert_eq!(
        selected_tests(&plan),
        [
            ("alpha".to_owned(), "tests::family::case_1".to_owned()),
            ("alpha".to_owned(), "tests::family::case_2".to_owned()),
            ("alpha".to_owned(), "tests::family::case_3".to_owned()),
            ("beta::integration".to_owned(), "shared_name".to_owned()),
            ("alpha::integration".to_owned(), "shared_name".to_owned()),
        ]
    );
    assert_eq!(
        (
            plan.total_reached,
            plan.selected,
            plan.overflow,
            plan.cutoff_rank
        ),
        (5, 5, 0, None)
    );
    assert!(plan.absent_selectors.is_empty() && plan.unavailable.is_empty());
    assert_eq!(
        plan.areas[0].filters[0].filter,
        "(binary_id(=alpha) & (test(=tests::family::case_1) | test(=tests::family::case_2) | test(=tests::family::case_3))) \
         | (binary_id(=beta::integration) & test(=shared_name)) | (binary_id(=alpha::integration) & test(=shared_name))"
    );
    assert_eq!(plan.areas[0].filters[0].expect_count, 5);
}

#[test]
fn ignored_filtered_and_unbuilt_tests_are_absent() {
    let entries = [
        entry(
            "alpha",
            Some("ws"),
            vec![
                exact("alpha", "lib", "alpha", "tests::unit_ignored"),
                exact("alpha", "test", "integration", "alpha_only"),
                exact("alpha", "lib", "alpha", "tests::nonexistent"),
            ],
        ),
        entry(
            "beta",
            Some("ws"),
            vec![
                exact("beta", "test", "unbuilt", "never_listed"),
                exact("beta", "test", "never_compiled", "x"),
            ],
        ),
    ];

    let plan = allocate(request(&entries, &root(), 200), &fixture_listings());

    let reasons: Vec<_> = plan
        .absent_selectors
        .iter()
        .map(|absent| (absent.rank, absent.reason))
        .collect();
    assert_eq!(
        reasons,
        [
            (1, AbsentReason::NoRunnableCase),
            (2, AbsentReason::NoRunnableCase),
            (3, AbsentReason::NoRunnableCase),
            (4, AbsentReason::BinaryNotBuilt),
            (5, AbsentReason::BinaryNotListed),
        ]
    );
    assert_eq!((plan.total_reached, plan.selected), (0, 0));
    assert!(plan.areas.is_empty(), "an empty selection runs nothing");
}

#[test]
fn unlistable_and_unplaced_candidates_are_unavailable() {
    let unplaced = candidate(
        Selector::Unplaced {
            reason: UnplacedReason::CustomHarness,
            nextest: None,
        },
        Some(1),
        Proof::Resolved,
        WitnessKind::Reference,
    );
    let incomplete = candidate(
        selector("alpha", "lib", "alpha", None, NameMatch::Exact),
        Some(1),
        Proof::Resolved,
        WitnessKind::Reference,
    );
    let entries = [
        entry(
            "alpha",
            None,
            vec![exact("alpha", "lib", "alpha", "tests::unit_one")],
        ),
        entry(
            "alpha",
            Some("elsewhere"),
            vec![exact("alpha", "lib", "alpha", "tests::unit_one")],
        ),
        entry("alpha", Some("ws"), vec![unplaced, incomplete]),
    ];

    let plan = allocate(request(&entries, &root(), 200), &fixture_listings());

    let reasons: Vec<_> = plan.unavailable.iter().map(|row| row.reason).collect();
    assert_eq!(
        reasons,
        [
            UnavailableReason::Unlistable,
            UnavailableReason::Unlistable,
            UnavailableReason::Unplaced,
            UnavailableReason::IncompleteSelector,
        ]
    );
    assert!(plan.areas.is_empty());
}

#[test]
fn ambiguous_runner_identity_gets_no_filter() {
    let mut listing = Listing {
        suites: vec![generated_suite("gamma", "t", 2)],
    };
    let mut twin = generated_suite("gamma", "t", 2);
    twin.binary_id = "gamma::twin".to_owned();
    listing.suites.push(twin);
    let entries = [entry(
        "gamma",
        Some("ws"),
        vec![exact("gamma", "lib", "gamma", "t::case_1")],
    )];

    let plan = allocate(
        request(&entries, &root(), 200),
        &BTreeMap::from([("ws".to_owned(), AreaListing::Listed(listing))]),
    );

    assert_eq!(
        plan.unavailable[0].reason,
        UnavailableReason::AmbiguousRunnerIdentity
    );
    assert!(plan.areas.is_empty());
}

#[test]
fn a_family_over_the_cap_is_partly_selected_before_any_farther_test() {
    let listing = Listing {
        suites: vec![
            generated_suite("gamma", "big", 214),
            generated_suite("delta", "small", 1),
        ],
    };
    let listings = BTreeMap::from([("ws".to_owned(), AreaListing::Listed(listing))]);
    let entries = [
        entry(
            "gamma",
            Some("ws"),
            vec![family("gamma", "lib", "gamma", "big", 1)],
        ),
        entry(
            "delta",
            Some("ws"),
            vec![exact("delta", "lib", "delta", "small::case_1")],
        ),
    ];

    let plan = allocate(
        request(&entries, &root(), DEFAULT_SLICE_LIMIT.get()),
        &listings,
    );

    assert_eq!(
        (
            plan.total_reached,
            plan.selected,
            plan.overflow,
            plan.cutoff_rank
        ),
        (215, 200, 15, Some(1))
    );
    assert!(
        selected_tests(&plan)
            .iter()
            .all(|(binary, _)| binary == "gamma"),
        "a farther test never displaces a nearer case"
    );

    let entries = [
        entry(
            "delta",
            Some("ws"),
            vec![family("delta", "lib", "delta", "small", 0)],
        ),
        entry(
            "gamma",
            Some("ws"),
            vec![family("gamma", "lib", "gamma", "big", 1)],
        ),
    ];
    let plan = allocate(request(&entries, &root(), 200), &listings);
    assert_eq!(
        (
            plan.total_reached,
            plan.selected,
            plan.overflow,
            plan.cutoff_rank
        ),
        (215, 200, 15, Some(2))
    );

    let plan = allocate(request(&entries, &root(), 215), &listings);
    assert_eq!((plan.selected, plan.cutoff_rank), (215, None));
}

#[test]
fn two_areas_share_one_budget_and_the_farther_family_is_partly_selected() {
    let listings = BTreeMap::from([
        (
            "one".to_owned(),
            AreaListing::Listed(Listing {
                suites: vec![generated_suite("gamma", "f", 130)],
            }),
        ),
        (
            "two".to_owned(),
            AreaListing::Listed(Listing {
                suites: vec![generated_suite("delta", "f", 130)],
            }),
        ),
    ]);
    let entries = [
        entry(
            "gamma",
            Some("one"),
            vec![family("gamma", "lib", "gamma", "f", 1)],
        ),
        entry(
            "delta",
            Some("two"),
            vec![family("delta", "lib", "delta", "f", 2)],
        ),
    ];

    let plan = allocate(request(&entries, &root(), 200), &listings);

    assert_eq!(
        (
            plan.total_reached,
            plan.selected,
            plan.overflow,
            plan.cutoff_rank
        ),
        (260, 200, 60, Some(2))
    );
    assert_eq!(area_counts(&plan), [("one", 130), ("two", 70)]);

    let plan = allocate(request(&entries, &root(), 260), &listings);
    assert_eq!(
        plan.areas
            .iter()
            .map(|area| area.launch_directory.as_str())
            .collect::<Vec<_>>(),
        ["one", "two"]
    );
    assert_eq!(plan.selected, 260);
}

#[test]
fn a_lone_family_over_the_cap_contributes_its_first_cases_in_listing_order() {
    let suite = generated_suite("gamma", "big", 214);
    let expected: Vec<_> = suite.cases[..200]
        .iter()
        .map(|case| ("gamma".to_owned(), case.name.clone()))
        .collect();
    let listings = BTreeMap::from([(
        "ws".to_owned(),
        AreaListing::Listed(Listing {
            suites: vec![suite],
        }),
    )]);
    let entries = [entry(
        "gamma",
        Some("ws"),
        vec![family("gamma", "lib", "gamma", "big", 1)],
    )];

    let plan = allocate(request(&entries, &root(), 200), &listings);

    assert_eq!(budget_counts(&plan), (214, 200, 14, Some(1)));
    assert_eq!(selected_tests(&plan), expected);
}

#[test]
fn a_whole_binary_over_the_cap_is_partly_selected() {
    let listings = BTreeMap::from([(
        "ws".to_owned(),
        AreaListing::Listed(Listing {
            suites: vec![generated_suite("gamma", "t", 214)],
        }),
    )]);
    let entries = [entry(
        "gamma",
        Some("ws"),
        vec![candidate(
            selector("gamma", "lib", "gamma", None, NameMatch::WholeBinary),
            None,
            Proof::FileRead,
            WitnessKind::FileRead,
        )],
    )];

    let plan = allocate(request(&entries, &root(), 200), &listings);

    assert_eq!(budget_counts(&plan), (214, 200, 14, Some(1)));
    assert_eq!(area_counts(&plan), [("ws", 200)]);
}

#[test]
fn a_limit_on_a_family_boundary_cuts_at_the_next_candidate() {
    let listings = BTreeMap::from([(
        "ws".to_owned(),
        AreaListing::Listed(Listing {
            suites: vec![
                generated_suite("gamma", "f", 5),
                generated_suite("delta", "f", 3),
            ],
        }),
    )]);
    let entries = [
        entry(
            "gamma",
            Some("ws"),
            vec![family("gamma", "lib", "gamma", "f", 1)],
        ),
        entry(
            "delta",
            Some("ws"),
            vec![family("delta", "lib", "delta", "f", 2)],
        ),
    ];

    let plan = allocate(request(&entries, &root(), 5), &listings);

    assert_eq!(budget_counts(&plan), (8, 5, 3, Some(2)));
    assert!(
        selected_tests(&plan)
            .iter()
            .all(|(binary, _)| binary == "gamma")
    );

    let plan = allocate(request(&entries[..1], &root(), 5), &listings);
    assert_eq!(budget_counts(&plan), (5, 5, 0, None));
}

#[test]
fn overlapping_candidates_keep_the_nearest_rank_and_merge_witnesses() {
    let far = candidate(
        selector(
            "alpha",
            "lib",
            "alpha",
            Some("tests::family"),
            NameMatch::Family,
        ),
        Some(2),
        Proof::NameOnly,
        WitnessKind::Reference,
    );
    let read = candidate(
        selector(
            "alpha",
            "lib",
            "alpha",
            Some("tests::family::case_2"),
            NameMatch::Exact,
        ),
        None,
        Proof::FileRead,
        WitnessKind::FileRead,
    );
    let changed = candidate(
        selector(
            "alpha",
            "lib",
            "alpha",
            Some("tests::family::case_2"),
            NameMatch::Exact,
        ),
        Some(0),
        Proof::ChangedTest,
        WitnessKind::ChangedTest,
    );
    // Report order puts the weakest evidence first; ranking must not.
    let entries = [entry("alpha", Some("ws"), vec![far, read, changed])];

    let plan = allocate(request(&entries, &root(), 200), &fixture_listings());

    assert_eq!((plan.total_reached, plan.selected), (3, 3));
    let cases: Vec<_> = plan.areas[0].filters[0]
        .cases
        .iter()
        .map(|case| (case.test.as_str(), case.rank))
        .collect();
    assert_eq!(
        cases,
        [
            ("tests::family::case_2", 1),
            ("tests::family::case_1", 2),
            ("tests::family::case_3", 2)
        ]
    );
    let merged = &plan.areas[0].filters[0].cases[0].witness_kinds;
    assert_eq!(
        merged,
        &BTreeSet::from([
            WitnessKind::ChangedTest,
            WitnessKind::Reference,
            WitnessKind::FileRead
        ])
    );
    assert!(
        plan.absent_selectors.is_empty(),
        "a duplicate reach is not an absent selector"
    );
}

#[test]
fn deduplication_is_by_manifest_binary_and_name() {
    // The same runtime name in two binaries that share a name is two cases.
    let entries = [
        entry(
            "alpha",
            Some("ws"),
            vec![exact("alpha", "test", "integration", "shared_name")],
        ),
        entry(
            "beta",
            Some("ws"),
            vec![exact("beta", "test", "integration", "shared_name")],
        ),
    ];

    let plan = allocate(request(&entries, &root(), 200), &fixture_listings());

    assert_eq!(plan.selected, 2);
}

#[test]
fn exact_filters_split_at_the_argument_budget() {
    let long = "x".repeat(120);
    let suites: Vec<Suite> = ["gamma", "delta"]
        .iter()
        .map(|package| {
            let mut suite = generated_suite(package, &long, 90);
            suite
                .cases
                .iter_mut()
                .for_each(|case| case.name = format!("{}::{}", case.name, "y".repeat(10)));
            suite
        })
        .collect();
    let listings = BTreeMap::from([("ws".to_owned(), AreaListing::Listed(Listing { suites }))]);
    let entries = [
        entry(
            "gamma",
            Some("ws"),
            vec![family("gamma", "lib", "gamma", &long, 1)],
        ),
        entry(
            "delta",
            Some("ws"),
            vec![family("delta", "lib", "delta", &long, 2)],
        ),
    ];

    let plan = allocate(request(&entries, &root(), 200), &listings);

    let filters = &plan.areas[0].filters;
    assert!(filters.len() > 2, "180 long names need several filters");
    assert!(
        filters
            .iter()
            .all(|filter| filter.filter.len() <= FILTER_BUDGET)
    );
    assert!(
        filters
            .iter()
            .all(|filter| filter.expect_count == filter.cases.len())
    );
    let mut all = selected_tests(&plan);
    assert_eq!(all.len(), 180);
    all.sort();
    all.dedup();
    assert_eq!(all.len(), 180, "every case lands in exactly one filter");
    for filter in filters {
        for case in &filter.cases {
            assert!(filter.filter.contains(&format!("test(={})", case.test)));
        }
    }
}

#[test]
fn a_partly_selected_family_splits_into_filters_that_count_to_the_limit() {
    let long = "x".repeat(120);
    let listings = BTreeMap::from([(
        "ws".to_owned(),
        AreaListing::Listed(Listing {
            suites: vec![generated_suite("gamma", &long, 214)],
        }),
    )]);
    let entries = [entry(
        "gamma",
        Some("ws"),
        vec![family("gamma", "lib", "gamma", &long, 1)],
    )];

    let plan = allocate(request(&entries, &root(), 200), &listings);

    assert_eq!(budget_counts(&plan), (214, 200, 14, Some(1)));
    let filters = &plan.areas[0].filters;
    assert!(filters.len() > 1, "200 long names need several filters");
    assert_eq!(area_counts(&plan), [("ws", 200)]);
    for filter in filters {
        assert!(filter.filter.len() <= FILTER_BUDGET);
        assert_eq!(filter.filter.matches("test(=").count(), filter.expect_count);
    }
    let distinct: BTreeSet<_> = selected_tests(&plan).into_iter().collect();
    assert_eq!(distinct.len(), 200, "every case lands in exactly one filter");
}

#[test]
fn listing_requests_union_binaries_per_directory_within_the_budget() {
    let entries = [
        entry(
            "alpha",
            Some("ws"),
            vec![
                exact("alpha", "lib", "alpha", "tests::unit_one"),
                family("alpha", "lib", "alpha", "tests::family", 1),
            ],
        ),
        entry(
            "beta",
            Some("ws"),
            vec![exact("beta", "test", "integration", "shared_name")],
        ),
        entry("gamma", None, vec![exact("gamma", "lib", "gamma", "t")]),
    ];

    let requests = listing_requests(&entries);

    assert_eq!(requests, [ListingRequest {
        launch_directory: "ws".to_owned(),
        filters: vec![
            "(package(=alpha) & kind(lib) & binary(=alpha)) | (package(=beta) & kind(test) & binary(=integration))"
                .to_owned()
        ],
    }]);

    let many: Vec<_> = (0..200)
        .map(|n| {
            let binary = format!("binary_{n}_{}", "z".repeat(60));
            entry(
                "alpha",
                Some("ws"),
                vec![exact("alpha", "test", &binary, "t")],
            )
        })
        .collect();
    let requests = listing_requests(&many);
    assert!(requests[0].filters.len() > 1);
    assert!(
        requests[0]
            .filters
            .iter()
            .all(|filter| filter.len() <= FILTER_BUDGET)
    );
    assert_eq!(
        requests[0]
            .filters
            .iter()
            .map(|filter| filter.matches("package(=").count())
            .sum::<usize>(),
        200
    );
}

#[test]
fn exact_arguments_escape_matcher_syntax() {
    assert_eq!(exact_argument("pkg::bin/name"), r"pkg::bin\/name");
    assert_eq!(exact_argument("a,b)c\\d"), r"a\,b\)c\\d");
    assert_eq!(exact_argument(" edge "), r"\u{20}edge\u{20}");
    assert_eq!(binary_id("p", "bin", "tool"), "p::bin/tool");
    assert_eq!(binary_id("p", "test", "it"), "p::it");
    assert_eq!(binary_id("p", "lib", "p_lib"), "p");
}

#[test]
fn batches_merge_a_suite_listed_in_any_of_them() {
    let listing = decode_listing(&fixture()).expect("fixture");
    let mut other = listing.clone();
    for suite in &mut other.suites {
        suite.status = SuiteStatus::Skipped;
        suite.cases.clear();
    }
    let mut beta = generated_suite("beta", "tests", 1);
    beta.cwd = listing.suites[2].cwd.clone();
    other.suites[2] = beta;

    let merged = merge_listings(vec![listing, other]).expect("merges");

    assert_eq!(merged.suites.len(), 5);
    assert!(
        merged
            .suites
            .iter()
            .take(4)
            .all(|suite| suite.status == SuiteStatus::Listed)
    );
    assert_eq!(merged.suites[0].cases.len(), 6);
    assert_eq!(merged.suites[2].cases.len(), 1);
}

#[test]
fn plan_serializes_versioned() {
    let entries = [entry(
        "alpha",
        Some("ws"),
        vec![exact("alpha", "lib", "alpha", "tests::unit_one")],
    )];

    let json = serde_json::to_value(allocate(
        request(&entries, &root(), 200),
        &fixture_listings(),
    ))
    .expect("json");

    assert_eq!(json["version"], 1);
    assert_eq!(json["limit"], 200);
    assert_eq!(json["selected"], 1);
    assert!(json["cutoff_rank"].is_null());
    assert_eq!(json["areas"][0]["filters"][0]["expect_count"], 1);
    assert_eq!(
        json["areas"][0]["filters"][0]["cases"][0]["witness_kinds"][0],
        "reference"
    );
}

// Budget input

#[test]
fn slice_limit_defaults_and_validates() {
    let parse = |text: &str| parse_slice_limit(Some(OsStr::new(text)));

    assert_eq!(parse_slice_limit(None), Ok(DEFAULT_SLICE_LIMIT));
    assert_eq!(DEFAULT_SLICE_LIMIT.get(), 200);
    assert_eq!(parse("50").map(NonZeroU32::get), Ok(50));
    assert_eq!(parse("007").map(NonZeroU32::get), Ok(7));
    assert_eq!(parse("4294967295").map(NonZeroU32::get), Ok(u32::MAX));
    assert_eq!(parse(""), Err(LimitError::Empty));
    for text in ["+5", "-5", "0x10", "1.5", "abc", " 5", "5 ", "1e3", "٣"] {
        assert_eq!(parse(text), Err(LimitError::NotDecimal), "{text:?}");
    }
    assert_eq!(parse("0"), Err(LimitError::Zero));
    assert_eq!(parse("000"), Err(LimitError::Zero));
    assert_eq!(parse("4294967296"), Err(LimitError::TooLarge));
    assert_eq!(parse("99999999999999999999999"), Err(LimitError::TooLarge));
}

#[cfg(unix)]
#[test]
fn slice_limit_rejects_non_unicode() {
    use std::os::unix::ffi::OsStringExt;

    let raw = OsString::from_vec(vec![b'5', 0xff]);

    assert_eq!(parse_slice_limit(Some(&raw)), Err(LimitError::NotUnicode));
}

#[cfg(windows)]
#[test]
fn slice_limit_rejects_non_unicode() {
    use std::os::windows::ffi::OsStringExt;

    let raw = OsString::from_wide(&[u16::from(b'5'), 0xd800]);

    assert_eq!(parse_slice_limit(Some(&raw)), Err(LimitError::NotUnicode));
}

// Execution protocol

/// A runner that answers listings from a queue and counts the test cases it
/// would launch. Like the recipe, a run whose built count differs from the
/// expected count launches nothing.
#[derive(Default)]
struct CountingRunner {
    listings: VecDeque<String>,
    /// The count the recipe's own preflight would find, per run call;
    /// `None` means it agrees with the expected count.
    preflight: VecDeque<Option<usize>>,
    /// Whether each run's tests fail once launched; a missing entry passes.
    failing: VecDeque<bool>,
    list_calls: usize,
    runs: Vec<(String, String, usize)>,
    launched: usize,
}

impl SliceRunner for CountingRunner {
    fn list(&mut self, _: &str, _: &str) -> Result<String, RunnerError> {
        self.list_calls += 1;
        self.listings
            .pop_front()
            .ok_or_else(|| RunnerError::Spawn(std::io::ErrorKind::NotFound.into()))
    }

    fn run(
        &mut self,
        launch_directory: &str,
        filter: &str,
        expect_count: usize,
    ) -> Result<RunOutcome, RunnerError> {
        self.runs
            .push((launch_directory.to_owned(), filter.to_owned(), expect_count));
        let built = self.preflight.pop_front().flatten().unwrap_or(expect_count);
        if built != expect_count {
            return Ok(RunOutcome::Stale);
        }
        self.launched += expect_count;
        Ok(if self.failing.pop_front().unwrap_or(false) {
            RunOutcome::Failed
        } else {
            RunOutcome::Passed
        })
    }
}

fn family_entries() -> Vec<BracketEntry> {
    vec![entry(
        "alpha",
        Some("ws"),
        vec![family("alpha", "lib", "alpha", "tests::family", 1)],
    )]
}

#[test]
fn listing_only_launches_no_tests() {
    let mut runner = CountingRunner {
        listings: VecDeque::from([fixture()]),
        ..CountingRunner::default()
    };
    let entries = family_entries();

    let plan = select(&mut runner, request(&entries, &root(), 200));

    assert_eq!(plan.selected, 3);
    assert_eq!(runner.list_calls, 1);
    assert!(runner.runs.is_empty());
    assert_eq!(runner.launched, 0);
}

#[test]
fn a_preflight_mismatch_launches_nothing_and_leaves_cases_pending() {
    let mut runner = CountingRunner {
        listings: VecDeque::from([fixture()]),
        preflight: VecDeque::from([Some(4)]),
        ..CountingRunner::default()
    };
    let entries = family_entries();

    let execution = execute(&mut runner, request(&entries, &root(), 200));

    assert_eq!(runner.launched, 0);
    assert!(execution.invalidated);
    assert_eq!(execution.runs.len(), 1);
    assert_eq!(execution.runs[0].outcome, RunOutcome::Stale);
    assert_eq!(execution.pending.len(), 3);
}

/// A listing document of one generated suite.
fn suite_json(suite: &Suite) -> String {
    let cases: serde_json::Map<String, Value> = suite
        .cases
        .iter()
        .map(|case| {
            (
                case.name.clone(),
                json!({"ignored": false, "filter-match": {"status": "matches"}}),
            )
        })
        .collect();
    let row = json!({
        "binary-id": suite.binary_id, "binary-name": suite.binary_name, "kind": suite.kind,
        "package-name": suite.package_name, "cwd": suite.cwd, "status": "listed", "testcases": cases,
    });
    let suites = serde_json::Map::from_iter([(suite.binary_id.clone(), row)]);
    json!({ "rust-suites": suites }).to_string()
}

/// Area `one` reaches 2 cases at rank 1, area `two` 3 cases at rank 2.
fn two_area_entries() -> (Vec<BracketEntry>, VecDeque<String>) {
    let entries = vec![
        entry(
            "gamma",
            Some("one"),
            vec![family("gamma", "lib", "gamma", "f", 1)],
        ),
        entry(
            "delta",
            Some("two"),
            vec![family("delta", "lib", "delta", "f", 2)],
        ),
    ];
    let listings = [
        generated_suite("gamma", "f", 2),
        generated_suite("delta", "f", 3),
    ]
    .iter()
    .map(suite_json)
    .collect();
    (entries, listings)
}

#[test]
fn an_invalidated_plan_after_a_run_leaves_the_rest_pending() {
    let (entries, listings) = two_area_entries();
    let mut runner = CountingRunner {
        listings,
        preflight: VecDeque::from([None, Some(5)]),
        ..CountingRunner::default()
    };

    let execution = execute(&mut runner, request(&entries, &root(), 200));

    assert_eq!(runner.launched, 2, "only the first area ran");
    assert!(execution.invalidated);
    let pending: Vec<_> = execution
        .pending
        .iter()
        .map(|case| case.launch_directory.as_str())
        .collect();
    assert_eq!(pending, ["two", "two", "two"]);
}

#[test]
fn failing_tests_do_not_invalidate_the_plan() {
    let (entries, listings) = two_area_entries();
    let mut runner = CountingRunner {
        listings,
        failing: VecDeque::from([true]),
        ..CountingRunner::default()
    };

    let execution = execute(&mut runner, request(&entries, &root(), 200));

    let outcomes: Vec<_> = execution.runs.iter().map(|run| run.outcome).collect();
    assert_eq!(outcomes, [RunOutcome::Failed, RunOutcome::Passed]);
    assert_eq!(runner.launched, 5);
    assert!(!execution.invalidated && execution.pending.is_empty());
}

#[test]
fn execution_recomputes_the_selection_from_a_fresh_listing() {
    // The build changed between the two listings: a fourth family case exists.
    let rebuilt = edited(
        r#""tests::family::case_3": {"#,
        r#""tests::family::case_4": {"kind": "test", "ignored": false, "filter-match": {"status": "matches"}},
        "tests::family::case_3": {"#,
    );
    let mut runner = CountingRunner {
        listings: VecDeque::from([fixture(), rebuilt]),
        ..CountingRunner::default()
    };
    let entries = family_entries();

    let planned = select(&mut runner, request(&entries, &root(), 200));
    let execution = execute(&mut runner, request(&entries, &root(), 200));

    assert_eq!(planned.selected, 3);
    assert_eq!(runner.list_calls, 2);
    assert_eq!(execution.plan.selected, 4);
    assert_eq!(runner.runs.len(), 1);
    assert_eq!(runner.runs[0].2, 4);
    assert!(runner.runs[0].1.contains("test(=tests::family::case_4)"));
    assert_eq!(runner.launched, 4);
    assert!(!execution.invalidated && execution.pending.is_empty());
}

#[test]
fn an_invalid_listing_is_reported_and_runs_nothing() {
    let mut runner = CountingRunner {
        listings: VecDeque::from([format!("{}{{}}", fixture())]),
        ..CountingRunner::default()
    };
    let entries = family_entries();

    let execution = execute(&mut runner, request(&entries, &root(), 200));

    assert_eq!(runner.launched, 0);
    assert!(runner.runs.is_empty());
    let error = &execution.plan.listing_errors[0];
    assert_eq!(
        (
            error.code(),
            error.reason(),
            error.launch_directory.as_str()
        ),
        (LISTING_INVALID, "trailing_content", "ws")
    );
    assert_eq!(
        execution.plan.unavailable[0].reason,
        UnavailableReason::ListingInvalid
    );
}

#[test]
fn a_failed_listing_makes_its_candidates_unavailable() {
    let mut runner = CountingRunner::default();
    let entries = family_entries();

    let plan = select(&mut runner, request(&entries, &root(), 200));

    assert_eq!(plan.unavailable[0].reason, UnavailableReason::ListingFailed);
    assert!(plan.areas.is_empty());
}
