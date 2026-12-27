//! Topic matching runs once per delivery and once per scanned row.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use observed_mqtt::topic::{TopicFilter, TopicName};

fn topic_matching(c: &mut Criterion) {
    let topic = TopicName::new("homeassistant/sensor/kitchen/temperature/state").unwrap();
    let mut group = c.benchmark_group("topic_matching");
    for (name, filter) in [
        ("exact", "homeassistant/sensor/kitchen/temperature/state"),
        ("single_level", "homeassistant/+/+/+/state"),
        ("multi_level", "homeassistant/#"),
        ("early_mismatch", "zigbee2mqtt/#"),
    ] {
        let filter = TopicFilter::new(filter).unwrap();
        group.bench_function(name, |b| b.iter(|| black_box(&filter).matches(black_box(&topic))));
    }
    group.finish();

    let subscribed = TopicFilter::new("homeassistant/#").unwrap();
    let requested = TopicFilter::new("homeassistant/sensor/+/temperature/#").unwrap();
    c.bench_function("filter_coverage", |b| {
        b.iter(|| black_box(&subscribed).covers(black_box(&requested)));
    });
}

criterion_group!(benches, topic_matching);
criterion_main!(benches);
