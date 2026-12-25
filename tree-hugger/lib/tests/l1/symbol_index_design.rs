//! Executes the SQL of the symbol-index storage design
//! (`docs/cache-design/symbol-index.md`, cache layout 2) against an
//! in-memory database with the bundled SQLite.
//!
//! The layout is designed but not yet built, so the topic's fenced SQL is
//! the contract. Every statement below is taken from the topic verbatim, by
//! heading, so a change to the design that breaks publication guards,
//! change routing, aggregate coverage or the record projections fails here.

use std::collections::BTreeMap;

use rusqlite::types::Value;
use rusqlite::{Connection, params};

const TOPIC: &str = include_str!("../../../docs/cache-design/symbol-index.md");

/// The fenced blocks of `language` in the section under `heading` (a full
/// heading line such as `#### Exact name`), up to the next heading of the
/// same or a higher level.
fn fences(heading: &str, language: &str) -> Vec<String> {
    let level = heading.chars().take_while(|c| *c == '#').count();
    let mut lines = TOPIC.lines().skip_while(|line| *line != heading);
    assert!(lines.next().is_some(), "the topic has a `{heading}` section");
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    let open = format!("```{language}");
    for line in lines {
        if current.is_none() {
            let depth = line.chars().take_while(|c| *c == '#').count();
            if depth > 0 && depth <= level && line[depth..].starts_with(' ') {
                break;
            }
            if line == open {
                current = Some(String::new());
            }
        } else if line == "```" {
            blocks.push(current.take().unwrap());
        } else if let Some(block) = current.as_mut() {
            block.push_str(line);
            block.push('\n');
        }
    }
    blocks
}

fn sql(heading: &str, index: usize) -> String {
    fences(heading, "sql").swap_remove(index)
}

/// Splits a block of plain statements (no trigger bodies) at the `;` that
/// ends a line outside a `--` comment.
fn statements(block: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut buffer = String::new();
    for line in block.lines() {
        buffer.push_str(line);
        buffer.push('\n');
        let trimmed = line.trim_end();
        if !trimmed.trim_start().starts_with("--") && trimmed.ends_with(';') {
            out.push(std::mem::take(&mut buffer));
        }
    }
    if !buffer.trim().is_empty() {
        out.push(buffer);
    }
    out
}

type Params = BTreeMap<&'static str, Value>;

fn blob(bytes: &[u8]) -> Value {
    Value::Blob(bytes.to_vec())
}

/// A native Unix `PathKey` (tag `0x00` then the bytes).
fn key(path: &str) -> Value {
    let mut bytes = vec![0u8];
    bytes.extend_from_slice(path.as_bytes());
    Value::Blob(bytes)
}

struct Db {
    conn: Connection,
}

/// Outcome of one statement: its rows and `changes()`.
struct Ran {
    rows: Vec<Vec<Value>>,
    changes: u64,
    columns: Vec<String>,
}

impl Db {
    /// A fresh layout-2 schema with one profile and two checkouts:
    /// checkout 1 holds packages 1 and 4 in area 2, plus its checkout
    /// scope 3; checkout 2 holds package 5.
    fn new() -> Self {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        let inherited = sql("#### Inherited from layout 1", 0);
        let index = sql("#### Index block", 0);
        conn.execute_batch(&inherited).unwrap();
        conn.execute_batch(&index).unwrap();
        conn.execute("INSERT INTO index_identity VALUES (1, ?1, 1)", params![vec![7u8; 16]]).unwrap();
        conn.execute("INSERT INTO capability_profile VALUES (1, ?1, 'core')", params![vec![0u8; 32]]).unwrap();
        for (id, root) in [(1, "/repo"), (2, "/other")] {
            conn.execute("INSERT INTO checkout VALUES (?1, ?2, ?3, 0)", params![id, key_bytes(root), vec![id as u8; 16]])
                .unwrap();
        }
        for (id, checkout, kind, root, area) in [
            (2, 1, "area", "pkgs", None),
            (1, 1, "package", "pkgs/pkg", Some(2)),
            (4, 1, "package", "pkgs/gone", Some(2)),
            (3, 1, "checkout", "", None),
            (5, 2, "package", "pkg", None),
        ] {
            conn.execute(
                "INSERT INTO scope (scope_id, checkout_id, kind, root_key, area_scope_id, last_use) VALUES (?1, ?2, ?3, ?4, ?5, 0)",
                params![id, checkout, kind, key_bytes(root), area],
            )
            .unwrap();
        }
        Db { conn }
    }

    fn run(&self, statement: &str, params: &Params) -> Ran {
        let mut stmt = self.conn.prepare(statement).unwrap_or_else(|e| panic!("{e}: {statement}"));
        for index in 1..=stmt.parameter_count() {
            let name = stmt.parameter_name(index).unwrap().trim_start_matches(':').to_string();
            let value = params.get(name.as_str()).unwrap_or_else(|| panic!("no :{name} for {statement}"));
            stmt.raw_bind_parameter(index, value.clone()).unwrap();
        }
        let columns: Vec<String> = stmt.column_names().into_iter().map(String::from).collect();
        let width = columns.len();
        let mut rows = Vec::new();
        {
            let mut cursor = stmt.raw_query();
            while let Some(row) = cursor.next().unwrap_or_else(|e| panic!("{e}: {statement}")) {
                rows.push((0..width).map(|i| row.get::<_, Value>(i).unwrap()).collect());
            }
        }
        Ran { rows, changes: self.conn.changes(), columns }
    }

    /// Runs a documented write transaction; commits only when the last
    /// statement changed exactly one row (the head compare-and-swap).
    fn transaction(&self, block: &str, params: &Params) -> bool {
        self.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        let mut last = 0;
        for statement in statements(block) {
            last = self.run(&statement, params).changes;
        }
        let commit = last == 1;
        self.conn.execute_batch(if commit { "COMMIT" } else { "ROLLBACK" }).unwrap();
        commit
    }

    fn int(&self, query: &str) -> i64 {
        self.conn.query_row(query, [], |row| row.get(0)).unwrap()
    }

    fn serial(&self, scope: i64) -> i64 {
        self.int(&format!("SELECT invalidation_serial FROM scope WHERE scope_id = {scope}"))
    }

    fn head(&self, scope: i64) -> Option<i64> {
        self.conn
            .query_row(
                "SELECT head_capture_id FROM scope_head WHERE scope_id = ?1 AND family = 'declarations'",
                [scope],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn marker(&self, capture: i64) -> (String, i64, i64, i64) {
        self.conn
            .query_row(
                "SELECT state, files, rows, limits FROM index_coverage WHERE capture_id = ?1 AND family = 'declarations'",
                [capture],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap()
    }

    /// `Claiming a capture`, verbatim; returns the claim's parameters.
    fn claim(&self, scope: i64) -> Params {
        let mut p = Params::new();
        p.insert("scope", Value::Integer(scope));
        p.insert("family", Value::Text("declarations".into()));
        p.insert("profile", Value::Integer(1));
        p.insert("revision", Value::Integer(1));
        p.insert("claim", blob(&[scope as u8; 16]));
        p.insert("now", Value::Integer(10));
        p.insert("observation", blob(&[0; 32]));
        self.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        let mut capture = None;
        for statement in statements(&sql("#### Claiming a capture", 0)) {
            if let Some(row) = self.run(&statement, &p).rows.first() {
                capture = Some(row[0].clone());
            }
        }
        self.conn.execute_batch("COMMIT").unwrap();
        let capture = capture.expect("the claim returns its capture ID");
        let Value::Integer(id) = capture else { panic!("capture ID") };
        let (head, invalidation): (i64, i64) = self
            .conn
            .query_row(
                "SELECT base_head_serial, base_invalidation_serial FROM capture WHERE capture_id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        p.insert("capture", capture);
        p.insert("base_head_serial", Value::Integer(head));
        p.insert("base_invalidation_serial", Value::Integer(invalidation));
        p
    }

    /// `Publishing declarations` for a package.
    fn publish_package(&self, claim: &Params, rows: i64) -> bool {
        let mut p = claim.clone();
        p.insert("files", Value::Integer(i64::from(rows > 0)));
        p.insert("rows", Value::Integer(rows));
        p.insert("inventory", Value::Text("complete".into()));
        self.transaction(&sql("#### Publishing declarations", 0), &p)
    }

    /// `Publishing an area or checkout` with the inventory's members.
    fn publish_aggregate(&self, claim: &Params, members: &[i64], inventory: &str) -> bool {
        let mut p = claim.clone();
        p.insert("members", Value::Text(format!("{members:?}")));
        p.insert("inventory", Value::Text(inventory.into()));
        self.transaction(&sql("#### Publishing an area or checkout", 0), &p)
    }

    /// `Recording an observed change`.
    fn observe(&self, checkout: i64, path: Option<&str>, absolute: &str) {
        let mut p = Params::new();
        p.insert("checkout", Value::Integer(checkout));
        p.insert("path", path.map_or(Value::Null, key));
        p.insert("absolute_path", key(absolute));
        let block = sql("#### Recording an observed change", 0);
        assert_eq!(statements(&block).len(), 1, "the routing is one statement");
        self.run(&block, &p);
    }

    fn record_input(&self, capture: &Params, kind: &str, anchor: &str, path: &str) {
        self.conn
            .execute(
                "INSERT INTO capture_input VALUES (?1, ?2, ?3, ?4, 'present', ?5)",
                params![capture["capture"], kind, anchor, key_bytes(path), vec![1u8; 32]],
            )
            .unwrap();
    }
}

fn key_bytes(path: &str) -> Vec<u8> {
    let Value::Blob(bytes) = key(path) else { unreachable!() };
    bytes
}

fn published_package(db: &Db, scope: i64) -> Params {
    let claim = db.claim(scope);
    assert!(db.publish_package(&claim, 1), "control: an unchanged package publishes");
    claim
}

// R1-F1: every head-moving publication carries the invalidation guard.

#[test]
fn a_package_publication_after_a_recorded_listing_change_is_refused() {
    let db = Db::new();
    let earlier = published_package(&db, 1);
    let claim = db.claim(1);
    db.record_input(&claim, "listing", "checkout", "pkgs/pkg");
    db.observe(1, Some("pkgs/pkg"), "/repo/pkgs/pkg");
    assert_eq!(db.serial(1), 1);
    assert!(!db.publish_package(&claim, 1));
    assert_eq!(db.head(1), Some(earlier["capture"].as_i64()));
}

#[test]
fn an_area_publication_after_a_recorded_listing_change_is_refused() {
    let db = Db::new();
    published_package(&db, 1);
    let control = db.claim(2);
    assert!(db.publish_aggregate(&control, &[1], "complete"), "control: an unchanged area publishes");
    let claim = db.claim(2);
    db.record_input(&claim, "listing", "checkout", "pkgs");
    db.observe(1, Some("pkgs"), "/repo/pkgs");
    assert_eq!(db.serial(2), 1);
    assert!(!db.publish_aggregate(&claim, &[1], "complete"));
    assert_eq!(db.head(2), Some(control["capture"].as_i64()), "the earlier area head stays");
}

#[test]
fn a_checkout_publication_after_a_recorded_listing_change_is_refused() {
    let db = Db::new();
    let area = db.claim(2);
    assert!(db.publish_aggregate(&area, &[], "complete"));
    let control = db.claim(3);
    assert!(db.publish_aggregate(&control, &[2], "complete"), "control: an unchanged checkout publishes");
    let claim = db.claim(3);
    db.record_input(&claim, "listing", "checkout", "");
    db.observe(1, Some(""), "/repo");
    assert!(!db.publish_aggregate(&claim, &[2], "complete"));
    assert_eq!(db.head(3), Some(control["capture"].as_i64()));
}

#[test]
fn a_dormant_link_publication_carries_the_same_invalidation_guard() {
    let db = Db::new();
    let declarations = published_package(&db, 1);
    db.conn
        .execute("INSERT INTO scope_head (scope_id, family, profile_id) VALUES (1, 'links', 1)", [])
        .unwrap();
    let mut p = declarations.clone();
    p.insert("declarations_capture_id", declarations["capture"].clone());
    p.insert("base_head_serial", Value::Integer(0));
    p.insert("base_invalidation_serial", Value::Integer(0));
    let head_update = sql("#### Publishing links (dormant)", 0);
    db.conn.execute_batch("BEGIN").unwrap();
    assert_eq!(db.run(&head_update, &p).changes, 1, "control: an unchanged scope moves the links head");
    db.conn.execute_batch("ROLLBACK").unwrap();
    db.conn.execute("UPDATE scope SET invalidation_serial = 1 WHERE scope_id = 1", []).unwrap();
    assert_eq!(db.run(&head_update, &p).changes, 0);
}

#[test]
fn eviction_visibility_makes_an_in_flight_publication_fail() {
    let db = Db::new();
    let earlier = published_package(&db, 1);
    let claim = db.claim(1);
    let visibility = statements(&sql("#### Deleting rows", 0));
    db.run(&visibility[0], &earlier);
    assert!(!db.publish_package(&claim, 1), "the head serial moved");
}

#[test]
fn an_early_advisory_batch_never_replaces_a_complete_head() {
    let db = Db::new();
    let mut p = db.claim(1);
    p.insert("batch", Value::Integer(0));
    p.insert("files", Value::Integer(1));
    p.insert("rows", Value::Integer(1));
    db.transaction(&sql("#### Early advisory batches", 0), &p);
    let advisory: Option<i64> =
        db.conn.query_row("SELECT advisory_capture_id FROM scope_head WHERE scope_id = 1", [], |r| r.get(0)).unwrap();
    assert_eq!(advisory, Some(p["capture"].as_i64()));
    let state: String = db
        .conn
        .query_row("SELECT state FROM index_coverage WHERE capture_id = ?1 AND family = 'suggestions'", [p["capture"].as_i64()], |r| r.get(0))
        .unwrap();
    assert_eq!(state, "partial");
    assert!(db.publish_package(&p, 1));

    let mut next = db.claim(1);
    next.insert("batch", Value::Integer(0));
    next.insert("files", Value::Integer(1));
    next.insert("rows", Value::Integer(1));
    db.transaction(&sql("#### Early advisory batches", 0), &next);
    let (head, advisory): (Option<i64>, Option<i64>) = db
        .conn
        .query_row("SELECT head_capture_id, advisory_capture_id FROM scope_head WHERE scope_id = 1", [], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!((head, advisory), (Some(p["capture"].as_i64()), None));
}

// R1-F2: change routing by both identities of a recorded input.

#[test]
fn every_input_kind_is_routed_for_either_anchor() {
    for kind in ["source", "config", "ignore", "listing", "probe"] {
        for (anchor, path, relative) in
            [("checkout", "pkgs/pkg/Cargo.toml", Some("pkgs/pkg/Cargo.toml")), ("absolute", "/home/u/.gitignore_global", None)]
        {
            let db = Db::new();
            let claim = db.claim(1);
            db.record_input(&claim, kind, anchor, path);
            let absolute = if anchor == "absolute" { path.to_string() } else { format!("/repo/{path}") };
            db.observe(1, relative, &absolute);
            assert_eq!(db.serial(1), 1, "{kind} input anchored {anchor}");
            assert!(!db.publish_package(&claim, 1), "{kind} input anchored {anchor}: stale claim refused");
        }
    }
}

#[test]
fn an_unrelated_or_other_checkout_path_routes_nowhere() {
    let db = Db::new();
    let claim = db.claim(1);
    db.record_input(&claim, "source", "checkout", "pkgs/pkg/src/lib.rs");
    // The same relative path reported by another checkout is another file.
    db.observe(2, Some("pkgs/pkg/src/lib.rs"), "/other/pkgs/pkg/src/lib.rs");
    // An absolute event never matches a checkout-relative key spelled the same.
    db.observe(1, None, "pkgs/pkg/src/lib.rs");
    db.observe(1, Some("pkgs/pkg/src/main.rs"), "/repo/pkgs/pkg/src/main.rs");
    assert_eq!(db.serial(1), 0);
    assert!(db.publish_package(&claim, 1));
}

#[test]
fn a_shared_global_ignore_change_invalidates_every_observing_checkout() {
    let db = Db::new();
    let first = db.claim(1);
    let second = db.claim(5);
    db.record_input(&first, "ignore", "absolute", "/home/u/.gitignore_global");
    db.record_input(&second, "ignore", "absolute", "/home/u/.gitignore_global");
    db.observe(1, None, "/home/u/.gitignore_global");
    assert_eq!((db.serial(1), db.serial(5)), (1, 1));
}

#[test]
fn a_published_capture_predating_an_external_change_reads_as_stale() {
    let db = Db::new();
    let claim = db.claim(1);
    db.record_input(&claim, "ignore", "absolute", "/home/u/.gitignore_global");
    assert!(db.publish_package(&claim, 1));
    db.observe(1, None, "/home/u/.gitignore_global");
    // The freshness rule: `stale` once the scope's serial moved past the capture's base.
    let base = db.int(&format!("SELECT base_invalidation_serial FROM capture WHERE capture_id = {}", claim["capture"].as_i64()));
    assert!(db.serial(1) > base);
}

#[test]
fn an_aggregate_that_witnessed_an_affected_member_reads_as_stale() {
    let db = Db::new();
    let member = db.claim(1);
    db.record_input(&member, "source", "checkout", "pkgs/pkg/src/lib.rs");
    assert!(db.publish_package(&member, 1));
    let area = db.claim(2);
    assert!(db.publish_aggregate(&area, &[1], "complete"));
    let checkout = db.claim(3);
    assert!(db.publish_aggregate(&checkout, &[2], "complete"));
    db.observe(1, Some("pkgs/pkg/src/lib.rs"), "/repo/pkgs/pkg/src/lib.rs");
    assert_eq!((db.serial(1), db.serial(2)), (1, 1), "the member and the area that witnessed it");
    assert_eq!(db.serial(3), 1, "the checkout witnessed the area capture that witnessed the member");
}

// R1-F3: every record projection returns the complete record.

/// `rust-control`'s `src/alpha.rs#parse`, stated independently of the SQL.
#[derive(Debug, PartialEq, Eq)]
struct Record {
    symbol_id: Vec<u8>,
    name: String,
    qualified_name: String,
    kind: i64,
    portable: String,
    span: [i64; 6],
}

fn parse_at(start: i64, line: i64) -> Record {
    Record {
        symbol_id: vec![9; 32],
        name: "parse".into(),
        qualified_name: "alpha::parse".into(),
        kind: 0,
        portable: "src/alpha.rs".into(),
        span: [start, start + 48, line, 1, line + 2, 2],
    }
}

fn decode(ran: &Ran) -> Vec<Record> {
    let column = |row: &Vec<Value>, name: &str| -> Value {
        let at = ran.columns.iter().position(|c| c == name).unwrap_or_else(|| panic!("projection lacks `{name}`"));
        row[at].clone()
    };
    let int = |v: Value| match v {
        Value::Integer(i) => i,
        other => panic!("{other:?}"),
    };
    let text = |v: Value| match v {
        Value::Text(t) => t,
        other => panic!("{other:?}"),
    };
    ran.rows
        .iter()
        .map(|row| {
            assert_eq!(column(row, "has_fact"), Value::Integer(1));
            Record {
                symbol_id: match column(row, "symbol_id") {
                    Value::Blob(b) => b,
                    other => panic!("{other:?}"),
                },
                name: text(column(row, "name")),
                qualified_name: text(column(row, "qualified_name")),
                kind: int(column(row, "kind")),
                portable: text(column(row, "portable")),
                span: ["start_byte", "end_byte", "start_line", "start_column", "end_line", "end_column"]
                    .map(|name| int(column(row, name))),
            }
        })
        .collect()
}

/// Stages one file through the documented `Staging declarations` block.
fn stage(db: &Db, claim: &Params, analysis: u8, start: i64, line: i64) {
    db.conn
        .execute("INSERT OR IGNORE INTO analysis VALUES (?1, 'Rust', 1, x'', 1)", params![vec![analysis; 32]])
        .unwrap();
    let mut p = claim.clone();
    let expected = parse_at(start, line);
    for (name, value) in [
        ("analysis", blob(&[analysis; 32])),
        ("fact_revision", Value::Integer(1)),
        ("kind", Value::Integer(0)),
        ("qualified", Value::Text(expected.qualified_name.clone())),
        ("ordinal", Value::Integer(0)),
        ("name", Value::Text(expected.name.clone())),
        ("authored_struct", Value::Integer(1)),
        ("docblocked", Value::Integer(0)),
        ("commented", Value::Null),
        ("local", Value::Integer(0)),
        ("start_byte", Value::Integer(expected.span[0])),
        ("end_byte", Value::Integer(expected.span[1])),
        ("start_line", Value::Integer(expected.span[2])),
        ("start_column", Value::Integer(expected.span[3])),
        ("end_line", Value::Integer(expected.span[4])),
        ("end_column", Value::Integer(expected.span[5])),
        ("generation", Value::Integer(1)),
        ("cardinality", Value::Integer(1)),
        ("fact_digest", blob(&[analysis; 32])),
        ("path", key("src/alpha.rs")),
        ("version", blob(&[analysis; 32])),
        ("portable", Value::Text("src/alpha.rs".into())),
        ("display", Value::Text("src/alpha.rs".into())),
        ("symbol_id", blob(&expected.symbol_id)),
        ("placement", Value::Null),
        ("batch", Value::Integer(0)),
        ("source_digest", blob(&[analysis; 32])),
    ] {
        p.insert(name, value);
    }
    db.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
    for statement in statements(&sql("#### Staging declarations", 0)) {
        db.run(&statement, &p);
    }
    db.conn.execute_batch("COMMIT").unwrap();
}

/// Every full-record lookup of the topic, with the parameters that select
/// the one staged declaration.
fn projections(capture: &Params) -> Vec<(&'static str, String, Params)> {
    let mut base = Params::new();
    base.insert("capture", capture["capture"].clone());
    base.insert("scope", Value::Integer(1));
    let with = |extra: &[(&'static str, Value)]| {
        let mut p = base.clone();
        p.extend(extra.iter().cloned());
        p
    };
    vec![
        ("exact name", sql("#### Exact name", 0), with(&[("name", Value::Text("alpha::parse".into()))])),
        (
            "prefix glob",
            sql("#### Name glob", 0),
            with(&[("prefix", Value::Text("alpha::par".into())), ("prefix_end", Value::Text("alpha::pas".into()))]),
        ),
        ("kinds and flags", sql("#### Kinds and flags", 0), with(&[("kinds", Value::Text("[0]".into()))])),
        ("authored struct", sql("#### Kinds and flags", 1), with(&[("type_kind", Value::Integer(0))])),
        ("by instance", sql("#### Exact name", 2), with(&[("instances", Value::Text("[1, 2]".into()))])),
    ]
}

#[test]
fn every_record_projection_returns_the_complete_record() {
    let db = Db::new();
    let first = db.claim(1);
    stage(&db, &first, 1, 23, 2);
    assert!(db.publish_package(&first, 1));
    // A span shift: a comment added above moves the declaration in a new version.
    let second = db.claim(1);
    stage(&db, &second, 2, 40, 3);
    assert!(db.publish_package(&second, 1));

    for (capture, expected) in [(&first, parse_at(23, 2)), (&second, parse_at(40, 3))] {
        for (label, query, params) in projections(capture) {
            let records = decode(&db.run(&query, &params));
            assert_eq!(records, vec![parse_at(expected.span[0], expected.span[2])], "{label}");
        }
    }

    // A path-glob narrowing yields instance IDs, then the full projection.
    let mut narrow = Params::new();
    narrow.insert("capture", second["capture"].clone());
    narrow.insert("scope", Value::Integer(1));
    narrow.insert("path_prefix", key("src/"));
    narrow.insert("path_prefix_end", key("src0"));
    let candidates = db.run(&sql("#### Name glob", 2), &narrow);
    let ids: Vec<String> = candidates.rows.iter().map(|row| format!("{:?}", row[0].as_i64())).collect();
    let mut by_instance = narrow.clone();
    by_instance.insert("instances", Value::Text(format!("[{}]", ids.join(","))));
    assert_eq!(decode(&db.run(&sql("#### Exact name", 2), &by_instance)), vec![parse_at(40, 3)]);
}

#[test]
fn the_record_projections_use_their_documented_plans() {
    let db = Db::new();
    let claim = db.claim(1);
    for (label, heading, index) in [
        ("exact name", "#### Exact name", 0),
        ("by instance", "#### Exact name", 2),
        ("prefix glob", "#### Name glob", 0),
        ("kinds and flags", "#### Kinds and flags", 0),
        ("authored struct", "#### Kinds and flags", 1),
        ("observed change", "#### Recording an observed change", 0),
    ] {
        let query = sql(heading, index);
        let documented: Vec<String> = fences(heading, "text")
            .into_iter()
            .nth(index)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect();
        let mut params = projections(&claim).into_iter().map(|(_, _, p)| p).fold(Params::new(), |mut all, p| {
            all.extend(p);
            all
        });
        params.insert("checkout", Value::Integer(1));
        params.insert("path", key("x"));
        params.insert("absolute_path", key("/x"));
        let plan = db.run(&format!("EXPLAIN QUERY PLAN {query}"), &params);
        let actual: Vec<String> = plan
            .rows
            .iter()
            .map(|row| match &row[3] {
                Value::Text(detail) => detail.clone(),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(actual, documented, "{label}");
    }
}

// R1-F4: aggregate coverage separates established empty membership from
// missing evidence.

#[test]
fn a_complete_inventory_with_no_members_is_a_verified_empty_aggregate() {
    for scope in [2, 3] {
        let db = Db::new();
        let claim = db.claim(scope);
        assert!(db.publish_aggregate(&claim, &[], "complete"));
        assert_eq!(db.marker(claim["capture"].as_i64()), ("complete".into(), 0, 0, 0), "scope {scope}");
    }
}

#[test]
fn aggregate_coverage_follows_its_members_and_its_own_inventory() {
    let cases: [(&str, Option<&str>, i64, &str, &str); 6] = [
        ("missing member head", None, 1, "complete", "partial"),
        ("partial member", Some("partial"), 1, "complete", "partial"),
        ("complete member", Some("complete"), 1, "complete", "complete"),
        ("complete empty member", Some("complete"), 0, "complete", "complete"),
        ("incomplete inventory, complete member", Some("complete"), 1, "incomplete", "partial"),
        ("incomplete inventory, no members", None, 0, "incomplete", "partial"),
    ];
    for (label, member, rows, inventory, expected) in cases {
        let db = Db::new();
        let mut members = vec![];
        if let Some(state) = member {
            let claim = db.claim(1);
            assert!(db.publish_package(&claim, rows));
            db.conn
                .execute("UPDATE index_coverage SET state = ?1 WHERE capture_id = ?2", params![state, claim["capture"]])
                .unwrap();
            members.push(1);
        } else if rows > 0 {
            members.push(1);
        }
        let area = db.claim(2);
        assert!(db.publish_aggregate(&area, &members, inventory), "{label}");
        assert_eq!(db.marker(area["capture"].as_i64()).0, expected, "{label}");
    }
}

#[test]
fn an_empty_package_publishes_a_complete_zero_row_marker() {
    let db = Db::new();
    let claim = db.claim(1);
    assert!(db.publish_package(&claim, 0));
    assert_eq!(db.marker(claim["capture"].as_i64()), ("complete".into(), 0, 0, 0));
}

#[test]
fn aggregate_membership_comes_from_the_inventory_and_counts_its_own_limits() {
    let db = Db::new();
    published_package(&db, 1);
    let area = db.claim(2);
    db.conn
        .execute(
            "INSERT INTO coverage_limit (capture_id, family, ordinal, reason) VALUES (?1, 'declarations', 0, 'missing_inventory')",
            params![area["capture"]],
        )
        .unwrap();
    // Scope 4 still names the area but the inventory no longer records it.
    assert!(db.publish_aggregate(&area, &[1], "incomplete"));
    let witnessed: Vec<i64> = db
        .conn
        .prepare("SELECT member_scope_id FROM capture_scope WHERE capture_id = ?1")
        .unwrap()
        .query_map([area["capture"].as_i64()], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(witnessed, vec![1]);
    assert_eq!(db.marker(area["capture"].as_i64()), ("partial".into(), 1, 1, 1));
}

const INPUT_KINDS: [&str; 5] = ["source", "config", "ignore", "listing", "probe"];

/// One recorded input per anchor: `(anchor, stored path, checkout-relative event path)`.
const ANCHORS: [(&str, &str, Option<&str>); 2] =
    [("checkout", "pkgs/pkg/Cargo.toml", Some("pkgs/pkg/Cargo.toml")), ("absolute", "/home/u/.gitignore_global", None)];

/// Delivers a change to the anchored input recorded by [`ANCHORS`].
fn observe_anchored(db: &Db, anchor: &str, path: &str, relative: Option<&str>) {
    let absolute = if anchor == "absolute" { path.to_string() } else { format!("/repo/{path}") };
    db.observe(1, relative, &absolute);
}

/// An aggregate scope and the member scopes its inventory records.
type Aggregate = (i64, &'static [i64]);

/// The aggregate shapes over package scope 1: area 2, checkout 3 directly,
/// and checkout 3 through area 2, each in publication order.
const SHAPES: [(&str, &[Aggregate]); 3] = [
    ("area", &[(2, &[1])]),
    ("direct checkout", &[(3, &[1])]),
    ("checkout through area", &[(2, &[1]), (3, &[2])]),
];

impl Db {
    fn publish_shape(&self, shape: &[Aggregate]) -> Vec<Params> {
        shape
            .iter()
            .map(|(scope, members)| {
                let claim = self.claim(*scope);
                assert!(self.publish_aggregate(&claim, members, "complete"), "control: aggregate {scope} publishes");
                claim
            })
            .collect()
    }

    fn base_serial(&self, capture: &Params) -> i64 {
        self.int(&format!("SELECT base_invalidation_serial FROM capture WHERE capture_id = {}", capture["capture"].as_i64()))
    }

    fn has_marker(&self, capture: &Params) -> bool {
        self.int(&format!(
            "SELECT count(*) FROM index_coverage WHERE capture_id = {} AND family = 'declarations'",
            capture["capture"].as_i64()
        )) == 1
    }
}

// R1-F2: an aggregate still reading a retired member is invalidated by its change.

#[test]
fn an_aggregate_reading_a_retired_member_is_invalidated_by_its_change() {
    for kind in INPUT_KINDS {
        for (anchor, path, relative) in ANCHORS {
            for (shape, aggregates) in SHAPES {
                let label = format!("{kind} anchored {anchor}, {shape}");
                let db = Db::new();
                let first = db.claim(1);
                db.record_input(&first, kind, anchor, path);
                assert!(db.publish_package(&first, 1));
                let readers = db.publish_shape(aggregates);
                let replacement = db.claim(1);
                db.record_input(&replacement, kind, anchor, path);
                assert!(db.publish_package(&replacement, 1), "{label}: the package replaces the witnessed head");
                observe_anchored(&db, anchor, path, relative);
                assert_eq!(db.serial(1), 1, "{label}: the replacement read the input");
                for ((scope, _), reader) in aggregates.iter().zip(&readers) {
                    assert_eq!(db.serial(*scope), 1, "{label}: aggregate {scope} still reads the retired member");
                    assert!(db.serial(*scope) > db.base_serial(reader), "{label}: aggregate {scope} reads stale");
                }
            }
        }
    }
}

#[test]
fn a_retired_capture_does_not_make_its_replacement_read_stale() {
    let db = Db::new();
    let first = db.claim(1);
    db.record_input(&first, "source", "checkout", "pkgs/pkg/src/old.rs");
    assert!(db.publish_package(&first, 1));
    let area = db.claim(2);
    assert!(db.publish_aggregate(&area, &[1], "complete"));
    // The replacement no longer reads the path (the file was deleted).
    assert!(db.publish_package(&db.claim(1), 1));
    db.observe(1, Some("pkgs/pkg/src/old.rs"), "/repo/pkgs/pkg/src/old.rs");
    assert_eq!(db.serial(1), 0, "the replacement head never read the path");
    assert_eq!(db.serial(2), 1, "the area still reads the retired capture that did");
}

#[test]
fn routing_passes_through_a_retired_intermediate_aggregate() {
    let db = Db::new();
    let first = db.claim(1);
    db.record_input(&first, "config", "checkout", "pkgs/pkg/Cargo.toml");
    assert!(db.publish_package(&first, 1));
    let area = db.claim(2);
    assert!(db.publish_aggregate(&area, &[1], "complete"));
    let checkout = db.claim(3);
    assert!(db.publish_aggregate(&checkout, &[2], "complete"));
    // The package and the area are replaced by heads that never read the path;
    // the checkout still reads area 1 → package 1, both retired.
    assert!(db.publish_package(&db.claim(1), 1));
    assert!(db.publish_aggregate(&db.claim(2), &[1], "complete"));
    for (label, replaced) in [("package", &first), ("area", &area)] {
        let state: String = db
            .conn
            .query_row("SELECT state FROM capture WHERE capture_id = ?1", [replaced["capture"].as_i64()], |r| r.get(0))
            .unwrap();
        assert_eq!(state, "retired", "a replaced {label} head is retired");
    }
    db.observe(1, Some("pkgs/pkg/Cargo.toml"), "/repo/pkgs/pkg/Cargo.toml");
    assert_eq!((db.serial(1), db.serial(2), db.serial(3)), (0, 0, 1));
    assert!(db.serial(3) > db.base_serial(&checkout));
}

// R2-F1: withdrawing a member's evidence reaches every aggregate that reads it.

const WITHDRAWALS: [&str; 8] = [
    "analysis eviction",
    "file-version invalidation",
    "instance repair",
    "capture-file removal",
    "capture-input replacement",
    "coverage limit",
    "eviction visibility",
    "marker deletion",
];

fn withdraw(db: &Db, origin: &str, package: &Params) {
    let capture = package["capture"].as_i64();
    let statement = match origin {
        // The fixture's only analysis; `analysis_evict_index` fires before the delete.
        "analysis eviction" => "DELETE FROM analysis".to_string(),
        "file-version invalidation" => {
            "UPDATE file_version SET analysis_key = NULL, read_state = 'evicted' WHERE scope_id = 1".to_string()
        }
        "instance repair" => "UPDATE symbol_instance SET symbol_id = zeroblob(32) WHERE scope_id = 1".to_string(),
        "capture-file removal" => format!("DELETE FROM capture_file WHERE capture_id = {capture}"),
        "capture-input replacement" => format!("UPDATE capture_input SET digest = zeroblob(32) WHERE capture_id = {capture}"),
        "coverage limit" => format!(
            "INSERT INTO coverage_limit (capture_id, family, ordinal, reason) VALUES ({capture}, 'declarations', 0, 'unreadable_file')"
        ),
        "eviction visibility" => {
            for statement in statements(&sql("#### Deleting rows", 0)).iter().take(3) {
                db.run(statement, package);
            }
            return;
        }
        "marker deletion" => format!("DELETE FROM index_coverage WHERE capture_id = {capture} AND family = 'declarations'"),
        other => unreachable!("{other}"),
    };
    let changed = db.conn.execute(&statement, []).unwrap();
    assert!(changed > 0, "{origin} changed a row");
}

impl Db {
    /// `Retaining a candidate result` against `endpoint`, with a query digest
    /// unique to that endpoint.
    fn retain_candidate(&self, endpoint: &Params) -> Params {
        let id = endpoint["capture"].as_i64();
        let mut p = Params::new();
        for (name, value) in [
            ("declarations", Value::Integer(id)),
            ("profile", Value::Integer(1)),
            ("revision", Value::Integer(1)),
            ("checkout", Value::Integer(1)),
            ("query", blob(&[id as u8; 32])),
            ("inputs", blob(&[0; 32])),
            ("families", Value::Integer(1)),
            ("evidence_revision", Value::Integer(1)),
            ("support", blob(&[0; 32])),
            ("coverage", Value::Text("complete".into())),
            ("rows", Value::Integer(1)),
            ("now", Value::Integer(10)),
            ("instance", Value::Integer(1)),
        ] {
            p.insert(name, value);
        }
        self.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        let block = statements(&sql("#### Retaining a candidate result", 0));
        assert_eq!(self.run(&block[0], &p).rows.len(), 1, "control: the endpoint {id} has a complete marker");
        for statement in &block[1..] {
            self.run(statement, &p);
        }
        self.conn.execute_batch("COMMIT").unwrap();
        p
    }

    /// The `Candidate results` lookup's `endpoint_state`, or `None` when no
    /// complete retained answer is found.
    fn candidate_lookup(&self, candidate: &Params) -> Option<Value> {
        let ran = self.run(&sql("#### Candidate results", 0), candidate);
        ran.rows.first().map(|row| row[ran.columns.iter().position(|c| c == "endpoint_state").unwrap()].clone())
    }

    /// The `Coverage witness` of a scope's head: the marker state column, or
    /// `None` when the scope has no head.
    fn witness_state(&self, scope: i64) -> Option<Value> {
        let mut p = Params::new();
        p.insert("scope", Value::Integer(scope));
        p.insert("family", Value::Text("declarations".into()));
        p.insert("profile", Value::Integer(1));
        p.insert("revision", Value::Integer(1));
        self.run(&sql("#### Coverage witness", 0), &p).rows.first().map(|row| row[5].clone())
    }
}

/// A staged one-file package (analysis `[1; 32]`) and the published shape over it.
fn staged_chain(db: &Db, aggregates: &[Aggregate]) -> (Params, Vec<Params>) {
    let package = db.claim(1);
    stage(db, &package, 1, 23, 2);
    assert!(db.publish_package(&package, 1));
    let readers = db.publish_shape(aggregates);
    (package, readers)
}

#[test]
fn every_withdrawal_reaches_every_aggregate_that_reads_the_member() {
    let complete = Some(Value::Text("complete".into()));
    for origin in WITHDRAWALS {
        for (shape, aggregates) in SHAPES {
            let label = format!("{origin}, {shape}");
            let db = Db::new();
            let (package, readers) = staged_chain(&db, aggregates);
            let all: Vec<&Params> = std::iter::once(&package).chain(&readers).collect();
            let candidates: Vec<Params> = all.iter().map(|capture| db.retain_candidate(capture)).collect();
            let top = aggregates.last().unwrap().0;
            assert_eq!(db.witness_state(top), complete, "{label}: control witness");
            for candidate in &candidates {
                assert_eq!(db.candidate_lookup(candidate), complete, "{label}: control candidate");
            }

            withdraw(&db, origin, &package);

            for capture in &all {
                assert!(!db.has_marker(capture), "{label}: capture {} keeps its marker", capture["capture"].as_i64());
            }
            for candidate in &candidates {
                assert_eq!(db.candidate_lookup(candidate), None, "{label}: candidate {:?} still trusted", candidate["declarations"]);
            }
            assert_eq!(db.witness_state(top), Some(Value::Null), "{label}: the top witness is not complete");
            // Retaining a new answer against the top aggregate is refused too.
            let ran = db.run(&statements(&sql("#### Retaining a candidate result", 0))[0], &candidates.last().unwrap().clone());
            assert!(ran.rows.is_empty(), "{label}: retention admits a withdrawn endpoint");
        }
    }
}

#[test]
fn removing_an_area_membership_row_withdraws_the_area_and_its_checkout() {
    let db = Db::new();
    let (package, readers) = staged_chain(&db, SHAPES[2].1);
    let candidates: Vec<Params> = readers.iter().map(|capture| db.retain_candidate(capture)).collect();
    db.conn.execute("DELETE FROM capture_scope WHERE capture_id = ?1", [readers[0]["capture"].as_i64()]).unwrap();
    assert!(db.has_marker(&package), "the member's own evidence is untouched");
    assert!(readers.iter().all(|reader| !db.has_marker(reader)));
    assert!(candidates.iter().all(|candidate| db.candidate_lookup(candidate).is_none()));
}

#[test]
fn evicting_a_retired_member_withdraws_the_aggregates_still_reading_it() {
    let db = Db::new();
    let (retired, readers) = staged_chain(&db, SHAPES[2].1);
    let replacement = db.claim(1);
    assert!(db.publish_package(&replacement, 1));
    withdraw(&db, "eviction visibility", &retired);
    assert!(db.has_marker(&replacement), "the replacement head keeps its marker");
    assert!(readers.iter().all(|reader| !db.has_marker(reader)), "area and checkout read the evicted capture");
    assert_eq!(db.witness_state(3), Some(Value::Null));
}

#[test]
fn another_family_withdrawal_leaves_aggregate_declarations_alone() {
    let db = Db::new();
    let (package, readers) = staged_chain(&db, SHAPES[2].1);
    let candidates: Vec<Params> = std::iter::once(&package).chain(&readers).map(|c| db.retain_candidate(c)).collect();
    db.conn
        .execute("DELETE FROM index_coverage WHERE capture_id = ?1 AND family = 'public'", [package["capture"].as_i64()])
        .unwrap();
    assert!(db.has_marker(&package) && readers.iter().all(|reader| db.has_marker(reader)));
    let complete = Some(Value::Text("complete".into()));
    assert!(candidates.iter().all(|candidate| db.candidate_lookup(candidate) == complete));
}

// R2-F2: an aggregate never certifies a member changed after it was captured.

#[test]
fn a_first_aggregate_publication_refuses_a_member_changed_after_its_claim() {
    // `(shape, aggregates published before the event, the aggregate claimed before it)`.
    let cases: [(&str, &[Aggregate], Aggregate); 3] = [
        ("first area", &[], (2, &[1])),
        ("first checkout over the package", &[], (3, &[1])),
        ("first checkout over an existing area", &[(2, &[1])], (3, &[2])),
    ];
    for kind in INPUT_KINDS {
        for (anchor, path, relative) in ANCHORS {
            for (shape, before, (scope, members)) in cases {
                let label = format!("{kind} anchored {anchor}, {shape}");
                let db = Db::new();
                let member = db.claim(1);
                db.record_input(&member, kind, anchor, path);
                assert!(db.publish_package(&member, 1));
                db.publish_shape(before);
                let claim = db.claim(scope);
                observe_anchored(&db, anchor, path, relative);
                assert_eq!(db.serial(scope), 0, "{label}: the event cannot reach a claim with no witnesses");
                assert!(!db.publish_aggregate(&claim, members, "complete"), "{label}: stale member adopted");
                assert_eq!(db.head(scope), None, "{label}: no head is certified");
                assert!(!db.has_marker(&claim), "{label}: no marker is left behind");

                // Retry contract: refresh the member chain, then a new claim publishes complete.
                let fresh = db.claim(1);
                db.record_input(&fresh, kind, anchor, path);
                assert!(db.publish_package(&fresh, 1), "{label}: the refreshed member publishes");
                db.publish_shape(before);
                let retry = db.claim(scope);
                assert!(db.publish_aggregate(&retry, members, "complete"), "{label}: the retry publishes");
                assert_eq!(db.marker(retry["capture"].as_i64()).0, "complete", "{label}");
            }
        }
    }
}

#[test]
fn a_replacement_aggregate_refuses_a_member_changed_after_its_claim() {
    for (shape, aggregates) in SHAPES {
        let db = Db::new();
        let member = db.claim(1);
        db.record_input(&member, "source", "checkout", "pkgs/pkg/src/lib.rs");
        assert!(db.publish_package(&member, 1));
        let earlier = db.publish_shape(aggregates);
        let (scope, members) = *aggregates.last().unwrap();
        let claim = db.claim(scope);
        db.observe(1, Some("pkgs/pkg/src/lib.rs"), "/repo/pkgs/pkg/src/lib.rs");
        assert!(!db.publish_aggregate(&claim, members, "complete"), "{shape}");
        assert_eq!(db.head(scope), Some(earlier.last().unwrap()["capture"].as_i64()), "{shape}: the earlier head stays");
    }
}

#[test]
fn a_links_publication_refuses_declarations_already_stale_at_its_claim() {
    let db = Db::new();
    let declarations = db.claim(1);
    db.record_input(&declarations, "source", "checkout", "pkgs/pkg/src/lib.rs");
    assert!(db.publish_package(&declarations, 1));
    db.observe(1, Some("pkgs/pkg/src/lib.rs"), "/repo/pkgs/pkg/src/lib.rs");
    db.conn
        .execute("INSERT INTO scope_head (scope_id, family, profile_id) VALUES (1, 'links', 1)", [])
        .unwrap();
    // A links claim taken now observes serial 1, but resolves against declarations captured at 0.
    let mut p = declarations.clone();
    p.insert("declarations_capture_id", declarations["capture"].clone());
    p.insert("base_head_serial", Value::Integer(0));
    p.insert("base_invalidation_serial", Value::Integer(db.serial(1)));
    assert_eq!(db.run(&sql("#### Publishing links (dormant)", 0), &p).changes, 0);
}

trait AsI64 {
    fn as_i64(&self) -> i64;
}

impl AsI64 for Value {
    fn as_i64(&self) -> i64 {
        match self {
            Value::Integer(i) => *i,
            other => panic!("not an integer: {other:?}"),
        }
    }
}
