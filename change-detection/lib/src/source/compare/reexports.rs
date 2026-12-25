//! Side-local effects of Rust forwarding syntax and same-file targets.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};

use tree_hugger::{ReexportForm, rust_identifier_key};

use crate::report::{Confidence, Endpoint, EndpointType, Evidence, Limit, LimitCode, Origin, Relationship};

use super::{ChangedText, SideView, normalize, qualified_name_key};
use super::super::facts::{Decl, Reexport};

type Key<'a> = (&'a str, &'a str, Option<Cow<'a, str>>, &'a str, bool, Vec<String>);

pub(super) fn compare(
    views: &[Option<&SideView<'_>>; 2],
    changed: &[Vec<usize>; 2],
    changed_text: &[Vec<ChangedText>; 2],
    relationships: &mut Vec<Relationship>,
    limits: &mut Vec<Limit>,
) {
    let mut groups: BTreeMap<Key<'_>, [Vec<usize>; 2]> = BTreeMap::new();
    for (slot, view) in views.iter().enumerate() {
        let Some(view) = view else { continue };
        for (index, reexport) in view.facts.reexports.iter().enumerate() {
            let key = (
                reexport.source.as_str(),
                reexport.exported.as_str(),
                reexport.scope.as_deref().map(qualified_name_key),
                reexport.visibility.as_str(),
                reexport.conditional,
                reexport.attributes.iter().map(|span| normalize(view.slice(span))).collect(),
            );
            groups.entry(key).or_default()[slot].push(index);
        }
    }
    let mut edited = [HashSet::new(), HashSet::new()];
    for [old, new] in groups.into_values() {
        // Location shifts and unchanged grouped leaves have the same key.
        // Distinct copies still count as separate sites.
        let paired = old.len().min(new.len());
        for (slot, mut indices) in [old, new].into_iter().enumerate() {
            if indices.len() == paired {
                continue;
            }
            let view = views[slot].expect("forwarded leaves came from this side");
            if paired > 0 {
                // Prefer the occurrence that intersects the edit when two
                // indistinguishable forwards coexist (for example, as `_`).
                indices.sort_by_key(|&index| intersects(&changed_text[slot], &view.facts.reexports[index].leaf));
            }
            edited[slot].extend(indices.into_iter().skip(paired));
        }
    }

    for (slot, view) in views.iter().enumerate() {
        let Some(view) = view else { continue };
        for span in &view.facts.reexport_macro_limits {
            if intersects(&changed_text[slot], span) {
                limits.push(view.limit(LimitCode::MacroExpansion).location(view.span(span)));
            }
        }
        if view.facts.reexports.is_empty() {
            continue;
        }
        let declarations = module_items(&view.facts.decls);
        let conditional_declarations: HashSet<_> = view.facts.decls.iter()
            .filter(|decl| decl.cfg)
            .map(|decl| decl.id.as_str()).collect();
        let changed: HashSet<_> = changed[slot].iter().map(|&index| view.facts.decls[index].id.as_str()).collect();
        let crate_root = view.context.is_crate_root();
        let conditional_route = view.context.conditional_route();
        for (index, reexport) in view.facts.reexports.iter().enumerate() {
            let target = (reexport.form == ReexportForm::Named)
                .then(|| target(reexport, &declarations, crate_root)).flatten();
            let changed_target = target.filter(|decl| changed.contains(decl.id.as_str()));
            if !edited[slot].contains(&index) && changed_target.is_none() {
                continue;
            }
            let leaf = view.span(&reexport.leaf);
            let alias = reexport.scope.as_ref().map_or_else(
                || reexport.exported.clone(),
                |scope| format!("{scope}::{}", reexport.exported),
            );
            let to = Endpoint {
                path: Some(view.path.clone()),
                name: Some(alias),
                kind: Some(reexport.visibility.clone()),
                location: Some(leaf),
                ..Endpoint::new(EndpointType::Declaration)
            };
            let from = changed_target.map_or_else(
                || Endpoint {
                    name: Some(reexport.source.clone()),
                    location: Some(view.span(&reexport.statement)),
                    ..Endpoint::path(view.path.clone())
                },
                |decl| view.endpoint(decl, true),
            );
            let conditional = reexport.conditional
                || conditional_route
                || target.is_some_and(|decl| {
                    decl.cfg
                        || decl.container_ids.iter().any(|id| conditional_declarations.contains(id.as_str()))
                        || view.facts.conditional_inner_attributes.iter()
                            .any(|gate| gate.scope.start <= decl.span.start && decl.span.end <= gate.scope.end)
                });
            if conditional {
                limits.push(view.limit(LimitCode::ConditionalCompilation).location(leaf).origin(to.clone()));
            }
            if target.is_none() {
                limits.push(view.limit(LimitCode::UnresolvedReference).location(leaf).origin(to.clone()));
            }
            relationships.push(Relationship {
                origin: if changed_target.is_some() { Origin::FileLocal } else { Origin::Candidate },
                side: view.side,
                from,
                to,
                via: Vec::new(),
                conditional: None,
                evidence: Some(Evidence {
                    confidence: Some(if target.is_some() { Confidence::Scoped } else { Confidence::Unresolved }),
                    occurrence: Some(leaf),
                    reexport: Some(true),
                    ..Evidence::default()
                }),
            });
        }
    }
}

fn intersects(changes: &[ChangedText], span: &std::ops::Range<usize>) -> bool {
    let first = changes.partition_point(|change| change.range.end <= span.start);
    changes.get(first).is_some_and(|change| change.range.start < span.end)
}

/// Importable declarations have module scope, except enum variants, which
/// Rust may import from their enum. Equal names cannot establish a binding.
fn module_items(decls: &[Decl]) -> HashMap<Vec<Cow<'_, str>>, Option<&Decl>> {
    let mut items = HashMap::new();
    for decl in decls {
        let containers = if decl.kind == "enum_variant" {
            let Some((container, modules)) = decl.containment.split_last() else { continue };
            if container.kind != "enum" {
                continue;
            }
            modules
        } else {
            &decl.containment
        };
        if containers.iter().any(|container| container.kind != "module") {
            continue;
        }
        let path: Vec<_> = decl.containment.iter().map(|container| rust_identifier_key(&container.name))
            .chain(std::iter::once(rust_identifier_key(&decl.simple_name))).collect();
        items.entry(path).and_modify(|item| *item = None).or_insert(Some(decl));
    }
    items
}

/// A named forward can bind through a same-file module chain, optionally
/// ending with an enum variant. Root-relative paths need captured placement
/// and a leading `::` never establishes a file-local target by itself.
fn target<'a>(
    reexport: &'a Reexport,
    declarations: &HashMap<Vec<Cow<'a, str>>, Option<&'a Decl>>,
    crate_root: bool,
) -> Option<&'a Decl> {
    let mut scope: Vec<_> = reexport.scope.as_deref().into_iter().flat_map(|scope| scope.split("::"))
        .map(rust_identifier_key).collect();
    let mut path = reexport.source.split("::").peekable();
    match path.peek().copied()? {
        "crate" if crate_root => {
            path.next();
            scope.clear();
        }
        "self" => {
            path.next();
        }
        "super" => {
            while path.peek() == Some(&"super") {
                scope.pop()?;
                path.next();
            }
        }
        // An implicit path in a non-root scope can start at the crate root
        // (2015) or the containing module (2018+).
        "crate" | "" => return None,
        _ if !crate_root || !scope.is_empty() => return None,
        _ => {}
    }
    scope.extend(path.map(rust_identifier_key));
    let target = declarations.get(&scope)?.as_ref()?;
    let variant = target.kind == "enum_variant";
    for length in 1..scope.len() {
        let container = declarations.get(&scope[..length])?.as_ref()?;
        if variant && length + 1 == scope.len() {
            if container.kind != "enum" || !container.visible {
                return None;
            }
        } else if container.kind != "module" || container.body.is_none() {
            return None;
        }
    }
    (variant || target.visible).then_some(*target)
}
