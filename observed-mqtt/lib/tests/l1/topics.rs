use observed_mqtt::Violation;
use observed_mqtt::topic::{MAX_TOPIC_BYTES, TopicFilter, TopicName, TopicPrefix};

fn filter(value: &str) -> TopicFilter {
    TopicFilter::new(value).unwrap_or_else(|error| panic!("{value:?}: {error}"))
}

fn matches(pattern: &str, topic: &str) -> bool {
    filter(pattern).matches(&TopicName::new(topic).expect(topic))
}

#[test]
fn a_filter_matches_whole_levels_only() {
    for (pattern, topic) in [
        ("home/kitchen", "home/kitchen"),
        ("home/+", "home/kitchen"),
        ("home/+", "home/"),
        ("+/kitchen", "/kitchen"),
        ("+/+", "/"),
        ("a/+/c", "a//c"),
        ("home/#", "home"),
        ("home/#", "home/"),
        ("home/#", "home/kitchen/light"),
        ("#", "home"),
        ("#", "/"),
        ("a//b", "a//b"),
        ("Küche/+", "Küche/Licht 1"),
        ("$SYS/#", "$SYS/broker"),
        ("home/#", "home/$private"),
    ] {
        assert!(matches(pattern, topic), "{pattern} should match {topic}");
    }
    for (pattern, topic) in [
        ("home/kitchen", "home/Kitchen"),
        ("home/+", "home"),
        ("home/+", "home/kitchen/light"),
        ("home/#", "homely"),
        ("+", "/kitchen"),
        ("a/b", "a//b"),
        ("home/kitchen", "home/kitchen/"),
        ("#", "$SYS/broker"),
        ("+/broker", "$SYS/broker"),
        // SQL pattern characters are ordinary text.
        ("home/%", "home/kitchen"),
        ("home/_", "home/k"),
    ] {
        assert!(!matches(pattern, topic), "{pattern} should not match {topic}");
    }
}

#[test]
fn a_filter_covers_another_only_when_it_matches_all_of_it() {
    for (subscribed, requested) in [
        ("zigbee2mqtt/#", "zigbee2mqtt/+"),
        ("zigbee2mqtt/#", "zigbee2mqtt"),
        ("zigbee2mqtt/#", "zigbee2mqtt/#"),
        ("#", "+/a/#"),
        ("#", "#"),
        ("+/#", "#"),
        ("+/#", "a/#"),
        ("a/+/c", "a/b/c"),
        ("$SYS/#", "$SYS/+"),
    ] {
        assert!(filter(subscribed).covers(&filter(requested)), "{subscribed} should cover {requested}");
    }
    for (subscribed, requested) in [
        ("zigbee2mqtt/+", "zigbee2mqtt/#"),
        ("home/kitchen", "home/#"),
        ("a/+/#", "a/#"),
        ("+/+/#", "#"),
        ("a/b", "a/+"),
        ("+", "#"),
        ("#", "$SYS/#"),
        ("+/broker", "$SYS/broker"),
    ] {
        assert!(!filter(subscribed).covers(&filter(requested)), "{subscribed} should not cover {requested}");
    }
}

/// `covers` and `overlaps` against their definitions: over every topic of up
/// to four levels from a small alphabet, a covering filter matches whatever
/// the other does, and overlapping filters both match some topic.
#[test]
fn coverage_and_overlap_agree_with_matching_over_an_exhaustive_small_universe() {
    fn extend(shorter: &[String], levels: &[&str]) -> Vec<String> {
        shorter.iter().flat_map(|head| levels.iter().map(move |level| format!("{head}/{level}"))).collect()
    }
    // `z` appears in no filter, so it stands for every other level.
    let mut topics: Vec<String> = ["a", "$s", "z"].map(String::from).to_vec();
    let mut filters: Vec<String> = ["a", "$s", "+", "#"].map(String::from).to_vec();
    for _ in 0..3 {
        topics.extend(extend(&topics, &["a", "", "z"]));
        topics.sort();
        topics.dedup();
    }
    for _ in 0..2 {
        let open: Vec<String> = filters.iter().filter(|f| !f.ends_with('#')).cloned().collect();
        filters.extend(extend(&open, &["a", "", "+", "#"]));
        filters.sort();
        filters.dedup();
    }
    let topics: Vec<TopicName> = topics.into_iter().map(|topic| TopicName::new(topic).unwrap()).collect();
    let filters: Vec<TopicFilter> = filters.iter().map(|text| filter(text)).collect();
    let matched: Vec<Vec<bool>> = filters
        .iter()
        .map(|filter| topics.iter().map(|topic| filter.matches(topic)).collect())
        .collect();
    for (own, own_matches) in filters.iter().zip(&matched) {
        for (requested, requested_matches) in filters.iter().zip(&matched) {
            let includes_all = requested_matches.iter().zip(own_matches).all(|(theirs, ours)| !theirs || *ours);
            assert_eq!(own.covers(requested), includes_all, "{own} covers {requested}");
            let shares_one = requested_matches.iter().zip(own_matches).any(|(theirs, ours)| *theirs && *ours);
            assert_eq!(own.overlaps(requested), shares_one, "{own} overlaps {requested}");
        }
    }
}

#[test]
fn an_invalid_filter_names_its_rule() {
    let too_long = "a".repeat(MAX_TOPIC_BYTES + 1);
    for (value, expected) in [
        ("", Violation::FilterEmpty),
        ("a\0b", Violation::FilterNul),
        ("home/#/light", Violation::FilterMultiLevel),
        ("home#", Violation::FilterMultiLevel),
        ("home/kit+", Violation::FilterSingleLevel),
        ("$share/group/home/#", Violation::FilterExtension),
        ("$exclusive/home", Violation::FilterExtension),
        (too_long.as_str(), Violation::FilterTooLong),
    ] {
        assert_eq!(TopicFilter::new(value), Err(expected));
    }
    assert!(TopicFilter::new("a".repeat(MAX_TOPIC_BYTES)).is_ok());
}

#[test]
fn a_topic_or_prefix_rejects_wildcards_and_keeps_everything_else() {
    let too_long = "é".repeat(MAX_TOPIC_BYTES / 2 + 1);
    for (value, expected) in [
        ("", Violation::TopicEmpty),
        ("a\0", Violation::TopicNul),
        ("home/+", Violation::TopicWildcard),
        ("home/#", Violation::TopicWildcard),
        (too_long.as_str(), Violation::TopicTooLong),
    ] {
        assert_eq!(TopicName::new(value), Err(expected.clone()));
        assert_eq!(TopicPrefix::new(value), Err(expected));
    }
    for value in ["/", " a /B//", "%_"] {
        assert_eq!(TopicName::new(value).unwrap().as_str(), value);
    }
}

#[test]
fn the_literal_prefix_never_excludes_a_match() {
    for (pattern, prefix) in [
        ("home/kitchen", "home/kitchen"),
        ("home/#", "home"),
        ("home/+/light", "home/"),
        ("#", ""),
        ("/#", ""),
        ("+", ""),
    ] {
        assert_eq!(filter(pattern).literal_prefix(), prefix, "{pattern}");
    }
}
