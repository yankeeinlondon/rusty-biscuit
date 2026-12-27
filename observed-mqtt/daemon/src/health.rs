//! `mqttd health`: asking a running daemon how it is.

use std::path::PathBuf;

use observed_mqtt::model::{Cursor, ConnectionState};
use observed_mqtt::wire::{ConnectionsQuery, StatusQuery};

use crate::command::{Outcome, client};

pub async fn check(runtime_dir: Option<PathBuf>, live: bool) -> Outcome {
    let client = client(runtime_dir)?;
    if live {
        client.live().await?;
        eprintln!("mqttd: alive");
        return Ok(true);
    }
    let status = client.status(&StatusQuery { request_id: None }).await?.data;
    if status.ready {
        eprintln!("mqttd: ready");
        return Ok(true);
    }
    eprintln!("mqttd: not ready");
    if !status.storage.writable {
        eprintln!("  the archive cannot be written");
    }
    if status.idle {
        eprintln!("  no broker is enabled");
        return Ok(false);
    }
    let mut cursor: Option<Cursor> = None;
    loop {
        let page = client.connections(&ConnectionsQuery { limit: None, cursor }).await?.data;
        for connection in page.items {
            if matches!(connection.state, ConnectionState::Ready | ConnectionState::Disabled) {
                continue;
            }
            let reason = connection.last_error.map(|error| format!(": {error}")).unwrap_or_default();
            let state = format!("{:?}", connection.state).to_lowercase();
            eprintln!("  {} is {state}{reason}", connection.profile);
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            return Ok(false);
        }
    }
}
