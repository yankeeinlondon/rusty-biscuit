//! Storing a batch, and the two queries people repeat most, on an archive with
//! 100 topics and 20,000 messages.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use observed_mqtt::config::{Config, Storage};
use observed_mqtt::model::ConnectionGeneration;
use observed_mqtt::store::{Delivery, Options, Store, StoredProperties};
use observed_mqtt::time::Timestamp;
use observed_mqtt::topic::TopicFilter;
use observed_mqtt::wire::{HistoryQuery, LatestQuery};

const CONFIG: &str = include_str!("../../deploy/config.example.toml");
const START_US: i64 = 1_766_000_000_000_000;

fn at(offset: i64) -> Timestamp {
    Timestamp::from_micros(START_US + offset).unwrap()
}

fn batch(config: &Config, generation: ConnectionGeneration, first: i64) -> Vec<Delivery> {
    (first..first + 100)
        .map(|n| Delivery {
            profile: config.profiles[0].id.clone(),
            generation,
            topic: format!("zigbee2mqtt/device-{:02}", n % 100).parse().unwrap(),
            received_at: at(n * 10_000),
            qos: Default::default(),
            retained: false,
            dup: false,
            payload: vec![b'x'; 256],
            properties: StoredProperties::default(),
        })
        .collect()
}

fn storage(c: &mut Criterion) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, CONFIG).unwrap();
    let config = Config::load(&path).unwrap();
    let profile = config.profiles[0].id.clone();
    let filter: TopicFilter = "zigbee2mqtt/#".parse().unwrap();

    let (mut store, generation) = runtime.block_on(async {
        let options = Options::new(Storage::default());
        let mut store =
            Store::open(&dir.path().join("data"), options, &config.profiles, at(0)).await.unwrap();
        let generation = store.connected(&profile, std::slice::from_ref(&filter), at(0)).await.unwrap();
        for first in (0..20_000).step_by(100) {
            store.append(&batch(&config, generation, first)).await.unwrap();
        }
        (store, generation)
    });
    let reader = store.reader();
    let now = at(20_000 * 10_000);

    let mut group = c.benchmark_group("storage");
    let next = batch(&config, generation, 20_000);
    group.bench_function("append_100", |b| {
        b.iter(|| runtime.block_on(store.append(black_box(&next))).unwrap());
    });
    let history = HistoryQuery {
        profile: profile.clone(),
        topic: "zigbee2mqtt/device-07".parse().unwrap(),
        since: None,
        until: None,
        limit: None,
        cursor: None,
    };
    group.bench_function("history_50", |b| {
        b.iter(|| runtime.block_on(reader.history(black_box(&history), now)).unwrap());
    });
    let latest = LatestQuery { profile, filter, limit: None, cursor: None };
    group.bench_function("latest_50", |b| {
        b.iter(|| runtime.block_on(reader.latest(black_box(&latest), now)).unwrap());
    });
    group.finish();
}

criterion_group!(benches, storage);
criterion_main!(benches);
