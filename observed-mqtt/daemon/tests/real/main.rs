//! The shipped container image, with real brokers. `just test-real` builds the
//! images and runs these; `observed-mqtt/docs/testing.md` describes them.
#![cfg(unix)]

mod control;
mod load;
mod operation;
mod rig;
mod trouble;
