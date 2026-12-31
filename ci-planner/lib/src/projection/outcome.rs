//! The plan fields derived from resolved cells and package records
//! (`classify_preflight`, `estimate_jobs`, `outcome_fields`,
//! `area_records`).

use std::collections::BTreeSet;

use crate::doc::{Json, Object, strings};
use crate::error::{PlanError, Result};
use crate::policy::{capability, producer_of};
use crate::tables::{EXECUTION_PATH, SCOPE_HOST_OS};

use super::{BUILD_GATES, field, runs_cargo, str_field};

fn executes(cell: &Object) -> Result<bool> {
    Ok(field(cell, "execution")?.as_str() == Some("execute"))
}

/// The change class and its bootstrap-preflight runner matrix
/// (`classify_preflight`), as `(change_class, preflight_os, reason)`.
///
/// `full` preflights the scope host plus every environment's runner; with
/// gating packages the class is `package` and the matrix is the scope host,
/// the runner of each executing cell's environment, and, for a test tier, the
/// runner of the producer compiling its archive (an environment no producer
/// claims adds none). A cell that runs no Cargo work ([`runs_cargo`]: a
/// Bash-only maintenance row) adds neither, because preflight verifies the
/// Rust toolchain, nextest, and Cargo metadata that row never uses. With no
/// gating package the class is `documentation` and the matrix is empty, which
/// the workflow reads as "skip preflight".
///
/// # Errors
///
/// A runtime error when a cell or environment lacks a member read here.
pub fn classify_preflight(
    cells: &[Object],
    gating: &[Object],
    full_scope: bool,
    environments: &[Object],
) -> Result<(String, Vec<String>, String)> {
    if full_scope {
        let mut runners = BTreeSet::from([SCOPE_HOST_OS.to_owned()]);
        for environment in environments {
            runners.insert(str_field(environment, "runner")?.to_owned());
        }
        return Ok((
            "full".to_owned(),
            runners.into_iter().collect(),
            "explicit full-scope request selects every scheduled runner OS".to_owned(),
        ));
    }

    if !gating.is_empty() {
        let mut runner_of = std::collections::HashMap::new();
        for environment in environments {
            runner_of.insert(
                str_field(environment, "name")?,
                str_field(environment, "runner")?,
            );
        }
        let runner = |name: &str| runner_of.get(name).copied().unwrap_or(name).to_owned();
        let mut os_set = BTreeSet::from([SCOPE_HOST_OS.to_owned()]);
        for cell in cells {
            if !executes(cell)? || !runs_cargo(cell) {
                continue;
            }
            let environment = str_field(cell, "environment")?;
            os_set.insert(runner(environment));
            if BUILD_GATES.contains(&str_field(cell, "gate")?) {
                // The reference catches only `producer_of`'s RuntimeError.
                let Ok(producer) = producer_of(environments, environment) else {
                    continue;
                };
                os_set.insert(runner(&producer));
            }
        }
        let reason = format!(
            "package-local change across {} package(s); preflight covers the scope host plus the runner OS \
             hosting each package's required environments and the producers compiling for them",
            gating.len()
        );
        return Ok(("package".to_owned(), os_set.into_iter().collect(), reason));
    }

    Ok((
        "documentation".to_owned(),
        Vec::new(),
        "no build/test packages affected; there is no fan-out to bootstrap".to_owned(),
    ))
}

/// The expanded job-count estimate for the package fan-out (`estimate_jobs`):
/// each executing cell counts one job, two on an `archive_only` environment
/// (the Linux archive builder plus the guest) unless the cell runs no Cargo
/// work ([`runs_cargo`]), which builds nothing and is the guest alone. An
/// estimate only; the enforced limit is the gating-package count.
///
/// # Errors
///
/// As [`capability`], or when a cell lacks `execution` or `environment`.
pub fn estimate_jobs(cells: &[Object], environments: &[Object]) -> Result<u64> {
    let mut archive_only = BTreeSet::new();
    for environment in environments {
        if capability(environment, "archive_only")? {
            archive_only.insert(str_field(environment, "name")?);
        }
    }
    let mut jobs = 0;
    for cell in cells {
        if executes(cell)? {
            jobs += if archive_only.contains(str_field(cell, "environment")?) && runs_cargo(cell) {
                2
            } else {
                1
            };
        }
    }
    Ok(jobs)
}

/// The plan fields that are a function of the resolved cells alone
/// (`outcome_fields`), in the reference's order: `change_class`,
/// `accepted_evidence`, `evidence_rejections`, `policy_gaps`,
/// `prohibited_cells`, `job_estimate`, `preflight_os`, `preflight_reason`.
///
/// `gating` is the gating, dispatched package records (it is only counted).
/// Recomputed whenever a cell's execution changes; the caller merges the
/// result into the plan and then applies [`super::guard_owner_accounting`].
///
/// # Errors
///
/// A runtime error when a cell lacks a member read here, or as
/// [`classify_preflight`] and [`estimate_jobs`].
pub fn outcome_fields(
    cells: &[Object],
    gating: &[Object],
    full_scope: bool,
    environments: &[Object],
    evidence_rejections: &[String],
) -> Result<Object> {
    let (change_class, preflight_os, preflight_reason) =
        classify_preflight(cells, gating, full_scope, environments)?;
    let mut accepted = Vec::new();
    for cell in cells {
        if field(cell, "execution")?.as_str() == Some("reuse") {
            accepted.push(field(cell, "evidence")?.clone());
        }
    }
    let mut gaps = Vec::new();
    for cell in cells {
        let Some(gap) = cell.get("gap") else { continue };
        let mut record = Object::new();
        for key in ["package", "area", "environment", "gate"] {
            record.insert(key, field(cell, key)?.clone());
        }
        let gap = gap
            .as_object()
            .ok_or_else(|| PlanError::runtime("a cell's 'gap' is not an object"))?;
        super::update(&mut record, gap.clone());
        gaps.push(Json::Object(record));
    }
    let mut prohibited = Vec::new();
    for cell in cells {
        if field(cell, "state")?.as_str() == Some("prohibited") {
            prohibited.push(Json::string(&format!(
                "{}/{}/{}",
                str_field(cell, "package")?,
                str_field(cell, "environment")?,
                str_field(cell, "gate")?
            )));
        }
    }
    let mut fields = Object::new();
    fields.insert("change_class", change_class);
    fields.insert("accepted_evidence", accepted);
    fields.insert("evidence_rejections", strings(evidence_rejections));
    fields.insert("policy_gaps", gaps);
    fields.insert("prohibited_cells", prohibited);
    fields.insert("job_estimate", estimate_jobs(cells, environments)?);
    fields.insert("preflight_os", strings(&preflight_os));
    fields.insert("preflight_reason", preflight_reason);
    Ok(fields)
}

/// Areas grouped from their package records, sorted by area
/// (`area_records`): `{area, selection_reason, packages, execution_path}`.
///
/// The reason is decided over the area's members, first match wins: an
/// explicit full scope; all `release_candidates` (only when that set is
/// non-empty); all `suite_owners`; all `input_readers`; all `test_code`; all
/// in one of those three; otherwise a source change. Members are named
/// sorted.
///
/// # Errors
///
/// A runtime error when a record lacks `area` or `package`.
pub fn area_records(
    package_records: &[Object],
    full_scope: bool,
    suite_owners: &BTreeSet<String>,
    input_readers: &BTreeSet<String>,
    test_code: &BTreeSet<String>,
    release_candidates: &BTreeSet<String>,
) -> Result<Vec<Object>> {
    let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
    for entry in package_records {
        let area = str_field(entry, "area")?;
        let package = str_field(entry, "package")?.to_owned();
        match grouped.iter_mut().find(|(name, _)| name == area) {
            Some((_, members)) => members.push(package),
            None => grouped.push((area.to_owned(), vec![package])),
        }
    }
    grouped.sort_by(|left, right| left.0.cmp(&right.0));

    let reason = |members: &[String]| -> String {
        if full_scope {
            return "explicit full-scope request".to_owned();
        }
        let mut sorted = members.to_vec();
        sorted.sort();
        let named = sorted.join(", ");
        let within = |set: &BTreeSet<String>| members.iter().all(|member| set.contains(member));
        if !release_candidates.is_empty() && within(release_candidates) {
            return format!("release candidate package(s) {named}");
        }
        if within(suite_owners) {
            return format!("changed suite input owned by package(s) {named}");
        }
        if within(input_readers) {
            return format!("changed test input read by package(s) {named}");
        }
        if within(test_code) {
            return format!("changed test code of package(s) {named}");
        }
        let selected_by_tests = |member: &String| input_readers.contains(member) || test_code.contains(member);
        if members.iter().any(|member| test_code.contains(member))
            && members.iter().all(|member| suite_owners.contains(member) || selected_by_tests(member))
        {
            return format!("changed suite input, test input, or test code of package(s) {named}");
        }
        if members
            .iter()
            .all(|member| suite_owners.contains(member) || input_readers.contains(member))
        {
            return format!("changed suite or test input of package(s) {named}");
        }
        format!("source change in package(s) {named}")
    };

    Ok(grouped
        .into_iter()
        .map(|(area, members)| {
            let selection_reason = reason(&members);
            let mut sorted = members;
            sorted.sort();
            let mut record = Object::new();
            record.insert("area", area);
            record.insert("selection_reason", selection_reason);
            record.insert("packages", strings(&sorted));
            record.insert("execution_path", EXECUTION_PATH);
            record
        })
        .collect())
}
