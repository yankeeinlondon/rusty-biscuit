//! Contract tests of the default build: no engine, no broker, no database.

mod broker_url;
mod config_editing;
mod config_loading;
#[path = "../common/corpus.rs"]
mod corpus;
mod fixture_corpus;
mod local_connection;
#[path = "../common/private_temp.rs"]
mod private_temp;
mod probe_exchange;
mod probe_messages;
mod request_frames;
mod results;
mod test_layout;
mod time_windows;
mod topics;
