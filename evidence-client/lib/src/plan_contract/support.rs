//! Python value semantics and the shared `schema.py` helpers (`_keys`,
//! `_member`, `_sha`, `_str_list`, path normalization) the plan validators
//! are built from. Every message is byte-compatible with its Python
//! f-string.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::HashMap;

use crate::canonical::python::{PyNumber, is_python_space, repr, repr_string, str_of};
use crate::canonical::{Json, JsonString, Object};


/// Python `repr` of a Rust string.
pub(super) fn rs(text: &str) -> String {
    repr_string(&JsonString::from(text))
}

/// Python `repr` of a loaded value; absent is `None`.
pub(super) fn r(value: Option<&Json>) -> String {
    repr(value)
}

/// Python `str` of a loaded value, as an f-string interpolates it.
pub(super) fn st(value: Option<&Json>) -> String {
    str_of(value)
}

/// Python `repr(list(allowed))`.
pub(super) fn repr_list(items: &[&str]) -> String {
    crate::canonical::python::repr_list(items)
}

/// Python `repr` of a tuple of loaded values.
pub(super) fn repr_tuple(parts: &[Option<&Json>]) -> String {
    let parts: Vec<String> = parts.iter().map(|part| r(*part)).collect();
    format!("({})", parts.join(", "))
}

pub(super) fn text(value: Option<&Json>) -> Option<&JsonString> {
    value.and_then(Json::as_json_string)
}

/// `isinstance(value, str) and value` with Python truthiness.
pub(super) fn nonempty_str(value: Option<&Json>) -> bool {
    text(value).is_some_and(|text| !text.is_empty())
}

/// `isinstance(value, str) and value.strip()`.
pub(super) fn nonblank_str(value: Option<&Json>) -> bool {
    text(value).is_some_and(|text| !crate::canonical::python::is_blank(text))
}

pub(super) fn truthy(value: Option<&Json>) -> bool {
    crate::canonical::python::truthy(value)
}

pub(super) fn is_true(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Bool(true)))
}

pub(super) fn is_bool(value: Option<&Json>) -> bool {
    matches!(value, Some(Json::Bool(_)))
}

/// `value is None` for a `dict.get`: absent or null.
pub(super) fn is_none(value: Option<&Json>) -> bool {
    matches!(value, None | Some(Json::Null))
}

pub(super) fn object(value: Option<&Json>) -> Option<&Object> {
    value.and_then(Json::as_object)
}

pub(super) fn array(value: Option<&Json>) -> Option<&[Json]> {
    value.and_then(Json::as_array)
}

/// `value == "literal"`.
pub(super) fn is(value: Option<&Json>, literal: &str) -> bool {
    text(value).is_some_and(|text| text == literal)
}

/// `value in allowed` for a tuple of strings.
pub(super) fn is_in(value: Option<&Json>, allowed: &[&str]) -> bool {
    text(value).is_some_and(|text| allowed.iter().any(|known| text == known))
}

/// `type(value) is int`: an integer token, never a boolean.
pub(super) fn integer(value: Option<&Json>) -> Option<&str> {
    value.and_then(Json::as_number).and_then(|number| number.integer_text())
}

/// `type(value) is int and value == expected` (`schema.is_version`).
pub fn is_version(value: Option<&Json>, expected: u32) -> bool {
    integer(value).is_some_and(|digits| digits == expected.to_string())
}

/// `type(value) is not int or value < 1`, negated.
pub(super) fn positive_int(value: Option<&Json>) -> bool {
    integer(value).is_some_and(|digits| !digits.starts_with('-') && digits != "0")
}

/// Python `type(value).__name__` for a loaded value.
pub(super) fn type_name(value: &Json) -> &'static str {
    match value {
        Json::Null => "NoneType",
        Json::Bool(_) => "bool",
        Json::Number(number) if number.is_integer() => "int",
        Json::Number(_) => "float",
        Json::String(_) => "str",
        Json::Array(_) => "list",
        Json::Object(_) => "dict",
    }
}

/// Python `==` over loaded values; absent is `None`. Dicts ignore member
/// order and numbers compare by value across int, float, and bool.
pub(super) fn eq(left: Option<&Json>, right: Option<&Json>) -> bool {
    match (left, right) {
        (None | Some(Json::Null), None | Some(Json::Null)) => true,
        (Some(Json::String(left)), Some(Json::String(right))) => left == right,
        (Some(Json::Array(left)), Some(Json::Array(right))) => {
            left.len() == right.len() && left.iter().zip(right).all(|(left, right)| eq(Some(left), Some(right)))
        }
        (Some(Json::Object(left)), Some(Json::Object(right))) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(key, value)| right.iter().any(|(other, found)| other == key && eq(Some(value), Some(found))))
        }
        (left, right) => match (PyNumber::of(left), PyNumber::of(right)) {
            (Some(left), Some(right)) => left.equals(&right),
            _ => false,
        },
    }
}

/// `value in items` for a Python list (membership by `==`).
pub(super) fn contains(items: &[Json], value: Option<&Json>) -> bool {
    items.iter().any(|item| eq(Some(item), value))
}

/// What `for item in value` visits: a list's items, a dict's keys, or a
/// string's characters. Python raises on any other value; the port visits
/// nothing there.
pub(super) fn py_iter(value: Option<&Json>) -> Cow<'_, [Json]> {
    match value {
        Some(Json::Array(items)) => Cow::Borrowed(items),
        Some(Json::Object(object)) => Cow::Owned(object.keys().map(|key| Json::String(key.clone())).collect()),
        Some(Json::String(text)) => Cow::Owned(
            text.to_string_lossy()
                .chars()
                .map(|character| Json::string(character.encode_utf8(&mut [0; 4])))
                .collect(),
        ),
        _ => Cow::Owned(Vec::new()),
    }
}

/// Python `<` between loaded values where it is defined: strings with
/// strings, numbers with numbers, lists lexicographically. `None` where
/// Python raises `TypeError`.
pub(super) fn py_cmp(left: &Json, right: &Json) -> Option<Ordering> {
    match (left, right) {
        (Json::String(left), Json::String(right)) => Some(left.cmp(right)),
        (Json::Array(left), Json::Array(right)) => {
            for (left, right) in left.iter().zip(right) {
                if eq(Some(left), Some(right)) {
                    continue;
                }
                return py_cmp(left, right);
            }
            Some(left.len().cmp(&right.len()))
        }
        _ => {
            let left = PyNumber::of(Some(left))?.to_f64()?;
            let right = PyNumber::of(Some(right))?.to_f64()?;
            left.partial_cmp(&right)
        }
    }
}

/// `list(value) == sorted(value)`; `None` where Python's sort raises.
pub(super) fn is_sorted(items: &[Json]) -> Option<bool> {
    let mut sorted = true;
    for pair in items.windows(2) {
        if py_cmp(&pair[0], &pair[1])? == Ordering::Greater {
            sorted = false;
        }
    }
    Some(sorted)
}

/// `value == sorted(set(value))` for a list of strings.
pub(super) fn is_sorted_unique_strings(items: &[&JsonString]) -> bool {
    items.windows(2).all(|pair| pair[0] < pair[1])
}

/// The strings of a list whose every item is a string.
pub(super) fn strings(items: &[Json]) -> Option<Vec<&JsonString>> {
    items.iter().map(Json::as_json_string).collect()
}

/// `schema._keys`.
pub(super) fn keys(where_: &str, value: Option<&Json>, fields: &[(&str, bool)], code: &str) -> Vec<String> {
    let Some(object) = object(value) else {
        return vec![format!("{code}: {where_} must be an object")];
    };
    let mut problems: Vec<String> = fields
        .iter()
        .filter(|(name, required)| *required && !object.contains(name))
        .map(|(name, _)| format!("{code}: {where_} is missing required field '{name}'"))
        .collect();
    for (name, _) in object.sorted() {
        if !fields.iter().any(|(known, _)| name == known) {
            problems.push(format!("{code}: {where_} has unknown field '{}'", name.to_string_lossy()));
        }
    }
    problems
}

/// `schema._keys` with the default `malformed-receipt` code.
pub(super) fn shape(where_: &str, value: Option<&Json>, fields: &[(&str, bool)]) -> Vec<String> {
    keys(where_, value, fields, "malformed-receipt")
}

/// Whether an object's key set is exactly `names`.
pub(super) fn key_set_is(object: &Object, names: &[&str]) -> bool {
    object.len() == names.len() && names.iter().all(|name| object.contains(name))
}

/// `schema._member`.
pub(super) fn member(where_: &str, value: Option<&Json>, allowed: &[&str], code: &str) -> Vec<String> {
    if is_in(value, allowed) {
        return Vec::new();
    }
    vec![format!("{code}: {where_} is {}, expected one of {}", r(value), repr_list(allowed))]
}

pub(super) fn is_hex(text: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&text.len()) && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// `isinstance(value, str) and re.fullmatch("[0-9a-f]{min,max}", value)`.
pub(super) fn hex(value: Option<&Json>, min: usize, max: usize) -> bool {
    value.and_then(Json::as_str).is_some_and(|text| is_hex(text, min, max))
}

/// `schema._sha`.
pub(super) fn sha(where_: &str, value: Option<&Json>) -> Vec<String> {
    if hex(value, 40, 40) {
        return Vec::new();
    }
    vec![format!("malformed-receipt: {where_} is not a full Git object ID: {}", r(value))]
}

/// `schema._str_list`.
pub(super) fn str_list(where_: &str, value: Option<&Json>, allowed: Option<&[&str]>) -> Vec<String> {
    let Some(items) = array(value).filter(|items| items.iter().all(|item| item.as_json_string().is_some())) else {
        return vec![format!("malformed-receipt: {where_} must be a list of strings")];
    };
    let Some(allowed) = allowed else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|item| !is_in(Some(item), allowed))
        .map(|item| format!("malformed-receipt: {where_} contains unknown value {}", r(Some(item))))
        .collect()
}

/// `schema._is_normalized_relative_path`.
pub(super) fn is_normalized_relative_path(entry: &JsonString) -> bool {
    let points: Vec<u32> = entry.code_points().collect();
    let space = |point: Option<&u32>| point.and_then(|point| char::from_u32(*point)).is_some_and(is_python_space);
    if points.is_empty() || space(points.first()) || space(points.last()) {
        return false;
    }
    let text = entry.to_string_lossy();
    if text.contains('\\') || text.starts_with("./") || text.starts_with('/') {
        return false;
    }
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    !text.split('/').any(|part| part == "..")
}

/// `schema._unnormalized`.
pub(super) fn unnormalized(where_: &str, entries: &[&JsonString]) -> Vec<String> {
    entries
        .iter()
        .filter(|entry| !is_normalized_relative_path(entry))
        .map(|entry| {
            format!(
                "malformed-receipt: {where_} carries {}, which is not a normalized repository-relative path",
                repr_string(entry)
            )
        })
        .collect()
}

/// `schema._normalized_path_list`.
pub(super) fn normalized_path_list(where_: &str, value: Option<&Json>) -> Vec<String> {
    let mut problems = str_list(where_, value, None);
    if !problems.is_empty() {
        return problems;
    }
    let entries = array(value).and_then(strings).unwrap_or_default();
    if !entries.windows(2).all(|pair| pair[0] <= pair[1]) {
        problems.push(format!("malformed-receipt: {where_} is not sorted"));
    }
    let mut unique = entries.clone();
    unique.sort();
    unique.dedup();
    if unique.len() != entries.len() {
        problems.push(format!("malformed-receipt: {where_} repeats a path"));
    }
    problems.extend(unnormalized(where_, &entries));
    problems
}

/// A Python `dict` keyed by string: assignment to an existing key keeps its
/// position and replaces its value.
pub(super) struct PyDict<'a> {
    order: Vec<(&'a JsonString, &'a Object)>,
    index: HashMap<&'a JsonString, usize>,
}

impl<'a> PyDict<'a> {
    pub(super) fn new() -> Self {
        Self { order: Vec::new(), index: HashMap::new() }
    }

    pub(super) fn insert(&mut self, key: &'a JsonString, value: &'a Object) {
        match self.index.get(key) {
            Some(&at) => self.order[at].1 = value,
            None => {
                self.index.insert(key, self.order.len());
                self.order.push((key, value));
            }
        }
    }

    pub(super) fn get(&self, key: &JsonString) -> Option<&'a Object> {
        self.index.get(key).map(|&at| self.order[at].1)
    }

    /// `key in dict` for a loaded value: only a string can be a key here.
    pub(super) fn has(&self, key: Option<&Json>) -> bool {
        text(key).is_some_and(|key| self.index.contains_key(key))
    }

    pub(super) fn lookup(&self, key: Option<&Json>) -> Option<&'a Object> {
        text(key).and_then(|key| self.get(key))
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&'a JsonString, &'a Object)> + '_ {
        self.order.iter().copied()
    }

    pub(super) fn sorted_keys(&self) -> Vec<&'a JsonString> {
        let mut keys: Vec<_> = self.order.iter().map(|(key, _)| *key).collect();
        keys.sort();
        keys
    }
}

/// The ordinal (days since 0001-01-01 is day 1) of the date
/// `date.fromisoformat(text)` returns, or `None` where it raises. Mirrors
/// CPython's C parser: lengths 7, 8, and 10, the calendar and ISO-week forms
/// with or without dashes, and no check of bytes past what it parsed.
pub(super) fn iso_ordinal(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    if !matches!(bytes.len(), 7 | 8 | 10) {
        return None;
    }
    let at = |index: usize| bytes.get(index).copied().unwrap_or(0);
    let digits = |from: usize, count: usize| -> Option<i64> {
        (from..from + count).try_fold(0i64, |total, index| {
            let byte = at(index);
            byte.is_ascii_digit().then(|| total * 10 + i64::from(byte - b'0'))
        })
    };
    let year = digits(0, 4)?;
    let dashed = at(4) == b'-';
    let mut position = 4 + usize::from(dashed);
    if at(position) == b'W' {
        position += 1;
        let week = digits(position, 2)?;
        position += 2;
        let day = if position < bytes.len() {
            if dashed {
                if at(position) != b'-' {
                    return None;
                }
                position += 1;
            }
            digits(position, 1)?
        } else {
            1
        };
        if !(1..=9999).contains(&year) {
            return None;
        }
        if week <= 0 || week >= 53 {
            let first_weekday = (ordinal(year, 1, 1) + 6) % 7;
            if !(week == 53 && (first_weekday == 3 || (first_weekday == 2 && leap(year)))) {
                return None;
            }
        }
        if !(1..=7).contains(&day) {
            return None;
        }
        let first = ordinal(year, 1, 1);
        let first_weekday = (first + 6) % 7;
        let mut monday = first - first_weekday;
        if first_weekday > 3 {
            monday += 7;
        }
        let result = monday + (week - 1) * 7 + day - 1;
        return (1..=ordinal(9999, 12, 31)).contains(&result).then_some(result);
    }
    let month = digits(position, 2)?;
    position += 2;
    if dashed {
        if at(position) != b'-' {
            return None;
        }
        position += 1;
    }
    let day = digits(position, 2)?;
    let valid = (1..=9999).contains(&year) && (1..=12).contains(&month) && day >= 1 && day <= month_days(year, month);
    valid.then(|| ordinal(year, month, day))
}

fn leap(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn month_days(year: i64, month: i64) -> i64 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// CPython's `ymd_to_ord`.
pub(super) fn ordinal(year: i64, month: i64, day: i64) -> i64 {
    let before = year - 1;
    let mut days = before * 365 + before / 4 - before / 100 + before / 400;
    for earlier in 1..month {
        days += month_days(year, earlier);
    }
    days + day
}

/// Whether `record`'s filter selects tests by what they compile. A record
/// without a `filter_kind` was narrowed to tests that read a changed file.
pub(super) fn is_test_code(record: &Object) -> bool {
    is(record.get("filter_kind"), "test-code")
}

/// What `record`'s filter may narrow, and how a message says so
/// (`schema.filterable_gates`).
pub(super) struct Narrowable {
    pub gates: &'static [&'static str],
    pub name: &'static str,
    pub phrase: &'static str,
}

impl Narrowable {
    pub fn of(record: &Object) -> Self {
        if is_test_code(record) {
            Self {
                gates: super::fields::BUILD_GATES,
                name: "test-code test_filter",
                phrase: "an L1, L2 or browser",
            }
        } else {
            Self {
                gates: &["L1"],
                name: "test_filter",
                phrase: "an L1",
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_dates_parse_as_cpython_does() {
        // Each expectation is `date.fromisoformat` on CPython 3.12.
        let day = |year, month, day| Some(ordinal(year, month, day));
        for (text, expected) in [
            ("2026-11-25", day(2026, 11, 25)),
            ("20261125", day(2026, 11, 25)),
            ("2026-W48-3", day(2026, 11, 25)),
            ("2026W483", day(2026, 11, 25)),
            ("2026-W48", day(2026, 11, 23)),
            ("2026112599", day(2026, 11, 25)),
            ("2026-W53-1", day(2026, 12, 28)),
            ("0001-W01-1", day(1, 1, 1)),
            ("2028-02-29", day(2028, 2, 29)),
            ("2026-02-29", None),
            ("2026-W00-1", None),
            ("2026-W48-8", None),
            ("2026-W48+3", None),
            ("9999-W52-6", None),
            ("0000-01-01", None),
            ("2026-1125", None),
            ("2026-11-25 ", None),
            ("2026-11-2x", None),
        ] {
            assert_eq!(iso_ordinal(text), expected, "{text}");
        }
    }

    #[test]
    fn normalized_paths_stay_inside_the_checkout() {
        for (path, expected) in [
            ("a/b.rs", true),
            ("", false),
            (" a.rs", false),
            ("a\\b.rs", false),
            ("./a.rs", false),
            ("/etc/passwd", false),
            ("C:rel.rs", false),
            ("a/../../out.rs", false),
            ("a/..b/c.rs", true),
        ] {
            assert_eq!(is_normalized_relative_path(&JsonString::from(path)), expected, "{path}");
        }
    }
}
