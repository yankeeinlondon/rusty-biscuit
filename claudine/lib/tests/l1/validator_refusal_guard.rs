//! No Claudine producer puts a validation problem's `message` into
//! `validator_message`: the message is a SimplifiedSchema sentence when one
//! of its keywords refused the value, so the fact comes from Darkmatter's
//! `ValidatorRefusal`.

#[test]
fn no_producer_copies_a_validation_message_into_validator_message() {
    let src = biscuit_test_harness::manifest_dir!().join("src");
    let mut files = Vec::new();
    let mut pending = vec![src.clone()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().map(Result::unwrap) {
            let path = entry.path();
            if path.is_dir() { pending.push(path); } else if path.extension().is_some_and(|extension| extension == "rs") { files.push(path); }
        }
    }
    files.sort();
    assert!(files.len() > 100, "the scan found only {} files", files.len());
    let mut found = Vec::new();
    for file in files {
        let name = biscuit_file::to_forward_slash_string(file.strip_prefix(&src).unwrap());
        if name.ends_with("tests.rs") || name.contains("/tests/") { continue; }
        for (index, line) in std::fs::read_to_string(&file).unwrap().lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if (code.contains("validator_message") || code.contains("ValidatorRefusal::Words(")) && code.contains(".message") {
                found.push(format!("{name}:{}", index + 1));
            }
        }
    }
    assert_eq!(found, Vec::<String>::new());
}
