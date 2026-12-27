//! Query results against the same questions asked of a plain list.

use std::collections::BTreeMap;

use observed_mqtt::model::{Cursor, Message, Page, TopicSummary};
use observed_mqtt::query::{Answer, Reader};
use observed_mqtt::store::{Delivery, Store};
use observed_mqtt::time::{TimeBound, Timestamp};
use observed_mqtt::topic::{TopicFilter, TopicPrefix};
use observed_mqtt::wire::{
    ExportQuery, HistoryQuery, LatestQuery, PageLimit, SearchQuery, SearchScope, StatsQuery, TopicsQuery,
};
use observed_mqtt::{Error, ErrorCode};

use crate::common::{Archive, at, bound, filter, id, message, numbers, pages, two_profiles};

/// Topics whose names would mislead SQL patterns, prefix scans, or a
/// case-insensitive collation.
const TOPICS: &[&str] = &[
    "home",
    "home/",
    "home/a",
    "home/A",
    "home/a/b",
    "home//b",
    "home0",
    "homeassistant/x",
    "/",
    "/home",
    "%",
    "h_me/a",
    "Küche/Licht",
    "$SYS/broker/load",
    "\u{10FFFF}/x",
];

const PAYLOADS: &[&[u8]] = &[b"", b"21", b"Motion DETECTED", b"\xff\x00on", "caf\u{e9}".as_bytes()];

/// A repeatable, uneven mix: equal times, times that go backwards, retained
/// and duplicate flags, and both profiles.
fn traffic(count: u64) -> Vec<Delivery> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut pick = move |bound: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % bound as u64) as usize
    };
    (0..count)
        .map(|n| {
            let seconds = n as i64 / 3 - pick(20) as i64;
            let name = ["venice", "venice", "london"][pick(3)];
            let mut delivery = message(name, TOPICS[pick(TOPICS.len())], seconds, PAYLOADS[pick(PAYLOADS.len())]);
            delivery.retained = pick(4) == 0;
            delivery.dup = pick(5) == 0;
            delivery
        })
        .collect()
}

/// The stored deliveries of `venice` with their IDs, newest first.
struct Oracle(Vec<(i64, Delivery)>);

impl Oracle {
    fn of(mut stored: Vec<(i64, Delivery)>) -> Self {
        stored.retain(|(_, delivery)| delivery.profile == id("venice"));
        stored.reverse();
        Self(stored)
    }

    fn matching(&self, filter: &TopicFilter) -> Vec<&(i64, Delivery)> {
        self.0.iter().filter(|(_, delivery)| filter.matches(&delivery.topic)).collect()
    }

    fn between(&self, filter: &TopicFilter, since: i64, until: i64) -> Vec<&(i64, Delivery)> {
        let inside = |delivery: &Delivery| at(since) <= delivery.received_at && delivery.received_at < at(until);
        self.matching(filter).into_iter().filter(|(_, delivery)| inside(delivery)).collect()
    }

    /// Per topic in byte order: latest ID, count, latest live time.
    fn topics(&self, filter: &TopicFilter) -> BTreeMap<&str, (i64, u64, Option<Timestamp>)> {
        let mut topics: BTreeMap<&str, (i64, u64, Option<Timestamp>)> = BTreeMap::new();
        for (seq, delivery) in self.matching(filter) {
            let entry = topics.entry(delivery.topic.as_str()).or_insert((*seq, 0, None));
            entry.1 += 1;
            if !delivery.retained && entry.2.is_none() {
                entry.2 = Some(delivery.received_at);
            }
        }
        topics
    }
}

fn ids(found: &[&(i64, Delivery)]) -> Vec<i64> {
    found.iter().map(|(seq, _)| *seq).collect()
}

async fn store_traffic(store: &mut Store, count: u64) -> Oracle {
    let mut stored = Vec::new();
    for batch in traffic(count).chunks(37) {
        let ids = numbers(store.append(batch).await.unwrap());
        stored.extend(ids.into_iter().zip(batch.iter().cloned()));
    }
    Oracle::of(stored)
}

fn take(answer: Result<Answer<Page<Message>>, Error>) -> (Vec<Message>, Option<Cursor>) {
    let page = answer.unwrap().data;
    (page.items, page.next_cursor)
}

fn limit(limit: u32) -> Option<PageLimit> {
    Some(PageLimit::new(limit).unwrap())
}

async fn history(reader: &Reader, topic: &str, since: i64, until: i64, size: u32) -> Vec<Message> {
    let query = HistoryQuery {
        profile: id("venice"),
        topic: topic.parse().unwrap(),
        since: bound(since),
        until: bound(until),
        limit: limit(size),
        cursor: None,
    };
    let call = async |reader: &Reader, cursor| {
        take(reader.history(&HistoryQuery { cursor, ..query.clone() }, at(9_000)).await)
    };
    pages(reader, call).await.concat()
}

async fn latest(reader: &Reader, topics: &str, size: u32) -> Vec<Message> {
    let query =
        LatestQuery { profile: id("venice"), filter: filter(topics), limit: limit(size), cursor: None };
    let call = async |reader: &Reader, cursor| {
        take(reader.latest(&LatestQuery { cursor, ..query.clone() }, at(9_000)).await)
    };
    pages(reader, call).await.concat()
}

async fn topics(reader: &Reader, prefix: Option<&str>, size: u32) -> Vec<TopicSummary> {
    let query = TopicsQuery {
        profile: id("venice"),
        prefix: prefix.map(|prefix| TopicPrefix::new(prefix).unwrap()),
        depth: None,
        limit: limit(size),
        cursor: None,
    };
    let call = async |reader: &Reader, cursor| {
        let page = reader.topics(&TopicsQuery { cursor, ..query.clone() }, at(9_000)).await.unwrap().data.page;
        (page.items, page.next_cursor)
    };
    pages(reader, call).await.concat()
}

const FILTERS: &[&str] = &[
    "#", "home", "home/", "home/#", "home/+", "home/+/b", "+", "+/+", "/#", "%", "h_me/a", "$SYS/#",
    "homeassistant/#", "\u{10FFFF}/#", "nothing/here",
];

async fn history_equals_the_oracle(topic: &str) {
    let archive = Archive::new();
    let store = archive.open(&two_profiles(), 0).await;
    let deliveries = traffic(1_200);
    let oracle = Oracle::of(archive.fill(&deliveries).await.into_iter().zip(deliveries).collect());
    let reader = store.reader();
    for (since, until) in [(-100, 1_000), (100, 200), (150, 151), (500, 600)] {
        let expected = oracle.between(&filter(topic), since, until);
        for size in [1, 7, 200] {
            let found = history(&reader, topic, since, until, size).await;
            let case = format!("{topic} {since}..{until} by {size}");
            assert_eq!(numbers(found.iter().map(|m| m.seq)), ids(&expected), "{case}");
            for (message, (_, delivery)) in found.iter().zip(&expected) {
                assert_eq!(message.topic, delivery.topic, "{case}");
                assert_eq!(message.received_at, delivery.received_at, "{case}");
                assert_eq!((message.retained, message.dup), (delivery.retained, delivery.dup), "{case}");
                let view = observed_mqtt::model::PayloadView::new(&delivery.payload, 4096);
                assert_eq!(message.payload, view, "{case}");
            }
        }
    }
}

/// One test per topic, so that they run side by side.
macro_rules! histories {
    ($($name:ident: $topic:literal;)+) => {
        $(#[tokio::test]
        async fn $name() {
            history_equals_the_oracle($topic).await;
        })+

        #[test]
        fn every_topic_has_a_history_test() {
            assert_eq!([$($topic),+], TOPICS);
        }
    };
}

histories! {
    history_of_a_parent: "home";
    history_of_an_empty_last_level: "home/";
    history_of_a_child: "home/a";
    history_of_another_case: "home/A";
    history_of_a_grandchild: "home/a/b";
    history_of_an_empty_middle_level: "home//b";
    history_of_a_name_after_the_separator: "home0";
    history_of_a_longer_name: "homeassistant/x";
    history_of_two_empty_levels: "/";
    history_of_an_empty_first_level: "/home";
    history_of_a_percent_sign: "%";
    history_of_an_underscore: "h_me/a";
    history_of_a_letter_beyond_ascii: "Küche/Licht";
    history_of_a_system_topic: "$SYS/broker/load";
    history_of_the_last_character: "\u{10FFFF}/x";
}

#[tokio::test]
async fn an_export_pages_through_the_same_records() {
    let archive = Archive::new();
    let store = archive.open(&two_profiles(), 0).await;
    archive.fill(&traffic(1_200)).await;
    let reader = store.reader();
    let query = ExportQuery {
        profile: id("venice"),
        topic: "home/a".parse().unwrap(),
        since: bound(100),
        until: bound(200),
        limit: limit(200),
        cursor: None,
    };
    let (exported, _) = take(reader.export(&query, at(9_000)).await);
    assert!(!exported.is_empty());
    assert_eq!(exported, history(&reader, "home/a", 100, 200, 200).await);
}

#[tokio::test]
async fn topic_views_equal_the_oracle_for_every_filter() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let oracle = store_traffic(&mut store, 600).await;
    let reader = store.reader();
    for topics in FILTERS {
        let expected = oracle.topics(&filter(topics));
        for size in [1, 4, 200] {
            let found = latest(&reader, topics, size).await;
            let found: Vec<_> = found.iter().map(|m| (m.topic.as_str(), m.seq.get())).collect();
            let expected: Vec<_> = expected.iter().map(|(topic, (seq, _, _))| (*topic, *seq)).collect();
            assert_eq!(found, expected, "{topics} by {size}");
        }
    }
    let everything = oracle.0.iter().fold(BTreeMap::new(), |mut all, (_, delivery)| {
        all.extend(oracle.topics(&delivery.topic.clone().into()));
        all
    });
    for prefix in [None, Some("home"), Some("home/"), Some("%"), Some("h_"), Some("\u{10FFFF}"), Some("x")] {
        for size in [1, 4, 200] {
            let found = topics(&reader, prefix, size).await;
            let found: Vec<_> =
                found.iter().map(|t| (t.topic.as_str(), (t.last_seq.get(), t.count, t.last_live))).collect();
            let start = prefix.unwrap_or("");
            let expected: Vec<_> =
                everything.iter().map(|(t, s)| (*t, *s)).filter(|(t, _)| t.starts_with(start)).collect();
            assert_eq!(found, expected, "{prefix:?} by {size}");
        }
    }
}

#[tokio::test]
async fn statistics_equal_the_oracle_and_ignore_other_profiles() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let oracle = store_traffic(&mut store, 900).await;
    for topics in FILTERS {
        for (since, until) in [(-100, 1_000), (100, 200), (500, 600)] {
            let expected = oracle.between(&filter(topics), since, until);
            let query = StatsQuery {
                profile: id("venice"),
                filter: filter(topics),
                since: bound(since),
                until: bound(until),
                cursor: None,
            };
            let stats = store.reader().stats(&query, at(9_000)).await.unwrap().data;
            let sum = |of: fn(&Delivery) -> u64| expected.iter().map(|(_, delivery)| of(delivery)).sum::<u64>();
            let case = format!("{topics} {since}..{until}");
            assert_eq!(stats.messages, expected.len() as u64, "{case}");
            assert_eq!(stats.payload_bytes, sum(|d| d.payload.len() as u64), "{case}");
            assert_eq!((stats.retained, stats.duplicates), (sum(|d| d.retained.into()), sum(|d| d.dup.into())), "{case}");
            assert_eq!(stats.first_received, expected.iter().map(|(_, d)| d.received_at).min(), "{case}");
            assert_eq!(stats.last_received, expected.iter().map(|(_, d)| d.received_at).max(), "{case}");
            assert_eq!(stats.next_cursor, None, "{case}");
        }
    }
}

#[tokio::test]
async fn search_finds_literal_text_in_topics_and_payload_starts() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let late = [vec![b'.'; 4_094], b"needle".to_vec()].concat();
    let early = [vec![b'.'; 4_090], b"needle".to_vec()].concat();
    let batch = [
        message("venice", "home/Motion", 1, b"idle"),
        message("venice", "home/door", 2, b"MOTION now"),
        message("venice", "home/door", 3, b"closed"),
        message("venice", "binary", 4, b"motion\xff"),
        message("venice", "pattern", 5, b"100%_"),
        message("venice", "late", 6, &late),
        message("venice", "early", 7, &early),
        message("venice", "umlaut", 8, "\u{c4}rger".as_bytes()),
        message("london", "home/motion", 9, b"motion"),
    ];
    store.append(&batch).await.unwrap();
    let reader = store.reader();
    let search = async |text: &str, scope, since: Option<TimeBound>| {
        let query = SearchQuery {
            profile: id("venice"),
            query: text.into(),
            scope: Some(scope),
            since,
            until: None,
            limit: None,
            cursor: None,
        };
        let (found, next) = take(reader.search(&query, at(100)).await);
        assert_eq!(next, None);
        numbers(found.iter().map(|m| m.seq))
    };
    for (text, latest, all) in [
        ("motion", &[1][..], &[2, 1][..]),
        ("%_", &[5], &[5]),
        ("needle", &[7], &[7]),
        // Only ASCII letters ignore case.
        ("\u{e4}rger", &[], &[]),
        ("\u{c4}RGER", &[8], &[8]),
        ("absent", &[], &[]),
    ] {
        assert_eq!(search(text, SearchScope::Latest, None).await, latest, "{text}");
        assert_eq!(search(text, SearchScope::History, bound(0)).await, all, "{text}");
    }
    assert_eq!(search("motion", SearchScope::History, bound(2)).await, [2]);
}

/// Branches respect levels, so `home` never swallows `homeassistant`.
#[tokio::test]
async fn branches_total_the_topics_of_their_page() {
    let archive = Archive::new();
    let mut store = archive.open(&two_profiles(), 0).await;
    let batch: Vec<_> = ["home/a/x", "home/a/y", "home/a/y", "home/b/z", "homeassistant/x", "home"]
        .map(|topic| message("venice", topic, 1, b""))
        .to_vec();
    store.append(&batch).await.unwrap();
    let branches = async |prefix: Option<&str>, depth: Option<u32>, size| {
        let query = TopicsQuery {
            profile: id("venice"),
            prefix: prefix.map(|prefix| prefix.parse().unwrap()),
            depth: depth.map(|depth| observed_mqtt::wire::TopicDepth::new(depth).unwrap()),
            limit: limit(size),
            cursor: None,
        };
        let page = store.reader().topics(&query, at(10)).await.unwrap().data;
        let branches = page.branches.into_iter().map(|b| (b.prefix.to_string(), b.topics, b.messages));
        branches.collect::<Vec<_>>()
    };
    let owned = |list: &[(&str, u64, u64)]| -> Vec<(String, u64, u64)> {
        list.iter().map(|(prefix, topics, messages)| (prefix.to_string(), *topics, *messages)).collect()
    };
    assert_eq!(branches(None, None, 50).await, owned(&[("home/", 3, 4), ("homeassistant/", 1, 1)]));
    assert_eq!(branches(Some("home/"), None, 50).await, owned(&[("home/a/", 2, 3), ("home/b/", 1, 1)]));
    assert_eq!(branches(None, Some(2), 50).await, owned(&[("home/a/", 2, 3), ("home/b/", 1, 1)]));
    // "home" and "home/a/x" are the first two topics.
    assert_eq!(branches(None, None, 2).await, owned(&[("home/", 1, 1)]));
}

#[tokio::test]
async fn an_unknown_profile_is_an_error_and_an_unheard_topic_is_not() {
    let archive = Archive::new();
    let store = archive.open(&two_profiles(), 0).await;
    let query =
        LatestQuery { profile: id("paris"), filter: filter("#"), limit: None, cursor: None };
    let error = store.reader().latest(&query, at(1)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::ProfileUnknown);
    assert!(history(&store.reader(), "never/seen", 0, 10, 50).await.is_empty());
}
