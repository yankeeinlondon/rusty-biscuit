//! MQTT history for Rusty Biscuit.
//!
//! The default build is the contract every front end shares: broker
//! [profiles](profile), [topic](topic) semantics, the [result model](model),
//! the typed [error catalog](error), and the versioned [request
//! frames](wire). It opens no file except the configuration it is asked to
//! load, and links no database or MQTT client.
//!
//! The `engine` feature adds the dependencies that collection and persistence
//! need. Only the daemon and embedding programs enable it.

pub mod config;
pub mod error;
pub mod model;
pub mod profile;
pub mod secret;
mod strict;
pub mod time;
pub mod topic;
pub mod wire;

pub use config::Config;
pub use error::{ConfigError, Error, ErrorCode, ErrorDetail, Violation};
