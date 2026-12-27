//! Everything of `mqttd` except its `main` function.
//!
//! `mqttd` itself is the supported interface. This library exists so that the
//! programs of this package share one command line, and so that tests can replace
//! the service manager and those of the
//! CLI and of the MCP server can run against the real server.

pub mod command;
mod config;
mod health;
mod lifecycle;
mod probe;
mod reload;
pub mod server;
pub mod service;
