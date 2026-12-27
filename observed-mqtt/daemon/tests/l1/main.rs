//! `mqttd` as a process. The rules themselves are tested in the `observed-mqtt` library
//! and in the server's own tests; these prove that the binary applies them.

#[allow(dead_code)]
#[path = "../../../lib/tests/common/broker.rs"]
mod broker;
mod check_command;
mod deployment;
mod process;
mod running;
mod test_layout;
