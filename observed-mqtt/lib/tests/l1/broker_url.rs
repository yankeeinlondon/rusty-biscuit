use observed_mqtt::Violation;
use observed_mqtt::profile::BrokerUrl;

#[test]
fn a_url_has_one_canonical_origin() {
    for (written, origin) in [
        ("mqtts://Venice.Example.com:8883", "mqtts://venice.example.com:8883"),
        ("MQTT://10.0.0.5:1883/", "mqtt://10.0.0.5:1883"),
        ("ws://broker:9001", "ws://broker:9001/mqtt"),
        ("wss://broker:443/mqtt", "wss://broker:443/mqtt"),
        ("wss://broker:443/", "wss://broker:443/"),
        ("ws://broker:80//Deep/../%2Fpath", "ws://broker:80//Deep/../%2Fpath"),
        ("mqtt://[2001:DB8::0001]:1883", "mqtt://[2001:db8::1]:1883"),
        ("mqtt://my_host:65535", "mqtt://my_host:65535"),
    ] {
        let url: BrokerUrl = written.parse().unwrap_or_else(|error| panic!("{written}: {error}"));
        assert_eq!(url.to_string(), origin);
        assert_eq!(origin.parse::<BrokerUrl>().as_ref(), Ok(&url), "{origin} must read back");
    }
}

#[test]
fn a_rejected_url_names_the_broken_part() {
    for (written, expected) in [
        ("", Violation::UrlSyntax),
        ("broker:1883", Violation::UrlSyntax),
        ("http://broker:80", Violation::UrlScheme),
        ("mqtt://user:hunter2@broker:1883", Violation::UrlUserinfo),
        ("mqtt://user:a/b@broker:1883", Violation::UrlUserinfo),
        ("ws://broker:80/mqtt?token=x", Violation::UrlQueryOrFragment),
        ("ws://broker:80/mqtt#x", Violation::UrlQueryOrFragment),
        ("mqtt://broker", Violation::UrlPort),
        ("mqtt://broker:", Violation::UrlPort),
        ("mqtt://broker:0", Violation::UrlPort),
        ("mqtt://broker:+1", Violation::UrlPort),
        ("mqtt://broker:65536", Violation::UrlPort),
        ("mqtt://a:b:1883", Violation::UrlPort),
        ("mqtt://[::1]", Violation::UrlPort),
        ("mqtt://:1883", Violation::UrlHost),
        ("mqtt://10.0.0.300:1883", Violation::UrlHost),
        ("mqtt://-bad:1883", Violation::UrlHost),
        ("mqtt://bro ker:1883", Violation::UrlHost),
        ("mqtt://a..b:1883", Violation::UrlHost),
        ("mqtt://[::1:1883", Violation::UrlHost),
        ("mqtt://broker:1883/mqtt", Violation::UrlPath),
        ("ws://broker:80/a b", Violation::UrlPath),
        ("ws://broker:80/%2", Violation::UrlPath),
        ("ws://broker:80/é", Violation::UrlPath),
    ] {
        assert_eq!(written.parse::<BrokerUrl>(), Err(expected), "{written}");
    }
}
