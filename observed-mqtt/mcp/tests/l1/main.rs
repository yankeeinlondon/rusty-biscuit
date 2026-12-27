//! `mqtt-mcp` as a process.

#[path = "../../../cli/tests/common/answers.rs"]
mod answers;
#[allow(dead_code)]
#[path = "../../../lib/tests/common/broker.rs"]
mod broker;
mod control;
#[path = "../../../lib/tests/common/corpus.rs"]
mod corpus;
mod documentation;
mod failures;
#[allow(dead_code)]
#[path = "../../../cli/tests/common/fake.rs"]
mod fake;
mod parity;
#[path = "../../../lib/tests/common/private_temp.rs"]
mod private_temp;
mod process;
mod protocol;
mod separation;
#[allow(dead_code)]
#[path = "../../../cli/tests/common/service.rs"]
mod service;
mod session;
mod test_layout;
mod tools;
