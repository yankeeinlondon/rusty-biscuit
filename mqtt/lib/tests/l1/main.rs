//! Contract tests of the default build: no engine, no broker, no database.

mod broker_url;
mod config_loading;
#[path = "../common/corpus.rs"]
mod corpus;
mod fixture_corpus;
mod local_connection;
mod request_frames;
mod results;
mod test_layout;
mod time_windows;
mod topics;
