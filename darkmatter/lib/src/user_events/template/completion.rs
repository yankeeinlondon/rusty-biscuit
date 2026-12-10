//! Passive completion queries over a prepared declaration: what an
//! expression may read where it is written, and the names, directives, and
//! usage entries the restricted template grammar admits. Nothing here
//! evaluates an expression or reads a file.

use simplified_schema::TypeExpr;

use super::PreparedTemplate;
use super::expressions::TEMPLATE_VALUE;
use crate::markdown::compose::directives_api::{DirectiveKind, scan_darkmatter_directives};
use crate::markdown::compose::expression::functions::{self, SlotClass};

/// The directives a template body admits.
pub const DIRECTIVES: &[&str] = &["::block", "::end-block", "::map", "::end-map", "::code"];

/// The options `::code` admits.
pub const CODE_OPTIONS: &[&str] = &["context"];

/// The consumers a `detail-usage` entry may name.
pub const USAGE_CONSUMERS: &[&str] = &["lifecycle", "report"];

/// Every function a template expression may call, sorted: the pure
/// built-ins by canonical name, and the `template_value` intrinsic. Host and
/// test functions are never offered, whatever a thread has installed.
pub fn admitted_functions() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = functions::dispatchable_canonical_names().into_iter()
        .filter(|name| functions::builtin_slot_class(name) == Some(SlotClass::Pure))
        .collect();
    names.push(TEMPLATE_VALUE);
    names.sort_unstable();
    names.dedup();
    names
}

impl PreparedTemplate {
    /// The roots an expression at `offset` (a byte offset into the `source`
    /// this template was prepared from) may read: `err`, and `i` inside a
    /// `::map` opened before that line.
    pub fn completion_roots(&self, source: &str, offset: usize) -> Vec<&'static str> {
        match self.map_item(source, offset) {
            Some(_) => vec!["err", "i"],
            None => vec!["err"],
        }
    }

    /// The members of the value `parent` reads (such as `err`, `err.detail`,
    /// `err.related[0]`, or `i`) at `offset`. A location's `line` and
    /// `column`, and a detail member declared as a source coordinate, are
    /// never offered, since a template may not read them; a detail `column`
    /// declared beside no line is.
    pub fn completion_members(&self, source: &str, offset: usize, parent: &str) -> Vec<String> {
        let split = parent.find(['.', '[']).unwrap_or(parent.len());
        let (root, rest) = parent.split_at(split);
        let path = match root {
            "err" => rest.strip_prefix('.').unwrap_or(rest).to_string(),
            "i" => match self.map_item(source, offset).flatten() {
                Some(item) => format!("{item}[0]{rest}"),
                None => return Vec::new(),
            },
            _ => return Vec::new(),
        };
        let names: Vec<String> = if path.is_empty() {
            self.facts_shape.properties.keys().cloned().collect()
        } else {
            match self.facts_schema.query(&path) {
                // `alternatives` keeps only the arms at the queried site: a
                // list's members appear after an index, never on the list.
                Ok(Some(definition)) => definition.alternatives().into_iter().flat_map(|alternative| match &alternative.atom.ty {
                    TypeExpr::InlineObject(shape) => shape.properties.keys().cloned().collect(),
                    _ => Vec::new(),
                }).collect(),
                _ => Vec::new(),
            }
        };
        let in_detail = |prefix: &str| path == prefix || path.starts_with(&format!("{prefix}.")) || path.starts_with(&format!("{prefix}["));
        let mut names: Vec<String> = names.into_iter()
            .filter(|name| if in_detail("detail") {
                !super::expressions::is_coordinate(&self.facts_schema, &path, name)
            } else {
                in_detail("cause.detail") || !matches!(name.as_str(), "line" | "column")
            })
            .collect();
        names.dedup();
        names
    }

    /// The declared detail leaf paths, the keys a `detail-usage` entry names
    /// (`changed[].property`).
    pub fn detail_leaves(&self) -> Vec<String> {
        super::usage::declared_leaves(self.detail_declaration()).unwrap_or_default()
    }

    /// Inside a `::map` opened on an earlier line: `Some` of the mapped
    /// source below `err` (`detail.changed`), or `Some(None)` when that
    /// source is not an `err` read. `None` outside every map.
    fn map_item(&self, source: &str, offset: usize) -> Option<Option<String>> {
        let body_start = source.len().checked_sub(self.body.len())?;
        let offset = offset.checked_sub(body_start)?;
        let body = source.get(body_start..)?;
        let mut open: Vec<Option<Option<String>>> = Vec::new();
        for directive in scan_darkmatter_directives(body) {
            if directive.span.end >= offset { break; }
            match directive.kind {
                DirectiveKind::Block => open.push(None),
                DirectiveKind::Map => open.push(Some(directive.target.as_ref()
                    .and_then(|target| target.value.trim().strip_prefix("err.").map(str::to_string)))),
                DirectiveKind::EndBlock | DirectiveKind::EndMap => { open.pop(); }
                _ => {}
            }
        }
        open.into_iter().rev().flatten().next()
    }
}
