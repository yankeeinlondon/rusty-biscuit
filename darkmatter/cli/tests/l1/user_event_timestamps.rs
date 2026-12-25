//! F2/L1: timestamp opt-in reaches only human entries on their destination stream.

use crate::common::CliProcessFixture;

#[test]
fn timestamp_opt_in_changes_only_human_entries() {
    let fixture = CliProcessFixture::named("event-timestamps-markdown");
    let doc = fixture.write_file("cwd/doc.md", "Hello {{ nmae }}\n");
    let run = |timed: bool| fixture.command_builder()
        .build().args(if timed { vec!["--timestamps"] } else { vec![] }).args(["compose", "--output", "markdown"]).arg(&doc).output().unwrap();
    let baseline = run(false);
    let timed = run(true);
    assert_eq!(baseline.status.code(), Some(0), "{}", String::from_utf8_lossy(&baseline.stderr));
    assert_eq!(timed.status.code(), Some(0), "{}", String::from_utf8_lossy(&timed.stderr));
    assert_eq!(baseline.stdout, timed.stdout);
    assert_eq!(String::from_utf8_lossy(&timed.stdout).trim_end(), "Hello");
    let baseline_stderr = String::from_utf8_lossy(&baseline.stderr);
    let stderr = String::from_utf8_lossy(&timed.stderr);
    assert!(baseline_stderr.contains("interpolate/undefined-untyped"), "{baseline_stderr}");
    assert!(stderr.contains("Undefined Variable: nmae"), "{stderr}");
    assert!(stderr.contains("interpolate/undefined-untyped"), "{stderr}");
    assert!(!baseline_stderr.lines().any(local_time_suffix), "the time is opt-in: {baseline_stderr}");
    let headers: Vec<_> = stderr.lines().filter(|line| line.starts_with("■ Warning:")).collect();
    assert_eq!(headers.len(), 1, "one spelled-out warning header: {stderr}");
    assert!(local_time_suffix(headers[0]), "the header ends with the local `HH:MM:SS ±HH:MM`: {stderr}");
    let offset = chrono::Local::now().format("%:z").to_string();
    assert!(headers[0].ends_with(&offset), "the offset is the local one, {offset}: {stderr}");
    assert!(!stderr.contains('\u{1b}'), "NO_COLOR and piped stderr stay plain: {stderr}");
}

#[test]
fn timestamps_leave_a_parsed_data_failure_on_stdout_only() {
    let fixture = CliProcessFixture::named("event-timestamps-json");
    let doc = fixture.write_file("cwd/doc.md", "Hello {{ nmae }}\n");
    let run = |timed: bool| fixture.command_builder()
        .build().args(if timed { vec!["--timestamps"] } else { vec![] }).args(["compose", "--deny", "all", "--output", "json"]).arg(&doc).output().unwrap();
    let baseline = run(false);
    let timed = run(true);
    assert_eq!(baseline.status.code(), Some(1));
    assert_eq!(timed.status.code(), Some(1));
    assert!(baseline.stderr.is_empty());
    assert!(timed.stderr.is_empty());
    let mut baseline_value: serde_json::Value = serde_json::from_slice(&baseline.stdout).unwrap();
    let mut timed_value: serde_json::Value = serde_json::from_slice(&timed.stdout).unwrap();
    baseline_value["diagnostics"][0].as_object_mut().unwrap().remove("at");
    timed_value["diagnostics"][0].as_object_mut().unwrap().remove("at");
    assert_eq!(baseline_value, timed_value);
    assert_eq!(timed_value["diagnostics"][0]["code"], "interpolate/undefined-untyped");
    assert_eq!(timed_value["diagnostics"][0]["severity"], "warn");
}

/// Whether `line` ends with a local time and its offset, `HH:MM:SS ±HH:MM`.
fn local_time_suffix(line: &str) -> bool {
    let mut words = line.split_whitespace().rev();
    let (Some(offset), Some(time)) = (words.next(), words.next()) else {
        return false;
    };
    let digits = |text: &str, colons: &[usize]| text.char_indices().all(|(index, c)| if colons.contains(&index) { c == ':' } else { c.is_ascii_digit() });
    time.len() == 8 && digits(time, &[2, 5])
        && offset.len() == 6 && (offset.starts_with('+') || offset.starts_with('-')) && digits(&offset[1..], &[2])
}
