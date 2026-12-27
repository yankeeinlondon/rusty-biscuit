//! The types of `tests/fixtures/two_profiles.json`, for every test binary. Each
//! test includes the file itself, so that CI maps an edit of it to that test.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use observed_mqtt::model::{FilterStatus, Gap};
use observed_mqtt::profile::{ProfileId, Qos};
use observed_mqtt::time::Timestamp;
use observed_mqtt::topic::TopicName;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Corpus {
    pub profiles: Vec<ProfileCase>,
    pub deliveries: Vec<Delivery>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileCase {
    pub id: ProfileId,
    pub subscriptions: Vec<FilterStatus>,
    pub gaps: Vec<Gap>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delivery {
    pub profile: ProfileId,
    pub topic: TopicName,
    pub received_at: Timestamp,
    pub qos: Qos,
    pub retained: bool,
    pub dup: bool,
    pub payload_b64: String,
}

impl Delivery {
    pub fn payload(&self) -> Vec<u8> {
        STANDARD.decode(&self.payload_b64).expect("fixture base64")
    }
}
