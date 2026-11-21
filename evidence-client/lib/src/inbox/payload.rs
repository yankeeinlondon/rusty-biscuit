//! Bind every byte to an original observation and refuse private proof data.

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::{Json, Object, Problem, load_strict};
use crate::contracts::{
    COLLECTION_SIZE_LIMIT, CommandObservation, FAILURE_DETAIL_LIMIT, MEMBER_LIMIT, Observation,
    ProofCell,
};
use crate::error::EvidenceError;
use crate::keys::{CellKey, InputDescriptor};
use crate::recording::public_proof::{
    fixed_name, project_public_command, project_public_completion, project_public_listing, public_filter, read_listing, relative_name, validate_public_report,
};
use crate::recording::staged::junit_counts;

use super::manifest::{InboxCell, InboxManifest, lower_hex};
use super::{attachment_path, collection_path, invalid};

pub(super) fn validate(manifest: &InboxManifest, members: &BTreeMap<String, Vec<u8>>) -> Result<(), EvidenceError> {
    let mut proof = ProofMembers {
        members, used: BTreeSet::new(),
    };
    let mut bound = BTreeSet::new();
    let mut observations = BTreeSet::new();
    let mut commands = BTreeMap::new();
    for member in &manifest.collections {
        let path = collection_path(&member.sha256);
        let bytes = &members[&path];
        let value = load_strict(bytes, COLLECTION_SIZE_LIMIT).map_err(|problem| located(&path, &problem))?;
        if value.as_object().and_then(|object| object.get("kind")).and_then(Json::as_str) == Some("command_observation") {
            let command = CommandObservation::read(&value, "").map_err(|problems| invalid_problems(&path, &problems))?;
            if !observations.insert(command.id().to_owned()) {
                return Err(invalid("the submission repeats an observation ID"));
            }
            let body = command.body();
            let cell = CellKey { package: body.package.clone(), environment: body.environment.clone(), gate: body.gate.clone() };
            let candidates = bind_cells(manifest, &cell, None, Some(&body.gate_input_identity), &mut bound)?;
            if (body.repository_id, body.head.as_str(), body.tree.as_str(), body.environment.as_str())
                != (manifest.source.repository_id, manifest.source.head.0.as_str(), manifest.source.tree.0.as_str(), manifest.environment.as_str())
                || candidates.iter().any(|candidate| candidate.expected_listing.is_some())
            {
                return Err(invalid(format!("{path}: command observation has the wrong context or an unexpected test listing")));
            }
            proof.command(&command)?;
            commands.insert(command.id().to_owned(), command);
            continue;
        }
        let collection = crate::contracts::ParsedCollection::from_value(value).map_err(|problems| invalid_problems(&path, &problems))?;
        if (collection.head(), collection.tree(), collection.environment())
            != (manifest.source.head.0.as_str(), manifest.source.tree.0.as_str(), manifest.environment.as_str())
        {
            return Err(invalid(format!("{path}: original collection has a different head, tree or environment")));
        }
        for observation in collection.observations() {
            if !observations.insert(observation.id().to_owned()) {
                return Err(invalid("the submission repeats an observation ID"));
            }
            let cell = CellKey {
                package: observation.package().to_owned(), environment: manifest.environment.clone(), gate: observation.gate().to_owned(),
            };
            let candidates = bind_cells(manifest, &cell, observation.test_filter(), observation.gate_input_identity(), &mut bound)?;
            let naked_filter = observation.cell().contains("test_filter") && observation.test_filter().is_none();
            if naked_filter || !safe_metadata(observation, &manifest.environment) {
                return Err(invalid(format!("{path}: observation metadata contains a private or malformed field")));
            }
            proof.observation(manifest, observation, &candidates)?;
        }
    }
    for command in commands.values() {
        let body = command.body();
        let mut seen = BTreeSet::from([command.id()]);
        let mut cursor = body.retry_of.as_deref();
        while let Some(id) = cursor {
            let previous = commands.get(id).ok_or_else(|| invalid("command retry lacks its original predecessor"))?.body();
            if !seen.insert(id) || (&previous.package, &previous.gate, &previous.run.run_id)
                != (&body.package, &body.gate, &body.run.run_id)
            {
                return Err(invalid("command retry is cyclic or crosses a cell or run"));
            }
            cursor = previous.retry_of.as_deref();
        }
    }
    if bound.len() != manifest.cells.len() {
        return Err(invalid("manifest.json lists a cell or input descriptor with no corresponding observation"));
    }
    if manifest.attachments.iter().any(|member| !proof.used.contains(&member.sha256)) {
        return Err(invalid("manifest.json contains an attachment that no observation uses"));
    }
    Ok(())
}

fn bind_cells<'a>(
    manifest: &'a InboxManifest, cell: &CellKey, filter: Option<&str>, identity: Option<&str>, bound: &mut BTreeSet<usize>,
) -> Result<Vec<&'a InboxCell>, EvidenceError> {
    let narrowed = filter.map(|filter| InputDescriptor::narrowed(filter, manifest.source.tree.clone()));
    let mut candidates = Vec::new();
    for (index, candidate) in manifest.cells.iter().enumerate().filter(|(_, candidate)| &candidate.cell == cell) {
        let inputs = InputDescriptor::from_segments(&candidate.inputs.split('/').collect::<Vec<_>>());
        let matches = match (&inputs, &narrowed) {
            (Some(InputDescriptor::Identity(digest)), None) => identity == Some(digest.as_str()),
            (Some(InputDescriptor::Tree(_)), None) => true,
            (Some(inputs), Some(narrowed)) => inputs == narrowed,
            _ => false,
        };
        if matches {
            bound.insert(index);
            candidates.push(candidate);
        }
    }
    if candidates.is_empty() {
        return Err(invalid(format!("observation of {}/{}/{} binds no planned cell inputs", cell.package, cell.environment, cell.gate)));
    }
    Ok(candidates)
}

fn field<'a>(value: &'a Object, name: &str) -> Option<&'a str> {
    value.get(name).and_then(Json::as_str)
}

fn safe_metadata(observation: &Observation, environment: &str) -> bool {
    let producer = observation.producer();
    let Some(host) = producer.get("host").and_then(Json::as_object) else { return false };
    let os = match environment {
        "macos-latest" => "macOS",
        "ubuntu-latest" | "wsl2-ubuntu" => "Linux",
        "windows-latest" => "Windows",
        _ => return false,
    };
    let fixed = |value: &Object, name, allowed: &[&str]| {
        value.get(name).is_none_or(|value| value.as_str().is_some_and(|str| allowed.contains(&str)))
    };
    let fixed_token = |value: &Object, name| value.get(name).is_none_or(|value| value.as_str().is_some_and(fixed_name));
    let names = |value: &Object, name, accept: fn(&str) -> bool| {
        value.get(name).is_none_or(|value| value.as_array()
            .is_some_and(|members| members.iter().all(|item| item.as_str().is_some_and(accept))))
    };
    let cell = observation.cell();
    field(host, "os") == Some(os)
        && field(host, "kernel") == Some("public-inbox")
        && fixed(host, "label", &[environment])
        && fixed(host, "report_dir", &["reports"])
        && fixed(producer, "workflow", &[".github/workflows/ci.yml", ".github/workflows/evidence-ingest.yml"])
        && fixed_token(producer, "run_id") && fixed_token(producer, "seed_id")
        && names(cell, "backends", fixed_name)
        && observation.value().get("features").is_none_or(|features| features.as_str().is_some_and(|features| {
            public_features(features)
        }))
        && field(cell, "report").is_some_and(|report| report.is_empty() || relative_name(report))
        && cell.get("test_filter").is_none_or(|value| value.as_str().is_some_and(public_filter))
        && cell.get("build").is_none_or(|build| build.as_object().is_some_and(|build| {
            fixed_token(build, "key") && fixed_token(build, "digest")
        }))
}

fn public_features(features: &str) -> bool {
    let names = |text: &str| text.split(',').all(|name| {
        let (package, feature) = name.split_once('/').unwrap_or(("", name));
        (package.is_empty() || fixed_name(package)) && fixed_name(feature)
    });
    if features.is_empty() || names(features) {
        return true;
    }
    let mut args = features.split_ascii_whitespace();
    while let Some(arg) = args.next() {
        match arg {
            "--features" | "-F" if args.next().is_some_and(names) => {}
            "--no-default-features" | "--all-features" => {}
            _ => return false,
        }
    }
    !features.trim().is_empty()
}

struct ProofMembers<'a> {
    members: &'a BTreeMap<String, Vec<u8>>,
    used: BTreeSet<String>,
}

impl<'a> ProofMembers<'a> {
    fn take(&mut self, digest: &str) -> Result<&'a [u8], EvidenceError> {
        if !lower_hex(digest, 64) {
            return Err(invalid("an observation cites a malformed proof digest"));
        }
        let member = self.members.get(&attachment_path(digest))
            .ok_or_else(|| invalid(format!("the original proof member {digest} is absent")))?;
        self.used.insert(digest.to_owned());
        Ok(member)
    }

    fn observation(
        &mut self, manifest: &InboxManifest, observation: &Observation, candidates: &[&InboxCell],
    ) -> Result<(), EvidenceError> {
        let mut binding = ProofCell::of(observation.value(), &manifest.environment, &manifest.source.head.0);
        let declared = candidates[0].expected_listing.as_ref();
        if candidates.iter().any(|cell| cell.expected_listing.as_ref() != declared) {
            return Err(invalid("one test observation is bound to conflicting selected listings"));
        }
        let listing = match observation.proof() {
            Some(proof) => {
                if declared.is_some() {
                    return Err(invalid("a test observation with proof also names a hook-only listing"));
                }
                let digest = field(proof, "expected_listing_digest").ok_or_else(|| invalid("the listing digest is missing"))?;
                Some(self.take(digest)?)
            }
            None if observation.producer_kind() == "hook" => declared.map(|member| self.take(&member.sha256)).transpose()?,
            None if declared.is_some() => return Err(invalid("only a hook observation uses a manifest listing")),
            None => None,
        };
        if let Some(listing) = listing {
            if binding.target.is_empty() {
                let raw = load_strict(listing, MEMBER_LIMIT).map_err(|problem| located("selected listing", &problem))?;
                binding.target = raw.as_object().and_then(|raw| field(raw, "target"))
                    .ok_or_else(|| invalid("the selected listing has no target"))?.to_owned();
            }
            if project_public_listing(listing, &binding)? != listing {
                return Err(invalid("the selected listing contains bytes outside its public projection; a new proof run is required"));
            }
        }
        let selected = listing.map(|bytes| read_listing(bytes, observation.package()).map(|(_, names)| names)).transpose()?;
        let reports = observation.reports();
        let mut reported = BTreeSet::new();
        let mut counts = [0_i64; 5];
        let mut covered = BTreeSet::new();
        let mut failing = Vec::new();
        for report in &reports {
            if !relative_name(&report.path) || !covered.insert(report.path.as_str()) {
                return Err(invalid("the observation contains an unsafe or repeated report path"));
            }
            let bytes = self.take(&report.sha256)?;
            if Some(bytes.len() as u64) != report.bytes {
                return Err(invalid("a report length differs from its original observation"));
            }
            let expected = selected.as_ref().ok_or_else(|| invalid("a public JUnit report needs the selected listing for its cell"))?;
            reported.extend(validate_public_report(bytes, expected)?);
            let measured = junit_counts(bytes).ok_or_else(|| invalid("a projected JUnit report is malformed"))?;
            for (total, amount) in counts.iter_mut().zip([measured.total, measured.passed, measured.failed, measured.skipped, measured.errored]) {
                *total += amount;
            }
            failing.extend(measured.failing);
        }
        if let Some(proof) = observation.proof()
            && let Some(digest) = field(proof, "completion_record_digest")
        {
            let completion = self.take(digest)?;
            if project_public_completion(completion, &binding)? != completion {
                return Err(invalid("the completion record contains bytes outside its public projection; a new proof run is required"));
            }
            let value = load_strict(completion, MEMBER_LIMIT).map_err(|problem| located("completion record", &problem))?;
            let reports = value.as_object().and_then(|raw| raw.get("reports")).and_then(Json::as_array)
                .expect("validated completion");
            let listed: BTreeSet<_> = reports.iter().map(|value| value.as_str().expect("validated report path")).collect();
            if listed != covered || listed.len() != reports.len() {
                return Err(invalid("the completion record does not cite exactly the observation's reports"));
            }
        }
        let observed = observation.cell().get("counts").and_then(Json::as_object);
        if !["total", "passed", "failed", "skipped", "errored"].into_iter().zip(counts).all(|(name, count)| {
            observed.and_then(|value| value.get(name)).and_then(Json::as_u64) == Some(count as u64)
        }) {
            return Err(invalid("the observation counts do not match the public reports"));
        }
        if observation.outcome() == "pass" && observation.completion() == "complete" {
            if counts[2] > 0 || counts[4] > 0 {
                return Err(invalid("a passing observation cites a failed test"));
            }
            if reports.is_empty() || selected.as_ref() != Some(&reported) {
                return Err(invalid("a complete pass must report the entire selected test listing"));
            }
        }
        failing.sort();
        let truncated = failing.len() > FAILURE_DETAIL_LIMIT;
        failing.truncate(FAILURE_DETAIL_LIMIT);
        let recorded = observation.cell().get("failed_tests").and_then(Json::as_array).unwrap_or(&[]);
        let recorded = recorded.iter().map(Json::as_str);
        if !recorded.eq(failing.iter().map(|name| Some(name.as_str())))
            || (observation.cell().get("failure_detail_truncated") == Some(&Json::Bool(true))) != truncated
        {
            return Err(invalid("the observation's failed test names do not match the public reports"));
        }
        Ok(())
    }

    fn command(&mut self, observation: &CommandObservation) -> Result<(), EvidenceError> {
        let body = observation.body();
        let status = self.take(&body.status.sha256)?;
        let completion = body.completion.as_ref().map(|item| self.take(&item.sha256)).transpose()?;
        let projected = project_public_command(observation, status, completion)?;
        if &projected.observation != observation
            || projected.status != status
            || projected.completion.as_deref() != completion
        {
            return Err(invalid("command proof contains bytes outside its public projection; a new proof run is required"));
        }
        Ok(())
    }
}

fn located(path: &str, problem: &Problem) -> EvidenceError {
    invalid(format!("{path}: {problem}"))
}

fn invalid_problems(path: &str, problems: &[Problem]) -> EvidenceError {
    invalid(format!("{path}: {}", problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")))
}
