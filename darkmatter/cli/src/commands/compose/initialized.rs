//! The one state every `md compose` check after `initialize` judges.
//!
//! A lifecycle run's `initialize` can assign values (`set`) and create or
//! change files before anything reads the document. Every check that runs
//! after it (the reference check, the combined report's passive checks, the
//! shell-approval walk, and composition) must judge the state composition
//! actually uses, never the request as it was before the stack ran.
//!
//! [`Initialized`] is that state. It is built once, from the outcome of
//! `initialize` ([`Initialized::after_initialize`]), or, on a route that runs
//! no `initialize`, from the request composition uses
//! ([`Initialized::without_initialize`]). The checks take `&Initialized`, so
//! none of them can be handed the bootstrap request; the lifecycle host keeps
//! that one only for the events it runs before preparation (a source guard,
//! `cli/tests/l1/initialized_state_guard.rs`, keeps the host to that).
//!
//! What composition uses after `initialize`:
//!
//! - every `set` value, as request **data** over the document's own value of
//!   that key, supplied by the stack (a finding about it names the `set`
//!   action and no line of the document);
//! - the files on disk, which `initialize` already wrote;
//! - the document **as loaded**: a frontmatter verb that rewrites the
//!   document itself changes what later lifecycle actions read, never what
//!   composition composes, so no check reads the rewritten copy either.

use darkmatter::lifecycle::md_host::MdRuntimeState;
use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, Supplier};
use serde_json::{Map, Value};

/// The request every check after `initialize` judges.
///
/// It is also where a check would learn which top-level values the stack
/// supplied (the data the request carries), rather than the document.
#[derive(Clone)]
pub(crate) struct Initialized {
    request: ComposeRequest,
}

impl Initialized {
    /// The state after `initialize` ran under `bootstrap`: `state`'s
    /// assignments installed as data for every later check and composition.
    pub(crate) fn after_initialize(bootstrap: ComposeRequest, state: &MdRuntimeState) -> Self {
        let assigned: Map<String, Value> = state.snapshot().into_iter().collect();
        if assigned.is_empty() {
            return Self { request: bootstrap };
        }
        // Each assigned key is the stack's, so a finding about its value
        // names the action, never the document's displaced value.
        let suppliers: Vec<(String, Supplier)> =
            assigned.keys().map(|key| (key.clone(), Supplier::new("the `initialize` stack's `set` action"))).collect();
        Self {
            request: bootstrap.map_options(|options| {
                options.with_data_overrides(Value::Object(assigned)).with_value_suppliers(suppliers)
            }),
        }
    }

    /// The state of a route that runs no `initialize`: `request` is already
    /// what composition uses.
    pub(crate) fn without_initialize(request: ComposeRequest) -> Self {
        Self { request }
    }

    /// The request the checks and composition read.
    pub(crate) fn request(&self) -> &ComposeRequest {
        &self.request
    }

    /// The same state under options `map` adjusts (a check's passive or
    /// condition-blind variant, or the approvals composition adds).
    #[must_use]
    pub(crate) fn map_options(&self, map: impl FnOnce(ComposeOptions) -> ComposeOptions) -> Self {
        Self { request: self.request.clone().map_options(map) }
    }

    /// The same state with `map` applied to its request (composition's
    /// command-slot session).
    #[must_use]
    pub(crate) fn map_request(&self, map: impl FnOnce(ComposeRequest) -> ComposeRequest) -> Self {
        Self { request: map(self.request.clone()) }
    }
}
