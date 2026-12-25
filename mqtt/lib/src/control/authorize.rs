//! Deciding one request against the policy.

use std::collections::HashMap;

use super::policy::{ControlGrant, Permission, Principal};
use crate::config::Config;
use crate::error::ConfigError;
use crate::model::CapabilitySet;
use crate::profile::{ProfileId, Qos};
use crate::secret::ControlToken;
use crate::topic::TopicName;
use crate::wire::{Operation, Request};

/// What a request would change, without its payload.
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
    /// `None` for a request that only reads.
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

/// The policy in force, with the tokens that prove who asks.
pub(crate) struct Authority {
    grants: Vec<ControlGrant>,
    tokens: HashMap<Principal, ControlToken>,
}

impl Authority {
    pub fn load(config: &Config) -> Result<Self, ConfigError> {
        Ok(Self { grants: config.control.clone(), tokens: config.control_tokens()? })
    }

    pub fn is_enabled(&self) -> bool {
        !self.grants.is_empty()
    }

    /// Whose token this is.
    pub fn authenticate(&self, token: Option<&ControlToken>) -> Option<&Principal> {
        let token = token?;
        // Compares with all of them, whichever one matches.
        self.tokens.iter().fold(None, |found, (principal, known)| {
            if known == token { Some(principal) } else { found }
        })
    }

    /// Whether one grant allows all of `mutation` by itself.
    pub fn permits(&self, principal: &Principal, mutation: &Mutation) -> bool {
        self.grants.iter().any(|grant| {
            grant.principal == *principal
                && grant.profile == mutation.profile
                && grant.permission.actions().contains(&mutation.action)
                && match (&grant.permission, &mutation.message) {
                    (Permission::Session(_), None) => true,
                    (Permission::Topics { prefix, max_qos, allow_retain, .. }, Some(target)) => {
                        let suffix = target.topic.as_str().strip_prefix(prefix.as_str());
                        suffix.is_some_and(|suffix| !suffix.is_empty())
                            && target.qos <= *max_qos
                            && (*allow_retain || !target.retained)
                    }
                    _ => false,
                }
        })
    }

    /// Every read, and each action that some grant of `principal` allows.
    pub fn capabilities(&self, principal: &Principal) -> CapabilitySet {
        let own = self.grants.iter().filter(|grant| grant.principal == *principal);
        let granted = own.flat_map(|grant| grant.permission.actions()).copied();
        CapabilitySet::read_only().operations().iter().copied().chain(granted).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::super::policy::TokenFile;
    use super::*;
    use crate::topic::TopicPrefix;

    fn grant(principal: &str, profile: &str, permission: Permission) -> ControlGrant {
        ControlGrant {
            principal: Principal::new(principal).unwrap(),
            token_file: TokenFile(PathBuf::new()),
            profile: ProfileId::new(profile).unwrap(),
            permission,
        }
    }

    fn topics(actions: &[Operation], prefix: &str, max_qos: Qos, allow_retain: bool) -> Permission {
        let prefix = TopicPrefix::new(prefix).unwrap();
        Permission::Topics { actions: actions.to_vec(), prefix, max_qos, allow_retain }
    }

    fn authority(grants: Vec<ControlGrant>) -> Authority {
        let mut tokens = HashMap::new();
        for (index, grant) in grants.iter().enumerate() {
            let token = ControlToken::new(format!("{index:064x}")).unwrap();
            tokens.entry(grant.principal.clone()).or_insert(token);
        }
        Authority { grants, tokens }
    }

    fn permits(authority: &Authority, principal: &str, operation: Operation, arguments: Value) -> bool {
        let request = Request::from_arguments(operation, arguments).unwrap();
        let mutation = Mutation::of(&request).unwrap();
        authority.permits(&Principal::new(principal).unwrap(), &mutation)
    }

    fn publish(profile: &str, topic: &str, qos: u8, retain: bool) -> Value {
        json!({
            "profile": profile, "topic": topic, "payload": "on", "qos": qos, "retain": retain,
            "confirm_topic": topic,
        })
    }

    #[test]
    fn a_topic_must_continue_the_exact_prefix() {
        let policy = topics(&[Operation::Publish], "testing/lab/", Qos::AtLeastOnce, false);
        let authority = authority(vec![grant("lab", "venice", policy)]);
        for (topic, allowed) in [
            ("testing/lab/a", true),
            ("testing/lab/a/b", true),
            // An empty level is a level of its own, below the prefix.
            ("testing/lab//a", true),
            ("testing/lab/", false),
            ("testing/lab", false),
            ("testing/laboratory/a", false),
            ("testing//lab/a", false),
            ("/testing/lab/a", false),
            ("Testing/lab/a", false),
            ("testing/LAB/a", false),
            ("other/testing/lab/a", false),
            // A Cyrillic `а`, which looks the same.
            ("testing/l\u{430}b/a", false),
        ] {
            let arguments = publish("venice", topic, 0, false);
            assert_eq!(permits(&authority, "lab", Operation::Publish, arguments), allowed, "{topic:?}");
        }
    }

    /// Composed and decomposed `é` are different bytes, so different topics.
    #[test]
    fn a_prefix_is_not_normalized() {
        let policy = topics(&[Operation::Publish], "caf\u{e9}/", Qos::AtMostOnce, false);
        let authority = authority(vec![grant("lab", "venice", policy)]);
        let ask = |topic| permits(&authority, "lab", Operation::Publish, publish("venice", topic, 0, false));
        assert!(ask("caf\u{e9}/a"));
        assert!(!ask("cafe\u{301}/a"));
    }

    /// Between them, these grants allow each part of the refused requests.
    #[test]
    fn grants_do_not_add_up() {
        let authority = authority(vec![
            grant("lab", "venice", topics(&[Operation::Publish], "a/", Qos::AtLeastOnce, false)),
            grant("lab", "venice", topics(&[Operation::Publish], "b/", Qos::AtMostOnce, true)),
            grant("lab", "london", topics(&[Operation::Publish], "c/", Qos::AtLeastOnce, true)),
            grant("lab", "venice", Permission::Session(vec![Operation::Connect])),
            grant("ops", "venice", topics(&[Operation::Publish], "a/", Qos::AtLeastOnce, true)),
        ]);
        let ask = |principal, profile, topic, qos, retain| {
            permits(&authority, principal, Operation::Publish, publish(profile, topic, qos, retain))
        };
        assert!(ask("lab", "venice", "a/x", 1, false));
        assert!(ask("lab", "venice", "b/x", 0, true));
        assert!(ask("lab", "london", "c/x", 1, true));
        assert!(ask("ops", "venice", "a/x", 1, true));
        assert!(!ask("lab", "venice", "a/x", 0, true), "retained only below b/");
        assert!(!ask("lab", "venice", "b/x", 1, false), "QoS 1 only below a/");
        assert!(!ask("lab", "venice", "c/x", 0, false), "only for london");
        assert!(!ask("lab", "london", "a/x", 0, false), "only for venice");
        assert!(!ask("ops", "venice", "b/x", 0, false), "only for the other principal");
        let session = json!({ "profile": "venice" });
        assert!(permits(&authority, "lab", Operation::Connect, session.clone()));
        assert!(!permits(&authority, "lab", Operation::Disconnect, session.clone()));
        assert!(!permits(&authority, "ops", Operation::Connect, session));
        assert!(!permits(&authority, "lab", Operation::Connect, json!({ "profile": "london" })));
    }

    /// The prefix that comes first does not decide for the ones after it.
    #[test]
    fn a_broader_prefix_neither_hides_nor_widens_a_narrower_one() {
        let broad = grant("lab", "venice", topics(&[Operation::Publish], "t/", Qos::AtMostOnce, false));
        let narrow = grant("lab", "venice", topics(&[Operation::Publish], "t/deep/", Qos::AtLeastOnce, true));
        for grants in [vec![broad.clone(), narrow.clone()], vec![narrow, broad]] {
            let authority = authority(grants);
            let ask = |topic, qos, retain| {
                permits(&authority, "lab", Operation::Publish, publish("venice", topic, qos, retain))
            };
            assert!(ask("t/deep/x", 1, true) && ask("t/x", 0, false));
            assert!(!ask("t/x", 1, false) && !ask("t/x", 0, true));
        }
    }

    #[test]
    fn deleting_a_retained_message_is_a_permission_of_its_own() {
        let clear = json!({ "profile": "venice", "topic": "a/x", "confirm_topic": "a/x" });
        let ask = |actions: &[Operation], operation, arguments| {
            let policy = topics(actions, "a/", Qos::AtLeastOnce, true);
            permits(&authority(vec![grant("lab", "venice", policy)]), "lab", operation, arguments)
        };
        let retained = publish("venice", "a/x", 1, true);
        assert!(ask(&[Operation::ClearRetained], Operation::ClearRetained, clear.clone()));
        assert!(!ask(&[Operation::Publish], Operation::ClearRetained, clear));
        assert!(!ask(&[Operation::ClearRetained], Operation::Publish, retained));
    }

    #[test]
    fn a_principal_is_known_by_its_token_alone() {
        let session = || Permission::Session(vec![Operation::Connect]);
        let authority = authority(vec![grant("lab", "venice", session()), grant("ops", "venice", session())]);
        let who = |digits: &str| {
            let token = ControlToken::new(digits).unwrap();
            authority.authenticate(Some(&token)).map(|principal| principal.as_str().to_string())
        };
        assert_eq!(who(&format!("{:064x}", 0)).as_deref(), Some("lab"));
        assert_eq!(who(&format!("{:064x}", 1)).as_deref(), Some("ops"));
        assert_eq!(who(&format!("{:064x}", 2)), None);
        assert_eq!(who(&format!("1{:063x}", 0)), None);
        assert_eq!(authority.authenticate(None), None);
    }

    #[test]
    fn capabilities_are_the_reads_and_what_this_principal_was_granted() {
        let authority = authority(vec![
            grant("lab", "venice", topics(&[Operation::Publish], "a/", Qos::AtMostOnce, false)),
            grant("lab", "london", Permission::Session(vec![Operation::Connect])),
            grant("ops", "venice", Permission::Session(vec![Operation::Disconnect])),
        ]);
        let set = authority.capabilities(&Principal::new("lab").unwrap());
        let controls: Vec<_> = set.operations().iter().filter(|operation| operation.is_control()).collect();
        assert_eq!(controls, [&Operation::Connect, &Operation::Publish]);
        assert!(CapabilitySet::read_only().operations().iter().all(|operation| set.allows(*operation)));
    }
}
