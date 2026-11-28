//! TOML through the spanned `DeTable` parser, converted to the shared tree.

use biscuit_file::toml_crate::de::{DeTable, DeValue};
use biscuit_file::toml_crate::Spanned;

use super::{Kind, Mapping, Member, Problem, Value};
use crate::report::DiagnosticCode;

pub(super) fn load(text: &str) -> Result<Value, Vec<Problem>> {
    let root = DeTable::parse(text).map_err(|error| {
        // The message is used only to choose a code; it never leaves here.
        let code = if error.message().contains("duplicate key") {
            DiagnosticCode::DuplicateKey
        } else {
            DiagnosticCode::MalformedDocument
        };
        vec![Problem::new(code, error.span())]
    })?;
    let span = root.span();
    let mut problems = Vec::new();
    let mapping = table(root.get_ref(), &mut problems);
    if problems.is_empty() {
        Ok(Value::new(Kind::Mapping(mapping), Some(span)))
    } else {
        Err(problems)
    }
}

fn table(table: &DeTable<'_>, problems: &mut Vec<Problem>) -> Mapping {
    table
        .iter()
        .map(|(key, value)| {
            let member = Member {
                key_span: Some(key.span()),
                value: value_of(value, problems),
            };
            (key.get_ref().to_string(), member)
        })
        .collect()
}

fn value_of(value: &Spanned<DeValue<'_>>, problems: &mut Vec<Problem>) -> Value {
    let span = value.span();
    let kind = match value.get_ref() {
        DeValue::String(text) => Kind::String(text.to_string()),
        DeValue::Integer(integer) => match i128::from_str_radix(integer.as_str(), integer.radix()) {
            Ok(number) => Kind::Integer(number),
            Err(_) => {
                problems.push(Problem::new(DiagnosticCode::MalformedDocument, Some(span.clone())));
                Kind::Null
            }
        },
        DeValue::Float(float) => match float.as_str().parse::<f64>() {
            Ok(number) => Kind::Float(number),
            Err(_) => {
                problems.push(Problem::new(DiagnosticCode::MalformedDocument, Some(span.clone())));
                Kind::Null
            }
        },
        DeValue::Boolean(flag) => Kind::Boolean(*flag),
        DeValue::Datetime(datetime) => Kind::Datetime(*datetime),
        DeValue::Array(items) => Kind::Array(items.iter().map(|item| value_of(item, problems)).collect()),
        DeValue::Table(inner) => Kind::Mapping(table(inner, problems)),
    };
    Value::new(kind, Some(span))
}
