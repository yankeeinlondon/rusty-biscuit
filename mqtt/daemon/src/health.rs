//! `mqttd health`: asking a running daemon how it is.

use std::path::PathBuf;

use mqtt::ipc::Endpoint;
use mqtt::model::{Cursor, ConnectionState};
use mqtt::wire::{ConnectionsQuery, StatusQuery};
use mqtt::{Client, Error, ErrorCode};

use crate::Outcome;

pub async fn check(runtime_dir: Option<PathBuf>, live: bool) -> Outcome {
    let runtime_dir = runtime_dir.or_else(Endpoint::default_runtime_dir).ok_or_else(|| {
        Error::new(ErrorCode::DaemonUnavailable, "name the runtime directory with --runtime-dir")
    })?;
    let client = Client::new(Endpoint::new(&runtime_dir)?);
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
    let mut cursor: Option<Cursor> = None;
    loop {
        let page = client.connections(&ConnectionsQuery { limit: None, cursor }).await?.data;
        for connection in page.items {
            if connection.state == ConnectionState::Ready {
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
