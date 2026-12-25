//! The passive check reads the invocation document's own `initialize`
//! through one post-initialize state (`document_check/initialized.rs`,
//! `RootInitialize`): a dry run declares what it writes as known only at
//! launch, and a real run's preflight report, taken after it ran, defers
//! nothing on its account. Each earlier stale-state defect was a check that
//! derived the stack's writes again from the authored root, and so read the
//! pre-initialize value on one route. This guard keeps every other file of
//! the check from reading the stack.

#[test]
fn only_the_post_initialize_state_reads_the_roots_initialize() {
    let dir = biscuit_test_harness::manifest_dir!().join("src/commands/document_check");
    let mut found = Vec::new();
    let mut scanned = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "rs") || path.ends_with("initialized.rs") {
            continue;
        }
        scanned += 1;
        // A Windows checkout may carry CRLF; the offsets below count LF.
        let text = std::fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
        // The file declarations read the stack's `created_files`, beside the
        // rewrites they hand to `RootInitialize::with_rewrites`.
        let declarations = text.find("fn declare_initialized_files(").map(|start| {
            let end = text[start..].find("\n    }\n").map_or(text.len(), |end| start + end);
            start..end
        });
        let mut offset = 0;
        for (number, line) in text.lines().enumerate() {
            let at = offset;
            offset += line.len() + 1;
            let in_declarations = declarations.as_ref().is_some_and(|range| range.contains(&at));
            if line.contains("collect_written_keys")
                || line.contains("\"initialize\"")
                || (line.contains("LifecycleSignal::Initialize") && !in_declarations)
            {
                found.push(format!("{}:{}: {}", path.file_name().unwrap().to_string_lossy(), number + 1, line.trim()));
            }
        }
    }
    assert!(scanned > 5, "scanned {}", dir.display());
    assert!(
        found.is_empty(),
        "read what the root's `initialize` writes through `RootInitialize`:\n{}",
        found.join("\n")
    );
}
