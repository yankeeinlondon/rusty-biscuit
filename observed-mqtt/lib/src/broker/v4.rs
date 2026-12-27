//! MQTT 3.1.1.

use std::sync::Arc;

use mqtt311::mqttbytes::{Error as CodecError, QoS};
use mqtt311::{
    AckMode, AsyncClient, Broker, ConnectionError, Event as Raw, EventLoop, MqttOptions,
    NetworkOptions, Outgoing as Sent, Packet, PublishNotice, PublishOptions, PublishResult, StateError, SubscribeFilter, SubscribeReasonCode, TlsError,
    Transport,
};

use super::session::{Client, End, Events, Fate, Link, Requests, Stream, Token, connect, io_failure, ipv6_address, once, websocket_failure};
use super::{
    Accepts, Ack, Event, Failure, LinkOptions, MAX_PACKET_BYTES, Outgoing, Publish, Target, io_problem, tls_problem, topic,
};
use crate::error::ConnectionProblem;
use crate::model::{GapReason, Grant};
use crate::profile::{Qos, Scheme, Subscription};
use crate::store::StoredProperties;

/// The broker's answer when it refuses a subscription; MQTT 3.1.1 has only one.
const REFUSED: u8 = 0x80;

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
    options
        .set_clean_session(true)
        .set_ack_mode(AckMode::Manual)
        .set_keep_alive(tuning.keep_alive_seconds())
        // The default for what is sent is only 10 KiB.
        .set_max_packet_size(MAX_PACKET_BYTES as usize, MAX_PACKET_BYTES as usize)
        // One publish at a time, so what is received but not yet offered to
        // the queue stays within one packet.
        .set_read_batch_size(1);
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
    let (client, mut events) = AsyncClient::builder(options).capacity(tuning.requests()).try_build().ok()?;
    let mut network = NetworkOptions::new();
    network.set_tcp_nodelay(true);
    network.set_connection_timeout(tuning.connect_timeout.as_secs() + 1);
    events.set_network_options(network);

    let link = Arc::new(Link::default());
    let source = Source { events, client: client.clone(), link: Arc::clone(&link) };
    Some((Client { requests: Requests::V4(client), link }, Events::V4(Box::new(source))))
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
        // This version's answer says nothing but that it arrived.
        Ok(_) => Fate::Acknowledged,
        Err(_) => Fate::Unknown,
    }
}

impl Source {
    pub async fn next(&mut self) -> Result<Event, End> {
        loop {
            match self.events.poll().await.map_err(|error| end(&error))? {
                Raw::Incoming(Packet::ConnAck(_)) => return Ok(Event::Connected(Accepts::default())),
                Raw::Incoming(Packet::SubAck(answer)) => {
                    return Ok(Event::Subscribed(answer.return_codes.iter().map(grant).collect()));
                }
                Raw::Incoming(Packet::Publish(publish)) => return Ok(self.publish(publish)),
                Raw::Outgoing(Sent::Disconnect) if !self.link.is_closing() => {
                    return Err(ConnectionProblem::Protocol.into());
                }
                _ => {}
            }
        }
    }

    fn publish(&self, publish: mqtt311::Publish) -> Event {
        let ack = match publish.qos {
            QoS::AtMostOnce => None,
            QoS::AtLeastOnce => self.client.prepare_ack(&publish).map(|ack| Ack {
                token: Token::V4(self.client.clone(), ack),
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
                properties: Some(StoredProperties::default()),
                ack,
            }),
            None => Event::Unusable,
        }
    }
}

fn grant(code: &SubscribeReasonCode) -> Grant {
    match code {
        SubscribeReasonCode::Success(QoS::AtMostOnce) => Grant::Granted { qos: Qos::AtMostOnce },
        SubscribeReasonCode::Success(_) => Grant::Granted { qos: Qos::AtLeastOnce },
        SubscribeReasonCode::Failure => Grant::Refused { reason_code: REFUSED },
    }
}

fn end(error: &ConnectionError) -> End {
    match error {
        ConnectionError::RequestsDone => End::Closed,
        ConnectionError::ConnectionRefused(code) => Failure::Rejected { reason_code: *code as u8 }.into(),
        ConnectionError::NetworkTimeout
        | ConnectionError::FlushTimeout
        | ConnectionError::DisconnectTimeout => ConnectionProblem::Timeout.into(),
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
            StateError::Deserialization(CodecError::PayloadSizeLimitExceeded(_)) => {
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
