//! Expiry by age and by size.

use observed_mqtt::config::Storage;
use observed_mqtt::model::Seq;
use observed_mqtt::store::{Pruned, Store};
use observed_mqtt::wire::{HistoryQuery, MessageQuery};
use observed_mqtt::{ErrorCode, WarningCode};
use sqlx::SqliteConnection;

use crate::common::{
    Archive, assert_consistent, at, bound, contents, id, message, retained, two_profiles,
};

const DAY: i64 = 86_400;

fn one_day() -> Storage {
    Storage { retention_days: 1, ..Storage::default() }
}

fn budget(max_payload_bytes: u64) -> Storage {
    Storage { max_payload_bytes, ..Storage::default() }
}

/// Prune to the end, checking the archive after every step.
async fn prune(store: &mut Store, raw: &mut SqliteConnection, seconds: i64) -> Vec<Pruned> {
    let mut steps = Vec::new();
    loop {
        let step = store.prune(at(seconds)).await.unwrap();
        assert_consistent(raw).await;
        steps.push(step);
        if !step.more {
            return steps;
        }
    }
}

async fn stored(raw: &mut SqliteConnection) -> Vec<i64> {
    sqlx::query_scalar("SELECT seq FROM messages ORDER BY seq").fetch_all(raw).await.unwrap()
}

/// (latest_seq, last_live_seq, n) of one topic.
async fn summary(raw: &mut SqliteConnection, topic: &str) -> Option<(i64, Option<i64>, i64)> {
    sqlx::query_as("SELECT latest_seq, last_live_seq, n FROM topics WHERE topic = ?")
        .bind(topic)
        .fetch_optional(raw)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_message_expires_strictly_after_the_retention_age() {
    let archive = Archive::with(one_day());
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    let batch = [message("venice", "a", 9, b"old"), message("venice", "a", 10, b"kept")];
    store.append(&batch).await.unwrap();
    let steps = prune(&mut store, &mut raw, DAY + 10).await;
    assert_eq!(steps[0], Pruned { messages: 1, payload_bytes: 3, more: true });
    assert_eq!(stored(&mut raw).await, [2]);
}

/// After a clock change the newest message can be the first to expire.
#[tokio::test]
async fn expiring_the_latest_row_falls_back_to_the_one_before_it() {
    let archive = Archive::with(one_day());
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    store
        .append(&[
            message("venice", "a", 100, b"ahead"),
            retained(message("venice", "a", 101, b"replay")),
            message("venice", "a", 50, b"after the clock went back"),
        ])
        .await
        .unwrap();
    assert_eq!(summary(&mut raw, "a").await, Some((3, Some(3), 3)));
    prune(&mut store, &mut raw, DAY + 60).await;
    assert_eq!(stored(&mut raw).await, [1, 2]);
    assert_eq!(summary(&mut raw, "a").await, Some((2, Some(1), 2)));
    prune(&mut store, &mut raw, DAY + 101).await;
    assert_eq!(summary(&mut raw, "a").await, Some((2, None, 1)));
}

#[tokio::test]
async fn the_budget_is_global_and_removes_the_fewest_oldest_messages() {
    let archive = Archive::with(budget(10));
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    store
        .append(&[
            message("venice", "a", 1, b"1234"),
            message("london", "a", 1, b""),
            message("london", "b", 1, b"1234"),
            message("venice", "a", 1, b"1234"),
        ])
        .await
        .unwrap();
    let steps = prune(&mut store, &mut raw, 2).await;
    assert_eq!(steps[0], Pruned { messages: 1, payload_bytes: 4, more: true });
    assert_eq!(stored(&mut raw).await, [2, 3, 4]);

    // Only the profile that lost something has a new epoch and boundary.
    let bounds: Vec<(String, i64, i64, Option<i64>)> = sqlx::query_as(
        "SELECT id, prune_epoch, max_pruned_seq, max_pruned_us FROM profiles ORDER BY id",
    )
    .fetch_all(&mut raw)
    .await
    .unwrap();
    assert_eq!(bounds[0], ("london".into(), 0, 0, None));
    assert_eq!(bounds[1], ("venice".into(), 1, 1, Some(at(1).as_micros())));
}

#[tokio::test]
async fn a_large_expiry_runs_in_bounded_steps_and_can_empty_the_archive() {
    let archive = Archive::with(one_day());
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    let batch: Vec<_> = (0..1_100)
        .map(|n| message(if n % 2 == 0 { "venice" } else { "london" }, &format!("t/{}", n % 7), n, b"xy"))
        .collect();
    store.append(&batch).await.unwrap();
    let steps = prune(&mut store, &mut raw, 3 * DAY).await;
    let deleted: Vec<u64> = steps.iter().map(|step| step.messages).collect();
    assert_eq!(deleted, [500, 500, 100, 0]);
    assert_eq!(summary(&mut raw, "t/1").await, None);

    // An emptied archive still never reuses an ID.
    store.close(at(3 * DAY)).await.unwrap();
    let mut store = archive.open(&two_profiles(), 3 * DAY + 1).await;
    let ids = store.append(&[message("venice", "a", 3 * DAY + 2, b"")]).await.unwrap();
    assert_eq!(ids, [Seq::new(1_101).unwrap()]);
}

#[tokio::test]
async fn a_failed_prune_removes_nothing() {
    let archive = Archive::with(budget(1));
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    store.append(&[message("venice", "a", 1, b"12"), message("venice", "b", 1, b"3")]).await.unwrap();
    let before = contents(&mut raw).await;
    for fault in ["DELETE ON messages", "DELETE ON topics", "UPDATE ON profiles"] {
        let trigger = format!("CREATE TRIGGER fault AFTER {fault} BEGIN SELECT RAISE(ABORT, 'no'); END");
        sqlx::query(&trigger).execute(&mut raw).await.unwrap();
        assert_eq!(store.prune(at(2)).await.unwrap_err().code(), ErrorCode::StorageFailed, "{fault}");
        sqlx::query("DROP TRIGGER fault").execute(&mut raw).await.unwrap();
        assert_eq!(contents(&mut raw).await, before, "{fault}");
    }
    assert_eq!(store.prune(at(2)).await.unwrap().messages, 1);
}

/// An expired message is gone, and queries that reach back to it say so.
#[tokio::test]
async fn pruned_history_is_reported_only_where_it_matters() {
    let archive = Archive::with(one_day());
    let mut store = archive.collecting(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    let ids =
        store.append(&[message("venice", "a", 10, b"1"), message("venice", "a", 20, b"2")]).await.unwrap();
    prune(&mut store, &mut raw, DAY + 15).await;

    let reader = store.reader();
    let gone = MessageQuery { profile: id("venice"), id: ids[0], offset: None, length: None };
    assert_eq!(reader.message(&gone).await.unwrap_err().code(), ErrorCode::MessageUnavailable);
    let warnings = async |profile: &str, since| {
        let query = HistoryQuery {
            profile: id(profile),
            topic: "a".parse().unwrap(),
            since: bound(since),
            until: bound(30),
            limit: None,
            cursor: None,
        };
        reader.history(&query, at(DAY + 15)).await.unwrap().warnings
    };
    assert_eq!(warnings("venice", 10).await, [WarningCode::HistoryPruned]);
    assert_eq!(warnings("venice", 11).await, []);
    assert_eq!(warnings("london", 10).await, []);
}

/// Finished records expire too. Open ones, the current run, and the run before
/// it stay however old they are.
#[tokio::test]
async fn old_records_expire_but_open_ones_and_the_last_stop_remain() {
    let archive = Archive::with(one_day());
    let profiles = two_profiles();
    for start in [0, 100, 200] {
        archive.collecting(&profiles, start).await.close(at(start + 50)).await.unwrap();
    }
    let mut store = archive.open(&profiles, 300).await;
    let mut raw = archive.raw().await;
    sqlx::query(
        "INSERT INTO control_log (request_id, profile_id, origin, action, started_us, finished_us, outcome)
         VALUES ('done', 'venice', 'cli', 'publish', 1, 2, 'sent'),
             ('reloaded', NULL, 'cli', 'reload', 1, 2, 'applied'),
             ('pending', NULL, 'cli', 'reload', 1, NULL, 'pending')",
    )
    .execute(&mut raw)
    .await
    .unwrap();
    prune(&mut store, &mut raw, 10 * DAY).await;

    let runs: Vec<i64> = sqlx::query_scalar("SELECT id FROM runs ORDER BY id").fetch_all(&mut raw).await.unwrap();
    assert_eq!(runs, [3, 4]);
    let open: Vec<(String, Option<i64>)> =
        sqlx::query_as("SELECT reason, end_us FROM gaps").fetch_all(&mut raw).await.unwrap();
    assert_eq!(open, [("startup".to_string(), None), ("startup".to_string(), None)]);
    let coverage: i64 =
        sqlx::query_scalar("SELECT count(*) FROM filter_coverage").fetch_one(&mut raw).await.unwrap();
    assert_eq!(coverage, 0);
    let audits: Vec<String> =
        sqlx::query_scalar("SELECT request_id FROM control_log").fetch_all(&mut raw).await.unwrap();
    assert_eq!(audits, ["pending"]);
    let expired: Vec<Option<i64>> =
        sqlx::query_scalar("SELECT max_expired_us FROM profiles").fetch_all(&mut raw).await.unwrap();
    assert_eq!(expired, [Some(at(300).as_micros()); 2]);
}

/// Pruning alone leaves the file as large as it was, which would keep a full
/// disk full.
#[tokio::test]
async fn reclaiming_after_a_prune_makes_the_files_smaller() {
    let archive = Archive::with(budget(1));
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    let payload = vec![b'x'; 200_000];
    let batch: Vec<_> = (0..10).map(|n| message("venice", "a", n, &payload)).collect();
    store.append(&batch).await.unwrap();
    prune(&mut store, &mut raw, 20).await;
    let before = store.reader().storage().await.unwrap().file_bytes;
    let reclaimed = store.reclaim().await.unwrap();
    assert!(!reclaimed.checkpoint_busy);
    let after = store.reader().storage().await.unwrap().file_bytes;
    assert!(before > 2_000_000 && after < 500_000, "{before} -> {after}");
    assert_consistent(&mut raw).await;
}
