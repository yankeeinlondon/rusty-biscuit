//! Bracket 1 test selection against built nextest listings.
//!
//! A blast-radius report names candidate tests by source-level selectors.
//! Nextest is the oracle for what those selectors run: each launch directory
//! lists the union of its candidates' binaries through `just test-slice
//! --list-json`, the listing is matched back to the candidates, and the
//! cases are counted once against a global budget. Every executed filter
//! names exact binary IDs and exact test names, and is run with
//! `--expect-count`, so a build change between listing and running runs
//! nothing instead of something else.

mod listing;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use darkmatter::blast_radius::{
    Bracket, BracketEntry, NameMatch, NextestSelector, RunStatus, Selector, TestCandidate,
    WitnessKind,
};
use indexmap::IndexMap;
use serde::Serialize;

pub(crate) use listing::{FilterMatch, Listing, ListingError, Suite, SuiteStatus, decode_listing};

/// The version of [`SlicePlan`]'s JSON shape.
pub(crate) const SLICE_PLAN_VERSION: u32 = 1;

/// The bracket 1 budget when `BISCUIT_SLICE_MAX_TESTS` is unset; the same
/// default `just test-slice` applies.
pub(crate) const DEFAULT_SLICE_LIMIT: NonZeroU32 = NonZeroU32::new(200).expect("200 is nonzero");

/// The longest filter passed as one argument. Windows caps a whole command
/// line at 32 KiB, and its quoting can grow an argument, so filters stay far
/// below it.
pub(crate) const FILTER_BUDGET: usize = 8 * 1024;

/// The registered event code of an invalid listing.
pub(crate) const LISTING_INVALID: &str = "blast-radius/listing-invalid";

/// Why a slice limit or expected count was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum LimitError {
    #[error("the value is empty")]
    Empty,
    #[error("the value is not valid Unicode")]
    NotUnicode,
    #[error("the value is not a decimal integer (digits only, no sign)")]
    NotDecimal,
    #[error("the value must be positive")]
    Zero,
    #[error("the value is larger than {}", u32::MAX)]
    TooLarge,
}

/// The bracket 1 budget from `BISCUIT_SLICE_MAX_TESTS`'s value; `None`
/// (unset) is [`DEFAULT_SLICE_LIMIT`]. Accepts exactly what `just
/// test-slice` accepts.
pub(crate) fn parse_slice_limit(raw: Option<&OsStr>) -> Result<NonZeroU32, LimitError> {
    raw.map_or(Ok(DEFAULT_SLICE_LIMIT), parse_positive_decimal)
}

/// A positive decimal integer no larger than `u32::MAX`. Leading zeros are
/// allowed; signs, whitespace, and other radixes are not.
pub(crate) fn parse_positive_decimal(raw: &OsStr) -> Result<NonZeroU32, LimitError> {
    let text = raw.to_str().ok_or(LimitError::NotUnicode)?;
    if text.is_empty() {
        return Err(LimitError::Empty);
    }
    if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(LimitError::NotDecimal);
    }
    let value: u32 = text.parse().map_err(|_| LimitError::TooLarge)?;
    NonZeroU32::new(value).ok_or(LimitError::Zero)
}

/// The versioned result of matching bracket 1 candidates to built tests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SlicePlan {
    pub version: u32,
    pub limit: u32,
    /// Distinct runnable cases every listed candidate reached.
    pub total_reached: usize,
    pub selected: usize,
    /// Reached cases left out by the budget; bracket 2 covers them.
    pub overflow: usize,
    /// The rank of the first candidate whose new cases did not fit; `null`
    /// when everything fit. Every candidate from this rank on is left out,
    /// so selection never skips a nearer candidate for a farther one.
    pub cutoff_rank: Option<usize>,
    /// One row per launch directory with a selection, in first-rank order.
    pub areas: Vec<AreaSlice>,
    pub absent_selectors: Vec<AbsentSelector>,
    pub unavailable: Vec<Unavailable>,
    pub listing_errors: Vec<ListingInvalid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AreaSlice {
    pub launch_directory: String,
    /// Run each with `just test-slice '<filter>' --expect-count=<expect_count>`.
    pub filters: Vec<SliceFilter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SliceFilter {
    pub filter: String,
    pub expect_count: usize,
    pub cases: Vec<SelectedCase>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SelectedCase {
    pub binary_id: String,
    pub test: String,
    /// The nearest candidate rank that reached the case (1-based).
    pub rank: usize,
    /// Every kind of evidence, across all candidates, that reached it.
    pub witness_kinds: BTreeSet<WitnessKind>,
}

/// A placed selector whose listing has no runnable case.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AbsentSelector {
    pub rank: usize,
    pub launch_directory: String,
    pub selector: NextestSelector,
    pub reason: AbsentReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AbsentReason {
    /// No suite in the listing has the selector's binary identity.
    BinaryNotListed,
    /// The binary is known but was not built into the listing.
    BinaryNotBuilt,
    /// The binary was listed, but no non-ignored case matching the name
    /// passed the L1 filter.
    NoRunnableCase,
}

/// A candidate that cannot be listed or addressed exactly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Unavailable {
    pub rank: usize,
    pub launch_directory: Option<String>,
    pub manifest: String,
    pub selector: Selector,
    pub reason: UnavailableReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum UnavailableReason {
    /// The package has no `just test` that uses the local slice contract.
    Unlistable,
    /// The report has no runnable placement for the test.
    Unplaced,
    /// The selector lacks a package, target, or name to address.
    IncompleteSelector,
    /// More than one built binary fits the selector's identity.
    AmbiguousRunnerIdentity,
    /// An exact filter for the binary or test exceeds [`FILTER_BUDGET`].
    FilterTooLong,
    /// The launch directory's listing could not be produced.
    ListingFailed,
    /// The launch directory's listing was rejected; see `listing_errors`.
    ListingInvalid,
}

/// The payload of a [`LISTING_INVALID`] event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListingInvalid {
    pub launch_directory: String,
    pub error: ListingError,
}

impl ListingInvalid {
    pub fn code(&self) -> &'static str {
        LISTING_INVALID
    }

    pub fn reason(&self) -> &'static str {
        self.error.reason()
    }
}

impl Serialize for ListingInvalid {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut row = serializer.serialize_struct("ListingInvalid", 5)?;
        row.serialize_field("code", self.code())?;
        row.serialize_field("launch_directory", &self.launch_directory)?;
        row.serialize_field("reason", self.reason())?;
        row.serialize_field("location", &self.error.location())?;
        row.serialize_field("message", &self.error.to_string())?;
        row.end()
    }
}

/// A bracket 1 candidate in global rank order.
struct Ranked<'a> {
    rank: usize,
    entry: &'a BracketEntry,
    candidate: &'a TestCandidate,
}

/// Bracket 1 candidates nearest first: by distance (file reads last), then
/// proof strength, then report order. Rank is 1-based.
fn ranked(entries: &[BracketEntry]) -> Vec<Ranked<'_>> {
    let mut ranked: Vec<_> = entries
        .iter()
        .filter(|entry| {
            entry.bracket == Bracket::ChangedSymbols && entry.status != RunStatus::Skipped
        })
        .flat_map(|entry| {
            entry
                .candidates
                .iter()
                .map(move |candidate| (entry, candidate))
        })
        .collect();
    ranked.sort_by_key(|(_, candidate)| {
        (
            candidate.distance.is_none(),
            candidate.distance,
            candidate.proof,
        )
    });
    ranked
        .into_iter()
        .enumerate()
        .map(|(at, (entry, candidate))| Ranked {
            rank: at + 1,
            entry,
            candidate,
        })
        .collect()
}

/// A selector with every field a listing match needs.
struct Placed<'a> {
    selector: &'a NextestSelector,
    package: &'a str,
    kind: &'a str,
    binary: &'a str,
    name: Option<&'a str>,
    name_match: NameMatch,
}

fn placed(selector: &Selector) -> Result<Placed<'_>, UnavailableReason> {
    let Selector::Nextest(selector) = selector else {
        return Err(UnavailableReason::Unplaced);
    };
    let (Some(package), Some(kind), Some(binary), Some(name_match)) = (
        selector.package.as_deref(),
        selector.target_kind.as_deref(),
        selector.target_name.as_deref(),
        selector.name_match,
    ) else {
        return Err(UnavailableReason::IncompleteSelector);
    };
    let name = selector.test_name.as_deref();
    if name.is_none() && name_match != NameMatch::WholeBinary {
        return Err(UnavailableReason::IncompleteSelector);
    }
    Ok(Placed {
        selector,
        package,
        kind,
        binary,
        name,
        name_match,
    })
}

/// The binary ID nextest assigns a Cargo target.
fn binary_id(package: &str, kind: &str, binary: &str) -> String {
    match kind {
        "lib" | "proc-macro" => package.to_owned(),
        "test" => format!("{package}::{binary}"),
        other => format!("{package}::{other}/{binary}"),
    }
}

/// `value` as the text of a nextest `=` matcher. The parser ends the text at
/// `,` or `)`, reads `\` escapes, and trims surrounding whitespace, so those
/// characters (and controls) are escaped and edge whitespace is written as a
/// Unicode escape. Kept identical to Tree Hugger's crate-private
/// `placement::exact_argument`, whose output is checked against nextest's own
/// filterset parser.
fn exact_argument(value: &str) -> String {
    let lead = value.len() - value.trim_start().len();
    let trail = value.len() - value.trim_end().len();
    let mut out = String::with_capacity(value.len());
    for (at, c) in value.char_indices() {
        let edge = at < lead || at >= value.len() - trail;
        match c {
            '\\' => out.push_str("\\\\"),
            '/' => out.push_str("\\/"),
            ')' => out.push_str("\\)"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || (edge && c.is_whitespace()) => {
                let _ = write!(out, "\\u{{{:x}}}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn binary_filter(package: &str, kind: &str, binary: &str) -> String {
    format!(
        "package(={}) & kind({kind}) & binary(={})",
        exact_argument(package),
        exact_argument(binary)
    )
}

fn exact_case_filter(binary_id: &str, test: &str) -> String {
    format!(
        "binary_id(={}) & test(={})",
        exact_argument(binary_id),
        exact_argument(test)
    )
}

/// Joins terms with `|` into as few filters as fit [`FILTER_BUDGET`], in order.
fn pack(terms: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut filters = Vec::new();
    let mut current = String::new();
    for term in terms {
        let term = format!("({term})");
        if !current.is_empty() && current.len() + 3 + term.len() > FILTER_BUDGET {
            filters.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push_str(" | ");
        }
        current.push_str(&term);
    }
    if !current.is_empty() {
        filters.push(current);
    }
    filters
}

/// The listing filters of one launch directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListingRequest {
    pub launch_directory: String,
    pub filters: Vec<String>,
}

/// The union of every listable candidate's binary per launch directory,
/// split at [`FILTER_BUDGET`].
pub(crate) fn listing_requests(entries: &[BracketEntry]) -> Vec<ListingRequest> {
    let mut areas: IndexMap<&str, IndexMap<String, ()>> = IndexMap::new();
    for ranked in ranked(entries) {
        let (Some(directory), Ok(placed)) = (
            ranked.entry.launch_directory.as_deref(),
            placed(&ranked.candidate.selector),
        ) else {
            continue;
        };
        let filter = binary_filter(placed.package, placed.kind, placed.binary);
        if filter.len() + 2 > FILTER_BUDGET {
            continue;
        }
        areas.entry(directory).or_default().insert(filter, ());
    }
    areas
        .into_iter()
        .map(|(directory, filters)| ListingRequest {
            launch_directory: directory.to_owned(),
            filters: pack(filters.into_keys()),
        })
        .collect()
}

/// Folds the listings of one directory's batches into one. A binary outside
/// a batch's filter is `skipped` there, so a suite listed by any batch is
/// listed, and a case matches if any batch matched it.
pub(crate) fn merge_listings(listings: Vec<Listing>) -> Result<Listing, ListingError> {
    let mut suites: IndexMap<String, Suite> = IndexMap::new();
    for listing in listings {
        for suite in listing.suites {
            let Some(known) = suites.get_mut(&suite.binary_id) else {
                suites.insert(suite.binary_id.clone(), suite);
                continue;
            };
            if (
                &known.binary_name,
                &known.kind,
                &known.package_name,
                &known.cwd,
            ) != (
                &suite.binary_name,
                &suite.kind,
                &suite.package_name,
                &suite.cwd,
            ) {
                return Err(ListingError::ConflictingIdentity {
                    location: format!(
                        "/rust-suites/{}",
                        suite.binary_id.replace('~', "~0").replace('/', "~1")
                    ),
                });
            }
            if suite.status == SuiteStatus::Listed {
                known.status = SuiteStatus::Listed;
            }
            for case in suite.cases {
                match known.cases.iter_mut().find(|known| known.name == case.name) {
                    Some(known) if case.filter_match == FilterMatch::Matches => {
                        known.filter_match = FilterMatch::Matches
                    }
                    Some(_) => {}
                    None => known.cases.push(case),
                }
            }
        }
    }
    Ok(Listing {
        suites: suites.into_values().collect(),
    })
}

/// What became of one launch directory's listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AreaListing {
    Listed(Listing),
    /// The runner could not produce a listing.
    Failed,
    Invalid(ListingError),
}

/// What [`allocate`] needs besides the listings.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SliceRequest<'a> {
    /// The checkout root that report manifest paths are relative to.
    pub repo_root: &'a Path,
    pub entries: &'a [BracketEntry],
    pub limit: NonZeroU32,
}

struct Reached {
    launch_directory: String,
    binary_id: String,
    test: String,
    rank: usize,
    witness_kinds: BTreeSet<WitnessKind>,
}

/// Matches the bracket 1 candidates to their launch directories' listings
/// and fills the budget nearest rank first. A directory absent from
/// `listings` is unlistable.
pub(crate) fn allocate(
    request: SliceRequest<'_>,
    listings: &BTreeMap<String, AreaListing>,
) -> SlicePlan {
    let mut absent_selectors = Vec::new();
    let mut unavailable = Vec::new();
    // Keyed by manifest directory, binary ID, and runtime name; the first
    // insertion is the nearest rank, because candidates arrive in rank order.
    let mut reached: IndexMap<(PathBuf, String, String), Reached> = IndexMap::new();

    for ranked in ranked(request.entries) {
        let selector = &ranked.candidate.selector;
        let unavailable_as = |reason| Unavailable {
            rank: ranked.rank,
            launch_directory: ranked.entry.launch_directory.clone(),
            manifest: ranked.entry.package.manifest.clone(),
            selector: selector.clone(),
            reason,
        };
        let placed = match placed(selector) {
            Ok(placed) => placed,
            Err(reason) => {
                unavailable.push(unavailable_as(reason));
                continue;
            }
        };
        let Some(directory) = ranked.entry.launch_directory.as_deref() else {
            unavailable.push(unavailable_as(UnavailableReason::Unlistable));
            continue;
        };
        let listing = match listings.get(directory) {
            None => {
                unavailable.push(unavailable_as(UnavailableReason::Unlistable));
                continue;
            }
            Some(AreaListing::Failed) => {
                unavailable.push(unavailable_as(UnavailableReason::ListingFailed));
                continue;
            }
            Some(AreaListing::Invalid(_)) => {
                unavailable.push(unavailable_as(UnavailableReason::ListingInvalid));
                continue;
            }
            Some(AreaListing::Listed(listing)) => listing,
        };
        if binary_filter(placed.package, placed.kind, placed.binary).len() + 2 > FILTER_BUDGET {
            unavailable.push(unavailable_as(UnavailableReason::FilterTooLong));
            continue;
        }

        let manifest_dir = request.repo_root.join(
            Path::new(&ranked.entry.package.manifest)
                .parent()
                .unwrap_or_else(|| Path::new("")),
        );
        let mut suites = listing.suites.iter().filter(|suite| {
            Path::new(&suite.cwd) == manifest_dir
                && suite.package_name == placed.package
                && suite.kind == placed.kind
                && suite.binary_name == placed.binary
        });
        let absent_as = |reason| AbsentSelector {
            rank: ranked.rank,
            launch_directory: directory.to_owned(),
            selector: placed.selector.clone(),
            reason,
        };
        let suite = match (suites.next(), suites.next()) {
            (None, _) => {
                absent_selectors.push(absent_as(AbsentReason::BinaryNotListed));
                continue;
            }
            (Some(suite), None)
                if suite.binary_id == binary_id(placed.package, placed.kind, placed.binary) =>
            {
                suite
            }
            _ => {
                unavailable.push(unavailable_as(UnavailableReason::AmbiguousRunnerIdentity));
                continue;
            }
        };
        if suite.status == SuiteStatus::Skipped {
            absent_selectors.push(absent_as(AbsentReason::BinaryNotBuilt));
            continue;
        }

        let witness_kinds: BTreeSet<WitnessKind> = ranked
            .candidate
            .evidence
            .iter()
            .map(|witness| witness.kind)
            .collect();
        let mut any = false;
        for case in &suite.cases {
            let named = match (placed.name_match, placed.name) {
                (NameMatch::WholeBinary, _) => true,
                (NameMatch::Exact, Some(name)) => case.name == name,
                (NameMatch::Family, Some(name)) => {
                    case.name == name
                        || case
                            .name
                            .strip_prefix(name)
                            .is_some_and(|rest| rest.starts_with("::"))
                }
                (_, None) => false,
            };
            if !named || case.ignored || case.filter_match != FilterMatch::Matches {
                continue;
            }
            if exact_case_filter(&suite.binary_id, &case.name).len() + 2 > FILTER_BUDGET {
                unavailable.push(unavailable_as(UnavailableReason::FilterTooLong));
                continue;
            }
            any = true;
            reached
                .entry((
                    manifest_dir.clone(),
                    suite.binary_id.clone(),
                    case.name.clone(),
                ))
                .and_modify(|known| known.witness_kinds.extend(witness_kinds.iter().copied()))
                .or_insert_with(|| Reached {
                    launch_directory: directory.to_owned(),
                    binary_id: suite.binary_id.clone(),
                    test: case.name.clone(),
                    rank: ranked.rank,
                    witness_kinds: witness_kinds.clone(),
                });
        }
        if !any {
            absent_selectors.push(absent_as(AbsentReason::NoRunnableCase));
        }
    }

    let total_reached = reached.len();
    let mut by_rank: BTreeMap<usize, Vec<Reached>> = BTreeMap::new();
    for case in reached.into_values() {
        by_rank.entry(case.rank).or_default().push(case);
    }
    let budget = request.limit.get() as usize;
    let mut chosen = Vec::new();
    let mut cutoff_rank = None;
    for (rank, cases) in by_rank {
        if chosen.len() + cases.len() > budget {
            cutoff_rank = Some(rank);
            break;
        }
        chosen.extend(cases);
    }
    let selected = chosen.len();

    SlicePlan {
        version: SLICE_PLAN_VERSION,
        limit: request.limit.get(),
        total_reached,
        selected,
        overflow: total_reached - selected,
        cutoff_rank,
        areas: area_slices(chosen),
        absent_selectors,
        unavailable,
        listing_errors: listings
            .iter()
            .filter_map(|(directory, listing)| match listing {
                AreaListing::Invalid(error) => Some(ListingInvalid {
                    launch_directory: directory.clone(),
                    error: error.clone(),
                }),
                _ => None,
            })
            .collect(),
    }
}

/// Groups the chosen cases by launch directory, then binary, and packs each
/// directory's exact filters into [`FILTER_BUDGET`].
fn area_slices(chosen: Vec<Reached>) -> Vec<AreaSlice> {
    let mut areas: IndexMap<String, IndexMap<String, Vec<SelectedCase>>> = IndexMap::new();
    for case in chosen {
        areas
            .entry(case.launch_directory)
            .or_default()
            .entry(case.binary_id.clone())
            .or_default()
            .push(SelectedCase {
                binary_id: case.binary_id,
                test: case.test,
                rank: case.rank,
                witness_kinds: case.witness_kinds,
            });
    }
    areas
        .into_iter()
        .map(|(launch_directory, binaries)| AreaSlice {
            launch_directory,
            filters: exact_filters(binaries),
        })
        .collect()
}

/// One binary's tests as `binary_id(=B) & (test(=a) | …)`.
fn binary_term(binary_id: &str, cases: &[SelectedCase]) -> String {
    let tests: Vec<String> = cases
        .iter()
        .map(|case| format!("test(={})", exact_argument(&case.test)))
        .collect();
    let tests = if tests.len() == 1 {
        tests.concat()
    } else {
        format!("({})", tests.join(" | "))
    };
    format!("binary_id(={}) & {tests}", exact_argument(binary_id))
}

fn render(groups: &[(String, Vec<SelectedCase>)]) -> String {
    groups
        .iter()
        .map(|(binary, cases)| format!("({})", binary_term(binary, cases)))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Splits between binaries where it can and inside a binary where it must;
/// every case lands in exactly one filter. A single case always fits: longer
/// ones were made unavailable before counting.
fn exact_filters(binaries: IndexMap<String, Vec<SelectedCase>>) -> Vec<SliceFilter> {
    let mut filters = Vec::new();
    let mut groups: Vec<(String, Vec<SelectedCase>)> = Vec::new();
    let flush = |groups: &mut Vec<(String, Vec<SelectedCase>)>, filters: &mut Vec<SliceFilter>| {
        if groups.is_empty() {
            return;
        }
        let filter = render(groups);
        let cases: Vec<SelectedCase> = groups.drain(..).flat_map(|(_, cases)| cases).collect();
        filters.push(SliceFilter {
            filter,
            expect_count: cases.len(),
            cases,
        });
    };
    for (binary, cases) in binaries {
        for case in cases {
            match groups.last_mut() {
                Some((last, cases)) if *last == binary => cases.push(case.clone()),
                _ => groups.push((binary.clone(), vec![case.clone()])),
            }
            if render(&groups).len() > FILTER_BUDGET {
                // Undo, close the filter, and start the next one with this case.
                match groups.last_mut() {
                    Some((_, cases)) if cases.len() > 1 => {
                        cases.pop();
                    }
                    _ => {
                        groups.pop();
                    }
                }
                flush(&mut groups, &mut filters);
                groups.push((binary.clone(), vec![case]));
            }
        }
    }
    flush(&mut groups, &mut filters);
    filters
}

/// The `just test-slice` protocol a selection runs through.
pub(crate) trait SliceRunner {
    /// `just test-slice '<filter>' --list-json` in `launch_directory`: the
    /// listing document, built under the slice lock. Runs no test.
    fn list(&mut self, launch_directory: &str, filter: &str) -> Result<String, RunnerError>;

    /// `just test-slice '<filter>' --expect-count=<expect_count>`.
    #[cfg_attr(not(test), allow(dead_code))]
    fn run(
        &mut self,
        launch_directory: &str,
        filter: &str,
        expect_count: usize,
    ) -> Result<RunOutcome, RunnerError>;
}

// Running bracket 1 (`execute`) has no command yet: the prompt workflow runs
// each exact filter through `just test-slice` itself, so only tests reach it.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RunOutcome {
    Passed,
    Failed,
    /// The recipe's own listing no longer selected `expect_count` tests, so
    /// it ran nothing.
    Stale,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum RunnerError {
    #[error("could not prepare the environment for just")]
    Environment(#[source] claudine::child_environment::ChildEnvironmentError),
    #[error("could not start just")]
    Spawn(#[source] std::io::Error),
    #[error("just test-slice --list-json exited with {0}")]
    ListFailed(std::process::ExitStatus),
    #[error("the listing is not UTF-8")]
    NotUtf8(#[source] std::string::FromUtf8Error),
}

/// Lists every launch directory afresh and allocates. Runs no test.
pub(crate) fn select(runner: &mut dyn SliceRunner, request: SliceRequest<'_>) -> SlicePlan {
    let mut listings = BTreeMap::new();
    for area in listing_requests(request.entries) {
        let mut batches = Vec::with_capacity(area.filters.len());
        let mut outcome = None;
        for filter in &area.filters {
            match runner.list(&area.launch_directory, filter) {
                Err(_) => {
                    outcome = Some(AreaListing::Failed);
                    break;
                }
                Ok(text) => match decode_listing(&text) {
                    Ok(listing) => batches.push(listing),
                    Err(error) => {
                        outcome = Some(AreaListing::Invalid(error));
                        break;
                    }
                },
            }
        }
        let outcome = outcome.unwrap_or_else(|| match merge_listings(batches) {
            Ok(listing) => AreaListing::Listed(listing),
            Err(error) => AreaListing::Invalid(error),
        });
        listings.insert(area.launch_directory, outcome);
    }
    allocate(request, &listings)
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SliceRun {
    pub launch_directory: String,
    pub filter: String,
    pub expect_count: usize,
    pub outcome: RunOutcome,
}

/// A selected case that did not run because the plan was invalidated; it is
/// left to bracket 2 for this pass.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct PendingCase {
    pub launch_directory: String,
    pub binary_id: String,
    pub test: String,
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Execution {
    /// The selection taken immediately before running.
    pub plan: SlicePlan,
    pub runs: Vec<SliceRun>,
    /// Whether a recipe refused a stale count or failed to start, which
    /// ends the pass.
    pub invalidated: bool,
    pub pending: Vec<PendingCase>,
}

/// Takes a fresh selection, then runs each exact filter with its expected
/// count. The first stale or unstartable filter ends the pass: it and every
/// filter after it run nothing, and their cases are pending.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn execute(runner: &mut dyn SliceRunner, request: SliceRequest<'_>) -> Execution {
    let plan = select(runner, request);
    let mut runs = Vec::new();
    let mut pending = Vec::new();
    let mut invalidated = false;
    for area in &plan.areas {
        for slice in &area.filters {
            if !invalidated {
                match runner.run(&area.launch_directory, &slice.filter, slice.expect_count) {
                    Ok(outcome) => {
                        runs.push(SliceRun {
                            launch_directory: area.launch_directory.clone(),
                            filter: slice.filter.clone(),
                            expect_count: slice.expect_count,
                            outcome,
                        });
                        invalidated = outcome == RunOutcome::Stale;
                        if !invalidated {
                            continue;
                        }
                    }
                    Err(_) => invalidated = true,
                }
            }
            pending.extend(slice.cases.iter().map(|case| PendingCase {
                launch_directory: area.launch_directory.clone(),
                binary_id: case.binary_id.clone(),
                test: case.test.clone(),
            }));
        }
    }
    Execution {
        plan,
        runs,
        invalidated,
        pending,
    }
}

/// Exit status `just test-slice` uses for a stale `--expect-count`.
#[cfg_attr(not(test), allow(dead_code))]
const STALE_EXIT: i32 = 3;

/// Runs `just test-slice` in `repo_root.join(launch_directory)`, passing the
/// filter as one argument (never through a shell).
pub(crate) struct JustRunner {
    pub repo_root: PathBuf,
}

impl SliceRunner for JustRunner {
    fn list(&mut self, launch_directory: &str, filter: &str) -> Result<String, RunnerError> {
        let output = claudine::child_environment::command("just")
            .map_err(RunnerError::Environment)?
            .current_dir(self.repo_root.join(launch_directory))
            .args(["test-slice", filter, "--list-json"])
            .stderr(std::process::Stdio::inherit())
            .output()
            .map_err(RunnerError::Spawn)?;
        if !output.status.success() {
            return Err(RunnerError::ListFailed(output.status));
        }
        String::from_utf8(output.stdout).map_err(RunnerError::NotUtf8)
    }

    fn run(
        &mut self,
        launch_directory: &str,
        filter: &str,
        expect_count: usize,
    ) -> Result<RunOutcome, RunnerError> {
        let status = claudine::child_environment::command("just")
            .map_err(RunnerError::Environment)?
            .current_dir(self.repo_root.join(launch_directory))
            .args([
                "test-slice",
                filter,
                &format!("--expect-count={expect_count}"),
            ])
            .status()
            .map_err(RunnerError::Spawn)?;
        Ok(match status.code() {
            Some(0) => RunOutcome::Passed,
            Some(STALE_EXIT) => RunOutcome::Stale,
            _ => RunOutcome::Failed,
        })
    }
}

#[cfg(test)]
mod tests;
