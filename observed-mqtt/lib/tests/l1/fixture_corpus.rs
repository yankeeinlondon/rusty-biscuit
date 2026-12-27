//! The two-broker corpus that later storage, IPC, and front-end tests share.
//! These checks keep the cases it exists for from being edited away.

use observed_mqtt::model::{Grant, PayloadView};
use observed_mqtt::profile::Qos;
use observed_mqtt::time::TimeWindow;

use crate::corpus::{Corpus, Delivery, ProfileCase};

#[test]
fn the_corpus_holds_every_case_it_was_built_for() {
    let corpus: Corpus = serde_json::from_str(include_str!("../fixtures/two_profiles.json")).unwrap();
    let [venice, london] = &corpus.profiles[..] else { panic!("expected two profiles") };
    let kitchen = |profile: &ProfileCase| -> Vec<&Delivery> {
        let wanted = |d: &&Delivery| d.profile == profile.id && d.topic.as_str() == "zigbee2mqtt/kitchen";
        corpus.deliveries.iter().filter(wanted).collect()
    };

    // One topic on both brokers, with different bytes.
    let (venetian, londoner) = (kitchen(venice), kitchen(london));
    assert_ne!(venetian[0].payload(), londoner[0].payload());
    // A binary payload and an empty one.
    assert!(std::str::from_utf8(&londoner[0].payload()).is_err());
    assert_eq!(PayloadView::new(&londoner[1].payload(), 4096).bytes, 0);
    assert_eq!(londoner[1].qos, Qos::AtMostOnce);

    // A device heard from only through retained replay.
    let garage: Vec<_> =
        corpus.deliveries.iter().filter(|d| d.topic.as_str() == "zigbee2mqtt/garage").collect();
    assert!(!garage.is_empty() && garage.iter().all(|d| d.retained));

    // `#` refused beside an accepted sibling that still matches every topic.
    let grants: Vec<_> = venice.subscriptions.iter().map(|s| (s.filter.as_str(), s.grant)).collect();
    assert!(grants.contains(&("#", Grant::Refused { reason_code: 128 })));
    let accepted = &venice.subscriptions[0];
    assert_eq!(accepted.grant, Grant::Granted { qos: Qos::AtLeastOnce });
    assert!(corpus.deliveries.iter().all(|d| accepted.filter.matches(&d.topic)));

    // The outage falls between two readings, and the second is a redelivery.
    let gap = &venice.gaps[0];
    let outage = TimeWindow { since: gap.start, until: gap.end.unwrap() };
    assert!(venetian[0].received_at < outage.since && venetian[1].received_at > outage.until);
    assert!(venetian[1].dup);
    assert!(venetian.iter().all(|d| !outage.contains(d.received_at)));
    assert!(london.gaps.is_empty());
}
