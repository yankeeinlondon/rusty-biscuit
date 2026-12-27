//! The control policy of a configuration, and the files that hold tokens.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::read_bounded;
use crate::error::Violation;
use crate::profile::{ProfileId, Qos};
use crate::secret::{ControlToken, Redacted};
use crate::topic::{TopicPrefix, validated_string};
use crate::wire::Operation;

/// The most grants a configuration may hold.
pub const MAX_GRANTS: usize = 64;

/// Who the audit record names when a request came without a valid token.
pub(crate) const ANONYMOUS: &str = "anonymous";

validated_string! {
    /// The operator's name for whoever holds a token.
    Principal, check_principal
}

fn check_principal(value: &str) -> Result<(), Violation> {
    if value != ANONYMOUS && ProfileId::new(value).is_ok() { Ok(()) } else { Err(Violation::Principal) }
}

/// One `[[control.grants]]` entry. It has to allow an action all by itself:
/// two grants never add up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlGrant {
    pub principal: Principal,
    pub token_file: TokenFile,
    pub profile: ProfileId,
    pub permission: Permission,
}

/// Where a token is kept. `Debug` does not reveal the path.
#[derive(Clone, PartialEq, Eq)]
pub struct TokenFile(pub PathBuf);

impl std::fmt::Debug for TokenFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

/// What a grant allows. Never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Permission {
    /// Connecting or disconnecting the profile.
    Session(Vec<Operation>),
    /// Publishing below a topic, or deleting a retained message there.
    Topics {
        actions: Vec<Operation>,
        /// Ends in `/`.
        prefix: TopicPrefix,
        max_qos: Qos,
        allow_retain: bool,
    },
}

impl Permission {
    #[must_use]
    pub fn actions(&self) -> &[Operation] {
        match self {
            Permission::Session(actions) | Permission::Topics { actions, .. } => actions,
        }
    }
}

/// An action as `actions` spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(try_from = "String")]
pub(crate) enum Action {
    Connect,
    Disconnect,
    Publish,
    ClearRetained,
}

impl Action {
    pub fn is_session(self) -> bool {
        matches!(self, Action::Connect | Action::Disconnect)
    }
}

impl TryFrom<String> for Action {
    type Error = Violation;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "connect" => Ok(Action::Connect),
            "disconnect" => Ok(Action::Disconnect),
            "publish" => Ok(Action::Publish),
            "clear_retained" => Ok(Action::ClearRetained),
            _ => Err(Violation::UnknownVariant),
        }
    }
}

impl From<Action> for Operation {
    fn from(action: Action) -> Self {
        match action {
            Action::Connect => Operation::Connect,
            Action::Disconnect => Operation::Disconnect,
            Action::Publish => Operation::Publish,
            Action::ClearRetained => Operation::ClearRetained,
        }
    }
}

/// Read a control token: 64 lowercase hexadecimal digits and at most one line
/// ending.
pub fn read_token(path: &Path) -> Result<ControlToken, Violation> {
    // 64 digits and `\r\n`. A longer file is not a token, whatever it holds.
    let bytes = read_bounded(path, 66).map_err(|violation| match violation {
        Violation::FileTooLarge => Violation::ControlToken,
        other => other,
    })?;
    let text = String::from_utf8(bytes).map_err(|_| Violation::ControlToken)?;
    let token = match text.strip_suffix('\n') {
        Some(line) => line.strip_suffix('\r').unwrap_or(line),
        None => &text,
    };
    ControlToken::try_from(Redacted::new(token))
}
