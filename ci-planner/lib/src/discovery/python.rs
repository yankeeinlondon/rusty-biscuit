//! Python `repr` and `type(...).__name__` of loaded values, for error text
//! that must read as the reference's (`_expect` interpolates both).
//!
//! `evidence_client::canonical` has an exact `repr` but keeps it
//! crate-private. This one differs only in Unicode printability, which it
//! approximates: controls, separators other than space, format characters
//! commonly met in text, private use, and noncharacters are escaped as Python
//! escapes them; any other non-ASCII character is printed.

use crate::doc::{Json, JsonString};

/// Python `repr(str)`.
pub(crate) fn repr_str(text: &str) -> String {
    repr_points(&text.chars().map(u32::from).collect::<Vec<_>>())
}

fn repr_json_string(text: &JsonString) -> String {
    repr_points(&text.code_points().collect::<Vec<_>>())
}

fn repr_points(points: &[u32]) -> String {
    let has = |wanted: char| points.contains(&u32::from(wanted));
    let quote = if has('\'') && !has('"') { '"' } else { '\'' };
    let mut result = String::new();
    result.push(quote);
    for &point in points {
        match char::from_u32(point) {
            Some(character) if character == quote || character == '\\' => {
                result.push('\\');
                result.push(character);
            }
            Some('\t') => result.push_str("\\t"),
            Some('\n') => result.push_str("\\n"),
            Some('\r') => result.push_str("\\r"),
            Some(character) if (0x20..0x7f).contains(&point) => result.push(character),
            Some(character) if point > 0xa0 && printable(point) => result.push(character),
            _ if point <= 0xff => result.push_str(&format!("\\x{point:02x}")),
            _ if point <= 0xffff => result.push_str(&format!("\\u{point:04x}")),
            _ => result.push_str(&format!("\\U{point:08x}")),
        }
    }
    result.push(quote);
    result
}

fn printable(point: u32) -> bool {
    !matches!(
        point,
        0xad | 0x600..=0x605 | 0x61c | 0x6dd | 0x70f | 0x1680 | 0x180e
            | 0x2000..=0x200f | 0x2028..=0x202f | 0x205f..=0x2064 | 0x2066..=0x206f
            | 0x3000 | 0xd800..=0xf8ff | 0xfeff | 0xfff9..=0xfffb | 0xfffe | 0xffff
            | 0xe0001 | 0xe0020..=0xe007f | 0xf0000..
    )
}

/// Python `type(value).__name__` of a value `json.loads` produced; `None`
/// is an absent member read with `dict.get`.
pub(crate) fn json_type(value: Option<&Json>) -> &'static str {
    match value {
        None | Some(Json::Null) => "NoneType",
        Some(Json::Bool(_)) => "bool",
        Some(Json::Number(number)) if number.is_integer() => "int",
        Some(Json::Number(_)) => "float",
        Some(Json::String(_)) => "str",
        Some(Json::Array(_)) => "list",
        Some(Json::Object(_)) => "dict",
    }
}

/// Python `repr` of a value `json.loads` produced. A float prints its JSON
/// lexeme, which Python would re-render (`1e5` as `100000.0`).
pub(crate) fn json_repr(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_owned(),
        Some(Json::Bool(true)) => "True".to_owned(),
        Some(Json::Bool(false)) => "False".to_owned(),
        Some(Json::Number(number)) => number.lexeme().to_owned(),
        Some(Json::String(text)) => repr_json_string(text),
        Some(Json::Array(items)) => {
            let items: Vec<String> = items.iter().map(|item| json_repr(Some(item))).collect();
            format!("[{}]", items.join(", "))
        }
        Some(Json::Object(object)) => {
            let members: Vec<String> = object
                .iter()
                .map(|(key, value)| format!("{}: {}", repr_json_string(key), json_repr(Some(value))))
                .collect();
            format!("{{{}}}", members.join(", "))
        }
    }
}

/// Python `str()` of a value `json.loads` produced (an f-string field).
pub(crate) fn json_str(value: Option<&Json>) -> String {
    match value {
        Some(Json::String(text)) => text.to_string_lossy(),
        other => json_repr(other),
    }
}

/// Python `type(value).__name__` of a value `tomllib` produced.
pub(crate) fn toml_type(value: &toml::Value) -> &'static str {
    match value {
        toml::Value::String(_) => "str",
        toml::Value::Integer(_) => "int",
        toml::Value::Float(_) => "float",
        toml::Value::Boolean(_) => "bool",
        toml::Value::Datetime(datetime) => match (datetime.date, datetime.time) {
            (Some(_), Some(_)) => "datetime",
            (Some(_), None) => "date",
            _ => "time",
        },
        toml::Value::Array(_) => "list",
        toml::Value::Table(_) => "dict",
    }
}

/// Python `repr` of a value `tomllib` produced. Dates and times print in
/// TOML form rather than as `datetime.date(...)`.
pub(crate) fn toml_repr(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => repr_str(text),
        toml::Value::Integer(number) => number.to_string(),
        toml::Value::Float(number) if number.is_nan() => "nan".to_owned(),
        toml::Value::Float(number) if number.is_infinite() => {
            if *number > 0.0 { "inf" } else { "-inf" }.to_owned()
        }
        toml::Value::Float(number) if number.fract() == 0.0 && number.abs() < 1e16 => {
            format!("{number:.1}")
        }
        toml::Value::Float(number) => number.to_string(),
        toml::Value::Boolean(true) => "True".to_owned(),
        toml::Value::Boolean(false) => "False".to_owned(),
        toml::Value::Datetime(datetime) => datetime.to_string(),
        toml::Value::Array(items) => {
            let items: Vec<String> = items.iter().map(toml_repr).collect();
            format!("[{}]", items.join(", "))
        }
        toml::Value::Table(table) => {
            let members: Vec<String> = table
                .iter()
                .map(|(key, value)| format!("{}: {}", repr_str(key), toml_repr(value)))
                .collect();
            format!("{{{}}}", members.join(", "))
        }
    }
}

/// Python `repr(list[str])`.
pub(crate) fn repr_list(items: &[String]) -> String {
    let items: Vec<String> = items.iter().map(|item| repr_str(item)).collect();
    format!("[{}]", items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_choose_the_quote_python_chooses() {
        assert_eq!(repr_str("plain"), "'plain'");
        assert_eq!(repr_str("it's"), "\"it's\"");
        assert_eq!(repr_str("both ' and \""), "'both \\' and \"'");
        assert_eq!(repr_str("tab\there\n"), "'tab\\there\\n'");
        assert_eq!(repr_str("\u{7f}\u{a0}é\u{200b}"), "'\\x7f\\xa0é\\u200b'");
    }

    #[test]
    fn toml_floats_render_as_python_floats() {
        assert_eq!(toml_repr(&toml::Value::Float(1.0)), "1.0");
        assert_eq!(toml_repr(&toml::Value::Float(1.5)), "1.5");
    }
}
