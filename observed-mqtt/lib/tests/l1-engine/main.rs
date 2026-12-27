//! Tests of the `engine` feature: the libraries it links, the archive, and
//! collection from a scripted broker.

mod archive;
#[path = "../common/broker.rs"]
mod broker;
mod collection;
mod common;
mod control;
#[path = "../common/corpus.rs"]
mod corpus;
mod ingestion;
mod lifecycle;
mod linked_libraries;
mod paging;
#[path = "../common/private_temp.rs"]
mod private_temp;
mod probing;
mod queries;
mod reloading;
mod retention;
mod rig;
mod subscriptions;
mod system_topics;
mod transports;
mod watching;
