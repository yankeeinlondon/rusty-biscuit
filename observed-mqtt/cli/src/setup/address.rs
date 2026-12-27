//! The address of a broker, as people write it.

use std::net::Ipv6Addr;

use observed_mqtt::Violation;
use observed_mqtt::profile::BrokerUrl;

const TLS_PORT: u16 = 8883;
const PLAIN_PORT: u16 = 1883;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// A whole URL, which is tried as it is.
    Exact(BrokerUrl),
    /// Only a host and perhaps a port. What the broker speaks there has to be
    /// found out.
    Open { encrypted: BrokerUrl, plain: BrokerUrl },
}

impl std::str::FromStr for Address {
    type Err = Violation;

    fn from_str(text: &str) -> Result<Self, Violation> {
        if text.contains("://") {
            return text.parse().map(Self::Exact);
        }
        if text.contains('/') {
            return Err(Violation::UrlSyntax);
        }
        let host = if text.parse::<Ipv6Addr>().is_ok() { format!("[{text}]") } else { text.to_string() };
        let has_port = match host.strip_prefix('[') {
            Some(address) => address.contains("]:"),
            None => host.contains(':'),
        };
        let url = |scheme: &str, port: u16| {
            if has_port { format!("{scheme}://{host}") } else { format!("{scheme}://{host}:{port}") }.parse()
        };
        Ok(Self::Open { encrypted: url("mqtts", TLS_PORT)?, plain: url("mqtt", PLAIN_PORT)? })
    }
}

impl Address {
    /// The first URL to try.
    pub fn first(&self) -> &BrokerUrl {
        match self {
            Self::Exact(url) | Self::Open { encrypted: url, .. } => url,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_alone_stands_for_the_usual_ports_with_encryption_first() {
        for (text, encrypted, plain) in [
            ("venice.example.com", "mqtts://venice.example.com:8883", "mqtt://venice.example.com:1883"),
            ("192.168.1.10", "mqtts://192.168.1.10:8883", "mqtt://192.168.1.10:1883"),
            ("venice:1884", "mqtts://venice:1884", "mqtt://venice:1884"),
            ("::1", "mqtts://[::1]:8883", "mqtt://[::1]:1883"),
            ("[::1]", "mqtts://[::1]:8883", "mqtt://[::1]:1883"),
            ("[::1]:9000", "mqtts://[::1]:9000", "mqtt://[::1]:9000"),
        ] {
            let Address::Open { encrypted: tls, plain: tcp } = text.parse().unwrap() else { panic!("{text}") };
            assert_eq!((tls.to_string().as_str(), tcp.to_string().as_str()), (encrypted, plain));
        }
    }

    #[test]
    fn a_url_is_taken_as_it_is() {
        let address: Address = "ws://venice:9001/some//path".parse().unwrap();
        assert_eq!(address, Address::Exact("ws://venice:9001/some//path".parse().unwrap()));
    }

    #[test]
    fn an_unusable_address_is_refused() {
        for (text, violation) in [
            ("", Violation::UrlHost),
            ("a b", Violation::UrlHost),
            ("venice/path", Violation::UrlSyntax),
            ("venice:0", Violation::UrlPort),
            ("historian:hunter2@venice", Violation::UrlUserinfo),
            ("mqtts://venice", Violation::UrlPort),
        ] {
            assert_eq!(text.parse::<Address>(), Err(violation), "{text:?}");
        }
    }
}
