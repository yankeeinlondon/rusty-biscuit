//! Entry points from raw bytes to validated original evidence, answering
//! with located problems.

use crate::canonical::{Json, Object, Problem, canonical, identity, load_strict};

use super::original::{collection_problems, validate_receipt};
use super::test_filter::TestFilter;

/// A valid version-3 collection with its identities.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCollection {
    collection: Object,
    canonical: String,
    collection_id: String,
    observations: Vec<Observation>,
}

impl ParsedCollection {
    /// Validates an already loaded collection.
    ///
    /// # Errors
    ///
    /// Every `validate_collection` problem.
    pub fn from_value(collection: Json) -> Result<Self, Vec<Problem>> {
        let (problems, texts) = collection_problems(&collection);
        if !problems.is_empty() {
            return Err(problems);
        }
        let Json::Object(collection) = collection else {
            unreachable!("a valid collection is an object")
        };
        let observations = collection
            .get("observations")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .zip(texts)
            .filter_map(|(observation, canonical)| {
                Observation::validated(observation.as_object()?.clone(), canonical)
            })
            .collect();
        let text = canonical(&Json::Object(collection.clone()));
        Ok(Self {
            collection_id: identity(&text),
            canonical: text,
            collection,
            observations,
        })
    }

    /// The collection as loaded.
    pub fn value(&self) -> &Object {
        &self.collection
    }

    /// Canonical text; its SHA-256 is [`Self::collection_id`].
    pub fn canonical(&self) -> &str {
        &self.canonical
    }

    pub fn collection_id(&self) -> &str {
        &self.collection_id
    }

    pub fn environment(&self) -> &str {
        self.text("environment")
    }

    pub fn head(&self) -> &str {
        self.text("head")
    }

    pub fn tree(&self) -> &str {
        self.text("tree")
    }

    /// Observations in collection order, which is ID order.
    pub fn observations(&self) -> &[Observation] {
        &self.observations
    }

    pub fn observation_ids(&self) -> impl Iterator<Item = &str> {
        self.observations.iter().map(Observation::id)
    }

    fn text(&self, name: &str) -> &str {
        self.collection
            .get(name)
            .and_then(Json::as_str)
            .unwrap_or_default()
    }
}

/// One validated original observation and its canonical bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    object: Object,
    canonical: String,
    id: String,
}

/// One entry of an observation's `reports`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportReference {
    pub path: String,
    pub sha256: String,
    /// `None` for a recorded count too large for `u64`, which no real file
    /// has, so no bytes can match it.
    pub bytes: Option<u64>,
    /// `host-dir` or `artifact`.
    pub store: String,
}

impl Observation {
    /// An observation that passed `validate_observation`, whose canonical
    /// text is `canonical`.
    pub(crate) fn validated(object: Object, canonical: String) -> Option<Self> {
        let id = object.get("observation_id")?.as_str()?.to_owned();
        Some(Self {
            object,
            canonical,
            id,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// The observation as loaded.
    pub fn value(&self) -> &Object {
        &self.object
    }

    /// The original bytes: its canonical text, from which its ID is computed.
    pub fn canonical_bytes(&self) -> &[u8] {
        self.canonical.as_bytes()
    }

    pub fn retry_of(&self) -> Option<&str> {
        self.object.get("retry_of").and_then(Json::as_str)
    }

    /// The receipt cell (`package`, `gate`, `outcome`, counts, ...).
    pub fn cell(&self) -> &Object {
        self.object
            .get("cell")
            .and_then(Json::as_object)
            .expect("a valid observation has a cell")
    }

    pub fn package(&self) -> &str {
        self.cell_text("package").unwrap_or_default()
    }

    pub fn gate(&self) -> &str {
        self.cell_text("gate").unwrap_or_default()
    }

    /// `pass` or `fail`.
    pub fn outcome(&self) -> &str {
        self.cell_text("outcome").unwrap_or_default()
    }

    /// The cell's own completion; [`Self::run_completion`] is the run's.
    pub fn completion(&self) -> &str {
        self.cell_text("completion").unwrap_or_default()
    }

    pub fn run_completion(&self) -> &str {
        self.object
            .get("completion")
            .and_then(Json::as_str)
            .unwrap_or_default()
    }

    /// The narrowing filter with its kind.
    ///
    /// `None` when absent, and also for a filter that is not valid Unicode
    /// (a lone surrogate escape the validator accepts): presence is
    /// `cell().contains("test_filter")`, and such a filter still narrows.
    pub fn test_filter(&self) -> Option<TestFilter> {
        TestFilter::of(self.cell())
    }

    /// `None` also for the historical non-string identities the validator
    /// tolerates, which equal no recomputed identity.
    pub fn gate_input_identity(&self) -> Option<&str> {
        self.cell_text("gate_input_identity")
    }

    /// Present but empty is distinct from absent. `None` also for features
    /// that are not valid Unicode; presence is `value().contains("features")`.
    pub fn features(&self) -> Option<&str> {
        self.object.get("features").and_then(Json::as_str)
    }

    pub fn producer(&self) -> &Object {
        self.object
            .get("producer")
            .and_then(Json::as_object)
            .expect("a valid observation has a producer")
    }

    pub fn producer_kind(&self) -> &str {
        self.producer()
            .get("kind")
            .and_then(Json::as_str)
            .unwrap_or_default()
    }

    pub fn proof(&self) -> Option<&Object> {
        self.object.get("proof").and_then(Json::as_object)
    }

    pub fn reports(&self) -> Vec<ReportReference> {
        let text = |report: &Object, name: &str| {
            report
                .get(name)
                .and_then(Json::as_str)
                .unwrap_or_default()
                .to_owned()
        };
        self.object
            .get("reports")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_object)
            .map(|report| ReportReference {
                path: text(report, "path"),
                sha256: text(report, "sha256"),
                bytes: report.get("bytes").and_then(Json::as_u64),
                store: text(report, "store"),
            })
            .collect()
    }

    fn cell_text(&self, name: &str) -> Option<&str> {
        self.cell().get(name).and_then(Json::as_str)
    }
}

/// One version-3 collection of at most `max_bytes` bytes: strict load,
/// `validate_collection`, then identities.
///
/// # Errors
///
/// The loader problem, or every validator problem.
pub fn parse_collection(bytes: &[u8], max_bytes: usize) -> Result<ParsedCollection, Vec<Problem>> {
    let loaded = load_strict(bytes, max_bytes).map_err(|problem| vec![problem])?;
    ParsedCollection::from_value(loaded)
}

/// One version-2 receipt of at most `max_bytes` bytes: strict load, then
/// `validate_receipt`.
///
/// # Errors
///
/// The loader problem, or every validator problem.
pub fn parse_receipt(bytes: &[u8], max_bytes: usize) -> Result<Json, Vec<Problem>> {
    let loaded = load_strict(bytes, max_bytes).map_err(|problem| vec![problem])?;
    let problems = validate_receipt(&loaded);
    if problems.is_empty() {
        Ok(loaded)
    } else {
        Err(problems)
    }
}
