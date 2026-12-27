//! `mqttd reload`: having a running daemon apply its edited configuration.

use std::path::PathBuf;

use observed_mqtt::model::{Application, ReloadResult};
use observed_mqtt::wire::ConfigIdentityQuery;
use observed_mqtt::{Error, ErrorCode, ErrorDetail};

use crate::command::{Outcome, client};

pub async fn reload(runtime_dir: Option<PathBuf>) -> Outcome {
    let client = client(runtime_dir)?;
    let identity = client.config_identity(&ConfigIdentityQuery {}).await?.data;
    let reply = client.reload(identity.binding).await;
    let result = reply.outcome.inspect_err(|error| {
        // Asked a moment ago, it did answer, so it may have the request.
        if error.code() == ErrorCode::DaemonUnavailable {
            let id = reply.request_id;
            eprintln!("mqttd: the configuration may be in effect; `mqtt status --request-id {id}` tells");
        }
    })?;
    if result.application == Application::RestartRequired {
        return Err(restart_required(result));
    }
    eprintln!("mqttd: the configuration is in effect");
    let ReloadResult { added, changed, removed, unchanged, .. } = result;
    let lists = [("added", added), ("changed", changed), ("removed", removed), ("unchanged", unchanged)];
    for (name, profiles) in lists {
        if !profiles.is_empty() {
            let profiles: Vec<String> = profiles.iter().map(ToString::to_string).collect();
            eprintln!("  {name}: {}", profiles.join(", "));
        }
    }
    Ok(true)
}

fn restart_required(result: ReloadResult) -> Error {
    let names: Vec<String> = result.restart.iter().map(ToString::to_string).collect();
    let message = format!("restart mqttd to change {}; nothing was applied", names.join(", "));
    Error::new(ErrorCode::DaemonRestartRequired, message)
        .with_detail(ErrorDetail::Restart { settings: result.restart })
}
