//! L1: object-key encoding and digests.

use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{
    AREAS, CellCoordinates, InputDescriptor, Keys, branch_digest, decode_segment, encode_segment,
    filter_digest,
};
use evidence_client::storage::ObjectKey;
use evidence_client::{CellKey, EvidenceError, RepositoryContext, Scope};

const TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
const HEAD: &str = "8fa24cff22cbc22809c363962a9757deaa5301ea";

fn sha(fill: char) -> String {
    fill.to_string().repeat(64)
}

fn keys() -> Keys {
    Keys::new(&RepositoryContext::rusty_biscuit())
}

fn cell() -> CellKey {
    CellKey { package: "biscuit-hash".into(), environment: "macos-latest".into(), gate: "L1".into() }
}

fn key(result: Result<ObjectKey, EvidenceError>) -> String {
    result.expect("a valid key").0
}

#[test]
fn every_byte_outside_the_unreserved_set_is_percent_encoded() {
    let table = [
        ("AZaz09", "AZaz09"),
        ("-_~", "-_~"),
        (".", "%2E"),
        ("..", "%2E%2E"),
        ("v1.2.0", "v1%2E2%2E0"),
        ("a/b", "a%2Fb"),
        ("%", "%25"),
        (" ", "%20"),
        ("+", "%2B"),
        ("é", "%C3%A9"),
        ("🦀", "%F0%9F%A6%80"),
        ("\u{0}", "%00"),
        ("\u{7f}", "%7F"),
    ];
    for (raw, encoded) in table {
        assert_eq!(encode_segment(raw).expect(raw), encoded, "{raw:?}");
        assert_eq!(decode_segment(encoded).expect(encoded), raw, "{encoded:?}");
    }
    for reserved in ":/?#[]@!$&'()*+,;=\"<>\\^`{|}".chars() {
        let encoded = encode_segment(&reserved.to_string()).expect("one character");
        assert_eq!(encoded, format!("%{:02X}", reserved as u32), "{reserved:?}");
    }
}

#[test]
fn an_empty_segment_is_refused_both_ways() {
    assert!(matches!(encode_segment(""), Err(EvidenceError::InvalidInput(_))));
    assert!(matches!(decode_segment(""), Err(EvidenceError::InvalidInput(_))));
    let empty_package = CellKey { package: String::new(), ..cell() };
    assert!(keys().latest(&empty_package).is_err());
}

#[test]
fn decoding_happens_exactly_once_and_only_for_canonical_text() {
    assert_eq!(decode_segment("%2541").expect("an encoded percent"), "%41");
    assert_eq!(decode_segment(&encode_segment("%2E").expect("text")).expect("round trip"), "%2E");
    for invalid in ["a.b", "a/b", "%2e", "%2", "%G0", "%41", "%7E", "%C3", "a b"] {
        assert!(decode_segment(invalid).is_err(), "{invalid:?} is not canonical encoder output");
    }
}

#[test]
fn the_filter_digest_is_sha256_of_the_exact_filter_bytes() {
    assert_eq!(filter_digest("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    assert_ne!(filter_digest("test(a)"), filter_digest("test(a) "), "no normalization");
}

#[test]
fn input_descriptors_take_their_forms() {
    let identity = sha('a');
    assert_eq!(InputDescriptor::Identity(identity.clone()).segments().expect("identity"), [identity]);
    assert_eq!(InputDescriptor::Tree(ObjectId(TREE.into())).segments().expect("tree"), [format!("tree-{TREE}")]);
    assert_eq!(
        InputDescriptor::narrowed(&crate::common::test_input("abc"), ObjectId(TREE.into())).segments().expect("narrowed"),
        [
            "narrowed".to_owned(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".to_owned(),
            format!("tree-{TREE}"),
        ],
    );
    assert_eq!(
        InputDescriptor::narrowed(&crate::common::test_code("abc"), ObjectId(TREE.into())).segments().expect("narrowed")[0],
        "narrowed-test-code",
        "the same expression of another kind is another key"
    );
    for invalid in [
        InputDescriptor::Identity("tree-abcdef12".into()),
        InputDescriptor::Identity("ABCDEF12".into()),
        InputDescriptor::Identity("abc".into()),
        InputDescriptor::Tree(ObjectId("main".into())),
        InputDescriptor::Narrowed { kind: evidence_client::contracts::FilterKind::TestInput, filter_digest: "abc".into(), tree: ObjectId(TREE.into()) },
    ] {
        assert!(invalid.segments().is_err(), "{invalid:?}");
    }
}

#[test]
fn keys_follow_the_object_layout() {
    let keys = keys();
    let cell = cell();
    let identity = InputDescriptor::Identity(sha('a'));
    let narrowed = InputDescriptor::narrowed(&crate::common::test_input("abc"), ObjectId(TREE.into()));
    let branch = Scope::Branch { digest: sha('b') };
    let revision = sha('c');
    let (a, b, c, f) = (sha('a'), sha('b'), sha('c'), filter_digest("abc"));

    assert_eq!(
        key(keys.cell_index(&Scope::Main, &cell, &identity)),
        format!("rb/main/biscuit-hash/macos-latest/L1/{a}.json")
    );
    assert_eq!(
        key(keys.cell_index(&Scope::PullRequest(42), &cell, &narrowed)),
        format!("rb/prs/42/biscuit-hash/macos-latest/L1/narrowed/{f}/tree-{TREE}.json")
    );
    assert_eq!(
        key(keys.cell_index(&branch, &cell, &InputDescriptor::Tree(ObjectId(TREE.into())))),
        format!("rb/branches/{b}/biscuit-hash/macos-latest/L1/tree-{TREE}.json")
    );
    assert_eq!(
        key(keys.revision(&Scope::Main, &cell, &identity, &revision)),
        format!("rb/revisions/main/biscuit-hash/macos-latest/L1/{a}/{c}.json")
    );
    assert_eq!(
        key(keys.revision(&Scope::PullRequest(7), &cell, &identity, &revision)),
        format!("rb/revisions/prs/7/biscuit-hash/macos-latest/L1/{a}/{c}.json")
    );
    assert_eq!(key(keys.latest(&cell)), "rb/main/biscuit-hash/macos-latest/L1/latest.json");
    assert_eq!(key(keys.blob(&c)), format!("rb/blobs/sha256/{c}"));
    assert_eq!(key(keys.legacy("wsl2-ubuntu", &ObjectId(TREE.into()))), format!("rb/legacy/wsl2-ubuntu/{TREE}.json"));
    assert_eq!(key(keys.promotion(&ObjectId(HEAD.into()))), format!("rb/promotions/{HEAD}.json"));
    assert_eq!(key(keys.anchor("windows-latest")), "rb/anchors/windows-latest.json");
    assert_eq!(key(keys.release("biscuit-hash-v0.2.0")), "rb/releases/biscuit-hash-v0%2E2%2E0.json");
    assert_eq!(key(keys.release_result("biscuit-hash-v0.2.0")), "rb/release-results/biscuit-hash-v0%2E2%2E0.json");
    assert_eq!(
        key(keys.release_record("biscuit-hash-v0.2.0", &cell, &identity, &c)),
        format!("rb/releases/biscuit-hash-v0%2E2%2E0/biscuit-hash/macos-latest/L1/{a}/{c}.json")
    );
    let index = keys.cell_index(&Scope::Main, &cell, &identity).expect("index");
    assert_eq!(
        key(keys.superseded("2026-11-15", &index)),
        format!("rb/superseded/2026-11-15/main/biscuit-hash/macos-latest/L1/{a}.json")
    );
}

#[test]
fn variable_segments_cannot_reshape_a_key() {
    let keys = keys();
    let hostile = CellKey { package: "../main".into(), environment: "a/b".into(), gate: "L1.json".into() };
    let identity = InputDescriptor::Identity(sha('a'));
    assert_eq!(
        key(keys.cell_index(&Scope::Main, &hostile, &identity)),
        format!("rb/main/%2E%2E%2Fmain/a%2Fb/L1%2Ejson/{}.json", sha('a'))
    );
    assert_eq!(key(keys.latest(&CellKey { gate: "latest".into(), ..cell() })), "rb/main/biscuit-hash/macos-latest/latest/latest.json");
    assert!(keys.cell_index(&Scope::Branch { digest: "feature".into() }, &cell(), &identity).is_err());
    assert!(keys.revision(&Scope::Main, &cell(), &identity, "not-a-digest").is_err());
    assert!(keys.blob("ABC").is_err());
    assert!(keys.superseded("2026-1-15", &ObjectKey("rb/main/x".into())).is_err());
    assert!(keys.superseded("2026-11-15", &ObjectKey("other/main/x".into())).is_err());
    assert!(keys.superseded("2026-11-15", &ObjectKey("rb/superseded/2026-11-14/x".into())).is_err());
}

/// Expected digests computed with Python's `json.dumps(..., sort_keys=True,
/// separators=(",", ":"))` and `hashlib.sha256`, the canonical form every
/// other identity uses; the second branch needs `ensure_ascii` escapes,
/// including a surrogate pair.
#[test]
fn the_branch_digest_hashes_the_canonical_source_triple() {
    assert_eq!(
        branch_digest(1_131_837_348, "feat/fuzz-infra-release"),
        "967fc599d5cdef0beda6bcd4893be385220df00ef5868d47ddbb2cb35f499432"
    );
    assert_eq!(
        branch_digest(1_131_837_348, "caf\u{e9}/\u{1F600}"),
        "0108bef0e1ac756be8a8460d8bba0c0b2b0111f256e6a4e1456584c9c2453847"
    );
    // A fork's same-named branch has its own prefix.
    assert_ne!(branch_digest(1, "main"), branch_digest(1_131_837_348, "main"));
    let digest = branch_digest(1_131_837_348, "main");
    let key = keys()
        .cell_index(&Scope::Branch { digest: digest.clone() }, &cell(), &InputDescriptor::Identity(sha('a')))
        .expect("a branch digest is a valid scope segment");
    assert!(key.0.starts_with(&format!("rb/branches/{digest}/")), "{}", key.0);
}

#[test]
fn listing_prefixes_and_maintenance_keys_follow_the_layout() {
    let keys = keys();
    let (b, c) = (sha('b'), sha('c'));
    let branch = Scope::Branch { digest: b.clone() };
    assert_eq!(key(keys.scope_prefix(&Scope::Main)), "rb/main/");
    assert_eq!(key(keys.scope_prefix(&Scope::PullRequest(7))), "rb/prs/7/");
    assert_eq!(key(keys.scope_prefix(&branch)), format!("rb/branches/{b}/"));
    assert_eq!(key(keys.revisions_prefix(&Scope::PullRequest(7))), "rb/revisions/prs/7/");
    assert_eq!(key(keys.revisions_prefix(&branch)), format!("rb/revisions/branches/{b}/"));
    for area in AREAS {
        assert_eq!(key(keys.area(area)), format!("rb/{area}/"));
    }
    for invalid in ["maintenance", "anchors", "", "../main", "main/"] {
        assert!(matches!(keys.area(invalid), Err(EvidenceError::InvalidInput(_))), "{invalid:?}");
    }
    assert_eq!(key(keys.sweep(&c)), format!("rb/maintenance/sweeps/{c}.json"));
    assert_eq!(key(keys.sweep_pointer()), "rb/maintenance/sweeps/latest.json");
    assert_eq!(key(keys.inventory_page(&c)), format!("rb/maintenance/pages/{c}.json"));
    assert_eq!(key(keys.retention_certificate(&c)), format!("rb/maintenance/certificates/{c}.json"));
    for digest in ["latest", "C".repeat(64).as_str(), "c"] {
        assert!(keys.sweep(digest).is_err() && keys.inventory_page(digest).is_err(), "{digest:?}");
        assert!(keys.retention_certificate(digest).is_err(), "{digest:?}");
    }
    assert_eq!(
        [Scope::Main.label(), Scope::PullRequest(7).label(), branch.label()],
        ["main".to_owned(), "prs/7".to_owned(), format!("branches/{b}")]
    );
}

#[test]
fn parsed_keys_round_trip_and_anything_else_is_refused() {
    let keys = keys();
    let cell = CellKey { package: "biscuit.hash".into(), environment: "macos-latest".into(), gate: "L1".into() };
    let scopes = [Scope::Main, Scope::PullRequest(42), Scope::Branch { digest: sha('b') }];
    let inputs = [
        InputDescriptor::Identity(sha('a')),
        InputDescriptor::Tree(ObjectId(TREE.into())),
        InputDescriptor::narrowed(&crate::common::test_input("abc"), ObjectId(TREE.into())),
        InputDescriptor::narrowed(&crate::common::test_code("abc"), ObjectId(TREE.into())),
        InputDescriptor::narrowed_identity(&crate::common::test_input("abc"), sha('a')),
        InputDescriptor::narrowed_identity(&crate::common::test_code("abc"), sha('a')),
    ];
    for scope in &scopes {
        for input in &inputs {
            let coordinates = CellCoordinates { scope: scope.clone(), cell: cell.clone(), inputs: input.clone() };
            let index = keys.cell_index(scope, &cell, input).expect("index");
            assert_eq!(keys.parse_index(&index), Some(coordinates.clone()), "{index:?}");
            assert_eq!(keys.parse_revision(&index), None);
            let revision = keys.revision(scope, &cell, input, &sha('c')).expect("revision");
            assert_eq!(keys.parse_revision(&revision), Some((coordinates, sha('c'))), "{revision:?}");
            assert_eq!(keys.parse_index(&revision), None);
        }
    }
    let record = keys.release_record("biscuit-hash-v0.2.0", &cell, &inputs[2], &sha('c')).expect("release record");
    assert_eq!(
        keys.parse_release_record(&record),
        Some(("biscuit-hash-v0.2.0".to_owned(), cell.clone(), inputs[2].clone(), sha('c')))
    );
    assert_eq!(keys.parse_release_record(&keys.release("biscuit-hash-v0.2.0").expect("release")), None);
    assert!(keys.release_record("biscuit-hash-v0.2.0", &cell, &inputs[2], "C0FFEE").is_err());

    let a = sha('a');
    for refused in [
        "rb/main/biscuit-hash/macos-latest/L1/latest.json".to_owned(),
        format!("rb/main/biscuit.hash/macos-latest/L1/{a}.json"),
        format!("rb/main/biscuit%2ehash/macos-latest/L1/{a}.json"),
        format!("rb/prs/042/biscuit-hash/macos-latest/L1/{a}.json"),
        format!("rb/prs/0/biscuit-hash/macos-latest/L1/{a}.json"),
        format!("rb/branches/main/biscuit-hash/macos-latest/L1/{a}.json"),
        format!("rb/main/biscuit-hash/macos-latest/L1/{a}"),
        format!("rb/main/biscuit-hash/macos-latest/{a}.json"),
        format!("rb/main/biscuit-hash/macos-latest/L1/{a}/extra.json"),
        format!("rb/main/biscuit-hash/macos-latest/L1/tree-{TREE}/{a}.json"),
        format!("rb/elsewhere/biscuit-hash/macos-latest/L1/{a}.json"),
        format!("other/main/biscuit-hash/macos-latest/L1/{a}.json"),
    ] {
        assert_eq!(keys.parse_index(&ObjectKey(refused.clone())), None, "{refused}");
    }
    for refused in [
        format!("rb/revisions/main/biscuit-hash/macos-latest/L1/{a}/{}.json", "C".repeat(64)),
        format!("rb/revisions/main/biscuit-hash/macos-latest/L1/{a}.json"),
        format!("rb/superseded/2026-11-15/revisions/main/biscuit-hash/macos-latest/L1/{a}/{a}.json"),
    ] {
        assert_eq!(keys.parse_revision(&ObjectKey(refused.clone())), None, "{refused}");
    }

    assert_eq!(InputDescriptor::from_segments(&[a.as_str()]), Some(InputDescriptor::Identity(a.clone())));
    let tree = format!("tree-{TREE}");
    assert_eq!(InputDescriptor::from_segments(&[tree.as_str()]), Some(InputDescriptor::Tree(ObjectId(TREE.into()))));
    let digest = filter_digest("abc");
    assert_eq!(
        InputDescriptor::from_segments(&["narrowed", digest.as_str(), tree.as_str()]),
        Some(InputDescriptor::narrowed(&crate::common::test_input("abc"), ObjectId(TREE.into())))
    );
    for refused in [
        &[][..],
        &["tree-abc"],
        &["ABCDEF12"],
        &["narrowed", "abc", tree.as_str()],
        &["narrowed-test-code", "abc", tree.as_str()],
        &["narrowed-test-input", digest.as_str(), tree.as_str()],
        &["narrowed-", digest.as_str(), tree.as_str()],
        &["narrowed-test-code", digest.as_str()],
        &[a.as_str(), a.as_str()],
    ] {
        assert_eq!(InputDescriptor::from_segments(refused), None, "{refused:?}");
        assert_eq!(InputDescriptor::parse(&refused.join("/")), None, "{refused:?}");
    }
}
