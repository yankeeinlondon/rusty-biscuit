//! Python value semantics the frozen problem strings and canonical text
//! depend on: `repr`, `str`, truthiness, numeric equality, and float
//! rendering.

use unicode_general_category::{GeneralCategory, get_general_category};

use super::value::{Json, JsonString, Number};

/// How an infinite float is spelled: `json.dumps` writes `Infinity`, `repr`
/// writes `inf`.
#[derive(Clone, Copy)]
pub(crate) enum Infinity {
    Json,
    Repr,
}

/// Python `repr(float)`: the shortest digits that round-trip, positional for
/// a decimal exponent in [-4, 16), `.0` on an integral value, and an exponent
/// of at least two digits otherwise.
pub(crate) fn float_repr(value: f64, infinity: Infinity) -> String {
    if value.is_nan() {
        return match infinity {
            Infinity::Json => "NaN",
            Infinity::Repr => "nan",
        }
        .to_owned();
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    if value.is_infinite() {
        return match infinity {
            Infinity::Json => format!("{sign}Infinity"),
            Infinity::Repr => format!("{sign}inf"),
        };
    }
    if value == 0.0 {
        return format!("{sign}0.0");
    }
    // `{:e}` is Rust's shortest round-trip rendering, `d.ddde[-]x`.
    let scientific = format!("{:e}", value.abs());
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let exponent: i32 = exponent.parse().unwrap_or(0);
    // Position of the decimal point relative to the first digit.
    let point = exponent + 1;
    let length = digits.len() as i32;
    if point > -4 && point <= 16 {
        if point <= 0 {
            return format!("{sign}0.{}{digits}", "0".repeat((-point) as usize));
        }
        if point >= length {
            return format!("{sign}{digits}{}.0", "0".repeat((point - length) as usize));
        }
        let (whole, fraction) = digits.split_at(point as usize);
        return format!("{sign}{whole}.{fraction}");
    }
    let head = if digits.len() > 1 {
        format!("{}.{}", &digits[..1], &digits[1..])
    } else {
        digits.to_owned()
    };
    let marker = if exponent < 0 { '-' } else { '+' };
    format!("{sign}{head}e{marker}{:02}", exponent.abs())
}

/// How Python re-serializes a loaded number: integers verbatim (`-0` is `0`),
/// floats through `repr`.
pub(crate) fn number_text(number: &Number, infinity: Infinity) -> String {
    match number.integer_text() {
        Some(text) => text.to_owned(),
        None => float_repr(number.as_f64(), infinity),
    }
}

/// Python's `str.isprintable` is false for categories C* and Z* other than
/// the ASCII space.
fn printable(point: u32) -> bool {
    if point == 0x20 {
        return true;
    }
    let Some(character) = char::from_u32(point) else {
        return false;
    };
    !matches!(
        get_general_category(character),
        GeneralCategory::Control
            | GeneralCategory::Format
            | GeneralCategory::Surrogate
            | GeneralCategory::PrivateUse
            | GeneralCategory::Unassigned
            | GeneralCategory::LineSeparator
            | GeneralCategory::ParagraphSeparator
            | GeneralCategory::SpaceSeparator
    )
}

/// Python `repr(str)`.
pub(crate) fn repr_string(text: &JsonString) -> String {
    let has = |wanted: u32| text.code_points().any(|point| point == wanted);
    let quote = if has(u32::from('\'')) && !has(u32::from('"')) {
        '"'
    } else {
        '\''
    };
    let mut result = String::new();
    result.push(quote);
    for point in text.code_points() {
        match char::from_u32(point) {
            Some(character) if character == quote || character == '\\' => {
                result.push('\\');
                result.push(character);
            }
            Some('\t') => result.push_str("\\t"),
            Some('\n') => result.push_str("\\n"),
            Some('\r') => result.push_str("\\r"),
            _ if point < 0x20 || point == 0x7f => result.push_str(&format!("\\x{point:02x}")),
            Some(character) if point < 0x7f || printable(point) => result.push(character),
            _ if point <= 0xff => result.push_str(&format!("\\x{point:02x}")),
            _ if point <= 0xffff => result.push_str(&format!("\\u{point:04x}")),
            _ => result.push_str(&format!("\\U{point:08x}")),
        }
    }
    result.push(quote);
    result
}

/// Python `repr` of a loaded value; an absent member (`dict.get`) is `None`.
pub(crate) fn repr(value: Option<&Json>) -> String {
    match value {
        None | Some(Json::Null) => "None".to_owned(),
        Some(Json::Bool(true)) => "True".to_owned(),
        Some(Json::Bool(false)) => "False".to_owned(),
        Some(Json::String(text)) => repr_string(text),
        Some(Json::Number(number)) => number_text(number, Infinity::Repr),
        Some(Json::Array(items)) => {
            let items: Vec<String> = items.iter().map(|item| repr(Some(item))).collect();
            format!("[{}]", items.join(", "))
        }
        Some(Json::Object(object)) => {
            let members: Vec<String> = object
                .iter()
                .map(|(key, value)| format!("{}: {}", repr_string(key), repr(Some(value))))
                .collect();
            format!("{{{}}}", members.join(", "))
        }
    }
}

/// Python `repr` of a list of strings, as `list(allowed)` renders.
pub(crate) fn repr_list(items: &[&str]) -> String {
    let items: Vec<String> = items
        .iter()
        .map(|item| repr_string(&JsonString::from(*item)))
        .collect();
    format!("[{}]", items.join(", "))
}

/// Python `str()` of a loaded value.
pub(crate) fn str_of(value: Option<&Json>) -> String {
    match value {
        Some(Json::String(text)) => text.to_string_lossy(),
        other => repr(other),
    }
}

/// Python `text[:count]`, which slices code points.
pub(crate) fn head(text: &str, count: usize) -> &str {
    match text.char_indices().nth(count) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

/// Python truthiness of a loaded value; absent is falsy.
pub(crate) fn truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) | Some(Json::Bool(false)) => false,
        Some(Json::Bool(true)) => true,
        Some(Json::String(text)) => !text.is_empty(),
        Some(Json::Array(items)) => !items.is_empty(),
        Some(Json::Object(object)) => !object.is_empty(),
        Some(Json::Number(number)) => match number.integer_text() {
            Some(text) => text != "0",
            None => number.as_f64() != 0.0,
        },
    }
}

/// Python's `str.isspace` set, which `str.strip()` removes.
pub(crate) fn is_python_space(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n'
            | '\u{0b}'
            | '\u{0c}'
            | '\r'
            | '\u{1c}'..='\u{1f}'
            | ' '
            | '\u{85}'
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// Whether `text.strip()` is empty, counting lone surrogates as non-space.
pub(crate) fn is_blank(text: &JsonString) -> bool {
    text.code_points()
        .all(|point| char::from_u32(point).is_some_and(is_python_space))
}

/// A number as Python holds it under `isinstance(value, (int, float))`.
#[derive(Clone, Debug)]
pub(crate) enum PyNumber {
    /// Decimal digits with an optional leading `-`, never `-0`.
    Int(String),
    Float(f64),
}

impl PyNumber {
    /// Booleans are integers in Python.
    pub(crate) fn of(value: Option<&Json>) -> Option<Self> {
        match value? {
            Json::Bool(flag) => Some(Self::Int(if *flag { "1" } else { "0" }.to_owned())),
            Json::Number(number) => Some(match number.integer_text() {
                Some(text) => Self::Int(text.to_owned()),
                None => Self::Float(number.as_f64()),
            }),
            _ => None,
        }
    }

    pub(crate) fn is_negative(&self) -> bool {
        match self {
            Self::Int(text) => text.starts_with('-'),
            Self::Float(value) => *value < 0.0,
        }
    }

    /// The double Python's `float(int)` gives, `None` where it raises
    /// `OverflowError`.
    pub(crate) fn to_f64(&self) -> Option<f64> {
        let value = match self {
            Self::Int(text) => text.parse::<f64>().ok()?,
            Self::Float(value) => *value,
        };
        value.is_finite().then_some(value)
    }

    /// Python `a == b`: exact, even between an int and a float.
    pub(crate) fn equals(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Int(left), Self::Int(right)) => left == right,
            (Self::Float(left), Self::Float(right)) => left == right,
            (Self::Int(whole), Self::Float(float)) | (Self::Float(float), Self::Int(whole)) => {
                integral_text(*float).is_some_and(|text| &text == whole)
            }
        }
    }

    pub(crate) fn text(&self) -> String {
        match self {
            Self::Int(text) => text.clone(),
            Self::Float(value) => float_repr(*value, Infinity::Repr),
        }
    }

    /// A key equal exactly when Python's dict-key equality holds
    /// (`1 == 1.0 == True`).
    pub(crate) fn hash_key(&self) -> String {
        match self {
            Self::Int(text) => format!("i{text}"),
            Self::Float(value) => match integral_text(*value) {
                Some(text) => format!("i{text}"),
                None => format!("f{}", float_repr(*value, Infinity::Repr)),
            },
        }
    }
}

/// The exact decimal integer an integral finite double equals.
fn integral_text(value: f64) -> Option<String> {
    if !value.is_finite() || value.fract() != 0.0 {
        return None;
    }
    if value == 0.0 {
        return Some("0".to_owned());
    }
    // Rust renders a double with an explicit precision exactly.
    Some(format!("{value:.0}"))
}

/// The sum of two non-negative decimal integers.
pub(crate) fn add_decimal(left: &str, right: &str) -> String {
    let (left, right) = (left.as_bytes(), right.as_bytes());
    let mut digits = Vec::with_capacity(left.len().max(right.len()) + 1);
    let mut carry = 0;
    for index in 0..left.len().max(right.len()) {
        let digit = |bytes: &[u8]| {
            bytes
                .len()
                .checked_sub(index + 1)
                .map_or(0, |at| bytes[at] - b'0')
        };
        let total = digit(left) + digit(right) + carry;
        digits.push(b'0' + total % 10);
        carry = total / 10;
    }
    if carry > 0 {
        digits.push(b'0' + carry);
    }
    while digits.len() > 1 && digits.last() == Some(&b'0') {
        digits.pop();
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

/// A Python dict key for a loaded value, or `None` for an unhashable list
/// or object.
pub(crate) fn hash_key(value: Option<&Json>) -> Option<String> {
    match value {
        None | Some(Json::Null) => Some("n".to_owned()),
        Some(Json::String(text)) => Some(format!("s{}", text.to_string_lossy())),
        Some(Json::Array(_)) | Some(Json::Object(_)) => None,
        number => PyNumber::of(number).map(|number| number.hash_key()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_repr_matches_python() {
        for (value, expected) in [
            (1e5, "100000.0"),
            (1.5e-7, "1.5e-07"),
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (-2.5, "-2.5"),
            (9007199254740993.0, "9007199254740992.0"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
            (5e-324, "5e-324"),
            (0.1, "0.1"),
            (123.456, "123.456"),
        ] {
            assert_eq!(float_repr(value, Infinity::Repr), expected, "{value:e}");
        }
    }

    #[test]
    fn decimal_addition_carries() {
        assert_eq!(add_decimal("999", "1"), "1000");
        assert_eq!(add_decimal("0", "0"), "0");
        assert_eq!(
            add_decimal("18446744073709551615", "1"),
            "18446744073709551616"
        );
    }

    #[test]
    fn integral_doubles_render_exactly() {
        assert_eq!(
            integral_text(1e23).as_deref(),
            Some("99999999999999991611392")
        );
        assert_eq!(integral_text(-0.0).as_deref(), Some("0"));
        assert_eq!(integral_text(0.5), None);
    }
}
