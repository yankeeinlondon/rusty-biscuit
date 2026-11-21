//! A conditional in-memory [`ObjectStore`] for append, recovery, and
//! retention interleavings.
//!
//! It keeps R2's write semantics: `put_create` fails when the key exists,
//! `put_match` fails unless the current ETag is byte-for-byte the expected
//! one, and every successful write gets an ETag never issued before (even
//! after a delete and re-create). Listings are lexicographic, paged by
//! `page_size`, with an opaque continuation.
//!
//! Every call is logged. A [`Hook`] runs before a matching call and may
//! mutate the objects (another writer winning a race, a cleanup deleting a
//! blob) and then choose a [`Fault`]: fail the call before it happens, or
//! perform it and lose the response. Hooks fire in registration order and
//! count down, so an interleaving is scripted deterministically, never by
//! sleeping.

use std::collections::BTreeMap;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll};

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::EvidenceError;
use evidence_client::storage::{
    ETag, ListPage, ObjectBody, ObjectKey, ObjectMeta, ObjectStore, PutOutcome,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Get,
    Head,
    PutCreate,
    PutMatch,
    List,
    Delete,
}

/// What a hook does to the call it intercepted.
pub enum Fault {
    /// Return this error without performing the call.
    Fail(EvidenceError),
    /// Perform the call, then return this error instead of its result: the
    /// write committed but its caller cannot know.
    LoseResponse(EvidenceError),
}

/// The stored objects, as a hook sees them.
#[derive(Default)]
pub struct Objects {
    map: BTreeMap<String, (Bytes, u64)>,
    next_version: u64,
}

impl Objects {
    /// Write unconditionally, as another writer would; returns the new ETag.
    pub fn insert(&mut self, key: &str, bytes: impl Into<Bytes>) -> ETag {
        self.next_version += 1;
        self.map.insert(key.to_owned(), (bytes.into(), self.next_version));
        etag(self.next_version)
    }

    pub fn remove(&mut self, key: &str) -> Option<Bytes> {
        self.map.remove(key).map(|(bytes, _)| bytes)
    }

    pub fn bytes(&self, key: &str) -> Option<Bytes> {
        self.map.get(key).map(|(bytes, _)| bytes.clone())
    }

    pub fn etag(&self, key: &str) -> Option<ETag> {
        self.map.get(key).map(|(_, version)| etag(*version))
    }

    pub fn keys(&self) -> Vec<String> {
        self.map.keys().cloned().collect()
    }
}

type Action = Box<dyn FnMut(&str, &mut Objects) -> Option<Fault> + Send>;

/// Runs before calls of `op` on keys starting with `prefix`, `remaining`
/// more times.
pub struct Hook {
    op: Op,
    prefix: String,
    remaining: u32,
    action: Action,
}

#[derive(Default)]
struct State {
    objects: Objects,
    calls: Vec<(Op, String)>,
    hooks: Vec<Hook>,
    page_size: Option<usize>,
}

#[derive(Default)]
pub struct MemoryStore(Mutex<State>);

fn etag(version: u64) -> ETag {
    ETag(format!("\"m{version}\""))
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Listings return at most `size` objects per page.
    pub fn with_page_size(self, size: usize) -> Self {
        self.0.lock().expect("lock").page_size = Some(size);
        self
    }

    /// Register a hook that runs before the next `times` calls of `op` on
    /// keys under `prefix`.
    pub fn hook(
        &self,
        op: Op,
        prefix: &str,
        times: u32,
        mut action: impl FnMut(&mut Objects) -> Option<Fault> + Send + 'static,
    ) {
        self.hook_key(op, prefix, times, move |_, objects| action(objects));
    }

    pub fn hook_key(
        &self,
        op: Op,
        prefix: &str,
        times: u32,
        action: impl FnMut(&str, &mut Objects) -> Option<Fault> + Send + 'static,
    ) {
        self.0.lock().expect("lock").hooks.push(Hook {
            op,
            prefix: prefix.to_owned(),
            remaining: times,
            action: Box::new(action),
        });
    }

    /// A new store holding a copy of these objects (no hooks, no calls), to
    /// compute what a concurrent writer or sweep would leave behind before
    /// a hook replays it here.
    pub fn fork(&self) -> Self {
        let state = self.0.lock().expect("lock");
        let objects = Objects {
            map: state.objects.map.clone(),
            next_version: state.objects.next_version,
        };
        Self(Mutex::new(State {
            objects,
            page_size: state.page_size,
            ..State::default()
        }))
    }

    /// Run `f` over the objects directly (setup and assertions).
    pub fn with<R>(&self, f: impl FnOnce(&mut Objects) -> R) -> R {
        f(&mut self.0.lock().expect("lock").objects)
    }

    pub fn insert(&self, key: &str, bytes: impl Into<Bytes>) -> ETag {
        self.with(|objects| objects.insert(key, bytes))
    }

    pub fn bytes(&self, key: &str) -> Option<Bytes> {
        self.with(|objects| objects.bytes(key))
    }

    pub fn keys(&self) -> Vec<String> {
        self.with(|objects| objects.keys())
    }

    /// Every call so far, in order.
    pub fn calls(&self) -> Vec<(Op, String)> {
        self.0.lock().expect("lock").calls.clone()
    }

    /// How many calls of `op` were made.
    pub fn count(&self, op: Op) -> usize {
        self.0.lock().expect("lock").calls.iter().filter(|(call, _)| *call == op).count()
    }

    /// Log the call and run the first live matching hook.
    fn enter(state: &mut State, op: Op, key: &str) -> Option<Fault> {
        state.calls.push((op, key.to_owned()));
        let State { objects, hooks, .. } = state;
        let hook = hooks
            .iter_mut()
            .find(|hook| hook.op == op && hook.remaining > 0 && key.starts_with(&hook.prefix))?;
        hook.remaining -= 1;
        (hook.action)(key, objects)
    }
}

struct Chunk(Option<Bytes>);

impl futures_core::Stream for Chunk {
    type Item = Result<Bytes, EvidenceError>;
    fn poll_next(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Poll::Ready(self.0.take().map(Ok))
    }
}

fn meta(key: &str, bytes: &Bytes, version: u64) -> ObjectMeta {
    ObjectMeta {
        key: ObjectKey(key.to_owned()),
        etag: etag(version),
        size: bytes.len() as u64,
    }
}

/// Apply `fault` around `perform`.
fn faulted<T>(fault: Option<Fault>, perform: impl FnOnce() -> Result<T, EvidenceError>) -> Result<T, EvidenceError> {
    match fault {
        Some(Fault::Fail(error)) => Err(error),
        Some(Fault::LoseResponse(error)) => {
            let _ = perform();
            Err(error)
        }
        None => perform(),
    }
}

#[async_trait]
impl ObjectStore for MemoryStore {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<ObjectBody>, EvidenceError> {
        let mut state = self.0.lock().expect("lock");
        let fault = Self::enter(&mut state, Op::Get, &key.0);
        let objects = &state.objects;
        faulted(fault, || {
            Ok(objects.map.get(&key.0).map(|(bytes, version)| ObjectBody {
                meta: meta(&key.0, bytes, *version),
                limit,
                chunks: Box::pin(Chunk(Some(bytes.clone()))),
            }))
        })
    }

    async fn put_create(&self, key: &ObjectKey, body: Bytes) -> Result<PutOutcome, EvidenceError> {
        let mut state = self.0.lock().expect("lock");
        let fault = Self::enter(&mut state, Op::PutCreate, &key.0);
        let objects = &mut state.objects;
        faulted(fault, || {
            if objects.map.contains_key(&key.0) {
                return Ok(PutOutcome::ConditionFailed);
            }
            Ok(PutOutcome::Written(objects.insert(&key.0, body)))
        })
    }

    async fn put_match(
        &self,
        key: &ObjectKey,
        expected: &ETag,
        body: Bytes,
    ) -> Result<PutOutcome, EvidenceError> {
        let mut state = self.0.lock().expect("lock");
        let fault = Self::enter(&mut state, Op::PutMatch, &key.0);
        let objects = &mut state.objects;
        faulted(fault, || {
            if objects.etag(&key.0).as_ref() != Some(expected) {
                return Ok(PutOutcome::ConditionFailed);
            }
            Ok(PutOutcome::Written(objects.insert(&key.0, body)))
        })
    }

    async fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>, EvidenceError> {
        let mut state = self.0.lock().expect("lock");
        let fault = Self::enter(&mut state, Op::Head, &key.0);
        let objects = &state.objects;
        faulted(fault, || {
            Ok(objects.map.get(&key.0).map(|(bytes, version)| meta(&key.0, bytes, *version)))
        })
    }

    async fn list_page(
        &self,
        prefix: &ObjectKey,
        continuation: Option<&str>,
    ) -> Result<ListPage, EvidenceError> {
        let mut state = self.0.lock().expect("lock");
        let fault = Self::enter(&mut state, Op::List, &prefix.0);
        let page_size = state.page_size.unwrap_or(usize::MAX);
        let objects = &state.objects;
        faulted(fault, || {
            let mut matching = objects
                .map
                .iter()
                .filter(|(key, _)| key.starts_with(&prefix.0))
                .filter(|(key, _)| continuation.is_none_or(|after| key.as_str() > after));
            let page: Vec<ObjectMeta> = matching
                .by_ref()
                .take(page_size)
                .map(|(key, (bytes, version))| meta(key, bytes, *version))
                .collect();
            let continuation = if matching.next().is_some() {
                page.last().map(|last| last.key.0.clone())
            } else {
                None
            };
            Ok(ListPage { objects: page, continuation })
        })
    }

    async fn delete(&self, key: &ObjectKey) -> Result<(), EvidenceError> {
        let mut state = self.0.lock().expect("lock");
        let fault = Self::enter(&mut state, Op::Delete, &key.0);
        let objects = &mut state.objects;
        faulted(fault, || {
            objects.map.remove(&key.0);
            Ok(())
        })
    }
}
