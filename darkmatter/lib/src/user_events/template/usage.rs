//! Declaration accounting: every declared detail leaf is read by the title or
//! body, or justified by a `detail-usage` entry that a real producer of the
//! selected codes supplies.
//!
//! Paths are relative to `detail`, members dotted and collection elements
//! written `[]` (`changed[].property`). A nested inline object is not a leaf:
//! its members are. A list of inline objects descends as `name[]`; a list of
//! scalars is one leaf. Reading a container establishes only the container.

use std::collections::BTreeMap;

use serde_json::Value;
use simplified_schema::{PropertyDef, SchemaRoot, SchemaShape, TypeExpr};

use super::{TemplateError, TemplateReason, UsageConsumer};
use crate::user_events::ClassificationPrefix;

/// The declared leaf paths of a closed detail declaration, in declaration order.
pub(super) fn declared_leaves(detail: &Value) -> Result<Vec<String>, TemplateError> {
    let yaml = serde_yaml_ng::to_value(detail).map_err(|error| TemplateError::schema("$schema.detail", error))?;
    let SchemaRoot::Single(shape) = simplified_schema::parse_yaml_schema(&yaml)
        .map_err(|error| TemplateError::schema("$schema.detail", error))? else {
        return Err(TemplateError::schema("$schema.detail", "detail must be a single object"));
    };
    fn walk(shape: &SchemaShape, prefix: &str, out: &mut Vec<String>) {
        for (key, definition) in &shape.properties {
            let path = if prefix.is_empty() { key.clone() } else { format!("{prefix}.{key}") };
            match definition {
                PropertyDef::Single(atom) => match &atom.ty {
                    TypeExpr::InlineObject(child) if !child.properties.is_empty() => {
                        walk(child, &if atom.is_array { format!("{path}[]") } else { path }, out);
                    }
                    _ => out.push(path),
                },
                PropertyDef::Union(_) => out.push(path),
            }
        }
    }
    let mut leaves = Vec::new();
    walk(&shape, "", &mut leaves);
    Ok(leaves)
}

/// `read` reads leaf `leaf` itself or something below it.
fn covers(leaf: &str, read: &str) -> bool {
    read == leaf || read.strip_prefix(leaf).is_some_and(|rest| rest.starts_with(['.', '[']))
}

/// A usage key with every `[N]` written as `[]`.
fn normalize(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        match rest[open..].find(']') {
            Some(close) if rest[open + 1..open + close].bytes().all(|byte| byte.is_ascii_digit()) => {
                out.push_str("[]");
                rest = &rest[open + close + 1..];
            }
            _ => { out.push_str(&rest[open..]); rest = ""; }
        }
    }
    out.push_str(rest);
    out
}

/// The active codes whose longest embedded template prefix is `prefix`
/// (a code with a deeper shipped template does not select this one).
pub(super) fn selected_codes(prefix: &str) -> Vec<&'static str> {
    let Ok(own) = prefix.parse::<ClassificationPrefix>() else { return Vec::new() };
    crate::user_events::catalog::ACTIVE_CLASSIFICATIONS.iter().copied().filter(|code| {
        let Ok(code) = code.parse() else { return false };
        own.matches(code) && !crate::user_events::embedded_templates::EMBEDDED_TEMPLATES.iter().any(|(other, _)| {
            other.len() > prefix.len() && other.parse::<ClassificationPrefix>().is_ok_and(|other| other.matches(code))
        })
    }).collect()
}

/// Account for every declared leaf. Returns the unread-declaration findings a
/// legacy template reports instead of failing on; every other finding, and
/// any unread declaration of a template outside the migration set, fails.
pub(super) fn account(
    prefix: &str,
    leaves: &[String],
    reads: &[String],
    usage: Option<&BTreeMap<String, UsageConsumer>>,
) -> Result<Vec<TemplateError>, TemplateError> {
    let read = |leaf: &str| reads.iter().any(|path| covers(leaf, path));
    let mut justified = Vec::new();
    if let Some(usage) = usage {
        let supplied = selected_codes(prefix).into_iter()
            .flat_map(crate::user_events::producer_contracts::supported_paths).collect::<Vec<_>>();
        for key in usage.keys() {
            let path = normalize(key);
            let at = format!("detail-usage.{key}");
            if !leaves.contains(&path) {
                return Err(TemplateError::typed("schema/unknown", &at, TemplateReason::UnknownUsagePath, Some(path),
                    "detail-usage names a path that is not a declared detail leaf"));
            }
            if read(&path) {
                return Err(TemplateError::typed("schema/not-allowed", &at, TemplateReason::ReadUsageEntry, Some(path),
                    "the title or body reads this fact, so it needs no detail-usage entry"));
            }
            if !supplied.iter().any(|supply| covers(&path, supply)) {
                return Err(TemplateError::typed("schema/not-allowed", &at, TemplateReason::UnprovenUsageEntry, Some(path),
                    "no active producer of the codes this template selects supplies this fact"));
            }
            justified.push(path);
        }
    }
    let unread = leaves.iter().filter(|leaf| !read(leaf) && !justified.contains(leaf)).map(|leaf| {
        TemplateError::typed("schema/not-allowed", &format!("$schema.detail.{}", leaf.replace("[]", "")), TemplateReason::UnreadDetail,
            Some(leaf.clone()), "the title and body never read this declared fact; read it, or name its consumer in detail-usage")
    }).collect::<Vec<_>>();
    if unread.is_empty() || crate::user_events::catalog::LEGACY_DETAIL_USAGE.contains(&prefix) {
        return Ok(unread);
    }
    Err(unread.into_iter().next().expect("nonempty unread findings"))
}
