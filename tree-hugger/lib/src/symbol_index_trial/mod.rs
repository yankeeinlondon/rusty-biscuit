//! Disposable harness for the symbol index design trial.
//!
//! Hidden and temporary: it pins the trial's inputs, generates its control
//! fixtures, observes what today's extractor and resolver report for them,
//! builds the first-pass index in a private database and measures it. It is
//! not a supported interface and is removed when the design's measurements
//! are recorded. Nothing here writes to the checkout or to the shared cache
//! database.

pub mod expected;
pub mod fixtures;
pub mod index;
pub mod measure;
pub mod model;
pub mod observe;
pub mod pin;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod index_tests;
