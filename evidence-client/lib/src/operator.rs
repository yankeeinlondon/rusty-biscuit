//! Operator commands over the account that holds the evidence bucket:
//! provisioning the bucket, its lifecycle rule, and its tokens
//! ([`provision`]), account-wide Free-plan usage ([`usage`]), a capacity
//! inventory of the bucket's objects ([`inventory`]), exact legacy Worker
//! retirement ([`retirement`]), and the append-only operations journal
//! ([`journal`]).
//!
//! Management requests use a Cloudflare API token and account ID
//! ([`cloudflare::Management`]), separate from the bucket's object
//! credentials, and nothing here ever prints, logs, or journals either.
//! See `evidence-client/docs/operations.md`.

pub mod cloudflare;
pub mod inventory;
pub mod journal;
mod private;
pub mod provision;
pub mod retirement;
pub mod usage;

/// The production evidence bucket.
pub const BUCKET: &str = "rusty-biscuit-evidence";
