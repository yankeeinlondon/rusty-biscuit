//! What was collected when, and what an absent message therefore means.

use observed_mqtt::model::{Coverage, Gap, GapReason, Grant, Page, Silence, SilentTopic};
use observed_mqtt::profile::{Profile, Qos};
use observed_mqtt::store::{Delivery, Heartbeat, Store, StoredProperties};
use observed_mqtt::time::TimeBound;
use observed_mqtt::wire::{GapsQuery, HistoryQuery, LatestQuery, SilentQuery, StatsQuery};
use observed_mqtt::{ErrorCode, WarningCode};

use crate::common::{
    Archive, at, bound, connect, filter, id, message, profile, retained, two_profiles,
};
use crate::corpus::Corpus;

const DAY: i64 = 86_400;

fn home() -> Vec<Profile> {
    vec![profile("venice", &["home/#"])]
}

async fn silent(store: &Store, topics: &str, since: i64, until: i64) -> Page<SilentTopic> {
    let query = SilentQuery {
        profile: id("venice"),
        filter: filter(topics),
        since: bound(since).unwrap(),
        until: bound(until),
        limit: None,
        cursor: None,
    };
    store.reader().silent(&query, at(until)).await.unwrap().data
}

fn statuses(page: &Page<SilentTopic>) -> Vec<(&str, Silence)> {
    page.items.iter().map(|item| (item.topic.as_str(), item.status)).collect()
}

async fn coverage(store: &Store, topics: &str, since: i64, until: i64, now: i64) -> Coverage {
    let query = StatsQuery {
        profile: id("venice"),
        filter: filter(topics),
        since: bound(since),
        until: bound(until),
        cursor: None,
    };
    store.reader().stats(&query, at(now)).await.unwrap().data.coverage
}

/// Every gap of a profile as (filter, reason, start, end, uncertain), oldest
/// first, in seconds.
async fn gaps(store: &Store, name: &str) -> Vec<(String, GapReason, i64, Option<i64>, bool)> {
    let seconds = |time: observed_mqtt::time::Timestamp| (time.as_micros() - at(0).as_micros()) / 1_000_000;
    let query = GapsQuery { profile: id(name), since: bound(-DAY), until: bound(DAY), limit: None, cursor: None };
    let page = store.reader().gaps(&query, at(DAY)).await.unwrap().data;
    let mut gaps: Vec<_> = page
        .items
        .into_iter()
        .map(|gap| {
            let filter = gap.filter.map(|filter| filter.to_string()).unwrap_or_default();
            (filter, gap.reason, seconds(gap.start), gap.end.map(seconds), gap.uncertain)
        })
        .collect();
    gaps.reverse();
    gaps
}

fn gap(reason: GapReason, start: i64, end: i64) -> Gap {
    Gap { filter: None, reason, start: at(start), end: Some(at(end)), uncertain: false, lost_count: None }
}

/// The spec's example: a reading, an outage, and a reading after it.
#[tokio::test]
async fn the_corpus_separates_silence_from_an_outage_and_survives_a_restart() {
    let corpus: Corpus = serde_json::from_str(include_str!("../fixtures/two_profiles.json")).unwrap();
    let archive = Archive::new();
    let profiles: Vec<Profile> = corpus
        .profiles
        .iter()
        .map(|case| {
            let filters: Vec<&str> = case.subscriptions.iter().map(|s| s.filter.as_str()).collect();
            profile(case.id.as_str(), &filters)
        })
        .collect();
    let mut store = archive.open(&profiles, 0).await;
    let answer = async |store: &mut Store, seconds: observed_mqtt::time::Timestamp, only: Option<&str>| {
        for case in corpus.profiles.iter().filter(|case| only.is_none_or(|only| case.id.as_str() == only)) {
            let filters: Vec<_> = case.subscriptions.iter().map(|s| s.filter.clone()).collect();
            store.connected(&case.id, &filters, seconds).await.unwrap();
            for subscription in &case.subscriptions {
                let granted = match subscription.grant {
                    Grant::Granted { qos } => Some(qos),
                    _ => None,
                };
                store
                    .subscribed(&case.id, &subscription.filter, subscription.requested_qos, granted, seconds)
                    .await
                    .unwrap();
            }
        }
    };
    answer(&mut store, at(0), None).await;
    let outage = &corpus.profiles[0].gaps[0];
    let mut ids = Vec::new();
    let mut pending: Vec<_> = corpus.deliveries.iter().collect();
    pending.sort_by_key(|delivery| delivery.received_at);
    let (before, after): (Vec<_>, Vec<_>) = pending.into_iter().partition(|d| d.received_at < outage.start);
    for (index, deliveries) in [before, after].into_iter().enumerate() {
        if index == 1 {
            store.disconnected(&id("venice"), outage.reason, outage.start).await.unwrap();
            answer(&mut store, outage.end.unwrap(), Some("venice")).await;
        }
        for delivery in deliveries {
            let stored = Delivery {
                profile: delivery.profile.clone(),
                generation: observed_mqtt::model::ConnectionGeneration::new(1).unwrap(),
                topic: delivery.topic.clone(),
                received_at: delivery.received_at,
                qos: delivery.qos,
                retained: delivery.retained,
                dup: delivery.dup,
                payload: delivery.payload(),
                properties: StoredProperties::default(),
            };
            ids.push((store.append(&[stored]).await.unwrap()[0], delivery));
        }
    }

    // 02:14 to 02:15:02 has the outage in it; 02:15:04 onwards does not.
    let during = silent(&store, "zigbee2mqtt/#", 840, 902).await;
    assert_eq!(during.coverage, Coverage::Partial);
    assert_eq!(
        statuses(&during),
        [("zigbee2mqtt/garage", Silence::Uncertain), ("zigbee2mqtt/kitchen", Silence::Uncertain)]
    );
    // `#` stays refused throughout, which takes nothing from its sibling.
    let since_recovery = silent(&store, "zigbee2mqtt/#", 904, 960).await;
    assert_eq!(since_recovery.coverage, Coverage::Complete);
    assert_eq!(
        statuses(&since_recovery),
        [("zigbee2mqtt/garage", Silence::RetainedOnly), ("zigbee2mqtt/kitchen", Silence::Silent)]
    );
    let heard = silent(&store, "zigbee2mqtt/kitchen", 901, 960).await;
    assert_eq!(statuses(&heard), []);

    // The same bytes, times, and flags come back after a restart.
    store.close(at(960)).await.unwrap();
    let store = archive.open(&profiles, 970).await;
    for (seq, delivery) in ids {
        let query = observed_mqtt::wire::MessageQuery {
            profile: delivery.profile.clone(),
            id: seq,
            offset: Some(0),
            length: None,
        };
        let detail = store.reader().message(&query).await.unwrap().data;
        assert_eq!(detail.range.unwrap().payload_b64, delivery.payload_b64);
        assert_eq!(detail.message.received_at, delivery.received_at);
        assert_eq!(
            (detail.message.qos, detail.message.retained, detail.message.dup),
            (delivery.qos, delivery.retained, delivery.dup)
        );
    }
}

/// An accepted filter is coverage even if nothing ever arrives on it.
#[tokio::test]
async fn an_idle_subscription_is_complete_and_an_unanswered_one_is_not() {
    let archive = Archive::new();
    let mut store = archive.open(&home(), 0).await;
    assert_eq!(coverage(&store, "home/a", 0, 5, 5).await, Coverage::Unknown);
    let filters = [filter("home/#")];
    store.connected(&id("venice"), &filters, at(10)).await.unwrap();
    assert_eq!(coverage(&store, "home/a", 10, 15, 15).await, Coverage::Unknown);
    let qos = Qos::AtLeastOnce;
    store.subscribed(&id("venice"), &filters[0], qos, Some(qos), at(20)).await.unwrap();
    assert_eq!(coverage(&store, "home/a", 20, 30, 30).await, Coverage::Complete);
    assert_eq!(coverage(&store, "home/a", 19, 30, 30).await, Coverage::Partial);
    assert_eq!(coverage(&store, "garden/a", 20, 30, 30).await, Coverage::Unknown);
    // Nobody can vouch for the future.
    assert_eq!(coverage(&store, "home/a", 20, 31, 30).await, Coverage::Partial);
    assert_eq!(
        gaps(&store, "venice").await,
        [
            (String::new(), GapReason::Startup, 0, Some(10), false),
            ("home/#".into(), GapReason::Subscribing, 10, Some(20), false),
        ]
    );
}

#[tokio::test]
async fn a_refused_or_lowered_filter_is_a_gap_until_it_is_granted() {
    let archive = Archive::new();
    let mut store = archive.open(&home(), 0).await;
    let (venice, home) = (id("venice"), filter("home/#"));
    let (low, high) = (Qos::AtMostOnce, Qos::AtLeastOnce);
    store.connected(&venice, std::slice::from_ref(&home), at(0)).await.unwrap();
    for (granted, seconds) in [(None, 10), (None, 20), (Some(low), 30), (Some(high), 40)] {
        store.subscribed(&venice, &home, high, granted, at(seconds)).await.unwrap();
    }
    assert_eq!(coverage(&store, "home/a", 10, 30, 30).await, Coverage::Unknown);
    assert_eq!(coverage(&store, "home/a", 30, 40, 40).await, Coverage::Partial);
    assert_eq!(coverage(&store, "home/a", 40, 50, 50).await, Coverage::Complete);
    let refusals: Vec<_> = gaps(&store, "venice").await.into_iter().skip(2).collect();
    assert_eq!(refusals, [("home/#".to_string(), GapReason::SubscriptionRefused, 10, Some(40), false)]);
}

#[tokio::test]
async fn a_disconnect_reason_replaces_the_previous_one() {
    let archive = Archive::new();
    let mut store = archive.collecting(&home(), 0).await;
    let venice = id("venice");
    for (reason, seconds) in [
        (GapReason::TransportOutage, 10),
        (GapReason::TransportOutage, 15),
        (GapReason::Disabled, 20),
    ] {
        store.disconnected(&venice, reason, at(seconds)).await.unwrap();
    }
    connect(&mut store, &home()[0], 30).await;
    let recorded: Vec<_> = gaps(&store, "venice").await.into_iter().filter(|gap| gap.2 != gap.3.unwrap()).collect();
    assert_eq!(
        recorded,
        [
            (String::new(), GapReason::TransportOutage, 10, Some(20), false),
            (String::new(), GapReason::Disabled, 20, Some(30), false),
        ]
    );
    assert_eq!(coverage(&store, "home/a", 0, 10, 40).await, Coverage::Complete);
    assert_eq!(coverage(&store, "home/a", 9, 11, 40).await, Coverage::Partial);
}

/// Dropped messages count against the time they were dropped in, and against
/// no other profile.
#[tokio::test]
async fn an_overload_records_how_many_messages_were_lost() {
    let archive = Archive::new();
    let mut store = archive.collecting(&two_profiles(), 0).await;
    let venice = id("venice");
    let open = Gap { end: None, ..gap(GapReason::Overload, 10, 10) };
    store.record_gap(&venice, &open).await.unwrap();
    store.record_gap(&venice, &Gap { start: at(11), ..open.clone() }).await.unwrap();
    store.close_gap(&venice, None, GapReason::Overload, at(20), Some(7)).await.unwrap();
    // One dropped message is a gap of no length.
    let single = Gap { lost_count: Some(1), ..gap(GapReason::Oversize, 30, 30) };
    store.record_gap(&venice, &single).await.unwrap();

    let query = GapsQuery { profile: venice.clone(), since: bound(5), until: bound(40), limit: None, cursor: None };
    let answer = store.reader().gaps(&query, at(40)).await.unwrap();
    let found: Vec<_> = answer.data.items.iter().map(|gap| (gap.reason, gap.lost_count)).collect();
    assert_eq!(found, [(GapReason::Oversize, Some(1)), (GapReason::Overload, Some(7))]);
    assert_eq!((answer.data.coverage, answer.warnings), (Coverage::Partial, vec![WarningCode::CoverageGap]));
    assert_eq!(coverage(&store, "a", 21, 30, 40).await, Coverage::Complete);
    assert_eq!(coverage(&store, "a", 30, 40, 40).await, Coverage::Partial);

    let quiet = GapsQuery { profile: id("london"), ..query };
    let answer = store.reader().gaps(&quiet, at(40)).await.unwrap();
    assert_eq!((answer.data.items.len(), answer.data.coverage), (0, Coverage::Complete));
    let unknown = store.record_gap(&id("paris"), &open).await.unwrap_err();
    assert_eq!(unknown.code(), ErrorCode::ProfileUnknown);
}

#[tokio::test]
async fn a_clean_stop_leaves_an_exact_gap_and_a_crash_an_uncertain_one() {
    let archive = Archive::new();
    let mut store = archive.collecting(&home(), 0).await;
    store.append(&[message("venice", "home/a", 1, b"x")]).await.unwrap();
    store.heartbeat(at(10)).await.unwrap();
    store.close(at(15)).await.unwrap();

    let mut store = archive.collecting(&home(), 20).await;
    store.heartbeat(at(30)).await.unwrap();
    store.disconnected(&id("venice"), GapReason::TransportOutage, at(33)).await.unwrap();
    // Crashed at some point after 33; the last sign of life is from 30.
    drop(store);

    let store = archive.collecting(&home(), 50).await;
    let recorded: Vec<_> =
        gaps(&store, "venice").await.into_iter().filter(|gap| Some(gap.2) != gap.3).collect();
    assert_eq!(
        recorded,
        [
            (String::new(), GapReason::CollectorDown, 15, Some(20), false),
            (String::new(), GapReason::CollectorDown, 30, Some(50), true),
        ]
    );
    assert_eq!(coverage(&store, "home/a", 0, 15, 60).await, Coverage::Complete);
    assert_eq!(coverage(&store, "home/a", 20, 30, 60).await, Coverage::Complete);
    assert_eq!(coverage(&store, "home/a", 20, 31, 60).await, Coverage::Partial);
    assert_eq!(statuses(&silent(&store, "home/#", 2, 15).await), [("home/a", Silence::Silent)]);
    assert_eq!(statuses(&silent(&store, "home/#", 2, 16).await), [("home/a", Silence::Uncertain)]);
}

/// A profile has no history before it was first configured, and none is
/// invented. One that leaves the configuration keeps what it has.
#[tokio::test]
async fn profiles_come_and_go_without_inventing_or_losing_history() {
    let archive = Archive::new();
    let mut store = archive.collecting(&home(), 0).await;
    store.append(&[message("venice", "home/a", 1, b"x")]).await.unwrap();
    store.close(at(10)).await.unwrap();

    let store = archive.collecting(&[profile("london", &["#"])], 20).await;
    assert_eq!(
        gaps(&store, "london").await,
        [
            (String::new(), GapReason::Startup, 20, Some(20), false),
            ("#".into(), GapReason::Subscribing, 20, Some(20), false),
        ]
    );
    let left: Vec<_> = gaps(&store, "venice").await.into_iter().skip(2).collect();
    assert_eq!(
        left,
        [
            (String::new(), GapReason::CollectorDown, 10, Some(20), false),
            (String::new(), GapReason::Disabled, 20, None, false),
        ]
    );
    let query = LatestQuery { profile: id("venice"), filter: filter("#"), limit: None, cursor: None };
    let latest = store.reader().latest(&query, at(30)).await.unwrap().data;
    assert_eq!((latest.items.len(), latest.coverage), (1, Coverage::Partial));

    store.close(at(30)).await.unwrap();
    let store = archive.collecting(&home(), 40).await;
    assert_eq!(coverage(&store, "home/a", 40, 50, 50).await, Coverage::Complete);
    assert_eq!(coverage(&store, "home/a", 20, 30, 50).await, Coverage::Unknown);
}

#[tokio::test]
async fn a_late_heartbeat_means_the_host_slept_and_an_earlier_one_that_the_clock_moved() {
    let archive = Archive::new();
    let mut store = archive.collecting(&home(), 0).await;
    for (seconds, expected) in [
        (10, Heartbeat::Steady),
        (40, Heartbeat::Steady),
        (71, Heartbeat::Suspended),
        (61, Heartbeat::ClockReversed),
        (71, Heartbeat::Steady),
    ] {
        assert_eq!(store.heartbeat(at(seconds)).await.unwrap(), expected, "{seconds}");
    }
    let recorded: Vec<_> = gaps(&store, "venice").await.into_iter().skip(2).collect();
    assert_eq!(
        recorded,
        [
            (String::new(), GapReason::CollectorDown, 40, Some(71), true),
            (String::new(), GapReason::ClockChanged, 61, Some(71), true),
        ]
    );
    assert_eq!(coverage(&store, "home/a", 0, 40, 90).await, Coverage::Complete);
    assert_eq!(coverage(&store, "home/a", 60, 80, 90).await, Coverage::Partial);
}

/// A start or an end that the clock places before the beginning claims nothing.
#[tokio::test]
async fn a_clock_that_went_back_across_a_restart_is_uncertain() {
    let archive = Archive::new();
    archive.collecting(&home(), 100).await.close(at(90)).await.unwrap();
    let store = archive.collecting(&home(), 50).await;
    let down: Vec<_> =
        gaps(&store, "venice").await.into_iter().filter(|gap| gap.1 == GapReason::CollectorDown).collect();
    assert_eq!(down, [(String::new(), GapReason::CollectorDown, 50, Some(90), true)]);
    assert_eq!(coverage(&store, "home/a", 50, 60, 60).await, Coverage::Partial);
}

/// Mixed live and retained traffic, seen from windows that end now and earlier.
#[tokio::test]
async fn silence_is_judged_as_of_the_end_of_the_window() {
    let archive = Archive::new();
    let mut store = archive.collecting(&home(), 0).await;
    store
        .append(&[
            message("venice", "home/steady", 10, b"1"),
            message("venice", "home/stopped", 10, b"1"),
            retained(message("venice", "home/replayed", 10, b"1")),
            message("venice", "home/steady", 50, b"1"),
            retained(message("venice", "home/stopped", 50, b"1")),
            retained(message("venice", "home/replayed", 50, b"1")),
            message("venice", "home/replayed", 80, b"now live"),
            message("venice", "home/new", 80, b"1"),
        ])
        .await
        .unwrap();
    let page = silent(&store, "home/#", 40, 60).await;
    assert_eq!(page.coverage, Coverage::Complete);
    let found: Vec<_> = page.items.iter().map(|t| (t.topic.as_str(), t.status, t.last_live)).collect();
    assert_eq!(
        found,
        [
            ("home/replayed", Silence::RetainedOnly, None),
            ("home/stopped", Silence::Silent, Some(at(10))),
        ]
    );
    assert_eq!(
        statuses(&silent(&store, "home/#", 60, 90).await),
        [("home/steady", Silence::Silent), ("home/stopped", Silence::Silent)]
    );
}

/// The latest known value may be stale if collection stopped after it.
#[tokio::test]
async fn a_latest_value_is_complete_only_if_nothing_could_have_followed_it() {
    let archive = Archive::new();
    let mut store = archive.collecting(&home(), 0).await;
    store.append(&[message("venice", "home/old", 5, b"1"), message("venice", "home/new", 25, b"1")]).await.unwrap();
    store.disconnected(&id("venice"), GapReason::TransportOutage, at(10)).await.unwrap();
    connect(&mut store, &home()[0], 20).await;
    for (topics, expected) in [("home/new", Coverage::Complete), ("home/#", Coverage::Partial)] {
        let query =
            LatestQuery { profile: id("venice"), filter: filter(topics), limit: None, cursor: None };
        assert_eq!(store.reader().latest(&query, at(30)).await.unwrap().data.coverage, expected, "{topics}");
    }
}

/// An empty page is a success, and says whether its emptiness means anything.
#[tokio::test]
async fn an_empty_history_reports_whether_anyone_was_listening() {
    let archive = Archive::new();
    let mut store = archive.collecting(&home(), 0).await;
    let query = HistoryQuery {
        profile: id("venice"),
        topic: "home/a".parse().unwrap(),
        since: Some(TimeBound::Ago("5s".parse().unwrap())),
        until: None,
        limit: None,
        cursor: None,
    };
    let quiet = store.reader().history(&query, at(10)).await.unwrap();
    assert_eq!((quiet.data.items.len(), quiet.data.coverage, quiet.warnings), (0, Coverage::Complete, vec![]));
    store.disconnected(&id("venice"), GapReason::TransportOutage, at(12)).await.unwrap();
    let blind = store.reader().history(&query, at(15)).await.unwrap();
    assert_eq!(
        (blind.data.items.len(), blind.data.coverage, blind.warnings),
        (0, Coverage::Partial, vec![WarningCode::CoverageGap])
    );
}

/// Each kind of write must wait for another program that holds the lock, up to
/// the busy timeout, instead of failing at once.
#[tokio::test]
async fn every_write_waits_for_a_locked_database() {
    let mut archive = Archive::new();
    archive.options.busy_timeout = std::time::Duration::from_secs(30);
    let profiles = two_profiles();
    let mut store = archive.collecting(&profiles, 0).await;
    let venice = id("venice");
    for write in 0..4 {
        let mut other = archive.raw().await;
        sqlx::Executor::execute(&mut other, "BEGIN IMMEDIATE").await.unwrap();
        let release = async {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            sqlx::Executor::execute(&mut other, "ROLLBACK").await.unwrap();
        };
        let work = async {
            match write {
                0 => store.disconnected(&venice, GapReason::TransportOutage, at(1)).await,
                1 => store.connected(&venice, &[], at(2)).await.map(|_| ()),
                2 => store.prune(at(3)).await.map(|_| ()),
                _ => store.heartbeat(at(4)).await.map(|_| ()),
            }
        };
        let (result, ()) = tokio::join!(work, release);
        assert_eq!(result.map_err(|error| error.code()), Ok(()), "write {write}");
    }
}
