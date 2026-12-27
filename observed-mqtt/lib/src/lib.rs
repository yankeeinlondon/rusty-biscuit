//! MQTT history for Rusty Biscuit.
//!
//! The default build is the contract every front end shares: broker
//! [profiles](profile), [topic](topic) semantics, the [result model](model),
//! the typed [error catalog](error), and the versioned [request
//! frames](wire). With them comes the [client] that talks to a running daemon
//! over a private [local connection](ipc), the [editor](config_edit) of the
//! configuration, and the [trial](probe) of a broker by a [helper] program. It
//! links no database or MQTT client.
//!
//! The `engine` feature adds collection and persistence: `engine` connects to
//! the brokers and is the usual entry point, `store` owns the archive, and
//! `query` reads it. Only the daemon and embedding programs enable it.

#[cfg(feature = "engine")]
mod broker;
pub mod client;
pub mod config;
pub mod config_edit;
#[cfg(feature = "engine")]
mod control;
#[cfg(feature = "engine")]
pub mod engine;
pub mod error;
pub mod helper;
pub mod ipc;
pub mod locations;
pub mod model;
mod private_dir;
pub mod probe;
pub mod profile;
#[cfg(feature = "engine")]
pub mod query;
mod schema;
pub mod secret;
mod secrets;
pub mod service;
#[cfg(feature = "engine")]
pub mod store;
mod strict;
pub mod time;
mod tls;
pub mod topic;
pub mod wire;

pub use client::Client;
pub use config::Config;
pub use error::{
    ApprovalProblem, ConfigError, ConfigMismatch, ConnectionProblem, Error, ErrorCode, ErrorDetail,
    OutputProblem, PathProblem, ProbeProblem, RefusedFilter, ServiceProblem, StorageProblem, Violation, WarningCode,
};
pub use strict::is_unambiguous_json;
