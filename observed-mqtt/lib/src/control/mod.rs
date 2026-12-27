//! Changing a broker or a connection, which only an explicit grant allows.
//!
//! [`policy`] is what the configuration grants, and to whom. In the daemon,
//! `authorize` decides one request against it, and `receipt` keeps the durable
//! record of what was asked and what came of it.

#[cfg(feature = "engine")]
pub(crate) mod authorize;
pub mod policy;
#[cfg(feature = "engine")]
pub(crate) mod receipt;
