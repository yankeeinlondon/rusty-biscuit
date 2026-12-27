//! MQTT 5.

use std::sync::Arc;

use mqtt5::mqttbytes::{Error as CodecError, QoS};
use mqtt5::mqttbytes::v5::{ConnAck, PubAckReason};
use mqtt5::{
    AckMode, AsyncClient, Broker, ConnectReturnCode, ConnectionError, Event as Raw, EventLoop,
    IncomingPacketSizeLimit, MqttOptions, NetworkOptions, Outgoing as Sent, Packet, PublishNotice,
    PublishOptions, PublishProperties, PublishResult,
    SessionMode, StateError, SubscribeFilter, SubscribeReasonCode, TlsError, Transport,
};

use super::session::{Client, End, Events, Fate, Link, Requests, Stream, Token, connect, io_failure, ipv6_address, once, websocket_failure};
use super::{
    Accepts, Ack, Event, Failure, LinkOptions, MAX_PACKET_BYTES, Outgoing, Publish, Target, encode, io_problem, tls_problem,
    topic,
};
use crate::error::ConnectionProblem;
use crate::model::{GapReason, Grant, MessageProperties, UserProperty};
use crate::profile::{Qos, Scheme, Subscription};
use crate::store::StoredProperties;

/// How many topics a broker may shorten to a number on one connection.
const TOPIC_ALIASES: u16 = 16;

pub(crate) struct Source {
    events: EventLoop,
    client: AsyncClient,
    link: Arc<Link>,
}

/// `None` if the client refuses the URL, which [`Target::prepare`] rules out.
pub(super) fn open(
    target: &Target,
    tuning: LinkOptions,
    stream: Option<Stream>,
) -> Option<(Client, Events)> {
    let profile = &target.profile;
    let url = &profile.url;
    let id = profile.client_id.as_str();
    let tcp = || Broker::tcp(url.host(), url.port());
    let mut options = match (url.scheme(), target.tls()) {
        _ if stream.is_some() => MqttOptions::new(id, tcp()),
        (Scheme::Wss, tls) => {
            MqttOptions::websocket_with_tls_config(id, url.to_string(), tls?).ok()?
        }
        (Scheme::Ws, _) => {
            let mut options = MqttOptions::new(id, Broker::websocket(url.to_string()).ok()?);
            options.set_transport(Transport::ws());
            options
        }
        (Scheme::Mqtts, tls) => {
            let mut options = MqttOptions::new(id, tcp());
            options.set_transport(Transport::tls_with_config(tls?));
            options
        }
        (Scheme::Mqtt, _) => MqttOptions::new(id, tcp()),
    };
    let mut network = NetworkOptions::new();
    network.set_tcp_nodelay(true);
    options
        .set_session_mode(SessionMode::Clean)
        .set_ack_mode(AckMode::Manual)
        .set_keep_alive(tuning.keep_alive_seconds())
        .set_connect_timeout(tuning.connect_timeout)
        .set_network_options(network)
        // One publish at a time, so what is received but not yet offered to
        // the queue stays within one packet.
        .set_read_batch_size(1)
        // Every message that may await an acknowledgement has a place to queue it.
        .set_receive_maximum(Some(tuning.ack_queue))
        .set_topic_alias_max(Some(TOPIC_ALIASES))
        // This also tells the broker the limit, and a broker silently skips a
        // message above it. It therefore has to be the largest packet that can
        // be read at all, not the smaller configured message limit.
        .set_incoming_packet_size_limit(IncomingPacketSizeLimit::Bytes(MAX_PACKET_BYTES));
    match (&profile.login, &target.password) {
        (Some(login), Some(password)) => {
            options.set_credentials(login.username.as_str(), password.expose().as_bytes().to_vec());
        }
        (Some(login), None) => {
            options.set_username(login.username.as_str());
        }
        (None, _) => {}
    }
    if let Some(stream) = stream {
        options.set_socket_connector(once(stream));
    } else if let Some(address) = ipv6_address(url) {
        options.set_socket_connector(move |_, _| connect(address.clone()));
    }
    let (client, events) = AsyncClient::builder(options).capacity(tuning.requests()).try_build().ok()?;

    let link = Arc::new(Link::default());
    let source = Source { events, client: client.clone(), link: Arc::clone(&link) };
    Some((Client { requests: Requests::V5(client), link }, Events::V5(Box::new(source))))
}

pub(super) fn filters(subscriptions: &[&Subscription]) -> Vec<SubscribeFilter> {
    subscriptions
        .iter()
        .map(|subscription| SubscribeFilter::new(subscription.filter.to_string(), match subscription.qos {
            Qos::AtMostOnce => QoS::AtMostOnce,
            Qos::AtLeastOnce => QoS::AtLeastOnce,
        }))
        .collect()
}

/// `None` when the connection cannot take the message.
pub(super) fn publish(client: &AsyncClient, message: Outgoing) -> Option<PublishNotice> {
    let options = PublishOptions::new(match message.target.qos {
        Qos::AtMostOnce => QoS::AtMostOnce,
        Qos::AtLeastOnce => QoS::AtLeastOnce,
    });
    let options = if message.target.retained { options.retained() } else { options };
    client.try_publish_tracked(message.target.topic.as_str(), message.payload, options).ok()
}

pub(super) async fn fate(notice: PublishNotice) -> Fate {
    match notice.wait_async().await {
        Ok(PublishResult::Qos0Flushed) => Fate::Sent,
        Ok(PublishResult::Qos1(answer)) => match answer.reason {
            PubAckReason::Success => Fate::Acknowledged,
            PubAckReason::NoMatchingSubscribers => Fate::NoSubscribers,
            refused => Fate::Refused { reason_code: refused as u8 },
        },
        _ => Fate::Unknown,
    }
}

fn accepts(answer: &ConnAck) -> Accepts {
    let Some(said) = &answer.properties else { return Accepts::default() };
    Accepts {
        max_qos: if said.max_qos == Some(0) { Qos::AtMostOnce } else { Qos::AtLeastOnce },
        retained: said.retain_available != Some(0),
        max_packet: said.max_packet_size,
    }
}

impl Source {
    pub async fn next(&mut self) -> Result<Event, End> {
        loop {
            match self.events.poll().await.map_err(|error| end(&error))? {
                Raw::Incoming(Packet::ConnAck(answer)) => return Ok(Event::Connected(accepts(&answer))),
                Raw::Incoming(Packet::SubAck(answer)) => {
                    return Ok(Event::Subscribed(answer.return_codes.iter().map(grant).collect()));
                }
                Raw::Incoming(Packet::Publish(publish)) => return Ok(self.publish(publish)),
                // The client hangs up by itself on a topic alias that was never
                // defined, and skips the message.
                Raw::Outgoing(Sent::Disconnect) if !self.link.is_closing() => {
                    return Err(End::lost(ConnectionProblem::Protocol, GapReason::Malformed));
                }
                _ => {}
            }
        }
    }

    fn publish(&self, publish: mqtt5::Publish) -> Event {
        let ack = match publish.qos {
            QoS::AtMostOnce => None,
            QoS::AtLeastOnce => self.client.prepare_ack(&publish).map(|ack| Ack {
                token: Token::V5(self.client.clone(), ack),
                link: Arc::clone(&self.link),
            }),
            QoS::ExactlyOnce => return Event::Unusable,
        };
        match topic(&publish.topic) {
            Some(topic) => Event::Published(Publish {
                topic,
                payload: publish.payload.to_vec(),
                retained: publish.retain,
                dup: publish.dup,
                properties: match publish.properties {
                    Some(received) => StoredProperties::new(&properties(received)).ok(),
                    None => Some(StoredProperties::default()),
                },
                ack,
            }),
            None => Event::Unusable,
        }
    }
}

fn properties(received: PublishProperties) -> MessageProperties {
    MessageProperties {
        content_type: received.content_type,
        payload_is_utf8: received.payload_format_indicator.map(|format| format == 1),
        expiry_seconds: received.message_expiry_interval,
        response_topic: received.response_topic,
        correlation_data_b64: received.correlation_data.map(|data| encode(&data)),
        user_properties: received
            .user_properties
            .into_iter()
            .map(|(name, value)| UserProperty { name, value })
            .collect(),
        subscription_ids: received
            .subscription_identifiers
            .into_iter()
            .filter_map(|id| u32::try_from(id).ok())
            .collect(),
    }
}

fn grant(code: &SubscribeReasonCode) -> Grant {
    let reason_code = match code {
        SubscribeReasonCode::Success(QoS::AtMostOnce) => {
            return Grant::Granted { qos: Qos::AtMostOnce };
        }
        SubscribeReasonCode::Success(_) => return Grant::Granted { qos: Qos::AtLeastOnce },
        SubscribeReasonCode::Failure | SubscribeReasonCode::Unspecified => 0x80,
        SubscribeReasonCode::ImplementationSpecific => 0x83,
        SubscribeReasonCode::NotAuthorized => 0x87,
        SubscribeReasonCode::TopicFilterInvalid => 0x8F,
        SubscribeReasonCode::PkidInUse => 0x91,
        SubscribeReasonCode::QuotaExceeded => 0x97,
        SubscribeReasonCode::SharedSubscriptionsNotSupported => 0x9E,
        SubscribeReasonCode::SubscriptionIdNotSupported => 0xA1,
        SubscribeReasonCode::WildcardSubscriptionsNotSupported => 0xA2,
    };
    Grant::Refused { reason_code }
}

fn refusal(code: ConnectReturnCode) -> u8 {
    match code {
        ConnectReturnCode::Success => 0x00,
        ConnectReturnCode::RefusedProtocolVersion => 0x01,
        ConnectReturnCode::BadClientId => 0x02,
        ConnectReturnCode::ServiceUnavailable => 0x03,
        ConnectReturnCode::UnspecifiedError => 0x80,
        ConnectReturnCode::MalformedPacket => 0x81,
        ConnectReturnCode::ProtocolError => 0x82,
        ConnectReturnCode::ImplementationSpecificError => 0x83,
        ConnectReturnCode::UnsupportedProtocolVersion => 0x84,
        ConnectReturnCode::ClientIdentifierNotValid => 0x85,
        ConnectReturnCode::BadUserNamePassword => 0x86,
        ConnectReturnCode::NotAuthorized => 0x87,
        ConnectReturnCode::ServerUnavailable => 0x88,
        ConnectReturnCode::ServerBusy => 0x89,
        ConnectReturnCode::Banned => 0x8A,
        ConnectReturnCode::BadAuthenticationMethod => 0x8C,
        ConnectReturnCode::TopicNameInvalid => 0x90,
        ConnectReturnCode::PacketTooLarge => 0x95,
        ConnectReturnCode::QuotaExceeded => 0x97,
        ConnectReturnCode::PayloadFormatInvalid => 0x99,
        ConnectReturnCode::RetainNotSupported => 0x9A,
        ConnectReturnCode::QoSNotSupported => 0x9B,
        ConnectReturnCode::UseAnotherServer => 0x9C,
        ConnectReturnCode::ServerMoved => 0x9D,
        ConnectReturnCode::ConnectionRateExceeded => 0x9F,
    }
}

fn end(error: &ConnectionError) -> End {
    match error {
        ConnectionError::RequestsDone => End::Closed,
        ConnectionError::ConnectionRefused(code) => {
            Failure::Rejected { reason_code: refusal(*code) }.into()
        }
        ConnectionError::Timeout(_) | ConnectionError::DisconnectTimeout => {
            ConnectionProblem::Timeout.into()
        }
        ConnectionError::Io(error) => io_failure(error),
        ConnectionError::Tls(TlsError::Io(error)) => io_problem(error).into(),
        ConnectionError::Tls(TlsError::TLS(error)) => tls_problem(error).into(),
        ConnectionError::Tls(_) => ConnectionProblem::Tls.into(),
        ConnectionError::Websocket(error) => websocket_failure(error).into(),
        ConnectionError::ResponseValidation(_) => ConnectionProblem::WebsocketRejected.into(),
        ConnectionError::MqttState(error) => match error {
            StateError::Io(error) | StateError::Deserialization(CodecError::Io(error)) => {
                io_failure(error)
            }
            StateError::ConnectionAborted => ConnectionProblem::Closed.into(),
            StateError::AwaitPingResp => ConnectionProblem::Timeout.into(),
            StateError::ServerDisconnect { reason_code, .. } => {
                Failure::Rejected { reason_code: *reason_code as u8 }.into()
            }
            StateError::ConnFail { reason } => Failure::Rejected { reason_code: refusal(*reason) }.into(),
            StateError::IncomingPacketTooLarge { .. }
            | StateError::Deserialization(CodecError::PayloadSizeLimitExceeded { .. }) => {
                End::lost(ConnectionProblem::Oversize, GapReason::Oversize)
            }
            StateError::Deserialization(_) => {
                End::lost(ConnectionProblem::Protocol, GapReason::Malformed)
            }
            _ => ConnectionProblem::Protocol.into(),
        },
        _ => ConnectionProblem::Protocol.into(),
    }
}
