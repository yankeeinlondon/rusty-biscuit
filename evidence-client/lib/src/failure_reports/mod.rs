//! Windows and WSL2 failure reports: reconcile verified evidence at a pinned
//! `main` head into findings, render them as inert report text, and deliver
//! that text to one draft pull request and comment per environment.
//!
//! See `evidence-client/docs/failure-reports.md`.

pub mod delivery;
pub mod discovery;
#[cfg(any(test, feature = "test-fixtures"))]
pub mod fake_forge;
pub mod forge;
pub mod junit;
pub mod model;
pub mod proposal;
pub mod reconcile;
pub mod render;
pub mod state;
pub mod threshold;

pub use model::{
    BuildIdentity, CoverageVerdict, Diagnostic, EnvironmentReport, EvidenceCitation, Finding, FindingKey, FindingKind,
    FindingStatus, LatestEvidence, ReportEnvironment, RunEvent, SlowMeasurement, Threshold, ThresholdState, UnverifiedWork,
};
pub use discovery::{ConsultedListing, MAX_WALK_COMMITS};
pub use reconcile::{FailureReportEvaluation, FailureReportRequest, ROUND_DEADLINE, ROUNDS, ReadSet, RetainedFinding, RetainedSource};
pub use delivery::{DeliveryOutcome, DeliveryRequest, DeliveryResult, Identities, Revalidate, Step, Writes, deliver, load_state};
pub use forge::{BranchFacts, CommentFacts, CommitFacts, FileFacts, ForgeError, PullFacts, PullState, ReportForge};
pub use proposal::{ProposalArtifact, ProposalContext, ProposedReport, ReportProposal, RunAttempt, Trigger, TriggerEvent, TriggerMode};
pub use state::{DeliveryState, Episode, EpisodeEnd, FindingRecord, Pending, Stage, STATE_BRANCH};
