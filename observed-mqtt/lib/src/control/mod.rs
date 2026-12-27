//! What a request would change, and the durable record of it.

pub(crate) mod receipt;

use crate::profile::{ProfileId, Qos};
use crate::topic::TopicName;
use crate::wire::{Operation, Request};

/// A change to one profile, without the payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Mutation {
    pub action: Operation,
    pub profile: ProfileId,
    /// `None` for a change to the connection.
    pub message: Option<Target>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub topic: TopicName,
    pub qos: Qos,
    pub retained: bool,
}

impl Mutation {
    /// `None` for a request that does not change a profile.
    pub fn of(request: &Request) -> Option<Self> {
        let (profile, message) = match request {
            Request::Connect(session) | Request::Disconnect(session) => (&session.profile, None),
            Request::Publish(publish) => {
                let target = Target {
                    topic: publish.topic.clone(),
                    qos: publish.qos.unwrap_or_default(),
                    retained: publish.retain.unwrap_or_default(),
                };
                (&publish.profile, Some(target))
            }
            Request::ClearRetained(clear) => {
                let target =
                    Target { topic: clear.topic.clone(), qos: Qos::AtLeastOnce, retained: true };
                (&clear.profile, Some(target))
            }
            _ => return None,
        };
        Some(Self { action: request.operation(), profile: profile.clone(), message })
    }
}
