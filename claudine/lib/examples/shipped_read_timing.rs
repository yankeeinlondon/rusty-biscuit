//! Temporary timing probe for 2026-12-01-shipped-artifact-size: measures
//! the first read of the registered section of Claudine's shipped artifact.
//! Removed in Phase 4 of that fix.

use claudine::composition::schema::bundle::CLAUDINE_TRIGGER_FILES;
use claudine::composition::schema::shipped::{self, Registry};

fn main() {
    let registry = Registry::load(Some(shipped::ARTIFACT));
    assert!(registry.refusal().is_none());
    let start = std::time::Instant::now();
    let registered = std::hint::black_box(registry.registered().expect("accepted registered section"));
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(registered.len(), CLAUDINE_TRIGGER_FILES.len());
    println!("first registered read: {elapsed} ns");
}
