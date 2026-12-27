//! Cursors, snapshots, and the limits that end a page early.

use std::time::Duration;

use observed_mqtt::config::Storage;
use observed_mqtt::model::{Cursor, Message, Page, Stats};
use observed_mqtt::store::Delivery;
use observed_mqtt::time::TimeBound;
use observed_mqtt::wire::{
    Envelope, ExportQuery, GapsQuery, HistoryQuery, LatestQuery, MAX_RESULT_BYTES, MessageQuery, PageLimit,
    RangeLength, SearchQuery, SearchScope, SilentQuery, StatsQuery, TopicsQuery,
};
use observed_mqtt::{ErrorCode, ErrorDetail, Violation};
use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use uuid::Uuid;

use crate::common::{
    Archive, at, bound, filter, id, message, numbers, pages, problem, profile, retained, two_profiles,
};

fn history(topic: &str, since: i64, limit: u32) -> HistoryQuery {
    HistoryQuery {
        profile: id("venice"),
        topic: topic.parse().unwrap(),
        since: bound(since),
        until: None,
        limit: Some(PageLimit::new(limit).unwrap()),
        cursor: None,
    }
}

fn latest(topics: &str, limit: u32) -> LatestQuery {
    LatestQuery {
        profile: id("venice"),
        filter: filter(topics),
        limit: Some(PageLimit::new(limit).unwrap()),
        cursor: None,
    }
}

fn seqs(page: &Page<Message>) -> Vec<i64> {
    numbers(page.items.iter().map(|message| message.seq))
}

fn readings(topic: &str, range: std::ops::Range<i64>) -> Vec<Delivery> {
    range.map(|n| message("venice", topic, n, n.to_string().as_bytes())).collect()
}

/// Messages stored between two pages change neither what remains nor what the
/// topic views count, and a relative window stays where it was.
#[tokio::test]
async fn later_pages_answer_from_the_first_pages_snapshot() {
    let archive = Archive::new();
    let mut store = archive.collecting(&two_profiles(), 0).await;
    let mut batch = readings("a", 1..5);
    batch.extend([message("venice", "b", 5, b"old"), message("venice", "c", 6, b"old")]);
    batch.push(retained(message("venice", "c", 7, b"old")));
    store.append(&batch).await.unwrap();
    let reader = store.reader();
    let relative = HistoryQuery { since: Some(TimeBound::Ago("9s".parse().unwrap())), ..history("a", 0, 2) };
    let first = reader.history(&relative, at(10)).await.unwrap().data;
    assert_eq!(seqs(&first), [4, 3]);
    let first_latest = reader.latest(&latest("#", 1), at(10)).await.unwrap().data;
    let topics = TopicsQuery {
        profile: id("venice"),
        prefix: None,
        depth: None,
        limit: Some(PageLimit::new(1).unwrap()),
        cursor: None,
    };
    let first_topics = reader.topics(&topics, at(10)).await.unwrap().data.page;

    let newer = [
        message("venice", "a", 8, b"new"),
        message("venice", "aa", 8, b"new topic"),
        message("venice", "b", 8, b"new"),
        message("venice", "c", 9, b"new"),
    ];
    store.append(&newer).await.unwrap();

    // An hour later, `9s` still means one second after the start.
    let rest = HistoryQuery { cursor: first.next_cursor, ..relative };
    assert_eq!(seqs(&reader.history(&rest, at(3_600)).await.unwrap().data), [2, 1]);
    let rest = LatestQuery { cursor: first_latest.next_cursor, ..latest("#", 50) };
    assert_eq!(seqs(&reader.latest(&rest, at(3_600)).await.unwrap().data), [5, 7]);
    let rest = TopicsQuery { cursor: first_topics.next_cursor, limit: None, ..topics };
    let rest = reader.topics(&rest, at(3_600)).await.unwrap().data.page;
    let summaries: Vec<_> =
        rest.items.iter().map(|t| (t.topic.as_str(), t.count, t.last_seq.get(), t.last_live)).collect();
    assert_eq!(summaries, [("b", 1, 5, Some(at(5))), ("c", 2, 7, Some(at(6)))]);
}

#[tokio::test]
async fn a_cursor_works_only_for_the_query_it_came_from() {
    let archive = Archive::new();
    let mut store = archive.collecting(&two_profiles(), 0).await;
    let mut batch = readings("a", 1..5);
    batch.extend((1..5).map(|n| message("london", "a", n, b"x")));
    store.append(&batch).await.unwrap();
    let reader = store.reader();
    let query = history("a", 0, 1);
    let cursor = reader.history(&query, at(10)).await.unwrap().data.next_cursor;
    assert!(cursor.is_some());
    let query = HistoryQuery { cursor: cursor.clone(), ..query };

    // The page size may change; nothing else may.
    let wider = HistoryQuery { limit: None, ..query.clone() };
    assert_eq!(seqs(&reader.history(&wider, at(10)).await.unwrap().data), [3, 2, 1]);
    for changed in [
        HistoryQuery { profile: id("london"), ..query.clone() },
        HistoryQuery { topic: "b".parse().unwrap(), ..query.clone() },
        HistoryQuery { since: bound(1), ..query.clone() },
        HistoryQuery { until: bound(5), ..query.clone() },
    ] {
        let error = reader.history(&changed, at(10)).await.unwrap_err();
        assert_eq!(error.code(), ErrorCode::CursorInvalid);
        let field = Some("args.cursor".to_string());
        assert_eq!(error.detail(), Some(&ErrorDetail::Request { field, violation: Violation::CursorScope }));
    }
    let HistoryQuery { profile, topic, since, until, limit, cursor } = query;
    let export = ExportQuery { profile, topic, since, until, limit, cursor };
    assert_eq!(reader.export(&export, at(10)).await.unwrap_err().code(), ErrorCode::CursorInvalid);
}

#[tokio::test]
async fn a_damaged_or_edited_cursor_is_refused() {
    let archive = Archive::new();
    let mut store = archive.collecting(&two_profiles(), 0).await;
    store.append(&readings("a", 1..5)).await.unwrap();
    let reader = store.reader();
    let query = history("a", 0, 1);
    let cursor = reader.history(&query, at(10)).await.unwrap().data.next_cursor.unwrap();
    let json = String::from_utf8(URL_SAFE_NO_PAD.decode(cursor.as_str()).unwrap()).unwrap();
    let ask = async |cursor: Cursor| {
        let query = HistoryQuery { cursor: Some(cursor), ..query.clone() };
        reader.history(&query, at(10)).await.map_err(|error| error.code())
    };
    let edit = |from: &str, to: &str| {
        assert!(json.contains(from), "{json} has no {from}");
        Cursor::new(URL_SAFE_NO_PAD.encode(json.replacen(from, to, 1))).unwrap()
    };
    // The control: the same steps without an edit work.
    assert!(ask(edit("\"v\":1", "\"v\":1")).await.is_ok());
    for (from, to) in [
        ("\"v\":1", "\"v\":2"),
        ("\"high\":4", "\"high\":5"),
        ("\"high\":4", "\"high\":-1"),
        ("\"high\":4", "\"high\":4,\"high\":4"),
        ("\"high\":4", "\"high\":\"4\""),
        ("\"high\":4,", ""),
        ("\"epoch\":0", "\"epoch\":1"),
        ("\"epoch\":0", "\"epoch\":0,\"extra\":0"),
        ("\"next\":3", "\"next\":null"),
        ("\"w\":[", "\"w\":null,\"x\":["),
        ("\"at\":", "\"at\":99"),
    ] {
        assert_eq!(ask(edit(from, to)).await.unwrap_err(), ErrorCode::CursorInvalid, "{from} -> {to}");
    }
    let whole = cursor.as_str();
    for damaged in [&whole[..whole.len() / 2], "AAAA", "."] {
        assert_eq!(ask(Cursor::new(damaged).unwrap()).await.unwrap_err(), ErrorCode::CursorInvalid);
    }
}

/// Pruning ends a query only if it could have removed something the rest of
/// the query needs.
#[tokio::test]
async fn a_cursor_expires_when_a_prune_reaches_its_results() {
    let archive = Archive::with(Storage { retention_days: 1, ..Storage::default() });
    let mut store = archive.collecting(&two_profiles(), 0).await;
    let mut batch = vec![message("venice", "old", 1, b"x"), message("venice", "old", 5, b"x")];
    batch.extend(readings("a", 100..104));
    store.append(&batch).await.unwrap();
    let reader = store.reader();
    let now = at(200);
    let recent = reader.history(&history("a", 50, 1), now).await.unwrap().data.next_cursor;
    let early = reader.history(&history("a", 5, 1), now).await.unwrap().data.next_cursor;
    let views = reader.latest(&latest("#", 1), now).await.unwrap().data.next_cursor;
    let gaps = GapsQuery {
        profile: id("venice"),
        since: bound(-1),
        until: None,
        limit: Some(PageLimit::new(1).unwrap()),
        cursor: None,
    };
    let interruptions = reader.gaps(&gaps, now).await.unwrap().data.next_cursor;
    assert!([&recent, &early, &views, &interruptions].iter().all(|cursor| cursor.is_some()));

    let day = 86_400;
    let mut expect = async |seconds, live: [bool; 3]| {
        while store.prune(at(seconds)).await.unwrap().more {}
        let outcomes = [
            reader.history(&HistoryQuery { cursor: recent.clone(), ..history("a", 50, 1) }, now).await.err(),
            reader.history(&HistoryQuery { cursor: early.clone(), ..history("a", 5, 1) }, now).await.err(),
            reader.latest(&LatestQuery { cursor: views.clone(), ..latest("#", 1) }, now).await.err(),
        ];
        for (error, live) in outcomes.into_iter().zip(live) {
            assert_eq!(error.as_ref().map(|error| error.code()), (!live).then_some(ErrorCode::CursorExpired));
            if let Some(error) = error {
                assert_eq!(error.detail(), Some(&ErrorDetail::Profile { profile: id("venice") }));
            }
        }
        reader.gaps(&GapsQuery { cursor: interruptions.clone(), ..gaps.clone() }, now).await.unwrap();
    };
    expect(day, [true, true, true]).await;
    // Removes only the message at 1, before both windows.
    expect(day + 2, [true, true, false]).await;
    // Removes the message at 5, inside the earlier window.
    expect(day + 6, [true, false, false]).await;
    expect(day + 101, [false, false, false]).await;
}

/// 2,000 candidates end a page even when nothing matched, and the cursor goes
/// on from there.
#[tokio::test]
async fn a_long_scan_returns_empty_pages_that_still_advance() {
    let archive = Archive::new();
    let store = archive.collecting(&two_profiles(), 0).await;
    let mut batch = vec![message("venice", "x/needle", 0, b"")];
    batch.extend((0..4_500).map(|n| message("venice", &format!("x/{n:04}"), 1, b"")));
    archive.fill(&batch).await;
    let reader = store.reader();
    let sizes = |pages: &[Vec<i64>]| pages.iter().map(Vec::len).collect::<Vec<_>>();

    let query = SearchQuery {
        profile: id("venice"),
        query: "needle".into(),
        scope: Some(SearchScope::History),
        since: bound(0),
        until: None,
        limit: None,
        cursor: None,
    };
    let found = pages(&reader, async |reader, cursor| {
        let page = reader.search(&SearchQuery { cursor, ..query.clone() }, at(10)).await.unwrap().data;
        (seqs(&page), page.next_cursor)
    });
    assert_eq!(sizes(&found.await), [0, 0, 1]);

    let found = pages(&reader, async |reader, cursor| {
        let query = LatestQuery { cursor, ..latest("+/needle", 50) };
        let page = reader.latest(&query, at(10)).await.unwrap().data;
        (seqs(&page), page.next_cursor)
    });
    assert_eq!(sizes(&found.await), [0, 0, 1]);
}

/// Totals grow from page to page, and the last page has them all.
#[tokio::test]
async fn statistics_accumulate_across_pages() {
    let archive = Archive::new();
    let store = archive.collecting(&two_profiles(), 0).await;
    // One topic too large for a page, then many small ones.
    let mut batch: Vec<_> = (0..2_500).map(|n| message("venice", "a/busy", n % 60, b"12")).collect();
    batch.extend((0..1_000).map(|n| message("venice", &format!("a/{n:04}"), 30, b"1")));
    archive.fill(&batch).await;
    let query = StatsQuery {
        profile: id("venice"),
        filter: filter("a/#"),
        since: bound(0),
        until: bound(60),
        cursor: None,
    };
    let found: Vec<Stats> = pages(&store.reader(), async |reader, cursor| {
        let stats = reader.stats(&StatsQuery { cursor, ..query.clone() }, at(60)).await.unwrap().data;
        (stats.clone(), stats.next_cursor)
    })
    .await;
    assert!(found.len() > 1);
    assert!(found.windows(2).all(|pair| pair[0].messages < pair[1].messages));
    let last = found.last().unwrap();
    assert_eq!((last.messages, last.payload_bytes), (3_500, 6_000));
    assert_eq!((last.first_received, last.last_received), (Some(at(0)), Some(at(59))));
}

#[tokio::test]
async fn a_page_ends_before_the_encoded_size_limit() {
    let archive = Archive::new();
    let mut store = archive.collecting(&two_profiles(), 0).await;
    // Control characters take six bytes each in JSON.
    let payload = [1_u8; 4_096];
    let batch: Vec<_> = (0..100).map(|n| message("venice", "a", n, &payload)).collect();
    store.append(&batch).await.unwrap();
    let found = pages(&store.reader(), async |reader, cursor| {
        let page =
            reader.history(&HistoryQuery { cursor, ..history("a", 0, 200) }, at(200)).await.unwrap().data;
        let ids = seqs(&page);
        let next = page.next_cursor.clone();
        let reply = Envelope { request_id: Uuid::nil(), outcome: Ok(page), warnings: vec![] };
        let size = reply.encode().unwrap().len();
        assert!(size <= MAX_RESULT_BYTES, "{size}");
        assert!(next.is_none() || size > MAX_RESULT_BYTES * 9 / 10, "{size}");
        (ids, next)
    })
    .await;
    assert!(found.len() > 1);
    assert_eq!(found.concat(), (1..=100).rev().collect::<Vec<_>>());
}

/// The largest topics the protocol allows still page, cursor included.
#[tokio::test]
async fn the_longest_topics_fit_and_an_unrepresentable_one_is_named() {
    let archive = Archive::new();
    let mut store = archive.collecting(&two_profiles(), 0).await;
    let batch: Vec<_> =
        (0..6).map(|n| message("venice", &format!("a/{n}{}", "x".repeat(65_000)), 1, b"")).collect();
    let hostile = message("venice", &format!("b/{}", "\u{1}".repeat(65_533)), 1, &[1; 4_096]);
    store.append(&batch).await.unwrap();
    let id_of_hostile = store.append(&[hostile]).await.unwrap()[0];
    let reader = store.reader();
    let topics = TopicsQuery {
        profile: id("venice"),
        prefix: Some("a/".parse().unwrap()),
        depth: None,
        limit: None,
        cursor: None,
    };
    let found = pages(&reader, async |reader, cursor| {
        let page = reader.topics(&TopicsQuery { cursor, ..topics.clone() }, at(9)).await.unwrap().data;
        let (count, next) = (page.page.items.len(), page.page.next_cursor.clone());
        let reply = Envelope { request_id: Uuid::nil(), outcome: Ok(page), warnings: vec![] };
        assert!(reply.encode().unwrap().len() <= MAX_RESULT_BYTES);
        (count, next)
    })
    .await;
    assert_eq!(found.iter().sum::<usize>(), 6);

    let error = reader.latest(&latest("b/#", 50), at(9)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::LimitExceeded);
    let detail = ErrorDetail::Message { profile: id("venice"), id: id_of_hostile };
    assert_eq!(error.detail(), Some(&detail));
    // It is still available on its own.
    let query = MessageQuery { profile: id("venice"), id: id_of_hostile, offset: None, length: None };
    assert_eq!(reader.message(&query).await.unwrap().data.message.payload.bytes, 4_096);
}

/// With no time at all, a page still returns the row it managed to read. Only a
/// query that cannot reach its first row fails.
#[tokio::test]
async fn running_out_of_time_shortens_a_page_or_reports_a_timeout() {
    let mut archive = Archive::new();
    archive.options.query_budget = Duration::ZERO;
    let store = archive.collecting(&two_profiles(), 0).await;
    let mut batch = readings("a", 1..5);
    // Finding that none of these is live takes a walk through all of them.
    batch.extend((0..3_000).map(|n| retained(message("venice", "replayed", n % 9, b""))));
    archive.fill(&batch).await;
    let reader = store.reader();
    let found = pages(&reader, async |reader, cursor| {
        let page =
            reader.history(&HistoryQuery { cursor, ..history("a", 0, 200) }, at(10)).await.unwrap().data;
        (seqs(&page), page.next_cursor)
    })
    .await;
    assert_eq!(found.concat(), [4, 3, 2, 1]);
    assert!(found.len() >= 4, "{found:?}");

    let query = SilentQuery {
        profile: id("venice"),
        filter: filter("replayed"),
        since: bound(9).unwrap(),
        until: None,
        limit: None,
        cursor: None,
    };
    let error = reader.silent(&query, at(10)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::QueryTimeout);
    // The connection is not left in a state that interrupts the next caller.
    assert_eq!(reader.history(&history("a", 0, 1), at(10)).await.unwrap().data.items.len(), 1);
}

#[tokio::test]
async fn a_payload_is_read_in_ranges_that_reassemble_exactly() {
    let archive = Archive::new();
    let mut store = archive.collecting(&two_profiles(), 0).await;
    let payload: Vec<u8> = (0..300_000_u32).map(|n| (n * 7 % 251) as u8).collect();
    let ids = store.append(&[message("venice", "a", 1, &payload), message("venice", "a", 2, b"")]).await.unwrap();
    let reader = store.reader();
    let get = async |seq, offset, length: Option<u32>| {
        let length = length.map(|length| RangeLength::new(length).unwrap());
        reader.message(&MessageQuery { profile: id("venice"), id: seq, offset, length }).await
    };
    let (mut bytes, mut next) = (Vec::new(), Some(0));
    while let Some(offset) = next {
        let range = get(ids[0], Some(offset), None).await.unwrap().data.range.unwrap();
        assert_eq!(range.offset, offset);
        bytes.extend(STANDARD.decode(&range.payload_b64).unwrap());
        next = range.next_offset;
    }
    assert!(bytes == payload);

    let middle = get(ids[0], Some(10), Some(3)).await.unwrap().data.range.unwrap();
    assert_eq!((middle.payload_b64, middle.next_offset), (STANDARD.encode(&payload[10..13]), Some(13)));
    let end = get(ids[0], Some(300_000), None).await.unwrap().data.range.unwrap();
    assert_eq!((end.payload_b64.as_str(), end.next_offset), ("", None));
    let empty = get(ids[1], Some(0), None).await.unwrap().data.range.unwrap();
    assert_eq!((empty.payload_b64.as_str(), empty.next_offset), ("", None));
    for offset in [300_001, u64::MAX] {
        let error = get(ids[0], Some(offset), None).await.unwrap_err();
        let violation = Violation::OutOfRange { min: 0, max: 300_000 };
        let field = Some("args.offset".to_string());
        assert_eq!(error.detail(), Some(&ErrorDetail::Request { field, violation }));
    }
    assert_eq!(get(ids[1], None, None).await.unwrap().data.range, None);
}

#[tokio::test]
async fn an_empty_window_names_the_argument_at_fault() {
    let archive = Archive::new();
    let store = archive.collecting(&two_profiles(), 0).await;
    let field = async |since, until| {
        let query = HistoryQuery { since: bound(since), until, ..history("a", 0, 1) };
        let error = store.reader().history(&query, at(100)).await.unwrap_err();
        match error.detail() {
            Some(ErrorDetail::Request { field, violation: Violation::TimeOrder }) => field.clone().unwrap(),
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(field(50, bound(50)).await, "args.until");
    assert_eq!(field(101, None).await, "args.since");
}

#[tokio::test]
async fn a_reader_fails_with_a_typed_error_once_the_store_is_closed() {
    let archive = Archive::new();
    let store = archive.open(&[profile("venice", &["#"])], 0).await;
    let reader = store.reader();
    store.close(at(1)).await.unwrap();
    let error = reader.history(&history("a", 0, 1), at(2)).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::StorageFailed);
    assert!(problem(&error).is_some());
}
