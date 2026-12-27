//! Collect from every broker in a configuration file until Ctrl-C.
//!
//! ```sh
//! cargo run -p mqtt --features engine --example collect -- ./mqtt.toml
//! ```
//!
//! Prints a line whenever a connection changes and a summary every ten
//! seconds. Stop it with Ctrl-C and start it again: the history continues.

use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use observed_mqtt::engine::{Engine, Handle};
use observed_mqtt::wire::{ConnectionsQuery, StatusQuery};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let Some(path) = std::env::args_os().nth(1).map(PathBuf::from) else {
        return Err("usage: collect <configuration file>".into());
    };
    let engine = Engine::start(observed_mqtt::Config::load(&path)?).await?;
    let handle = engine.handle();
    tokio::select! {
        result = tokio::signal::ctrl_c() => result?,
        result = report(&handle) => result?,
    }
    let stopped = engine.shutdown(Instant::now() + Duration::from_secs(20)).await?;
    println!("stopped, clean: {}, unsaved messages: {}", stopped.clean, stopped.unsaved);
    Ok(())
}

async fn report(handle: &Handle) -> Result<(), observed_mqtt::Error> {
    let mut last = Vec::new();
    for second in 0u64.. {
        let query = ConnectionsQuery { limit: None, cursor: None };
        let mut lines = Vec::new();
        for connection in handle.connections(&query).await?.data.items {
            let error = connection.last_error.map(|error| format!(": {}", error.message()));
            let error = error.unwrap_or_default();
            lines.push(format!("{} is {:?}{error}", connection.profile, connection.state));
        }
        for line in lines.iter().filter(|line| !last.contains(*line)) {
            println!("{line}");
        }
        last = lines;
        if second % 10 == 0 {
            let status = handle.status(&StatusQuery { request_id: None }).await?.data;
            println!(
                "ready: {}, stored: {} payload bytes, open gaps: {}",
                status.ready, status.storage.payload_bytes, status.active_gaps
            );
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Ok(())
}
