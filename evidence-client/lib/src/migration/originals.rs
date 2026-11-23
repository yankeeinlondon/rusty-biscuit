//! The original report and proof bytes a note's observation cites,
//! retrieved where its producer retained them: a host directory through a
//! [`ReportReader`], or a hosted run's artifacts through an
//! [`ArtifactReader`]. Bytes that cannot be retrieved, or that differ from
//! the recorded digest, become an unavailable attachment; nothing is
//! invented in their place.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;

use async_trait::async_trait;

use crate::canonical::Json;
use crate::contracts::{Attachment, Availability, BlobRef, MEMBER_LIMIT, Observation, ReferenceKind, ReportReader};
use crate::hosted::{COMPLETION_FILE, RunArtifacts, archive_members, completion_artifact, expected_member, junit_artifact, list_artifacts};
use crate::qualification::ProofFile;

/// One member of a hosted run's artifact.
#[async_trait]
pub trait ArtifactReader: Send + Sync {
    /// `member` of `artifact`, preferring the copy whose SHA-256 is `sha256`:
    /// a rerun run lists a name once per attempt that uploaded it, and only
    /// the recorded digest says which copy the observation cites. When no
    /// copy matches, any copy is returned for the caller to refuse.
    ///
    /// # Errors
    ///
    /// Why the member cannot be retrieved: the run, artifact, or member is
    /// gone, or the artifact cannot be read.
    async fn member(&self, run_id: &str, artifact: &str, member: &str, sha256: &str) -> Result<Vec<u8>, String>;
}

/// An [`ArtifactReader`] for an import with no GitHub access: every
/// artifact reference is unavailable.
pub struct NoArtifacts;

#[async_trait]
impl ArtifactReader for NoArtifacts {
    async fn member(&self, _: &str, _: &str, _: &str, _: &str) -> Result<Vec<u8>, String> {
        Err("artifact retrieval is not configured for this import".to_owned())
    }
}

/// Every listed upload of one artifact name, each unpacked.
type Archive = Result<Vec<BTreeMap<String, Vec<u8>>>, String>;

/// Hosted runs' artifacts read from GitHub, each archive downloaded once.
pub struct HostedArtifacts<'a> {
    source: &'a dyn RunArtifacts,
    archives: Mutex<HashMap<(String, String), Archive>>,
}

impl<'a> HostedArtifacts<'a> {
    pub fn new(source: &'a dyn RunArtifacts) -> Self {
        Self { source, archives: Mutex::new(HashMap::new()) }
    }

    async fn archive(&self, run_id: &str, artifact: &str) -> Archive {
        let run: u64 = run_id.parse().map_err(|_| format!("run ID {run_id:?} is not a number"))?;
        let listed = list_artifacts(self.source, run).await?;
        let found: Vec<_> = listed.iter().filter(|found| found.name == artifact).collect();
        if found.is_empty() {
            return Err(format!("run {run_id} has no {artifact} artifact"));
        }
        if found.iter().all(|found| found.expired) {
            return Err(format!("run {run_id}'s {artifact} artifact has expired"));
        }
        let mut archives = Vec::new();
        for found in found.into_iter().filter(|found| !found.expired) {
            let bytes = self.source.download(found.id, MEMBER_LIMIT as u64).await.map_err(|error| error.to_string())?;
            archives.push(archive_members(&bytes, MEMBER_LIMIT).map_err(|reason| format!("{artifact} {reason}"))?);
        }
        Ok(archives)
    }
}

#[async_trait]
impl ArtifactReader for HostedArtifacts<'_> {
    async fn member(&self, run_id: &str, artifact: &str, member: &str, sha256: &str) -> Result<Vec<u8>, String> {
        let key = (run_id.to_owned(), artifact.to_owned());
        let cached = self.archives.lock().expect("the archive cache is never poisoned").get(&key).cloned();
        let archives = match cached {
            Some(archives) => archives,
            None => {
                let archives = self.archive(run_id, artifact).await;
                self.archives.lock().expect("the archive cache is never poisoned").insert(key, archives.clone());
                archives
            }
        }?;
        let held: Vec<&Vec<u8>> = archives.iter().filter_map(|members| members.get(member)).collect();
        held.iter()
            .find(|bytes| BlobRef::of(bytes).sha256 == sha256)
            .or_else(|| held.first())
            .map(|bytes| (*bytes).clone())
            .ok_or_else(|| format!("{artifact} has no {member}"))
    }
}

/// Where an observation's bytes are retrieved from.
pub(crate) struct Originals<'a> {
    pub(crate) reports: &'a dyn ReportReader,
    pub(crate) artifacts: &'a dyn ArtifactReader,
}

/// One retrieved observation: its attachments, and the bytes of each
/// available one by digest.
pub(crate) struct Retrieved {
    pub(crate) attachments: Vec<Attachment>,
    pub(crate) blobs: BTreeMap<String, Vec<u8>>,
}

impl Retrieved {
    /// Why some attachment is unavailable, each reason once.
    pub(crate) fn unavailable(&self) -> Vec<String> {
        self.attachments
            .iter()
            .filter_map(|attachment| match &attachment.availability {
                Availability::Unavailable { reason } => Some(reason.clone()),
                Availability::Available(_) => None,
            })
            .collect()
    }
}

enum Holder<'a> {
    Directory(&'a str),
    Artifact { run_id: &'a str, artifact: String, member: String },
}

impl Originals<'_> {
    /// One attachment per report and proof digest `observation` (of
    /// `environment`) cites.
    pub(crate) async fn retrieve(&self, environment: &str, observation: &Observation) -> Retrieved {
        let mut retrieved = Retrieved { attachments: Vec::new(), blobs: BTreeMap::new() };
        let producer = observation.producer();
        let text = |name: &str| producer.get(name).and_then(Json::as_str);
        let report_dir = producer.get("host").and_then(Json::as_object).and_then(|host| host.get("report_dir")?.as_str());
        let run_id = text("run_id");
        let (package, gate) = (observation.package(), observation.gate());
        for report in observation.reports() {
            let holder = match (report.store.as_str(), run_id) {
                ("artifact", Some(run_id)) => {
                    Some(Holder::Artifact { run_id, artifact: junit_artifact(package, gate, environment), member: report.path.clone() })
                }
                ("artifact", None) => None,
                _ => report_dir.map(Holder::Directory),
            };
            let availability = self.read(holder, &report.path, &report.sha256, Some(report.bytes), &mut retrieved.blobs).await;
            retrieved.attachments.push(Attachment {
                observation_id: observation.id().to_owned(),
                reference_kind: ReferenceKind::Report,
                original_reference: report.path.clone(),
                original_digest: report.sha256.clone(),
                availability,
            });
        }
        if let Some(proof) = observation.proof() {
            for (file, kind) in [
                (ProofFile::ExpectedListing, ReferenceKind::ExpectedListing),
                (ProofFile::CompletionRecord, ReferenceKind::CompletionRecord),
            ] {
                let Some(digest) = proof.get(file.field()).and_then(Json::as_str) else {
                    continue;
                };
                let name = file.name(package, gate);
                let holder = match (observation.producer_kind(), run_id) {
                    ("hosted", Some(run_id)) => Some(match file {
                        ProofFile::ExpectedListing => {
                            Holder::Artifact { run_id, artifact: junit_artifact(package, gate, environment), member: expected_member(gate) }
                        }
                        ProofFile::CompletionRecord => Holder::Artifact {
                            run_id,
                            artifact: completion_artifact(package, gate, environment),
                            member: COMPLETION_FILE.to_owned(),
                        },
                    }),
                    ("hosted", None) => None,
                    _ => report_dir.map(Holder::Directory),
                };
                let availability = self.read(holder, &name, digest, None, &mut retrieved.blobs).await;
                retrieved.attachments.push(Attachment {
                    observation_id: observation.id().to_owned(),
                    reference_kind: kind,
                    original_reference: name,
                    original_digest: digest.to_owned(),
                    availability,
                });
            }
        }
        retrieved
    }

    /// The availability of `reference` at `holder`, given the digest and (for
    /// a report) the length the observation recorded.
    async fn read(
        &self,
        holder: Option<Holder<'_>>,
        reference: &str,
        digest: &str,
        length: Option<Option<u64>>,
        blobs: &mut BTreeMap<String, Vec<u8>>,
    ) -> Availability {
        let unavailable = |reason: String| Availability::Unavailable { reason: format!("{reference} {reason}") };
        let bytes = match holder {
            None => return unavailable("names no report directory or hosted run to retrieve it from".to_owned()),
            Some(Holder::Directory(directory)) => match self.reports.read(directory, reference) {
                Ok(bytes) => bytes,
                Err(failure) => return unavailable(format!("is not retained in {}: {}", failure.directory, failure.message)),
            },
            Some(Holder::Artifact { run_id, artifact, member }) => match self.artifacts.member(run_id, &artifact, &member, digest).await {
                Ok(bytes) => bytes,
                Err(reason) => return unavailable(format!("cannot be retrieved from hosted run {run_id}: {reason}")),
            },
        };
        let blob = BlobRef::of(&bytes);
        let length_matches = length.is_none_or(|recorded| recorded == Some(blob.bytes));
        if blob.sha256 != digest || !length_matches {
            return unavailable("has retained bytes other than the ones the observation recorded".to_owned());
        }
        blobs.entry(blob.sha256.clone()).or_insert(bytes);
        Availability::Available(blob)
    }
}
