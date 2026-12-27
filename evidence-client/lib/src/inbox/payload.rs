//! Bind every byte to an original observation and refuse private proof data.

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::{Json, Object, Problem, load_strict};
use crate::contracts::{
    AttemptProof, COLLECTION_SIZE_LIMIT, CommandObservation, Document, MEMBER_LIMIT, Observation,
    ProofCell, ProofSubject, Selection, subject_problems, TestFilter,
};
use crate::error::EvidenceError;
use crate::keys::{CellKey, InputDescriptor};
use crate::recording::public_proof::{
    fixed_name, project_public_command, project_public_companions, project_public_completion, project_public_listing, public_filter,
    read_listing, relative_name, validate_public_report,
};
use crate::qualification::maintenance::{self, CaseListing};
use crate::recording::staged::PublicCounts;

use crate::plan_contract::transport::SelectionClaim;
use crate::plan_publication::check_selection;

use super::manifest::{InboxCell, InboxManifest, InboxSelection, lower_hex};
use super::{attachment_path, collection_path, invalid};

/// Validate every member against the manifest. Returns a selection-only
/// submission's claim, already checked against its selection bytes.
pub(super) fn validate(manifest: &InboxManifest, members: &BTreeMap<String, Vec<u8>>) -> Result<Option<SelectionClaim>, EvidenceError> {
    let mut proof = ProofMembers {
        members, used: BTreeSet::new(), current: BTreeSet::new(),
    };
    let mut bound = BTreeSet::new();
    let mut observations = BTreeSet::new();
    let mut commands = BTreeMap::new();
    let mut subjects = Subjects::default();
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
                || candidates.iter().any(|candidate| candidate.expected_listing.is_some() || candidate.case_listing.is_some())
            {
                return Err(invalid(format!("{path}: command observation has the wrong context or an unexpected test or case listing")));
            }
            proof.command(&command)?;
            subjects.cited.insert(command.id().to_owned(), std::mem::take(&mut proof.current));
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
            let candidates = bind_cells(manifest, &cell, observation.test_filter().as_ref(), observation.gate_input_identity(), &mut bound)?;
            let naked_filter = observation.cell().contains("test_filter") && observation.test_filter().is_none();
            if naked_filter || !safe_metadata(observation, &manifest.environment) {
                return Err(invalid(format!("{path}: observation metadata contains a private or malformed field")));
            }
            proof.observation(manifest, observation, &candidates)?;
            subjects.cited.insert(observation.id().to_owned(), std::mem::take(&mut proof.current));
            subjects.tests.insert(observation.id().to_owned(), (cell, collection.collection_id().to_owned()));
        }
    }
    if let Some(proofs) = &manifest.attempt_proofs {
        attempt_proofs(manifest, members, proofs, &subjects, &commands, &mut proof.used)?;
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
    let claim = manifest.selection.as_ref().map(|selection| selection_claim(manifest, members, selection, &mut proof.used)).transpose()?;
    if bound.len() != manifest.cells.len() {
        return Err(invalid("manifest.json lists a cell or input descriptor with no corresponding observation"));
    }
    if manifest.attachments.iter().any(|member| !proof.used.contains(&member.sha256)) {
        return Err(invalid("manifest.json contains an attachment that no observation uses"));
    }
    Ok(claim)
}

/// The selection claim, held as canonical bytes, for the submission's own
/// repository, head, and tree, whose selection [`check_selection`] admits.
/// Both members are marked used.
fn selection_claim(
    manifest: &InboxManifest, members: &BTreeMap<String, Vec<u8>>, selection: &InboxSelection, used: &mut BTreeSet<String>,
) -> Result<SelectionClaim, EvidenceError> {
    let path = attachment_path(&selection.claim.sha256);
    let bytes = members.get(&path).ok_or_else(|| invalid(format!("{path}: the selection claim is absent")))?;
    let claim = SelectionClaim::load(bytes).map_err(|error| error.into_input_error(&path))?;
    if claim.to_canonical().map_err(|error| error.into_input_error(&path))?.as_bytes() != bytes.as_slice() {
        return Err(invalid(format!("{path}: the selection claim must use canonical bytes")));
    }
    let (source, context) = (&manifest.source, &claim.context);
    if (context.repository_id, &context.head, &context.tree) != (source.repository_id, &source.head, &source.tree) {
        return Err(invalid(format!("{path}: the selection claim names another repository, head, or tree than the submission")));
    }
    if (claim.selection_sha256.as_str(), claim.selection_bytes) != (selection.selection.sha256.as_str(), selection.selection.bytes) {
        return Err(invalid(format!("{path}: the selection claim names other bytes than manifest.json's selection")));
    }
    let path = attachment_path(&selection.selection.sha256);
    let bytes = members.get(&path).ok_or_else(|| invalid(format!("{path}: the selection is absent")))?;
    check_selection(&claim, bytes).map_err(|error| invalid(format!("{path}: {error}")))?;
    used.insert(selection.claim.sha256.clone());
    used.insert(selection.selection.sha256.clone());
    Ok(claim)
}

fn bind_cells<'a>(
    manifest: &'a InboxManifest, cell: &CellKey, filter: Option<&TestFilter>, identity: Option<&str>, bound: &mut BTreeSet<usize>,
) -> Result<Vec<&'a InboxCell>, EvidenceError> {
    let mut candidates = Vec::new();
    for (index, candidate) in manifest.cells.iter().enumerate().filter(|(_, candidate)| &candidate.cell == cell) {
        let inputs = InputDescriptor::parse(&candidate.inputs);
        let matches = match (&inputs, filter) {
            (Some(InputDescriptor::Identity(digest)), None) => identity == Some(digest.as_str()),
            (Some(InputDescriptor::Tree(_)), None) => true,
            (Some(inputs), Some(filter)) => {
                inputs.selects(filter)
                    && inputs.tree().is_none_or(|tree| *tree == manifest.source.tree)
                    && inputs.identity().is_none_or(|digest| identity == Some(digest))
            }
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

/// Whether `observation`'s producer and cell metadata are what a public
/// submission of `environment` admits: a producer other than a hosted run,
/// fixed host fields, public tokens, and relative names only.
pub(crate) fn safe_metadata(observation: &Observation, environment: &str) -> bool {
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
    // A hosted run's identity orders its attempts in qualification, so only
    // hosted ingestion, which verifies it against the run, may carry it.
    observation.producer_kind() != "hosted"
        && field(host, "os") == Some(os)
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
    /// The digests the observation being checked cites.
    current: BTreeSet<String>,
}

impl<'a> ProofMembers<'a> {
    fn take(&mut self, digest: &str) -> Result<&'a [u8], EvidenceError> {
        if !lower_hex(digest, 64) {
            return Err(invalid("an observation cites a malformed proof digest"));
        }
        let member = self.members.get(&attachment_path(digest))
            .ok_or_else(|| invalid(format!("the original proof member {digest} is absent")))?;
        self.used.insert(digest.to_owned());
        self.current.insert(digest.to_owned());
        Ok(member)
    }

    fn observation(
        &mut self, manifest: &InboxManifest, observation: &Observation, candidates: &[&InboxCell],
    ) -> Result<(), EvidenceError> {
        let mut binding = ProofCell::of(observation.value(), &manifest.environment, &manifest.source.head.0);
        let declared = candidates[0].expected_listing.as_ref();
        let declared_cases = candidates[0].case_listing.as_ref();
        if candidates.iter().any(|cell| cell.expected_listing.as_ref() != declared || cell.case_listing.as_ref() != declared_cases) {
            return Err(invalid("one test observation is bound to conflicting selected or case listings"));
        }
        let (package, gate) = (observation.package(), observation.gate());
        let results_path = maintenance::results_path(package, gate);
        let reports = observation.reports();
        let (case_reports, cargo_reports): (Vec<_>, Vec<_>) = reports.iter().partition(|report| report.path == results_path);
        let maintenance_report = field(observation.cell(), "report").is_some_and(maintenance::is_maintenance_report);
        if cargo_reports.iter().any(|report| maintenance::is_maintenance_report(&report.path))
            || (!case_reports.is_empty() && field(observation.cell(), "report") != Some(results_path.as_str()))
            || (maintenance_report && field(observation.cell(), "report") != Some(results_path.as_str()))
        {
            return Err(invalid(format!(
                "the observation of {package}/{gate} cites case results that are not its own cell's {results_path}"
            )));
        }
        if maintenance_report && !reports.is_empty() && case_reports.is_empty() {
            return Err(invalid(format!("the maintenance observation of {package}/{gate} does not cite its case results {results_path}")));
        }
        let case_only_proof = observation.proof().is_some_and(|proof| {
            !proof.contains("nextest_version") && !proof.contains("target") && proof.contains("expected_listing_digest")
        });
        if case_only_proof && !maintenance_report {
            return Err(invalid("a case-only proof belongs to a maintenance observation only"));
        }
        if declared_cases.is_some() {
            // A hook observation never carries a proof, so this also
            // keeps a proof's listing from being bound twice.
            let refusal = if observation.producer_kind() != "hook" {
                Some("only a hook observation uses a manifest case listing")
            } else if !maintenance_report || case_reports.is_empty() {
                Some("a manifest case listing belongs to an observation that cites its maintenance case results")
            } else {
                None
            };
            if let Some(refusal) = refusal {
                return Err(invalid(format!("the observation of {package}/{gate}: {refusal}")));
            }
        }
        let mut case_listing = None;
        let listing = match observation.proof() {
            Some(proof) => {
                if declared.is_some() {
                    return Err(invalid("a test observation with proof also names a hook-only listing"));
                }
                let digest = field(proof, "expected_listing_digest").ok_or_else(|| invalid("the listing digest is missing"))?;
                if case_only_proof {
                    case_listing = Some(self.take(digest)?);
                    None
                } else {
                    Some(self.take(digest)?)
                }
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
        let mut reported = BTreeSet::new();
        let mut tally = PublicCounts::default();
        let mut covered = BTreeSet::new();
        for report in &reports {
            if !relative_name(&report.path) || !covered.insert(report.path.as_str()) {
                return Err(invalid("the observation contains an unsafe or repeated report path"));
            }
            let bytes = self.take(&report.sha256)?;
            if Some(bytes.len() as u64) != report.bytes {
                return Err(invalid("a report length differs from its original observation"));
            }
            if report.path == results_path {
                // A maintenance cell's case results travel unchanged; the
                // case listing its proof cites (or, in version 1, its
                // manifest cell names) is what names their suites and cases.
                let listing_name = maintenance::listing_path(package, gate);
                if case_listing.is_none() {
                    let digest = match declared_cases {
                        Some(member) => &member.sha256,
                        None => &manifest.attempt_proofs.as_ref().and_then(|proofs| proofs.get(observation.id()))
                            .and_then(|proof| proof.coverage.references.iter().find(|reference| reference.name == listing_name))
                            .ok_or_else(|| invalid(format!(
                                "the case results of {package}/{gate} need the case listing {listing_name}, cited by the \
                                 observation's attempt proof or, in a version-1 submission, named by its manifest cell"
                            )))?.sha256,
                    };
                    case_listing = Some(self.take(digest)?);
                }
                let cell = CellKey { package: package.to_owned(), environment: manifest.environment.clone(), gate: gate.to_owned() };
                let listed = maintenance::read_case_listing(case_listing.expect("found above"), &cell, &listing_name)?;
                if !public_case_listing(&listed) {
                    return Err(invalid(format!("{listing_name} holds a suite, case, or recipe outside its public form")));
                }
                tally.add_cases(&listed.read_results(bytes, &results_path)?);
                continue;
            }
            let expected = selected.as_ref().ok_or_else(|| invalid("a public JUnit report needs the selected listing for its cell"))?;
            reported.extend(validate_public_report(bytes, expected)?);
            tally.add_junit(bytes).ok_or_else(|| invalid("a projected JUnit report is malformed"))?;
        }
        if case_only_proof && case_reports.is_empty() && !reports.is_empty() {
            return Err(invalid("a case-only proof needs its case results"));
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
        let counts = tally.counts;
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
            // A Cargo half, which a selected listing or a JUnit report
            // declares, must report its entire listing; a companion-only
            // cell's whole work is its case results.
            let cargo = selected.is_some() || !cargo_reports.is_empty();
            if (cargo && (cargo_reports.is_empty() || selected.as_ref() != Some(&reported))) || (!cargo && case_reports.is_empty()) {
                return Err(invalid("a complete pass must report the entire selected test listing"));
            }
        }
        let (failing, truncated) = tally.failing();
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

/// What each original observation of the submission is and cites.
#[derive(Default)]
struct Subjects {
    /// Test observation ID to its cell and original collection ID.
    tests: BTreeMap<String, (CellKey, String)>,
    /// Observation ID to the member digests its own public proof cites.
    cited: BTreeMap<String, BTreeSet<String>>,
}

/// A version-2 submission's proofs: each is keyed by an observation of the
/// submission and agrees with it through the cell record's own validator,
/// names a planned cell and the tested source, cites only bytes that
/// observation already carries under its public projection or a public
/// companion record ([`companion_record`]), and holds no private value. Any
/// failure refuses the whole submission. Each companion record a proof
/// cites is added to `used`.
fn attempt_proofs(
    manifest: &InboxManifest, members: &BTreeMap<String, Vec<u8>>, proofs: &BTreeMap<String, AttemptProof>,
    subjects: &Subjects, commands: &BTreeMap<String, CommandObservation>, used: &mut BTreeSet<String>,
) -> Result<(), EvidenceError> {
    let source = &manifest.source;
    for (id, proof) in proofs {
        let subject = match (subjects.tests.get(id), commands.get(id)) {
            (Some((cell, collection)), _) => ProofSubject::Test {
                cell, collections: vec![(collection.as_str(), source.head.0.as_str(), source.tree.0.as_str())],
            },
            (None, Some(command)) => ProofSubject::Command(command),
            (None, None) => ProofSubject::Orphan,
        };
        let problems = subject_problems("/attempt_proofs", id, proof, &subject);
        if !problems.is_empty() {
            return Err(invalid_problems("manifest.json", &problems));
        }
        let binding = &proof.binding;
        if !manifest.cells.iter().any(|cell| cell.cell == binding.cell)
            || (binding.head.as_str(), binding.tree.as_str()) != (source.head.0.as_str(), source.tree.0.as_str())
        {
            return Err(invalid(format!("manifest.json: the attempt proof of {id} names an unplanned cell or another source")));
        }
        let cited = subjects.cited.get(id).expect("a bound observation was checked");
        for reference in &proof.coverage.references {
            let held = members.get(&attachment_path(&reference.sha256));
            if held.map(Vec::len) != Some(reference.bytes as usize)
                || !(cited.contains(&reference.sha256) || companion_record(proof, &reference.name, held.expect("sized")))
            {
                return Err(invalid(format!(
                    "manifest.json: the attempt proof of {id} cites {}, which is not a member its observation carries, or a public companion record of its activities, with that digest and size",
                    reference.name
                )));
            }
            if !cited.contains(&reference.sha256) {
                used.insert(reference.sha256.clone());
            }
        }
        if !public_proof(proof) {
            return Err(invalid(format!(
                "manifest.json: the attempt proof of {id} holds a value outside its public projection; a new proof run is required"
            )));
        }
    }
    Ok(())
}

/// Whether `bytes`, cited by `proof` as `name`, is a public companion
/// record of exactly the activities that cite it: only companion activities
/// name it, it is its own public projection, and it records each citing
/// activity's suite with the same outcome (`success` for `pass`).
fn companion_record(proof: &AttemptProof, name: &str, bytes: &[u8]) -> bool {
    let citing: Vec<_> = proof.coverage.companions.iter()
        .filter(|activity| activity.references.iter().any(|reference| reference == name)).collect();
    if citing.is_empty() || project_public_companions(bytes).ok().as_deref() != Some(bytes) {
        return false;
    }
    let Ok(record) = load_strict(bytes, MEMBER_LIMIT) else { return false };
    let outcome = |suite: &str| record.as_object().and_then(|record| record.get(suite))
        .and_then(Json::as_object).and_then(|entry| field(entry, "outcome")).map(str::to_owned);
    citing.iter().all(|activity| {
        outcome(&activity.name).as_deref() == Some(if activity.outcome == "pass" { "success" } else { "failure" })
    })
}

/// Whether every free-form value of `proof` is a public token: no path, home
/// directory, variable expansion, or variable assignment can appear. Digests,
/// enums, and the binding are already checked against the submission.
fn public_proof(proof: &AttemptProof) -> bool {
    let execution = &proof.execution;
    let coverage = &proof.coverage;
    let build = execution.build.as_ref();
    let platform = std::iter::once(&execution.platform.architecture)
        .chain(&execution.platform.target)
        .chain(build.into_iter().flat_map(|build| [&build.profile, &build.linker]));
    let tools = execution.tools.rust.iter().chain(&execution.tools.nextest)
        .chain(execution.tools.others.iter().flat_map(|tool| [&tool.name, &tool.version]));
    let selection: Vec<&String> = match &coverage.selection {
        Selection::Tests { filter, listing } => {
            if filter.as_ref().is_some_and(|filter| !public_filter(&filter.expression)) {
                return false;
            }
            // A companion-only cell's listing keeps its stage path.
            if relative_name(listing) && listing.contains('/') {
                Vec::new()
            } else {
                vec![listing]
            }
        }
        Selection::Command { argv, target_kinds } => argv.iter().chain(target_kinds).collect(),
    };
    let archive = execution.archive.as_ref().map(|archive| &archive.build_key);
    let flags = build.into_iter().flat_map(|build| &build.flags);
    platform.chain(tools).chain(flags).chain(selection).chain(archive)
        .all(|value| public_token(value))
        && build.into_iter().flat_map(|build| &build.features).all(|feature| public_features(feature))
        && coverage.backends.iter().all(|backend| fixed_name(backend))
        && coverage.companions.iter().all(|companion| {
            fixed_name(&companion.name) && companion.references.iter().all(|name| relative_name(name))
        })
        && coverage.references.iter().all(|reference| relative_name(&reference.name))
}

/// Whether every suite name, case name, and recipe of `listing` is public:
/// names are fixed tokens, and a recipe is a repository-relative command
/// with no home marker, variable expansion, quoting, or parent step.
fn public_case_listing(listing: &CaseListing) -> bool {
    let recipe = |recipe: &str| {
        recipe.len() <= 256 && !recipe.starts_with('/') && !recipe.contains("..")
            && recipe.bytes().all(|byte| byte.is_ascii_alphanumeric() || b" ._+-:,@=()/".contains(&byte))
    };
    listing.suites.iter().all(|suite| {
        fixed_name(&suite.name) && recipe(&suite.recipe)
            && suite.cases.iter().flatten().all(|case| fixed_name(case))
    })
}

/// Printable ASCII without path separators, a home marker, variable
/// expansion, quoting, or a leading `NAME=` assignment.
fn public_token(value: &str) -> bool {
    let assignment = value.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
    });
    !value.is_empty() && value.len() <= 256 && !assignment
        && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || b" ._+-:,@=()".contains(&byte))
}

fn located(path: &str, problem: &Problem) -> EvidenceError {
    invalid(format!("{path}: {problem}"))
}

fn invalid_problems(path: &str, problems: &[Problem]) -> EvidenceError {
    invalid(format!("{path}: {}", problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")))
}
