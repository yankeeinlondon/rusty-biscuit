//! What there is to say about the background service.
//!
//! `mqttd service` manages it. A program that is not `mqttd` has it done by
//! [`Helper::service`](crate::helper::Helper::service).

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What `mqttd service` can be asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceAction {
    /// Have it start at every login, and start it now.
    Install,
    /// Stop it and forget about it. The configuration and history stay.
    Uninstall,
    Start,
    /// Stop it until the next login.
    Stop,
    Status,
}

impl ServiceAction {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            ServiceAction::Install => "install",
            ServiceAction::Uninstall => "uninstall",
            ServiceAction::Start => "start",
            ServiceAction::Stop => "stop",
            ServiceAction::Status => "status",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceState {
    /// The operating system manages no services for this user here, as in a
    /// container or in WSL without systemd.
    Unavailable,
    /// It is not installed.
    Absent,
    /// It is installed, and starts at the next login.
    Stopped,
    Running,
}

/// The service after an action, or as it was found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceReport {
    pub state: ServiceState,
    /// The configuration it is installed for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<PathBuf>,
    /// When it starts by itself, and where its log is. For people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}
