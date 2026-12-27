//! Which attempts a broker gets, and what their outcome permits.
//!
//! Only two outcomes lead to a weaker connection by themselves: nobody listens
//! at the encrypted port, or what listens there certainly does not speak TLS.
//! Someone in between who disturbs a connection can cause every other one.

use observed_mqtt::error::{ConnectionProblem, RefusedFilter};
use observed_mqtt::helper::Helper;
use observed_mqtt::model::Grant;
use observed_mqtt::probe::{ProbeLogin, ProbeReason, ProbeReply, ProbeRequest, ProbeStage};
use observed_mqtt::profile::{BrokerUrl, ClientId, ProfileId, Protocol, Subscription, TlsFiles};
use observed_mqtt::{Error, ErrorCode, ErrorDetail};
use uuid::Uuid;

use super::address::Address;

/// What to try.
pub struct Candidate<'a> {
    pub address: &'a Address,
    /// The only version to try, if it is known.
    pub protocol: Option<Protocol>,
    pub subscriptions: &'a [Subscription],
    pub tls: &'a TlsFiles,
    pub login: Option<&'a ProbeLogin>,
}

/// The last attempt.
#[derive(Debug, PartialEq, Eq)]
pub struct Tried {
    pub url: BrokerUrl,
    pub protocol: Protocol,
    /// Whether there is a login that was not sent, because the connection is not
    /// encrypted.
    pub withheld_login: bool,
    pub finding: Finding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    Accepted,
    /// The broker refused someone without a login: the connection, or these
    /// subscriptions.
    WantsLogin(Refusal),
    LoginRejected { reason_code: u8 },
    FiltersRefused(Vec<RefusedFilter>),
    /// It did not answer. That can change.
    Silent { problem: ConnectionProblem, http_status: Option<u16>, connected: bool },
    /// It answered in a way that makes these settings useless.
    Unusable(ProbeReason),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    Connection { reason_code: u8 },
    Filters(Vec<RefusedFilter>),
}

/// Try `candidate` until there is an answer that decides something.
pub async fn run(
    helper: &Helper,
    candidate: &Candidate<'_>,
    mut starting: impl FnMut(&BrokerUrl),
) -> Result<Tried, Error> {
    let urls: Vec<&BrokerUrl> = match candidate.address {
        // Files for TLS mean that TLS is wanted.
        Address::Open { encrypted, plain } if *candidate.tls == TlsFiles::default() => vec![encrypted, plain],
        address => vec![address.first()],
    };
    let protocols = match candidate.protocol {
        Some(protocol) => vec![protocol],
        None => vec![Protocol::V5, Protocol::V311],
    };
    let (mut transport, mut version) = (0, 0);
    starting(urls[0]);
    loop {
        let (url, protocol) = (urls[transport], protocols[version]);
        let withheld_login = transport > 0 && candidate.login.is_some();
        let login = candidate.login.filter(|_| !withheld_login);
        let client_id = format!("observed-mqtt-trial-{}", Uuid::new_v4().simple());
        let request = ProbeRequest {
            url: url.clone(),
            protocol,
            client_id: client_id.parse::<ClientId>().expect("a valid client ID"),
            subscriptions: candidate.subscriptions.to_vec(),
            tls: candidate.tls.clone(),
            login: login.cloned(),
        };
        let reply = helper.probe(&request).await?;
        if transport + 1 < urls.len() && permits_plain(&reply) {
            (transport, version) = (transport + 1, 0);
            starting(urls[transport]);
        } else if version + 1 < protocols.len() && refuses_version(&reply) {
            version += 1;
        } else {
            let finding = judge(&reply, login.is_some());
            return Ok(Tried { url: url.clone(), protocol, withheld_login, finding });
        }
    }
}

fn permits_plain(reply: &ProbeReply) -> bool {
    use ProbeReason::{Connection, NotTls};
    matches!(
        reply,
        ProbeReply::Ended { stage: ProbeStage::Connect, reason: Connection { problem: ConnectionProblem::Refused, .. } }
            | ProbeReply::Ended { stage: ProbeStage::Tls, reason: NotTls {} }
    )
}

/// Whether the broker may only dislike the MQTT version. Many close the
/// connection instead of saying so.
fn refuses_version(reply: &ProbeReply) -> bool {
    let ProbeReply::Ended { stage: ProbeStage::Greeting, reason } = reply else { return false };
    matches!(
        reason,
        ProbeReason::Rejected { reason_code: 0x84 }
            | ProbeReason::Connection { problem: ConnectionProblem::Closed, .. }
    )
}

/// Bad user name or password, and not authorized: 4 and 5 in MQTT 3.1.1, 0x86
/// and 0x87 in MQTT 5.
fn is_about_login(reason_code: u8) -> bool {
    matches!(reason_code, 4 | 5 | 0x86 | 0x87)
}

fn judge(reply: &ProbeReply, with_login: bool) -> Finding {
    match reply {
        ProbeReply::Subscribed { grants } => {
            let refused = grants.iter().enumerate().filter_map(|(index, grant)| match grant {
                Grant::Refused { reason_code } => {
                    Some(RefusedFilter { position: index + 1, reason_code: *reason_code })
                }
                _ => None,
            });
            let refused: Vec<_> = refused.collect();
            match (refused.is_empty(), with_login) {
                (true, _) => Finding::Accepted,
                (false, true) => Finding::FiltersRefused(refused),
                (false, false) => Finding::WantsLogin(Refusal::Filters(refused)),
            }
        }
        ProbeReply::Ended { reason: ProbeReason::Rejected { reason_code }, .. } if is_about_login(*reason_code) => {
            if with_login {
                Finding::LoginRejected { reason_code: *reason_code }
            } else {
                Finding::WantsLogin(Refusal::Connection { reason_code: *reason_code })
            }
        }
        ProbeReply::Ended { stage, reason: ProbeReason::Connection { problem, http_status } } => {
            use ConnectionProblem::{Closed, Refused, SubscribeTimeout, Timeout, Unreachable};
            if matches!(problem, Closed | Refused | SubscribeTimeout | Timeout | Unreachable) {
                let connected = *stage == ProbeStage::Subscribe;
                Finding::Silent { problem: *problem, http_status: *http_status, connected }
            } else {
                Finding::Unusable(ProbeReason::Connection { problem: *problem, http_status: *http_status })
            }
        }
        ProbeReply::Ended { reason, .. } => Finding::Unusable(*reason),
    }
}

impl Tried {
    /// Whether the broker accepted the connection, so that its address and MQTT
    /// version are known to be right.
    pub fn has_connected(&self) -> bool {
        match &self.finding {
            Finding::Accepted | Finding::FiltersRefused(_) | Finding::WantsLogin(Refusal::Filters(_)) => true,
            Finding::Silent { connected, .. } => *connected,
            _ => false,
        }
    }

    /// What went wrong, for a script. Never names a filter.
    pub fn error(&self, id: &ProfileId, filters: usize) -> Error {
        let rejected = |message: String, detail| Error::new(ErrorCode::SetupBrokerRejected, message).with_detail(detail);
        let broker = |reason_code| ErrorDetail::Broker { profile: id.clone(), reason_code };
        let unavailable = |problem: ConnectionProblem, http_status| {
            let detail = ErrorDetail::Connection { profile: id.clone(), problem, http_status };
            Error::new(ErrorCode::BrokerUnavailable, format!("{problem}; nothing was saved")).with_detail(detail)
        };
        match &self.finding {
            Finding::Accepted => unreachable!("nothing went wrong"),
            Finding::WantsLogin(Refusal::Connection { reason_code }) => {
                rejected("the broker asks for a login; nothing was saved".into(), broker(*reason_code))
            }
            Finding::LoginRejected { reason_code } => {
                rejected("the broker refused this login; nothing was saved".into(), broker(*reason_code))
            }
            Finding::FiltersRefused(refused) | Finding::WantsLogin(Refusal::Filters(refused)) => {
                let more = if matches!(self.finding, Finding::WantsLogin(_)) { ", perhaps because it wants a login" } else { "" };
                let message = format!(
                    "the broker refused {} of {filters} subscriptions{more}; nothing was saved, and --save-anyway \
                     would save them",
                    refused.len()
                );
                rejected(message, ErrorDetail::Subscriptions { profile: id.clone(), refused: refused.clone() })
            }
            Finding::Silent { problem, http_status, .. } => unavailable(*problem, *http_status),
            Finding::Unusable(ProbeReason::Connection { problem, http_status }) => unavailable(*problem, *http_status),
            Finding::Unusable(ProbeReason::NotTls {}) => unavailable(ConnectionProblem::Tls, None),
            Finding::Unusable(ProbeReason::Rejected { reason_code }) => rejected(
                format!("the broker refused the connection (reason code {reason_code}); nothing was saved"),
                broker(*reason_code),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use observed_mqtt::profile::Qos;

    fn ended(stage: ProbeStage, reason: ProbeReason) -> ProbeReply {
        ProbeReply::Ended { stage, reason }
    }

    fn connection(problem: ConnectionProblem) -> ProbeReason {
        ProbeReason::Connection { problem, http_status: None }
    }

    #[test]
    fn only_a_refused_connection_or_proof_of_no_tls_permits_an_unencrypted_attempt() {
        use ConnectionProblem as P;
        assert!(permits_plain(&ended(ProbeStage::Connect, connection(P::Refused))));
        assert!(permits_plain(&ended(ProbeStage::Tls, ProbeReason::NotTls {})));
        for problem in [P::Unreachable, P::Timeout, P::Closed, P::CertificateUntrusted, P::CertificateName, P::Tls, P::Protocol] {
            for stage in [ProbeStage::Resolve, ProbeStage::Connect, ProbeStage::Tls, ProbeStage::Greeting] {
                assert!(!permits_plain(&ended(stage, connection(problem))), "{stage:?} {problem:?}");
            }
        }
        for reason_code in [1, 4, 5, 0x84, 0x86, 0x87] {
            assert!(!permits_plain(&ended(ProbeStage::Greeting, ProbeReason::Rejected { reason_code })));
        }
    }

    #[test]
    fn only_a_refused_version_or_a_silent_goodbye_permits_the_older_mqtt() {
        use ConnectionProblem as P;
        assert!(refuses_version(&ended(ProbeStage::Greeting, ProbeReason::Rejected { reason_code: 0x84 })));
        assert!(refuses_version(&ended(ProbeStage::Greeting, connection(P::Closed))));
        for (stage, reason) in [
            (ProbeStage::Greeting, ProbeReason::Rejected { reason_code: 0x86 }),
            (ProbeStage::Greeting, connection(P::Timeout)),
            (ProbeStage::Greeting, connection(P::Protocol)),
            (ProbeStage::Tls, connection(P::Closed)),
            (ProbeStage::Subscribe, connection(P::Closed)),
        ] {
            assert!(!refuses_version(&ended(stage, reason)), "{stage:?} {reason:?}");
        }
    }

    #[test]
    fn a_login_is_asked_for_only_when_the_broker_refused_someone_without_one() {
        for reason_code in [4, 5, 0x86, 0x87] {
            let reply = ended(ProbeStage::Greeting, ProbeReason::Rejected { reason_code });
            assert_eq!(judge(&reply, false), Finding::WantsLogin(Refusal::Connection { reason_code }));
            assert_eq!(judge(&reply, true), Finding::LoginRejected { reason_code });
        }
        for reason_code in [1, 2, 3, 0x85, 0x88, 0x8a] {
            let reason = ProbeReason::Rejected { reason_code };
            assert_eq!(judge(&ended(ProbeStage::Greeting, reason), false), Finding::Unusable(reason));
        }
        let granted = Grant::Granted { qos: Qos::AtLeastOnce };
        let grants = vec![granted, Grant::Refused { reason_code: 0x87 }];
        let refused = vec![RefusedFilter { position: 2, reason_code: 0x87 }];
        let reply = ProbeReply::Subscribed { grants };
        assert_eq!(judge(&reply, false), Finding::WantsLogin(Refusal::Filters(refused.clone())));
        assert_eq!(judge(&reply, true), Finding::FiltersRefused(refused));
        for (stage, problem) in [
            (ProbeStage::Greeting, ConnectionProblem::Timeout),
            (ProbeStage::Subscribe, ConnectionProblem::SubscribeTimeout),
        ] {
            let finding = judge(&ended(stage, connection(problem)), false);
            assert!(matches!(finding, Finding::Silent { .. }), "{finding:?}");
        }
    }

    /// Nothing about them would be different tomorrow.
    #[test]
    fn a_failed_certificate_check_is_not_an_absent_broker() {
        for problem in [ConnectionProblem::CertificateUntrusted, ConnectionProblem::CertificateName, ConnectionProblem::Tls] {
            let finding = judge(&ended(ProbeStage::Tls, connection(problem)), false);
            assert!(matches!(finding, Finding::Unusable(_)), "{finding:?}");
        }
    }
}
