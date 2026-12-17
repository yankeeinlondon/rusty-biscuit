//! Disposable harness for the symbol index design trial.
//!
//! Hidden and temporary: it pins the trial's inputs, generates its control
//! fixtures and observes what today's extractor and resolver report for
//! them. It is not a supported interface and is removed when the design's
//! measurements are recorded. Nothing here writes to the checkout or to the
//! shared cache database.

pub mod expected;
pub mod fixtures;
pub mod observe;
pub mod pin;

#[cfg(test)]
mod tests;
