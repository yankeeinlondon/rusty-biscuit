//! Ownership, durability, and atomicity of the archive.

use std::sync::atomic::Ordering;

use observed_mqtt::model::{MessageProperties, UserProperty};
use observed_mqtt::store::{BACKUP_DIR, DATABASE_FILE, StoredProperties};
use observed_mqtt::wire::{HistoryQuery, MessageQuery};
use observed_mqtt::{ErrorCode, ErrorDetail, Violation};
use observed_mqtt::error::StorageProblem;

use crate::common::{
    Archive, assert_consistent, at, bound, contents, id, message, numbers, problem, retained,
    two_profiles,
};

#[tokio::test]
async fn an_archive_has_one_owner_at_a_time() {
    let archive = Archive::new();
    let store = archive.open(&two_profiles(), 0).await;
    let second = archive.try_open(&two_profiles(), 1).await.err().unwrap();
    assert_eq!((second.code(), problem(&second)), (ErrorCode::StorageBusy, Some(StorageProblem::Owned)));
    store.close(at(2)).await.unwrap();
    archive.open(&two_profiles(), 3).await;
}

#[cfg(unix)]
#[tokio::test]
async fn only_the_owner_can_read_what_brokers_sent() {
    use std::os::unix::fs::PermissionsExt as _;
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    store.append(&[message("venice", "a", 1, b"x")]).await.unwrap();
    let mode = |path: std::path::PathBuf| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(archive.data()), 0o700);
    for entry in std::fs::read_dir(archive.data()).unwrap() {
        let path = entry.unwrap().path();
        assert_eq!(mode(path.clone()), 0o600, "{}", path.display());
    }
}

/// The connection's settings are what make a returned ID mean "durable".
#[tokio::test]
async fn the_database_uses_a_write_ahead_log_and_can_shrink() {
    let archive = Archive::new();
    let store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    let journal: String = sqlx::query_scalar("PRAGMA journal_mode").fetch_one(&mut raw).await.unwrap();
    let vacuum: i64 = sqlx::query_scalar("PRAGMA auto_vacuum").fetch_one(&mut raw).await.unwrap();
    assert_eq!((journal.as_str(), vacuum), ("wal", 2));
    drop(store);
}

/// A broker gets a new address without becoming another broker. What it sent
/// before stays under its name, and so do the numbers of its connections.
#[tokio::test]
async fn a_profile_that_moves_to_another_address_keeps_its_history() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    store.append(&[message("london", "home/a", 1, b"before")]).await.unwrap();
    store.close(at(2)).await.unwrap();

    let mut moved = two_profiles();
    moved[1].url = "mqtts://elsewhere.example.com:8883".parse().unwrap();
    let mut store = archive.open(&moved, 3).await;
    let after = store.append(&[message("london", "home/a", 4, b"after")]).await.unwrap();
    assert_eq!(numbers(after), [2]);
    let query: HistoryQuery =
        serde_json::from_value(serde_json::json!({ "profile": "london", "topic": "home/a" })).unwrap();
    let page = store.reader().history(&query, at(5)).await.unwrap().data;
    let payloads: Vec<_> = page.items.iter().map(|item| item.payload.payload.as_str()).collect();
    assert_eq!(payloads, ["after", "before"]);
}

#[tokio::test]
async fn an_unusable_database_file_is_reported_and_kept() {
    let archive = Archive::new();
    std::fs::create_dir(archive.data()).unwrap();
    let path = archive.data().join(DATABASE_FILE);
    let text = "not a database, but somebody's file\n".repeat(200);
    std::fs::write(&path, &text).unwrap();
    let error = archive.try_open(&two_profiles(), 0).await.err().unwrap();
    assert_eq!((error.code(), problem(&error)), (ErrorCode::StorageFailed, Some(StorageProblem::Corrupt)));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
    assert!(!archive.data().join(BACKUP_DIR).exists());
}

/// Fails each step of storing the second of three messages in turn. The last
/// case leaves a wrong pointer that only the commit itself can notice.
#[tokio::test]
async fn a_failure_at_any_step_stores_nothing_and_counts_nothing() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    store.append(&[message("venice", "home/a", 1, b"kept")]).await.unwrap();
    let mut raw = archive.raw().await;
    let before = contents(&mut raw).await;
    let batch = [
        message("venice", "home/a", 2, b"one"),
        message("venice", "home/b", 2, b"two"),
        message("london", "home/a", 2, b"three"),
    ];
    for (step, trigger) in [
        ("accounting", "AFTER UPDATE ON profiles BEGIN SELECT RAISE(ABORT, 'no'); END"),
        ("insert", "BEFORE INSERT ON messages WHEN NEW.topic = 'home/b' BEGIN SELECT RAISE(ABORT, 'no'); END"),
        ("summary", "BEFORE INSERT ON topics WHEN NEW.topic = 'home/b' BEGIN SELECT RAISE(ABORT, 'no'); END"),
        ("replaced summary", "BEFORE UPDATE ON topics BEGIN SELECT RAISE(ABORT, 'no'); END"),
        (
            "commit",
            "AFTER INSERT ON topics WHEN NEW.topic = 'home/b' BEGIN
                 UPDATE topics SET latest_seq = 99999 WHERE topic = 'home/b'; END",
        ),
    ] {
        sqlx::query(&format!("CREATE TRIGGER fault {trigger}")).execute(&mut raw).await.unwrap();
        let error = store.append(&batch).await.unwrap_err();
        assert_eq!(error.code(), ErrorCode::StorageFailed, "{step}");
        assert_eq!(problem(&error), Some(StorageProblem::Unusable), "{step}");
        sqlx::query("DROP TRIGGER fault").execute(&mut raw).await.unwrap();
        assert_eq!(contents(&mut raw).await, before, "{step}");
    }
    // The writer still works, and no ID was used up.
    assert_eq!(numbers(store.append(&batch).await.unwrap()), [2, 3, 4]);
    assert_consistent(&mut raw).await;
}

#[tokio::test]
async fn an_unknown_profile_rejects_the_whole_batch() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    let before = contents(&mut raw).await;
    let batch = [message("venice", "a", 1, b"x"), message("paris", "a", 1, b"x")];
    let error = store.append(&batch).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::ProfileUnknown);
    assert_eq!(error.detail(), Some(&ErrorDetail::Profile { profile: id("paris") }));
    assert_eq!(contents(&mut raw).await, before);
}

#[tokio::test]
async fn a_locked_database_is_busy_and_the_batch_can_be_repeated() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    sqlx::query("BEGIN IMMEDIATE").execute(&mut raw).await.unwrap();
    let batch = [message("venice", "a", 1, b"x")];
    let error = store.append(&batch).await.unwrap_err();
    assert_eq!((error.code(), problem(&error)), (ErrorCode::StorageBusy, Some(StorageProblem::Contended)));
    assert!(error.retryable());
    sqlx::query("ROLLBACK").execute(&mut raw).await.unwrap();
    assert_eq!(numbers(store.append(&batch).await.unwrap()), [1]);
}

#[tokio::test]
async fn low_space_refuses_messages_but_not_reads_or_records() {
    let archive = Archive::new();
    let mut store = archive.collecting(&two_profiles(), 0).await;
    store.append(&[message("venice", "a", 1, b"x")]).await.unwrap();
    let floor = archive.options.storage.min_free_bytes;

    archive.free.store(floor - 1, Ordering::Relaxed);
    let error = store.append(&[message("venice", "a", 2, b"y")]).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::StorageLowSpace);
    let expected = ErrorDetail::Space { free_bytes: floor - 1, required_bytes: floor };
    assert_eq!(error.detail(), Some(&expected));
    let status = store.reader().storage().await.unwrap();
    assert_eq!((status.writable, status.payload_bytes, status.free_bytes), (false, 1, floor - 1));
    assert!(status.file_bytes > 0);
    store.heartbeat(at(3)).await.unwrap();

    archive.free.store(floor, Ordering::Relaxed);
    assert_eq!(numbers(store.append(&[message("venice", "a", 4, b"y")]).await.unwrap()), [2]);
}

/// A committed batch must be in the files already, not only in this process.
/// The copy is what a crash right now would leave behind.
#[tokio::test]
async fn a_committed_batch_survives_a_crash_and_an_uncommitted_one_does_not() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    store.append(&[message("venice", "a", 1, b"committed")]).await.unwrap();
    let mut raw = archive.raw().await;
    sqlx::raw_sql(
        "BEGIN IMMEDIATE;
         UPDATE profiles SET payload_bytes = 999;
         INSERT INTO messages (profile_id, generation, topic, received_us, qos, retained, dup, utf8, payload)
         VALUES ('venice', 1, 'a', 1, 0, 0, 0, 1, x'41');",
    )
    .execute(&mut raw)
    .await
    .unwrap();
    // A reader is not blocked by the open transaction and does not see it.
    let status = store.reader().storage().await.unwrap();
    assert_eq!(status.payload_bytes, 9);

    let crashed = Archive::new();
    std::fs::create_dir(crashed.data()).unwrap();
    for name in [DATABASE_FILE.to_string(), format!("{DATABASE_FILE}-wal")] {
        std::fs::copy(archive.data().join(&name), crashed.data().join(&name)).unwrap();
    }
    let mut store = crashed.open(&two_profiles(), 10).await;
    assert_consistent(&mut crashed.raw().await).await;
    assert_eq!(store.reader().storage().await.unwrap().payload_bytes, 9);
    assert_eq!(numbers(store.append(&[message("venice", "a", 11, b"next")]).await.unwrap()), [2]);
}

#[tokio::test]
async fn a_generation_never_repeats_even_after_a_crash() {
    let archive = Archive::new();
    let profiles = two_profiles();
    let mut generations = Vec::new();
    for start in [0, 10, 20] {
        let mut store = archive.open(&profiles, start).await;
        for offset in [1, 2] {
            let generation = store.connected(&profiles[0].id, &[], at(start + offset)).await.unwrap();
            generations.push(generation.get());
        }
    }
    assert_eq!(generations, [1, 2, 3, 4, 5, 6]);
}

/// Everything about a delivery, after a clean stop and a new start.
#[tokio::test]
async fn every_field_of_a_delivery_is_read_back_as_it_arrived() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let properties = MessageProperties {
        content_type: Some("text/plain".into()),
        payload_is_utf8: Some(true),
        expiry_seconds: Some(0),
        response_topic: Some("reply/here".into()),
        correlation_data_b64: Some("AAE=".into()),
        user_properties: vec![
            UserProperty { name: "k".into(), value: "1".into() },
            UserProperty { name: "k".into(), value: "0".into() },
        ],
        subscription_ids: vec![7, 7],
    };
    let mut delivery = retained(message("venice", "home//Küche /", 5, b"\xff\x00\x01"));
    delivery.dup = true;
    delivery.properties = StoredProperties::new(&properties).unwrap();
    let plain = message("venice", "plain", 6, b"");
    let ids = store.append(&[delivery, plain]).await.unwrap();
    store.close(at(7)).await.unwrap();

    let store = archive.open(&two_profiles(), 8).await;
    let get = async |id| {
        let query = MessageQuery { profile: "venice".parse().unwrap(), id, offset: None, length: None };
        store.reader().message(&query).await.unwrap().data.message
    };
    let read = get(ids[0]).await;
    assert_eq!(read.topic.as_str(), "home//Küche /");
    assert_eq!((read.received_at, read.retained, read.dup), (at(5), true, true));
    assert_eq!(read.generation.unwrap().get(), 1);
    assert_eq!((read.payload.bytes, read.payload.payload.as_str()), (3, "/wAB"));
    assert_eq!(read.properties, Some(properties));
    let read = get(ids[1]).await;
    assert_eq!((read.payload.bytes, read.payload.truncated, read.properties), (0, false, None));
}

#[test]
fn properties_have_a_size_limit() {
    let with = |length: usize| {
        let content_type = Some("x".repeat(length));
        StoredProperties::new(&MessageProperties { content_type, ..Default::default() })
    };
    let overhead = with(0).unwrap().size();
    assert_eq!(with(32 * 1024 - overhead).unwrap().size(), 32 * 1024);
    let limit = Violation::OutOfRange { min: 0, max: 32 * 1024 };
    assert_eq!(with(32 * 1024 - overhead + 1).unwrap_err(), limit);
}

/// Broker data and local paths must not reach a log through an error.
#[tokio::test]
async fn a_storage_error_repeats_no_data_and_no_path() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let mut raw = archive.raw().await;
    sqlx::query(
        "CREATE TRIGGER leak BEFORE INSERT ON messages
         BEGIN SELECT RAISE(ABORT, 'hunter2 secret/topic'); END",
    )
    .execute(&mut raw)
    .await
    .unwrap();
    let error = store.append(&[message("venice", "secret/topic", 1, b"hunter2")]).await.unwrap_err();
    let text = format!("{error} {error:?} {}", serde_json::to_string(&error).unwrap());
    let data = archive.data();
    for secret in ["hunter2", "secret/topic", data.to_str().unwrap()] {
        assert!(!text.contains(secret), "{text}");
    }
}

/// The same topic on two brokers stays apart, before and after a restart.
#[tokio::test]
async fn profiles_do_not_mix() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let ids = store
        .append(&[message("venice", "home/a", 1, b"v"), message("london", "home/a", 1, b"l")])
        .await
        .unwrap();
    for start in [10, 20] {
        for (name, own, other, payload) in
            [("venice", ids[0], ids[1], "v"), ("london", ids[1], ids[0], "l")]
        {
            let reader = store.reader();
            let query = HistoryQuery {
                profile: id(name),
                topic: "home/a".parse().unwrap(),
                since: bound(0),
                until: None,
                limit: None,
                cursor: None,
            };
            let page = reader.history(&query, at(start)).await.unwrap().data;
            assert_eq!(page.items.len(), 1);
            assert_eq!((page.items[0].seq, page.items[0].payload.payload.as_str()), (own, payload));
            let foreign = MessageQuery { profile: id(name), id: other, offset: None, length: None };
            let error = reader.message(&foreign).await.unwrap_err();
            assert_eq!(error.code(), ErrorCode::MessageUnavailable);
        }
        store.close(at(start + 1)).await.unwrap();
        store = archive.open(&two_profiles(), start + 2).await;
    }
}
