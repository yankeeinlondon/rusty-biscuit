use observed_mqtt::Violation;
use observed_mqtt::time::{QueryDuration, TimeBound, TimeWindow, Timestamp};

fn at(value: &str) -> Timestamp {
    value.parse().expect(value)
}

fn bound(value: &str) -> TimeBound {
    value.parse().expect(value)
}

#[test]
fn a_timestamp_is_utc_with_six_digits() {
    for (written, rendered) in [
        ("2026-12-24T02:15:03.1Z", "2026-12-24T02:15:03.100000Z"),
        ("2026-12-24T03:15:03+01:00", "2026-12-24T02:15:03.000000Z"),
        ("1969-12-31T23:59:59.999999Z", "1969-12-31T23:59:59.999999Z"),
        ("2026-12-24T02:15:03.1234569Z", "2026-12-24T02:15:03.123456Z"),
    ] {
        let parsed = at(written);
        assert_eq!(parsed.to_string(), rendered);
        assert_eq!(Timestamp::from_micros(parsed.as_micros()), Some(parsed));
    }
    for written in ["2026-12-24T02:15:03", "2026-12-24", "", "yesterday"] {
        assert_eq!(written.parse::<Timestamp>(), Err(Violation::Timestamp), "{written}");
    }
    assert_eq!(Timestamp::from_micros(i64::MAX), None);
}

#[test]
fn a_duration_is_a_positive_whole_number_with_a_unit() {
    for (written, seconds) in [("45s", 45), ("15m", 900), ("6h", 21_600), ("30d", 2_592_000)] {
        assert_eq!(written.parse::<QueryDuration>().unwrap().as_secs(), seconds);
    }
    for written in ["", "m", "0m", "-1m", "+1m", "1.5h", "15", "15M", "1w", "1 m", "99999999999s", "5é"] {
        assert_eq!(written.parse::<QueryDuration>(), Err(Violation::Duration), "{written}");
        assert_eq!(written.parse::<TimeBound>(), Err(Violation::TimeBound), "{written}");
    }
}

#[test]
fn a_window_includes_its_start_and_excludes_its_end() {
    let now = at("2026-12-24T12:00:00Z");
    let window = TimeWindow::resolve(bound("1h"), None, now).unwrap();
    assert_eq!((window.since, window.until), (at("2026-12-24T11:00:00Z"), now));
    assert!(window.contains(window.since));
    assert!(window.contains(at("2026-12-24T11:59:59.999999Z")));
    assert!(!window.contains(now));
}

#[test]
fn an_empty_or_unrepresentable_window_is_refused() {
    let now = at("2026-12-24T12:00:00Z");
    let resolve = |since, until| TimeWindow::resolve(bound(since), Some(bound(until)), now);
    assert_eq!(resolve("1h", "1h"), Err(Violation::TimeOrder));
    assert_eq!(resolve("1h", "2h"), Err(Violation::TimeOrder));
    assert_eq!(resolve("4000000000d", "1h"), Err(Violation::TimeBound));
}
