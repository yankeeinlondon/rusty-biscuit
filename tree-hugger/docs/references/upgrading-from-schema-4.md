# Upgrading from Schema 4.x

Part of [Scope-Aware References](../references.md).

This note is for a consumer that read the relationship fields of records
written before schema 5. The field layout did not change; their meaning did.

In schema 4.x, `relations.references`, `dependencies`, `referenced_by` and
`semantics.is_recursive` pointed at "the first declaration with this name".
From schema 5.0 they mean "proven by a `Scoped` occurrence" (see
[Relationship summaries](../references.md#relationship-summaries)). A
consumer now gets edges to the declaration the name really binds, and
`is_recursive` is decided instead of always `Unknown`:

```rust
fn parse() {}
fn run() { let parse = || 1; parse(); }
fn countdown(n: u32) -> u32 { if n == 0 { 0 } else { countdown(n - 1) } }
fn walk(w: &W) { w.walk(); }
```

| Field | 4.x | 5.x |
|---|---|---|
| `run.references` | the function `parse` | the local `let parse` (its own record ID) |
| `fn parse`'s `referenced_by` | `[run]` | `[]` |
| `countdown.semantics.is_recursive` | `Unknown` (never trusted) | `Yes` |
| `parse.semantics.is_recursive` | `Unknown` | `No` |
| `walk.semantics.is_recursive` | `Unknown` | `Unknown` (`w.walk()` is a receiver call) |

Schema 5.0 also lets a file index carry `occurrences` and
`reference_coverage` (only under `Capability::Occurrences`). Schema 5.1
adds an occurrence's optional `import_span` (see
[Selected import provenance](identity-and-written-names.md#selected-import-provenance)).
Later minor versions only add fields; the current version is 5.4, and the
`--json` envelopes report `schema_version` `{"major":5,"minor":4}`. Every
version is listed in [Schema Versions](../symbol-records/versions.md).

Nothing has to be migrated by hand. The schema version is part of the
persistent cache's key, so an analysis stored by an earlier version, 5.0
included, is never read: the file is analyzed again on first use and stored
under the current version (see
[Cache Design](../cache-design/robustness.md#schema-versions-and-extractor-revisions)).
