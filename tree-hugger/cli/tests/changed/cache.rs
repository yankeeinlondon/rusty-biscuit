//! The cache rows: a file reached through a changed-file scan and an
//! ordinary scan shares one stored analysis — the selection never enters
//! the analysis key — and `hug cache clear` between changed scans makes the
//! next one cold.

use crate::{Repo, cache_stats, json_of};

/// A repository whose only changed file is `lib.rs`, edited after the
/// initial commit.
fn changed_fixture() -> Repo {
    let repo = Repo::committed(&[("lib.rs", "fn one() {}\n")]);
    repo.write("lib.rs", "fn one() {}\nfn two() {}\n");
    repo
}

#[test]
fn an_ordinary_scan_then_a_changed_scan_hits_the_same_entry() {
    let repo = changed_fixture();

    // Cold ordinary scan: one parse, one miss.
    let cold_args = ["--verbose", "--json", "symbols", "lib.rs"];
    let cold = repo.hug(&cold_args);
    assert!(cold.status.success(), "cold ordinary scan failed");
    assert!(
        cache_stats(&cold).starts_with("cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files"),
        "{}",
        cache_stats(&cold)
    );

    // The changed scan reads the same file from the cache: a complete hit
    // that parses nothing.
    let warm_args = ["--verbose", "--json", "symbols", "--changed-files"];
    let warm = repo.hug(&warm_args);
    assert!(warm.status.success(), "warm changed scan failed");
    assert!(
        cache_stats(&warm).starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"),
        "{}",
        cache_stats(&warm)
    );

    // And the two runs report the same records with the same identities.
    let ordinary = json_of(&String::from_utf8(cold.stdout).unwrap());
    let changed = json_of(&String::from_utf8(warm.stdout).unwrap());
    assert_eq!(ordinary["files"], changed["files"]);
    assert_eq!(changed["errors"], serde_json::json!([]));
    let repeated = repo.hug(&warm_args);
    assert!(repeated.status.success());
    assert!(cache_stats(&repeated).starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"));
    assert_eq!(json_of(&String::from_utf8(repeated.stdout).unwrap())["files"], changed["files"]);
}

#[test]
fn a_changed_scan_then_an_ordinary_scan_hits_the_same_entry() {
    let repo = changed_fixture();
    // A fresh temp directory and database, so the changed scan below is the
    // cold one.
    let cold_cache = tempfile::TempDir::new().unwrap();

    let cold_args = ["--verbose", "--json", "symbols", "--changed-files"];
    let cold = repo.hug_with_temp(cold_cache.path(), &cold_args);
    assert!(cold.status.success(), "cold changed scan failed");
    assert!(
        cache_stats(&cold).starts_with("cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files"),
        "{}",
        cache_stats(&cold)
    );

    let warm_args = ["--verbose", "--json", "symbols", "lib.rs"];
    let warm = repo.hug_with_temp(cold_cache.path(), &warm_args);
    assert!(warm.status.success(), "warm ordinary scan failed");
    assert!(
        cache_stats(&warm).starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"),
        "{}",
        cache_stats(&warm)
    );

    // Same records again: the entry one scan warmed, the other reused.
    let changed = json_of(&String::from_utf8(cold.stdout).unwrap());
    let ordinary = json_of(&String::from_utf8(warm.stdout).unwrap());
    assert_eq!(changed["files"], ordinary["files"]);
    assert_eq!(ordinary["errors"], serde_json::json!([]));
    let repeated = repo.hug_with_temp(cold_cache.path(), &warm_args);
    assert!(repeated.status.success());
    assert!(cache_stats(&repeated).starts_with("cache: 1 hits, 0 partial hits, 0 misses; parsed 0 files"));
    assert_eq!(json_of(&String::from_utf8(repeated.stdout).unwrap())["files"], ordinary["files"]);
}

#[test]
fn a_clear_between_changed_scans_makes_the_next_one_cold() {
    let repo = changed_fixture();
    let args = ["--verbose", "--json", "symbols", "--changed-files"];
    let cold = repo.hug(&args);
    assert!(cache_stats(&cold).starts_with("cache: 0 hits, 0 partial hits, 1 misses"), "{}", cache_stats(&cold));
    let warm = repo.hug(&args);
    assert!(cache_stats(&warm).starts_with("cache: 1 hits, 0 partial hits, 0 misses"), "{}", cache_stats(&warm));

    let cleared = repo.hug(&["cache", "clear"]);
    assert!(cleared.status.success(), "{}", String::from_utf8_lossy(&cleared.stderr));
    assert!(crate::db_in(repo.temp.path()).is_file(), "clear keeps the database file");

    let after = repo.hug(&args);
    assert!(cache_stats(&after).starts_with("cache: 0 hits, 0 partial hits, 1 misses; parsed 1 files"), "{}", cache_stats(&after));
    assert_eq!(json_of(&String::from_utf8(after.stdout).unwrap())["files"], json_of(&String::from_utf8(cold.stdout).unwrap())["files"]);
    let again = repo.hug(&args);
    assert!(cache_stats(&again).starts_with("cache: 1 hits, 0 partial hits, 0 misses"), "the cold run repopulated it");
}
