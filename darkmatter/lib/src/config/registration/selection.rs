//! Host selection: which host, if any, a document belongs to.
//!
//! [`RegisteredHosts`] holds one request's loaded registrations, grouped by
//! [`agreement`] once. [`RegisteredHosts::identify`] matches every usable
//! host's identifying registered triggers against a document's authored
//! frontmatter and path, with ordinary trigger semantics; the same match
//! decides which triggers' payloads apply. A document no host's trigger
//! matches is an `md` document: nothing in a schema root ever names a host.
//! An additive trigger (`registration-mode: additive`) never takes part in
//! that choice: every usable host's matching additive triggers are collected
//! beside it ([`Selected::additive`]), whichever host is selected. Selection is
//! passive: it reads no file, writes nothing, fetches nothing, and prompts
//! for nothing.
//!
//! User-facing guide: `darkmatter/docs/topics/host-registration.md`
//! ("Selection").

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use biscuit_file::FileResolutionContext;
use serde_json::Value;
use simplified_schema::triggers::PathSubject;
use simplified_schema::yaml_documents::{RegisteredDefinition, RegisteredKinds, RegisteredSource};

use super::{
    HOST_AMBIGUOUS_CODE, HostClaim, LoadedRegistrations, RegisteredHostProfile, RegistrationDiagnostic, agreement,
    load_registrations, md_owned_names,
};
use crate::config::load::ConfigSnapshot;
use crate::markdown::compose::expression::Severity;

/// The host a document is analyzed as.
#[derive(Debug, Clone)]
pub enum HostSelection {
    /// No host: the document is an `md` document. Also the result when a
    /// caller supplied its own executable host options, which registration
    /// never replaces.
    Md,
    /// Exactly one registered host's triggers matched the document: its
    /// matched triggers, globals, functions, and lifecycle apply together.
    Registered(Arc<RegisteredHostProfile>),
    /// More than one host's triggers matched the document, or those of a host
    /// whose registrations conflict did. The document is analyzed as `md`.
    /// Holds the host identifiers, in registration order.
    Ambiguous(Vec<String>),
}

impl HostSelection {
    /// The selected registered profile, when one was selected.
    #[must_use]
    pub fn registered(&self) -> Option<&Arc<RegisteredHostProfile>> {
        match self {
            Self::Registered(profile) => Some(profile),
            _ => None,
        }
    }
}

/// A selection with the warnings it produced for this document.
#[derive(Debug, Clone)]
pub struct Selected {
    #[allow(missing_docs)]
    pub selection: HostSelection,
    /// For [`HostSelection::Registered`], the indices into the profile's
    /// [`triggers`](RegisteredHostProfile::triggers) that matched, ascending
    /// (bundle-path order); empty otherwise.
    pub matched: Vec<usize>,
    /// `dm.host.ambiguous` when two hosts identified the document; the
    /// conflicting claims' `dm.host.registration` warnings when a conflicted
    /// host did. The same conflict warnings are also part of
    /// [`RegisteredHosts::diagnostics`], so a caller reporting both should
    /// report each distinct record once.
    pub diagnostics: Vec<RegistrationDiagnostic>,
    /// Every usable host's additive triggers that match the document, in
    /// host (first-claim) then bundle-path order, whichever host was
    /// selected, `md` and an ambiguous selection included. A host whose
    /// registrations conflict contributes none.
    pub additive: Vec<AdditiveMember>,
}

/// A matching additive trigger ([`Selected::additive`]).
#[derive(Debug, Clone)]
pub struct AdditiveMember {
    /// The host that registers it.
    pub profile: Arc<RegisteredHostProfile>,
    /// Its index in the profile's
    /// [`triggers`](RegisteredHostProfile::triggers).
    pub index: usize,
}

impl AdditiveMember {
    /// The registered trigger.
    #[must_use]
    pub fn trigger(&self) -> &super::RegisteredTrigger {
        &self.profile.triggers()[self.index]
    }
}

impl Selected {
    /// No host: an `md` document.
    #[must_use]
    pub const fn md() -> Self {
        Self { selection: HostSelection::Md, matched: Vec::new(), diagnostics: Vec::new(), additive: Vec::new() }
    }

    /// The selected profile's matched triggers, in bundle-path order; empty
    /// unless one host was selected.
    pub fn matched_triggers(&self) -> impl Iterator<Item = &super::RegisteredTrigger> {
        let triggers = self.selection.registered().map_or(&[][..], |profile| profile.triggers());
        self.matched.iter().filter_map(move |index| triggers.get(*index))
    }
}

/// One request's registrations, ready for selection: loaded once
/// ([`load_registrations`]), grouped by host once ([`agreement`]).
#[derive(Debug)]
pub struct RegisteredHosts {
    loaded: Arc<LoadedRegistrations>,
    claims: Vec<HostClaim>,
    /// Built at the first YAML kind lookup, so a request that selects only
    /// by trigger never prepares a profile's deferred YAML kinds
    /// ([`load_embedded_deferred`](super::load_embedded_deferred)).
    kinds: OnceLock<KindIndex>,
}

/// The claims' YAML kind definitions, indexed.
#[derive(Debug)]
struct KindIndex {
    kinds: RegisteredKinds,
    /// Each indexed definition's verified list metadata, by its source.
    lists: BTreeMap<RegisteredSource, super::RegisteredList>,
    /// The kinds some indexed definition declares list metadata for: the
    /// only kinds whose documents need kind selection to learn whether they
    /// are a registered list.
    list_kind_names: BTreeSet<String>,
}

impl RegisteredHosts {
    /// Groups `loaded` for selection.
    #[must_use]
    pub fn new(loaded: Arc<LoadedRegistrations>) -> Self {
        Self { claims: agreement(&loaded.profiles), loaded, kinds: OnceLock::new() }
    }

    fn kind_index(&self) -> &KindIndex {
        self.kinds.get_or_init(|| self.index_kinds())
    }

    fn index_kinds(&self) -> KindIndex {
        let claims = &self.claims;
        // A conflicting host's definitions stay indexed: its claims compete,
        // so a kind only it defines is a selection failure, never silently
        // one release's definition.
        let definitions: Vec<RegisteredDefinition> = claims
            .iter()
            .flat_map(|claim| match claim {
                HostClaim::Agreed { profile, .. } => std::slice::from_ref(profile),
                HostClaim::Conflict { claims, .. } => claims.as_slice(),
            })
            .flat_map(|profile| profile.yaml_kinds().iter().cloned())
            .collect();
        let lists: BTreeMap<RegisteredSource, super::RegisteredList> = claims
            .iter()
            .flat_map(|claim| match claim {
                HostClaim::Agreed { profile, .. } => std::slice::from_ref(profile),
                HostClaim::Conflict { claims, .. } => claims.as_slice(),
            })
            .flat_map(|profile| profile.list_kinds().iter().cloned())
            .map(|list| (list.source.clone(), list))
            .collect();
        let list_kind_names = lists.values().map(|list| list.kind.clone()).collect();
        KindIndex { kinds: RegisteredKinds::new(definitions), lists, list_kind_names }
    }

    /// Loads `snapshot`'s registrations in `context` ([`load_registrations`]
    /// with [`md_owned_names`]) and groups them.
    #[must_use]
    pub fn load(snapshot: &ConfigSnapshot, context: &FileResolutionContext) -> Self {
        Self::new(Arc::new(load_registrations(snapshot, context, md_owned_names())))
    }

    /// The loaded registrations.
    #[must_use]
    pub fn loaded(&self) -> &Arc<LoadedRegistrations> {
        &self.loaded
    }

    /// Every usable registered host's `kind: yaml-schema` definitions,
    /// indexed by the kinds they claim: the registered tier of YAML kind
    /// selection
    /// ([`select_with_registered`](simplified_schema::yaml_documents::select_with_registered)).
    #[must_use]
    pub fn yaml_kinds(&self) -> &RegisteredKinds {
        &self.kind_index().kinds
    }

    /// The kinds a registered definition declares list metadata for. A
    /// document whose `kind` is not one of them (nor the built-in `list`)
    /// is never a registered list, so it needs no kind selection.
    #[must_use]
    pub fn list_kind_names(&self) -> &BTreeSet<String> {
        &self.kind_index().list_kind_names
    }

    /// The verified list metadata of the registered definition `source`:
    /// the definition kind selection chose for a document, when it chose a
    /// registered one. A built-in or schema-root definition has none, so a
    /// higher tier that shadows a registered list kind leaves its documents
    /// ordinary data.
    #[must_use]
    pub fn list_kind(&self, source: &RegisteredSource) -> Option<&super::RegisteredList> {
        self.kind_index().lists.get(source)
    }

    /// The per-host claims, in first-claim order.
    #[must_use]
    pub fn claims(&self) -> &[HostClaim] {
        &self.claims
    }

    /// Whether nothing is registered (or nothing loaded).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.loaded.profiles.is_empty()
    }

    /// The request-level warnings: every refused entry's, then one per claim
    /// of each conflicting host. Independent of any document.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<RegistrationDiagnostic> {
        let mut diagnostics = self.loaded.diagnostics.clone();
        diagnostics.extend(self.claims.iter().flat_map(HostClaim::diagnostics));
        diagnostics
    }

    /// Whether `host` is a registered (installed) host, usable or not.
    #[must_use]
    pub fn is_installed(&self, host: &str) -> bool {
        self.claims.iter().any(|claim| claim.host() == host)
    }

    /// Which registered host a document with `frontmatter` (authored, before
    /// defaults or coercion; a `$schema` control key is ignored), the file
    /// `document` (when it has one) judged in its own `context`, belongs to:
    /// the host one of whose triggers matches it, with ordinary trigger
    /// semantics (a `literal` value must be equal; a `$path` test reads bare
    /// and `./` patterns from `context`'s tree root,
    /// [`FileResolutionContext::base_dir`], as for a user-level schema root).
    /// [`Selected::matched`] lists the selected host's matched triggers.
    /// Only identifying triggers select a host; [`Selected::additive`]
    /// lists the matching additive ones of every usable host.
    #[must_use]
    pub fn identify(&self, frontmatter: &Value, document: Option<&Path>, context: &FileResolutionContext) -> Selected {
        let frontmatter: Cow<'_, Value> = match frontmatter.as_object() {
            Some(map) if map.contains_key("$schema") => {
                let mut map = map.clone();
                map.remove("$schema");
                Cow::Owned(Value::Object(map))
            }
            _ => Cow::Borrowed(frontmatter),
        };
        let subject = match document {
            Some(document) => PathSubject::new(document, context).with_pattern_cwd(context.base_dir()),
            None => PathSubject::detached(),
        };
        let matched_by = |profile: &RegisteredHostProfile, additive: bool| -> Vec<usize> {
            profile
                .triggers()
                .iter()
                .enumerate()
                .filter(|(_, trigger)| trigger.is_additive() == additive)
                .filter(|(_, trigger)| trigger.trigger.envelope.conditions.matches(&frontmatter, &subject))
                .map(|(index, _)| index)
                .collect()
        };
        let additive: Vec<AdditiveMember> = self
            .claims
            .iter()
            .filter_map(|claim| match claim {
                HostClaim::Agreed { profile, .. } => Some(profile),
                HostClaim::Conflict { .. } => None,
            })
            .flat_map(|profile| {
                matched_by(profile, true).into_iter().map(|index| AdditiveMember { profile: Arc::clone(profile), index })
            })
            .collect();
        let mut hosts: Vec<String> = Vec::new();
        let mut agreed: Vec<(&Arc<RegisteredHostProfile>, Vec<usize>)> = Vec::new();
        let mut diagnostics = Vec::new();
        for claim in &self.claims {
            match claim {
                HostClaim::Agreed { profile, .. } => {
                    let matched = matched_by(profile, false);
                    if !matched.is_empty() {
                        hosts.push(profile.host().to_string());
                        agreed.push((profile, matched));
                    }
                }
                HostClaim::Conflict { host, claims } => {
                    if claims.iter().any(|claim| !matched_by(claim, false).is_empty()) {
                        hosts.push(host.clone());
                        diagnostics.extend(claim.diagnostics());
                    }
                }
            }
        }
        if hosts.is_empty() {
            return Selected { additive, ..Selected::md() };
        }
        if diagnostics.is_empty()
            && let [(profile, matched)] = agreed.as_mut_slice()
        {
            return Selected {
                selection: HostSelection::Registered(Arc::clone(profile)),
                matched: std::mem::take(matched),
                diagnostics: Vec::new(),
                additive,
            };
        }
        if hosts.len() > 1
            && let Some(entry) = self.first_entry_of(&hosts)
        {
            let named: Vec<String> = hosts.iter().map(|host| format!("`{host}`")).collect();
            let file = document.map_or_else(|| entry.declared_in.clone(), Path::to_path_buf);
            let message = format!(
                "hosts {} all identify this document; it is analyzed as an `md` document and no host's schemas apply",
                named.join(", ")
            );
            let refusal = super::Refusal {
                event: Default::default(),
                code: HOST_AMBIGUOUS_CODE,
                file: file.clone(),
                at: None,
                member: None,
                message: message.clone(),
                reason: super::RegistrationReason::AmbiguousHosts { hosts: hosts.clone() },
                related: Vec::new(),
            }
            .classified("integration/ambiguous");
            diagnostics.push(RegistrationDiagnostic {
                event: refusal.event,
                code: HOST_AMBIGUOUS_CODE,
                severity: Severity::Warning,
                message,
                file,
                line: None,
                column: None,
                line_prefix: None,
                entry,
                member: None,
                related: Vec::new(),
            });
        }
        Selected { selection: HostSelection::Ambiguous(hosts), matched: Vec::new(), diagnostics, additive }
    }

    fn first_entry_of(&self, hosts: &[String]) -> Option<super::Registration> {
        self.loaded
            .profiles
            .iter()
            .find(|profile| hosts.iter().any(|host| host == profile.host()))
            .and_then(|profile| profile.entries().first().cloned())
    }
}

/// Selects the host of a document: [`RegisteredHosts::identify`] when
/// `registered` is given, else [`HostSelection::Md`].
#[must_use]
pub fn select(
    registered: Option<&RegisteredHosts>,
    frontmatter: &Value,
    document: Option<&Path>,
    context: &FileResolutionContext,
) -> Selected {
    registered.map_or_else(Selected::md, |registered| registered.identify(frontmatter, document, context))
}

/// The host that runs agent prompts.
const PROMPT_HOST: &str = "claudine";
/// Its trigger identifying an inline prompt.
const INLINE_PROMPT_TRIGGER: &str = "schemas/inline-composition.yaml";
/// Its trigger identifying a prompt the provider composes from the body.
const COMPOSE_PROMPT_TRIGGER: &str = "schemas/composition.yaml";
/// Its triggers identifying a document that owns other work (a sequence,
/// task, group, or group catalog) rather than one provider run, even where
/// its composition trigger matches it too. Both prompt triggers already
/// refuse a `kind: list` document.
const CONTAINER_TRIGGERS: [&str; 4] = [
    "schemas/sequence-document.yaml",
    "schemas/task-document.yaml",
    "schemas/group-document.yaml",
    "schemas/group-catalog-document.yaml",
];

/// How the selected host runs the document as an agent prompt, judged by
/// which of its registered triggers matched: the `claudine` host's inline
/// trigger gives [`PromptMode::Inline`](crate::lifecycle::prompt_completion::PromptMode::Inline),
/// its composition trigger
/// [`PromptMode::Compose`](crate::lifecycle::prompt_completion::PromptMode::Compose).
/// `None` for an `md` document, another host, an ambiguous selection, and a
/// document a container trigger (sequence, task, group, or group catalog)
/// also identifies.
#[must_use]
pub fn registered_prompt_mode(selected: &Selected) -> Option<crate::lifecycle::prompt_completion::PromptMode> {
    use crate::lifecycle::prompt_completion::PromptMode;
    let profile = selected.selection.registered()?;
    if profile.host() != PROMPT_HOST {
        return None;
    }
    let matched: Vec<&str> = selected.matched_triggers().map(|trigger| trigger.bundle_path.as_str()).collect();
    if matched.iter().any(|path| CONTAINER_TRIGGERS.contains(path)) {
        return None;
    }
    if matched.contains(&INLINE_PROMPT_TRIGGER) {
        Some(PromptMode::Inline)
    } else if matched.contains(&COMPOSE_PROMPT_TRIGGER) {
        Some(PromptMode::Compose)
    } else {
        None
    }
}
