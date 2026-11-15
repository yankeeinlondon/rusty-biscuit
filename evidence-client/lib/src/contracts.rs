//! Document generations this client reads and writes.
//!
//! The existing generations are owned by `scripts/ci/schema.py` and
//! `scripts/ci-rollup.rs` until their readers move here; the `l1` suite fails
//! if this table and theirs disagree. `docs/cicd/schema-versions.md` lists the
//! same numbers for humans.

/// A document family and the one `schema_version` this client accepts for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generation {
    pub kind: &'static str,
    pub version: u32,
}

/// Existing generations, unchanged by the move to R2.
pub const EXISTING: &[Generation] = &[
    Generation { kind: "collection", version: 3 },
    Generation { kind: "receipt", version: 2 },
    // The version-1 receipt is read for legacy import, never written.
    Generation { kind: "legacy-receipt", version: 1 },
    Generation { kind: "scope-receipt", version: 1 },
    Generation { kind: "certification", version: 1 },
    Generation { kind: "expected-listing", version: 2 },
    Generation { kind: "completion", version: 1 },
    Generation { kind: "resolved-plan", version: 7 },
    Generation { kind: "results", version: 5 },
];

/// Documents introduced with R2 storage. Each carries `kind` and
/// `schema_version`, and a reader refuses an unknown version before reading
/// any other field.
pub const INTRODUCED: &[Generation] = &[
    Generation { kind: "cell_record", version: 1 },
    Generation { kind: "cell_index", version: 1 },
    Generation { kind: "main_pointer", version: 1 },
    Generation { kind: "attachment_manifest", version: 1 },
    Generation { kind: "promotion_boundary", version: 1 },
    Generation { kind: "anchor_envelope", version: 1 },
    Generation { kind: "release_manifest", version: 1 },
    Generation { kind: "publication_result", version: 1 },
    Generation { kind: "retention_certificate", version: 1 },
    Generation { kind: "sweep_manifest", version: 1 },
    Generation { kind: "pending_bundle", version: 1 },
    Generation { kind: "migration_journal", version: 1 },
    Generation { kind: "cutover_state", version: 1 },
    Generation { kind: "command_observation", version: 1 },
    Generation { kind: "decision", version: 1 },
    Generation { kind: "pin", version: 1 },
    Generation { kind: "compatibility", version: 1 },
];

/// The generation of `kind`, if this client knows it.
pub fn generation(kind: &str) -> Option<Generation> {
    EXISTING.iter().chain(INTRODUCED).find(|generation| generation.kind == kind).copied()
}
