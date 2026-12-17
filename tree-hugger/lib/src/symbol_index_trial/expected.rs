//! The written answers for each control fixture and variant.
//!
//! Declarations, proven links, name-only leads and limited regions are what
//! today's extractor and package search already report, and a test holds
//! them to it. Suggestions, selections, `commented`, aliases and upkeep are
//! the design's answers: no code produces them yet, so the trial and the
//! production stages are judged against them. Lines are 1-based; paths are
//! package-relative.

use serde::Serialize;

use super::fixtures::RustVariant;
use crate::package::references::{EvidenceKind, RouteKind, Tier};
use crate::shared::{LimitReason, SymbolKindV2};

/// One declaration a fixture must hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedDeclaration {
    pub path: &'static str,
    /// The in-file qualified name.
    pub qualified_name: &'static str,
    pub kind: SymbolKindV2,
    /// The authored `struct` predicate over the broad `type` kind.
    pub authored_struct: bool,
    /// Line of the declaration span's start (documentation excluded).
    pub line: usize,
    /// `MetricsFacet::has_docs`; `None` is unknown.
    pub docblocked: Option<bool>,
    /// Documentation or an attached leading ordinary comment; `None` is
    /// unknown.
    pub commented: Option<bool>,
}

/// One statement a link's resolver followed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedStep {
    pub kind: RouteKind,
    pub path: &'static str,
    pub line: usize,
}

/// One direct proven link, stored from owner to target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedLink {
    /// The file holding the site.
    pub source: &'static str,
    /// The owner's qualified name; `None` is an ownerless site.
    pub owner: Option<&'static str>,
    pub target_path: &'static str,
    pub target: &'static str,
    /// Separates same-named targets (a field and a method `Plain::size`).
    pub target_kind: SymbolKindV2,
    pub kind: EvidenceKind,
    pub tier: Tier,
    /// Line of the site.
    pub line: usize,
    pub written: &'static str,
    pub route: Vec<ExpectedStep>,
}

/// A name-only lead: a candidate for consumers that ask for uncertain
/// evidence, never a stored proven link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedLead {
    pub source: &'static str,
    pub line: usize,
    pub written: &'static str,
    pub target_path: &'static str,
    pub target: &'static str,
}

/// An owning region whose reference coverage is limited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedLimit {
    pub path: &'static str,
    /// `None` is file-level code.
    pub owner: Option<&'static str>,
    pub line: usize,
    pub reasons: Vec<LimitReason>,
    /// What an index result over the region must report as incomplete.
    pub affects: &'static str,
}

/// A proven alias: an additional qualification of its declaring record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedAlias {
    pub spelling: &'static str,
    pub target_path: &'static str,
    pub target: &'static str,
    /// The re-export statements from the library root to the declaration.
    pub route: Vec<ExpectedStep>,
}

/// One public suggestion, in list order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedSuggestion {
    pub spelling: &'static str,
    pub target_path: &'static str,
    pub target: &'static str,
}

/// A kind predicate: an existing kind, or the authored `struct` predicate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum KindFilter {
    Kind(SymbolKindV2),
    Struct,
}

/// One query and its declarations, in result order (path, start, ID).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedSelection {
    /// `[path-glob#]name-glob`.
    pub name: &'static str,
    pub kinds: Vec<KindFilter>,
    pub docblocked: Option<bool>,
    pub commented: Option<bool>,
    /// Returned declarations use one of these selections' declarations.
    pub depends_on: Vec<&'static str>,
    /// Returned declarations are used by one of these selections' declarations.
    pub dependants: Vec<&'static str>,
    /// `(path, qualified name)` of each match; empty is a verified empty.
    pub matches: Vec<(&'static str, &'static str)>,
}

/// How an index brings a variant's facts up to date from the control.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Upkeep {
    /// Nothing to refresh for links: the control's are the variant's.
    None,
    /// Recompute the edited file's outgoing links and rebind incoming ones.
    FileOnly { file: &'static str },
    /// Rebuild the package's links; the reason names the denied input.
    PackageRebuild { reason: &'static str },
}

/// Everything one fixture must produce.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExpectedOutcome {
    pub fixture: &'static str,
    pub edit: &'static str,
    pub declarations: Vec<ExpectedDeclaration>,
    pub links: Vec<ExpectedLink>,
    pub leads: Vec<ExpectedLead>,
    pub limits: Vec<ExpectedLimit>,
    pub aliases: Vec<ExpectedAlias>,
    pub suggestions: Vec<ExpectedSuggestion>,
    /// Public routes the prover must report as a coverage limit instead of
    /// a suggestion, with the reason.
    pub suggestion_limits: Vec<(&'static str, LimitReason)>,
    pub selections: Vec<ExpectedSelection>,
    pub upkeep: Upkeep,
    /// Whether every declaration keeps the control's `SymbolId`. A second
    /// checkout keeps none (the ID spells the file's path) but shares every
    /// content-addressed analysis.
    pub ids_match_control: bool,
    pub shares_analyses_with_control: bool,
}

fn decl(
    path: &'static str,
    qualified_name: &'static str,
    kind: SymbolKindV2,
    line: usize,
    docblocked: bool,
    commented: bool,
) -> ExpectedDeclaration {
    ExpectedDeclaration {
        path,
        qualified_name,
        kind,
        authored_struct: false,
        line,
        docblocked: Some(docblocked),
        commented: Some(commented),
    }
}

fn structure(path: &'static str, qualified_name: &'static str, line: usize) -> ExpectedDeclaration {
    ExpectedDeclaration { authored_struct: true, ..decl(path, qualified_name, SymbolKindV2::Type, line, false, false) }
}

fn step(kind: RouteKind, path: &'static str, line: usize) -> ExpectedStep {
    ExpectedStep { kind, path, line }
}

#[allow(clippy::too_many_arguments)]
fn link(
    source: &'static str,
    owner: Option<&'static str>,
    line: usize,
    written: &'static str,
    target: (&'static str, &'static str, SymbolKindV2),
    kind: EvidenceKind,
    tier: Tier,
    route: Vec<ExpectedStep>,
) -> ExpectedLink {
    ExpectedLink {
        source,
        owner,
        target_path: target.0,
        target: target.1,
        target_kind: target.2,
        kind,
        tier,
        line,
        written,
        route,
    }
}

/// A same-file local use: `Usage`, `Established`, no route.
fn local(
    source: &'static str,
    owner: Option<&'static str>,
    line: usize,
    written: &'static str,
    target: &'static str,
    target_kind: SymbolKindV2,
) -> ExpectedLink {
    link(source, owner, line, written, (source, target, target_kind), EvidenceKind::Usage, Tier::Established, vec![])
}

fn lead(line: usize, written: &'static str, target_path: &'static str, target: &'static str) -> ExpectedLead {
    ExpectedLead { source: "src/generated.rs", line, written, target_path, target }
}

fn selection(name: &'static str, matches: Vec<(&'static str, &'static str)>) -> ExpectedSelection {
    ExpectedSelection {
        name,
        kinds: vec![],
        docblocked: None,
        commented: None,
        depends_on: vec![],
        dependants: vec![],
        matches,
    }
}

fn suggestion(spelling: &'static str, target_path: &'static str, target: &'static str) -> ExpectedSuggestion {
    ExpectedSuggestion { spelling, target_path, target }
}

const ALPHA: &str = "src/alpha.rs";
const BETA: &str = "src/beta.rs";
const CALLER: &str = "src/caller.rs";
const GENERATED: &str = "src/generated.rs";
const LIB: &str = "src/lib.rs";
const SHAPES: &str = "src/shapes.rs";

/// The expected outcome of `variant`.
pub fn rust(variant: RustVariant) -> ExpectedOutcome {
    use EvidenceKind::{Call, Implements};
    use SymbolKindV2::{Enum, EnumVariant, Field, Function, Macro, Method, Module, Parameter, Trait, Variable};
    use Tier::{Established, Resolved};

    let shift = usize::from(variant == RustVariant::SpanShift);
    let declarations = vec![
        decl(ALPHA, "parse", Function, 2 + shift, true, true),
        decl(ALPHA, "parse::input", Parameter, 2 + shift, false, false),
        decl(BETA, "parse", Function, 1, false, false),
        decl(BETA, "parse::input", Parameter, 1, false, false),
        decl(CALLER, "run", Function, 3, false, false),
        decl(CALLER, "run::input", Parameter, 3, false, false),
        decl(CALLER, "run::total", Variable, 4, false, false),
        decl(CALLER, "run_text", Function, 8, false, false),
        decl(CALLER, "run_text::input", Parameter, 8, false, false),
        decl(GENERATED, "make_parser", Macro, 1, false, false),
        decl(LIB, "alpha", Module, 1, false, false),
        decl(LIB, "beta", Module, 2, false, false),
        decl(LIB, "forward", Module, 3, false, false),
        decl(LIB, "caller", Module, 4, false, false),
        decl(LIB, "generated", Module, 5, false, false),
        decl(LIB, "shapes", Module, 6, false, false),
        decl(SHAPES, "Kind", Enum, 2, true, true),
        decl(SHAPES, "Kind::Round", EnumVariant, 3, false, false),
        decl(SHAPES, "Kind::Square", EnumVariant, 4, false, false),
        structure(SHAPES, "Plain", 7),
        decl(SHAPES, "Plain::size", Field, 8, false, false),
        decl(SHAPES, "Measure", Trait, 11, false, false),
        decl(SHAPES, "Measure::size", Method, 12, false, false),
        decl(SHAPES, "Measure::size::self", Parameter, 12, false, false),
        decl(SHAPES, "Weigh", Trait, 15, false, false),
        decl(SHAPES, "Weigh::size", Method, 16, false, false),
        decl(SHAPES, "Weigh::size::self", Parameter, 16, false, false),
        decl(SHAPES, "Plain::size", Method, 20, false, false),
        decl(SHAPES, "Plain::size::self", Parameter, 20, false, false),
    ];

    let retargeted = variant == RustVariant::AliasRetarget;
    let alias_target = if retargeted { BETA } else { ALPHA };
    let implemented = if variant == RustVariant::TraitChange { "Weigh" } else { "Measure" };
    let links = vec![
        local(ALPHA, Some("parse"), 3 + shift, "input", "parse::input", Parameter),
        local(BETA, Some("parse"), 2, "input", "parse::input", Parameter),
        local(CALLER, Some("run"), 4, "input", "run::input", Parameter),
        link(CALLER, Some("run"), 4, "parse", (ALPHA, "parse", Function), Call, Resolved, vec![step(RouteKind::Import, CALLER, 1)]),
        local(CALLER, Some("run"), 5, "total", "run::total", Variable),
        link(
            CALLER,
            Some("run_text"),
            9,
            "crate::parse_text",
            (alias_target, "parse", Function),
            Call,
            Resolved,
            vec![step(RouteKind::Reexport, LIB, 8)],
        ),
        local(CALLER, Some("run_text"), 9, "input", "run_text::input", Parameter),
        local(GENERATED, None, 9, "make_parser", "make_parser", Macro),
        link(SHAPES, Some("Plain"), 19, implemented, (SHAPES, implemented, Trait), Implements, Established, vec![]),
        local(SHAPES, None, 19, "Plain", "Plain", SymbolKindV2::Type),
        local(SHAPES, Some("Plain::size"), 21, "self.size", "Plain::size", Field),
    ];

    // The macro body is a token tree: every name in it is only a lead.
    let leads = vec![
        lead(3, "input", ALPHA, "parse::input"),
        lead(3, "input", BETA, "parse::input"),
        lead(3, "input", CALLER, "run::input"),
        lead(3, "input", CALLER, "run_text::input"),
        lead(4, "alpha", LIB, "alpha"),
        lead(4, "input", ALPHA, "parse::input"),
        lead(4, "input", BETA, "parse::input"),
        lead(4, "input", CALLER, "run::input"),
        lead(4, "input", CALLER, "run_text::input"),
        lead(4, "parse", ALPHA, "parse"),
        lead(4, "parse", BETA, "parse"),
    ];
    let limits = vec![
        ExpectedLimit {
            path: ALPHA,
            owner: Some("parse"),
            line: 2 + shift,
            reasons: vec![LimitReason::IndirectDispatch],
            affects: "dependants of `parse` (the receiver call `input.len()`)",
        },
        ExpectedLimit {
            path: BETA,
            owner: Some("parse"),
            line: 1,
            reasons: vec![LimitReason::IndirectDispatch],
            affects: "dependants of `parse` (the receiver call `input.len()`)",
        },
        ExpectedLimit {
            path: GENERATED,
            owner: None,
            line: 1,
            reasons: vec![LimitReason::UnexpandedMacro],
            affects: "links from the expansion and the public routes of `generated`",
        },
    ];

    let aliases = vec![
        ExpectedAlias {
            spelling: "parse_text",
            target_path: alias_target,
            target: "parse",
            route: vec![step(RouteKind::Reexport, LIB, 8)],
        },
        ExpectedAlias {
            spelling: "reparse",
            target_path: ALPHA,
            target: "parse",
            route: vec![step(RouteKind::Reexport, LIB, 9), step(RouteKind::Reexport, "src/forward.rs", 1)],
        },
    ];

    // Public functions, structs and enums first, then the rest, each by
    // spelling. `Plain::size` (a field and a trait-impl method) is omitted:
    // no spelling, path-qualified included, identifies only one of them.
    let suggestions = vec![
        suggestion("Kind", SHAPES, "Kind"),
        suggestion("Plain", SHAPES, "Plain"),
        suggestion("parse_text", alias_target, "parse"),
        suggestion("reparse", ALPHA, "parse"),
        suggestion("run", CALLER, "run"),
        suggestion("run_text", CALLER, "run_text"),
        suggestion("Measure", SHAPES, "Measure"),
        suggestion("Weigh", SHAPES, "Weigh"),
        suggestion("caller", LIB, "caller"),
        suggestion("generated", LIB, "generated"),
        suggestion("shapes", LIB, "shapes"),
        suggestion("shapes::Kind::Round", SHAPES, "Kind::Round"),
        suggestion("shapes::Kind::Square", SHAPES, "Kind::Square"),
        suggestion("shapes::Measure::size", SHAPES, "Measure::size"),
        suggestion("shapes::Weigh::size", SHAPES, "Weigh::size"),
    ];

    let alpha_users = if retargeted { vec![(CALLER, "run")] } else { vec![(CALLER, "run"), (CALLER, "run_text")] };
    let (measure_users, weigh_users) =
        if variant == RustVariant::TraitChange { (vec![], vec![(SHAPES, "Plain")]) } else { (vec![(SHAPES, "Plain")], vec![]) };
    let selections = vec![
        selection("parse", vec![(ALPHA, "parse"), (BETA, "parse")]),
        selection("parse_text", vec![(alias_target, "parse")]),
        selection("src/beta.rs#parse", vec![(BETA, "parse")]),
        // `*` crosses `::`, so the locals of both functions match too.
        selection(
            "src/*.rs#run*",
            vec![(CALLER, "run"), (CALLER, "run::input"), (CALLER, "run::total"), (CALLER, "run_text"), (CALLER, "run_text::input")],
        ),
        selection("missing", vec![]),
        ExpectedSelection { depends_on: vec!["src/alpha.rs#parse"], ..selection("*", alpha_users) },
        ExpectedSelection { depends_on: vec!["parse"], ..selection("*", vec![(CALLER, "run"), (CALLER, "run_text")]) },
        ExpectedSelection {
            dependants: vec!["run"],
            ..selection("*", vec![(ALPHA, "parse"), (CALLER, "run::input"), (CALLER, "run::total")])
        },
        ExpectedSelection { depends_on: vec!["Measure"], ..selection("*", measure_users) },
        ExpectedSelection { depends_on: vec!["Weigh"], ..selection("*", weigh_users) },
        ExpectedSelection {
            kinds: vec![KindFilter::Struct, KindFilter::Kind(Enum)],
            docblocked: Some(false),
            ..selection("*", vec![(SHAPES, "Plain")])
        },
        ExpectedSelection {
            kinds: vec![KindFilter::Kind(Function)],
            commented: Some(true),
            ..selection("*", vec![(ALPHA, "parse")])
        },
    ];

    let upkeep = match variant {
        RustVariant::Control | RustVariant::SecondWorktree => Upkeep::None,
        RustVariant::BodyEdit => Upkeep::FileOnly { file: CALLER },
        RustVariant::SpanShift => Upkeep::PackageRebuild {
            reason: "the edit is outside an ordinary callable body; the first fast path admits body edits only",
        },
        RustVariant::AliasRetarget => Upkeep::PackageRebuild {
            reason: "a re-export changed: a binding in another file (caller.rs) moves to another declaration",
        },
        RustVariant::TraitChange => Upkeep::PackageRebuild { reason: "an impl header changed" },
        RustVariant::MacroInput => Upkeep::PackageRebuild { reason: "an opaque item macro's input changed" },
        RustVariant::EditionChange => Upkeep::PackageRebuild {
            reason: "a captured manifest input changed with identical source bytes",
        },
    };

    ExpectedOutcome {
        fixture: variant.fixture().name,
        edit: variant.edit(),
        declarations,
        links,
        leads,
        limits,
        aliases,
        suggestions,
        suggestion_limits: vec![("generated", LimitReason::UnexpandedMacro)],
        selections,
        upkeep,
        ids_match_control: variant != RustVariant::SecondWorktree,
        shares_analyses_with_control: true,
    }
}

/// The expected outcome of [`rust_ownerless_control`](super::fixtures::rust_ownerless_control).
pub fn rust_ownerless() -> ExpectedOutcome {
    use SymbolKindV2::{Field, Function, Method, Module, Parameter, Trait};
    const INNER: &str = "src/inner.rs";
    const USER: &str = "src/user.rs";
    let glob = || vec![step(RouteKind::Glob, USER, 6)];
    ExpectedOutcome {
        fixture: "rust-ownerless",
        edit: "none",
        declarations: vec![
            structure(INNER, "Kid", 1),
            decl(INNER, "Kid::x", Field, 1, false, false),
            decl(INNER, "Kid::make", Method, 3, false, false),
            decl(INNER, "Kid::area", Method, 4, false, false),
            decl(INNER, "Kid::area::self", Parameter, 4, false, false),
            decl(INNER, "Shape", Trait, 7, true, true),
            structure(INNER, "Pick", 8),
            decl("src/lib.rs", "inner", Module, 1, false, false),
            decl("src/lib.rs", "user", Module, 1, false, false),
            structure(USER, "Local", 2),
            decl(USER, "run", Function, 3, false, false),
        ],
        links: vec![
            local(INNER, None, 2, "Kid", "Kid", SymbolKindV2::Type),
            local(INNER, Some("Kid::make"), 3, "Self { x", "Kid::x", Field),
            link(USER, Some("run"), 7, "Pick", (INNER, "Pick", SymbolKindV2::Type), EvidenceKind::Usage, Tier::Resolved, glob()),
            link(USER, None, 7, "Shape", (INNER, "Shape", Trait), EvidenceKind::Implements, Tier::Resolved, glob()),
        ],
        leads: vec![],
        limits: vec![],
        aliases: vec![],
        // Public structs and functions first, then the trait, the public
        // modules and the public members of `Kid`, each by spelling.
        suggestions: vec![
            suggestion("Kid", INNER, "Kid"),
            suggestion("Local", USER, "Local"),
            suggestion("Pick", INNER, "Pick"),
            suggestion("run", USER, "run"),
            suggestion("Shape", INNER, "Shape"),
            suggestion("inner", "src/lib.rs", "inner"),
            suggestion("inner::Kid::area", INNER, "Kid::area"),
            suggestion("inner::Kid::make", INNER, "Kid::make"),
            suggestion("inner::Kid::x", INNER, "Kid::x"),
            suggestion("user", "src/lib.rs", "user"),
        ],
        suggestion_limits: vec![],
        selections: vec![
            // The ownerless site is kept as evidence but matches no declaration.
            ExpectedSelection { depends_on: vec!["Shape"], ..selection("*", vec![]) },
            ExpectedSelection { depends_on: vec!["src/inner.rs#Pick"], ..selection("*", vec![(USER, "run")]) },
        ],
        upkeep: Upkeep::None,
        ids_match_control: true,
        shares_analyses_with_control: true,
    }
}

/// The expected outcome of [`python_control`](super::fixtures::python_control).
pub fn python() -> ExpectedOutcome {
    use SymbolKindV2::Function;
    const FILE: &str = "comments.py";
    let unsupported = |owner, line| ExpectedLimit {
        path: FILE,
        owner,
        line,
        reasons: vec![LimitReason::UnsupportedLanguage],
        affects: "links from the region",
    };
    ExpectedOutcome {
        fixture: "python-control",
        edit: "none",
        declarations: vec![
            decl(FILE, "documented", Function, 1, true, true),
            decl(FILE, "adjacent", Function, 7, false, true),
            decl(FILE, "detached", Function, 13, false, false),
            decl(FILE, "trailing", Function, 17, false, false),
            decl(FILE, "after_body", Function, 20, false, false),
        ],
        links: vec![],
        leads: vec![],
        limits: vec![
            unsupported(None, 1),
            unsupported(Some("documented"), 1),
            unsupported(Some("adjacent"), 7),
            unsupported(Some("detached"), 13),
            unsupported(Some("trailing"), 17),
            unsupported(Some("after_body"), 20),
        ],
        aliases: vec![],
        suggestions: vec![],
        suggestion_limits: vec![],
        selections: vec![
            ExpectedSelection { commented: Some(true), ..selection("*", vec![(FILE, "documented"), (FILE, "adjacent")]) },
            ExpectedSelection {
                commented: Some(false),
                ..selection("*", vec![(FILE, "detached"), (FILE, "trailing"), (FILE, "after_body")])
            },
            ExpectedSelection { docblocked: Some(true), ..selection("*", vec![(FILE, "documented")]) },
        ],
        upkeep: Upkeep::None,
        ids_match_control: true,
        shares_analyses_with_control: true,
    }
}
