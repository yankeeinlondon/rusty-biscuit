//! Python's `repr`, `str`, equality, and type names for the values the
//! policy loaders quote in their errors, so a refusal reads byte for byte as
//! the reference's (`!r` in an f-string is `repr`, a bare `{value}` is `str`).

use crate::doc::{Json, key_text};

/// `repr(text)` for a Python `str`: single quotes unless the text holds a
/// single quote and no double quote.
pub(crate) fn repr_str(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::with_capacity(text.len() + 2);
    out.push(quote);
    for character in text.chars() {
        match character {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ if character == quote => {
                out.push('\\');
                out.push(quote);
            }
            _ if (character as u32) < 0x20 || (0x7f..0xa0).contains(&(character as u32)) => {
                out.push_str(&format!("\\x{:02x}", character as u32));
            }
            _ => out.push(character),
        }
    }
    out.push(quote);
    out
}

/// `repr(list_of_str)`.
pub(crate) fn repr_list<I, S>(items: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let parts: Vec<String> = items.into_iter().map(|item| repr_str(item.as_ref())).collect();
    format!("[{}]", parts.join(", "))
}

/// `repr` of a value `json.load` produced.
pub(crate) fn repr(value: &Json) -> String {
    match value {
        Json::Null => "None".to_owned(),
        Json::Bool(true) => "True".to_owned(),
        Json::Bool(false) => "False".to_owned(),
        Json::Number(number) => match number.integer_text() {
            Some(digits) => digits.to_owned(),
            None => format!("{:?}", number.as_f64()),
        },
        Json::String(text) => repr_str(&text.to_string_lossy()),
        Json::Array(items) => {
            let parts: Vec<String> = items.iter().map(repr).collect();
            format!("[{}]", parts.join(", "))
        }
        Json::Object(object) => {
            let parts: Vec<String> = object
                .iter()
                .map(|(key, value)| format!("{}: {}", repr_str(&key_text(key)), repr(value)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

/// `repr` of `dict.get(...)`: `None` when absent.
pub(crate) fn repr_opt(value: Option<&Json>) -> String {
    value.map_or_else(|| "None".to_owned(), repr)
}

/// `str(value)`: a string is itself, anything else its `repr`.
pub(crate) fn str_of(value: &Json) -> String {
    match value {
        Json::String(text) => text.to_string_lossy(),
        other => repr(other),
    }
}

/// `str(dict.get(key, ""))`.
pub(crate) fn str_or_empty(value: Option<&Json>) -> String {
    value.map_or_else(String::new, str_of)
}

/// `value == number` under Python's numeric equality, where `True == 1` and
/// `3.0 == 3`; an absent value is `None`, equal to no number.
pub(crate) fn equals_int(value: Option<&Json>, number: u64) -> bool {
    match value {
        Some(Json::Bool(flag)) => u64::from(*flag) == number,
        Some(Json::Number(found)) => match found.as_u64() {
            Some(integer) => integer == number,
            None => found.as_f64() == number as f64,
        },
        _ => false,
    }
}

/// `type(value).__name__` of a `tomllib` value.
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

/// Python truthiness of a `tomllib` value.
pub(crate) fn toml_truthy(value: &toml::Value) -> bool {
    match value {
        toml::Value::String(text) => !text.is_empty(),
        toml::Value::Integer(number) => *number != 0,
        toml::Value::Float(number) => *number != 0.0,
        toml::Value::Boolean(flag) => *flag,
        toml::Value::Datetime(_) => true,
        toml::Value::Array(items) => !items.is_empty(),
        toml::Value::Table(table) => !table.is_empty(),
    }
}

/// `str(value)` of a `tomllib` value: a date is `YYYY-MM-DD`, a datetime
/// separates its time with a space, as `datetime.__str__` does.
pub(crate) fn toml_str(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => text.clone(),
        toml::Value::Datetime(datetime) => {
            let mut parts = Vec::new();
            if let Some(date) = datetime.date {
                parts.push(format!("{:04}-{:02}-{:02}", date.year, date.month, date.day));
            }
            if let Some(time) = datetime.time {
                let mut text = format!(
                    "{:02}:{:02}:{:02}",
                    time.hour,
                    time.minute,
                    time.second.unwrap_or(0)
                );
                let micros = time.nanosecond.unwrap_or(0) / 1000;
                if micros != 0 {
                    text.push_str(&format!(".{micros:06}"));
                }
                match datetime.offset {
                    Some(toml::value::Offset::Z) => text.push_str("+00:00"),
                    Some(toml::value::Offset::Custom { minutes }) => {
                        let sign = if minutes < 0 { '-' } else { '+' };
                        let minutes = minutes.unsigned_abs();
                        text.push_str(&format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60));
                    }
                    None => {}
                }
                parts.push(text);
            }
            parts.join(" ")
        }
        other => toml_repr(other),
    }
}

/// `repr(value)` of a `tomllib` value.
pub(crate) fn toml_repr(value: &toml::Value) -> String {
    match value {
        toml::Value::String(text) => repr_str(text),
        toml::Value::Integer(number) => number.to_string(),
        toml::Value::Float(number) => format!("{number:?}"),
        toml::Value::Boolean(true) => "True".to_owned(),
        toml::Value::Boolean(false) => "False".to_owned(),
        toml::Value::Datetime(datetime) => match (datetime.date, datetime.time) {
            (Some(date), None) => format!("datetime.date({}, {}, {})", date.year, date.month, date.day),
            _ => format!("datetime.datetime({})", repr_str(&toml_str(value))),
        },
        toml::Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(toml_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        toml::Value::Table(table) => {
            let parts: Vec<String> = table
                .iter()
                .map(|(key, value)| format!("{}: {}", repr_str(key), toml_repr(value)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

/// `value == number` for a `tomllib` value (`3.0 == 3`, `True == 1`).
pub(crate) fn toml_equals_int(value: Option<&toml::Value>, number: i64) -> bool {
    match value {
        Some(toml::Value::Integer(found)) => *found == number,
        Some(toml::Value::Float(found)) => *found == number as f64,
        Some(toml::Value::Boolean(flag)) => i64::from(*flag) == number,
        _ => false,
    }
}

/// A `toml` parse error in the shape `tomllib.TOMLDecodeError` reports one:
/// the message, then `(at line L, column C)` when the error has a position.
pub(crate) fn toml_error(error: &toml::de::Error, text: &str) -> String {
    let message = error.message().trim_end();
    match error.span() {
        Some(span) => {
            let before = &text[..span.start.min(text.len())];
            let line = before.matches('\n').count() + 1;
            let column = before.rsplit('\n').next().map_or(0, |tail| tail.chars().count()) + 1;
            format!("{message} (at line {line}, column {column})")
        }
        None => message.to_owned(),
    }
}

/// The message `str(OSError)` gives for a file that is not there.
pub(crate) fn no_such_file(path: &str) -> String {
    format!("[Errno 2] No such file or directory: {}", repr_str(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repr_str_prefers_single_quotes() {
        assert_eq!(repr_str("a"), "'a'");
        assert_eq!(repr_str("it's"), "\"it's\"");
        assert_eq!(repr_str("'\""), "'\\'\"'");
        assert_eq!(repr_str("a\nb\\"), "'a\\nb\\\\'");
    }

    #[test]
    fn repr_of_json_follows_python() {
        let value = evidence_client::canonical::load_strict(br#"[null, true, 3, 1.5, "x", {"k": []}]"#, 1024)
            .expect("valid JSON");
        assert_eq!(repr(&value), "[None, True, 3, 1.5, 'x', {'k': []}]");
    }

    #[test]
    fn toml_dates_read_as_python_dates() {
        let table: toml::Table = toml::from_str("a = 2027-10-31\nb = 2027-10-31T10:00:00Z").expect("valid TOML");
        assert_eq!(toml_str(&table["a"]), "2027-10-31");
        assert_eq!(toml_type(&table["a"]), "date");
        assert_eq!(toml_str(&table["b"]), "2027-10-31 10:00:00+00:00");
    }

    #[test]
    fn python_numeric_equality() {
        let three = Json::uint(3);
        assert!(equals_int(Some(&three), 3));
        assert!(equals_int(Some(&Json::Bool(true)), 1));
        assert!(!equals_int(Some(&Json::string("3")), 3));
        assert!(!equals_int(None, 3));
    }
}
