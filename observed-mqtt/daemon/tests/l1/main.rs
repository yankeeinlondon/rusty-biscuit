//! `mqttd` as a process. The rules themselves are tested in the `observed-mqtt` library
//! and in the server's own tests; these prove that the binary applies them.

#[allow(dead_code)]
#[path = "../../../lib/tests/common/broker.rs"]
mod broker;
mod check_command;
mod deployment;
#[path = "../../../lib/tests/common/private_temp.rs"]
mod private_temp;
mod probing;
mod process;
mod reloading;
mod running;
mod service;
#[cfg(unix)]
mod service_commands;
mod service_definitions;
mod test_layout;
