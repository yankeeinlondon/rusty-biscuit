use std::collections::HashSet;

use renderable::tree::{NodeKind, RenderNode};
use simplified_schema::SimplifiedSchema;

use super::{Slot, TemplateError};
use crate::markdown::compose::expression::{Expr, ExpressionFinder};
use crate::markdown::compose::directives_api::scan_darkmatter_directives;

pub(super) fn prepare(text: &str, shape: &SimplifiedSchema, title: bool) -> Result<(String, Vec<Slot>), TemplateError> {
    if !title && let Some(directive) = scan_darkmatter_directives(text).first() {
        return Err(located("expression/not-allowed", false, directive.keyword_span.start, "directives are forbidden in event templates"));
    }
    if !title {
        for (event, span) in pulldown_cmark::Parser::new(text).into_offset_iter() {
            if matches!(event, pulldown_cmark::Event::Html(_) | pulldown_cmark::Event::InlineHtml(_)) {
                return Err(located("expression/not-allowed", false, span.start, "HTML and embedded tree markers are forbidden"));
            }
        }
    }
    let finder = ExpressionFinder::new(text);
    let excluded = if title { &[][..] } else { finder.code_regions() };
    let scan = if title { ExpressionFinder::scan_plain(text) } else { finder.scan() };
    for (start, _) in text.match_indices("{{") {
        if let Some(region) = simplified_schema::expression::scan::expression_region_at(text, start + 2, excluded)
            && region.start == start && (region.end.is_none() || !scan.expressions.iter().any(|span| span.start == start)) {
            return Err(located("expression/malformed", title, start, "unclosed or empty template expression"));
        }
    }
    if !scan.tokens.is_empty() {
        return Err(TemplateError::new("expression/not-allowed", "body", "active literal tokens are forbidden in event templates"));
    }
    let mut spans = Vec::new();
    for location in scan.expressions {
        let expr = simplified_schema::expression::parse(&location.expression)
            .map_err(|e| located("expression/malformed", title, location.start, e))?;
        admit(&expr, shape).map_err(|mut error| { error.offset = location.start; error.path = if title { "title" } else { "body" }.into(); error })?;
        spans.push((location.start, location.end, Some(expr), String::new()));
    }
    for literal in scan.literals { spans.push((literal.start, literal.end, None, format!("{{{{{}}}}}", literal.content))); }
    spans.sort_by_key(|row| row.0);
    let mut output = text.to_string();
    let mut slots = Vec::new();
    let mut salt = 0;
    while text.contains(&format!("DMEVENTSLOT{salt}X")) { salt += 1; }
    for (index, (start, end, expression, literal)) in spans.into_iter().enumerate().rev() {
        let marker = format!("DMEVENTSLOT{salt}X{index}END");
        output.replace_range(start..end, &marker);
        slots.push(Slot { marker, expression, literal });
    }
    Ok((output, slots))
}

fn located(code: &str, title: bool, offset: usize, message: impl ToString) -> TemplateError {
    let mut error = TemplateError::new(code, if title { "title" } else { "body" }, message);
    error.offset = offset; error
}

fn admit(expr: &Expr, shape: &SimplifiedSchema) -> Result<(), TemplateError> {
    match expr {
        Expr::FunctionCall { .. } | Expr::CallbackCall { .. } => return Err(TemplateError::new("expression/not-allowed", "body", "function calls are forbidden in event templates")),
        Expr::Variable(name) => {
            if name == "null" { return Ok(()); }
            let root = name.split('.').next().expect("variable root");
            if matches!(root, "ctx" | "current" | "env" | "fm" | "err" | "local") {
                return Err(TemplateError::new("expression/not-allowed", "body", format!("root '{root}' is unavailable to event templates")));
            }
            if shape.query(name).ok().flatten().is_none() {
                return Err(TemplateError::new("expression/unknown", "body", format!("unknown event field '{name}'")));
            }
        }
        Expr::Index { base, index } => {
            if !matches!(index.as_ref(), Expr::StringLiteral(_) | Expr::NumberLiteral(_)) {
                return Err(TemplateError::new("expression/not-allowed", "body", "lookup indexes must be constant strings or numbers"));
            }
            admit(base, shape)?;
            if dotted_path(base).is_none() { return Err(TemplateError::new("expression/not-allowed", "body", "member reads require a declared event field")); }
            let base_path = dotted_path(base).expect("checked static field");
            let base_type = shape.query(&base_path).ok().flatten().ok_or_else(|| TemplateError::new("expression/unknown", "body", "unknown indexed event field"))?;
            let numeric = matches!(index.as_ref(), Expr::NumberLiteral(_));
            if !can_index(base_type.def(), numeric) {
                return Err(TemplateError::new("expression/unknown", "body", "index does not match the declared event field type"));
            }
            let path = dotted_path(expr).ok_or_else(|| TemplateError::new("expression/not-allowed", "body", "lookup indexes must be constant integer positions or string keys"))?;
            if shape.query(&path).ok().flatten().is_none() {
                return Err(TemplateError::new("expression/unknown", "body", format!("unknown event field '{path}'")));
            }
        }
        Expr::MemberAccess { base, name } => {
            admit(base, shape)?;
            if dotted_path(base).is_none() { return Err(TemplateError::new("expression/not-allowed", "body", "member reads require a declared event field")); }
            if let Some(mut path) = dotted_path(base) {
                path.push('.'); path.push_str(name);
                if shape.query(&path).ok().flatten().is_none() {
                    return Err(TemplateError::new("expression/unknown", "body", format!("unknown event field '{path}'")));
                }
            }
        }
        Expr::UnaryNot(value) | Expr::UnaryMinus(value) | Expr::Paren(value) => admit(value, shape)?,
        Expr::Binary { left, right, .. } | Expr::Comparison { left, right, .. } | Expr::LogicalOr { left, right } => {
            admit(left, shape)?; admit(right, shape)?;
        }
        Expr::Ternary { condition, then_branch, else_branch } => {
            admit(condition, shape)?; admit(then_branch, shape)?; admit(else_branch, shape)?;
        }
        Expr::ArrayLiteral(items) => for value in items { admit(value, shape)?; },
        Expr::ObjectLiteral(entries) => for entry in entries { admit(entry.value(), shape)?; },
        Expr::StringLiteral(_) | Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => {}
    }
    Ok(())
}
fn can_index(definition: &simplified_schema::PropertyDef, numeric: bool) -> bool {
    fn atom(value: &simplified_schema::PropertyAtom, numeric: bool) -> bool {
        if numeric && value.is_array { return true; }
        if value.is_array { return false; }
        match &value.ty {
            simplified_schema::TypeExpr::Tuple(_) => numeric,
            simplified_schema::TypeExpr::InlineObject(_) => !numeric,
            simplified_schema::TypeExpr::Union(arms) => arms.iter().any(|value| atom(value, numeric)),
            _ => false,
        }
    }
    match definition {
        simplified_schema::PropertyDef::Single(value) => atom(value, numeric),
        simplified_schema::PropertyDef::Union(arms) => arms.iter().any(|value| atom(value, numeric)),
    }
}

fn dotted_path(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Variable(name) => Some(name.clone()),
        Expr::Paren(base) => dotted_path(base),
        Expr::MemberAccess { base, name } => Some(format!("{}.{name}", dotted_path(base)?)),
        Expr::Index { base, index } => match index.as_ref() {
            Expr::StringLiteral(name) => Some(format!("{}[{}]", dotted_path(base)?, serde_json::to_string(name).ok()?)),
            Expr::NumberLiteral(number) if number.fract() == 0.0 => Some(format!("{}[{number}]", dotted_path(base)?)),
            _ => None,
        },
        _ => None,
    }
}

pub(super) fn check_positions(node: &RenderNode, slots: &[Slot]) -> Result<(), TemplateError> {
    let mut seen = HashSet::new();
    fn walk(node: &RenderNode, slots: &[Slot], seen: &mut HashSet<String>) -> Result<(), TemplateError> {
        match &node.kind {
            NodeKind::Html { .. } | NodeKind::Extended { .. } => return Err(TemplateError::new("expression/not-allowed", "body", "HTML and embedded render-tree markers are forbidden in event templates")),
            NodeKind::Code { lang, meta, .. } => {
                let info = format!("{} {}", lang.as_deref().unwrap_or(""), meta.as_deref().unwrap_or(""));
                if info.contains("{{") || meta.as_ref().is_some_and(|meta| !meta.trim().is_empty()) {
                    return Err(TemplateError::new("expression/not-allowed", "body", "executable fence metadata and fence slots are forbidden"));
                }
            }
            NodeKind::Text { value } | NodeKind::InlineCode { value } => for slot in slots {
                if value.contains(&slot.marker) { seen.insert(slot.marker.clone()); }
            },
            _ => {}
        }
        if let NodeKind::Section { heading, .. } = &node.kind { for child in heading { walk(child, slots, seen)?; } }
        for child in node.children() { walk(child, slots, seen)?; }
        Ok(())
    }
    walk(node, slots, &mut seen)?;
    if slots.iter().any(|slot| !seen.contains(&slot.marker)) {
        return Err(TemplateError::new("expression/not-allowed", "body", "substitutions are permitted only in text and inline code"));
    }
    Ok(())
}
