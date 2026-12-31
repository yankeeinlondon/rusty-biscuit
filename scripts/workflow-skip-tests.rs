//! Guards every workflow against a job that an optional ancestor skips.
//!
//! GitHub adds `success()` to a job condition that names no status function,
//! and `success()` is false when any ancestor was skipped, not only a direct
//! need. A job that tolerates a skipped need therefore does not pass that
//! tolerance on: its dependents are skipped, and the run still succeeds.

use std::collections::{BTreeMap, BTreeSet};

use biscuit_file::Yaml;

struct Job {
    needs: Vec<String>,
    condition: Option<String>,
}

impl Job {
    fn names_a_status_function(&self) -> bool {
        let condition = self.condition.as_deref().unwrap_or_default();
        ["always()", "cancelled()", "failure()", "success()"].iter().any(|function| condition.contains(function))
    }
}

fn jobs(source: &str) -> BTreeMap<String, Job> {
    let workflow = Yaml::from_str(source).expect("a workflow is YAML");
    let jobs = workflow.value().get("jobs").and_then(|jobs| jobs.as_mapping()).expect("a workflow has jobs");
    jobs.iter()
        .map(|(id, job)| {
            let needs = match job.get("needs") {
                Some(needs) => match needs.as_sequence() {
                    Some(list) => list.iter().map(|need| need.as_str().expect("a job id").to_owned()).collect(),
                    None => vec![needs.as_str().expect("a job id").to_owned()],
                },
                None => Vec::new(),
            };
            let condition = job.get("if").map(|condition| condition.as_str().unwrap_or_default().to_owned());
            (id.as_str().expect("a job id").to_owned(), Job { needs, condition })
        })
        .collect()
}

/// `(job, ancestor)` for each job that is skipped whenever `ancestor` is, even
/// though a job between them runs without it.
fn silent_skips(jobs: &BTreeMap<String, Job>) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (id, job) in jobs {
        if job.names_a_status_function() || !job.needs.iter().any(|need| jobs[need].names_a_status_function()) {
            continue;
        }
        let mut seen = BTreeSet::new();
        let mut pending: Vec<&String> = job.needs.iter().flat_map(|need| &jobs[need].needs).collect();
        while let Some(ancestor) = pending.pop() {
            if seen.insert(ancestor) {
                pending.extend(&jobs[ancestor].needs);
                if jobs[ancestor].condition.is_some() && !job.needs.contains(ancestor) {
                    found.push((id.clone(), ancestor.clone()));
                }
            }
        }
    }
    found
}

#[test]
fn no_job_is_silently_skipped_by_an_optional_ancestor() {
    let workflows = biscuit_test_harness::manifest_dir!().parent().expect("scripts/ has a parent").join(".github/workflows");
    let mut offenders = Vec::new();
    let mut read = 0;
    for entry in std::fs::read_dir(&workflows).expect("the workflows directory is readable") {
        let path = entry.expect("a workflow entry").path();
        if !path.extension().is_some_and(|extension| extension == "yml" || extension == "yaml") {
            continue;
        }
        read += 1;
        let source = std::fs::read_to_string(&path).expect("a readable workflow");
        for (job, ancestor) in silent_skips(&jobs(&source)) {
            offenders.push(format!("{}: `{job}` is skipped whenever `{ancestor}` is", path.display()));
        }
    }
    assert!(read > 0, "no workflow was read from {}", workflows.display());
    assert!(offenders.is_empty(), "add `!cancelled()` and the needed results to each `if:`:\n{}", offenders.join("\n"));
}

#[test]
fn a_tolerated_skip_still_reaches_an_unguarded_dependent() {
    let workflow = |build: &str| {
        format!(
            "jobs:\n  optional:\n    if: github.event_name == 'release'\n  select:\n    needs: optional\n    if: '!cancelled()'\n  build:\n    needs: [select]\n    if: {build}\n"
        )
    };
    assert_eq!(
        silent_skips(&jobs(&workflow("needs.select.outputs.ok == 'true'"))),
        [("build".to_owned(), "optional".to_owned())]
    );
    assert!(silent_skips(&jobs(&workflow("\"!cancelled() && needs.select.result == 'success'\""))).is_empty());
}
