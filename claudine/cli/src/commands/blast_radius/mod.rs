//! Support for `claudine blast-radius`.

// The `select-tests` command that drives this lands in a later phase; until
// then only its tests call it.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) mod slices;
