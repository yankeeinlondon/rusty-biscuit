//! The part of `mqttd` that serves local clients.
//!
//! `mqttd` itself is the supported interface. This library exists so that the
//! tests of the CLI and of the MCP server can run against the real server.

pub mod server;
