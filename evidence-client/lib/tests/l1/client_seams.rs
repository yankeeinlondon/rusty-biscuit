//! The public seams compile against injected fakes, and the error-to-exit
//! mapping callers rely on is fixed.

use std::future::Future;
use std::path::Path;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};
use std::time::SystemTime;

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::git_inputs::{ObjectId, RawTreeEntry, TreeEntry};
use evidence_client::promotion::{PromotionRequest, PullRequestFacts};
use evidence_client::storage::{ETag, ListPage, ObjectBody, ObjectKey, ObjectMeta, PutOutcome};
use evidence_client::{
    CellDecision, CellKey, CellState, Clock, EvidenceClient, EvidenceError, Forge, GitObjects,
    LocalBytes, ObjectStore, RepositoryContext, Scope, Services, VerificationRequest,
    VerificationResult,
};

/// Every fake below answers synchronously, so one poll completes the future.
fn ready<F: Future>(future: F) -> F::Output {
    match pin!(future).as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("a fake service suspended"),
    }
}

struct Empty;

#[async_trait]
impl ObjectStore for Empty {
    async fn get(&self, _: &ObjectKey, _: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        Ok(None)
    }
    async fn put_create(&self, _: &ObjectKey, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        Ok(PutOutcome::ConditionFailed)
    }
    async fn put_match(&self, _: &ObjectKey, _: &ETag, _: Bytes) -> Result<PutOutcome, EvidenceError> {
        Ok(PutOutcome::ConditionFailed)
    }
    async fn head(&self, _: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        Ok(None)
    }
    async fn list_page(&self, _: &ObjectKey, _: Option<&str>) -> Result<ListPage, EvidenceError> {
        Ok(ListPage { objects: Vec::new(), continuation: None })
    }
    async fn delete(&self, _: &ObjectKey) -> Result<(), EvidenceError> {
        Ok(())
    }
}

#[async_trait]
impl GitObjects for Empty {
    async fn commit_tree(&self, _: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(None)
    }
    async fn tree(&self, _: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(None)
    }
    async fn tree_entry(&self, _: &ObjectId, _: &str) -> Result<Option<TreeEntry>, EvidenceError> {
        Ok(None)
    }
    async fn blob(&self, _: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(None)
    }
    async fn is_ancestor(&self, _: &ObjectId, _: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        Ok(None)
    }
}

#[async_trait]
impl Forge for Empty {
    async fn pull_request(&self, _: u64) -> Result<Option<PullRequestFacts>, EvidenceError> {
        Ok(None)
    }
}

impl Clock for Empty {
    fn now(&self) -> SystemTime {
        SystemTime::UNIX_EPOCH
    }
}

#[async_trait]
impl LocalBytes for Empty {
    async fn read(&self, _: &Path, _: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(None)
    }
}

fn client() -> EvidenceClient {
    let empty = Arc::new(Empty);
    let services = Services {
        store: empty.clone(),
        git: empty.clone(),
        forge: empty.clone(),
        clock: empty.clone(),
        local: empty,
    };
    EvidenceClient::new(RepositoryContext::rusty_biscuit(), services)
}

fn cell(package: &str) -> CellKey {
    CellKey { package: package.into(), environment: "ubuntu-latest".into(), gate: "L1".into() }
}

#[test]
fn the_repository_binding_is_rusty_biscuit() {
    let context = RepositoryContext::rusty_biscuit();
    assert_eq!(context.segment, "rb");
    assert_eq!(context.repository_id, 1_131_837_348);
    assert_eq!(context.full_name, "yankeeinlondon/rusty-biscuit");
    assert_eq!(client().context(), &context);
}

#[test]
fn unbuilt_operations_report_unimplemented_and_exit_unavailable() {
    let client = client();
    let head = ObjectId("a".repeat(40));
    let request = VerificationRequest {
        context: client.context().clone(),
        scope: Scope::Main,
        head: head.clone(),
        cells: vec![cell("alpha")],
    };
    let error = ready(client.evaluate(&request)).expect_err("evaluate is not built yet");
    assert!(matches!(error, EvidenceError::Unimplemented("evaluate")), "{error:?}");
    // An unbuilt operation must never read as a completed evaluation that
    // found nothing: work stays scheduled.
    assert_eq!(error.exit_code(), 7);

    let promotion = PromotionRequest { context: client.context().clone(), main_head: head };
    let error = ready(client.promote(&promotion)).expect_err("promote is not built yet");
    assert!(matches!(error, EvidenceError::Unimplemented("promote")), "{error:?}");
}

#[test]
fn exit_codes_follow_the_evaluation_contract() {
    use evidence_client::error::{EXIT_INCOMPATIBLE_VERSION, EXIT_INVALID_INPUT, EXIT_UNAVAILABLE};
    assert_eq!((EXIT_INVALID_INPUT, EXIT_INCOMPATIBLE_VERSION, EXIT_UNAVAILABLE), (2, 6, 7));
    let incompatible = EvidenceError::IncompatibleVersion {
        kind: "cell_record".into(),
        found: "2".into(),
        supported: "1".into(),
    };
    for (error, expected) in [
        (EvidenceError::InvalidInput("plan".into()), 2),
        (incompatible, 6),
        (EvidenceError::Unavailable("timeout".into()), 7),
        (EvidenceError::Missing("rb/x".into()), 7),
        (EvidenceError::Unauthorized("rb/x".into()), 7),
        (EvidenceError::Malformed { key: "rb/x".into(), reason: "json".into() }, 7),
        (EvidenceError::Integrity("rb/x".into()), 7),
    ] {
        assert_eq!(error.exit_code(), expected, "{error}");
    }
}

#[test]
fn projections_partition_decisions_by_state() {
    let decision = |package: &str, state| CellDecision { cell: cell(package), state, reasons: Vec::new() };
    let result = VerificationResult {
        decisions: vec![
            decision("a", CellState::Accepted),
            decision("b", CellState::Rejected),
            decision("c", CellState::Missing),
            decision("d", CellState::Unavailable),
        ],
    };
    let packages = |decisions: Vec<&CellDecision>| -> Vec<String> {
        decisions.into_iter().map(|decision| decision.cell.package.clone()).collect()
    };
    assert_eq!(packages(result.accepted().collect()), ["a"]);
    assert_eq!(packages(result.rejected().collect()), ["b"]);
}
