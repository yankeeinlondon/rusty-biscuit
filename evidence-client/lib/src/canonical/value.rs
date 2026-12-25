//! The lossless JSON value model.

use std::fmt;

/// One JSON value exactly as loaded: number lexemes and lone surrogate
/// escapes survive, and object members keep their document order.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(Number),
    String(JsonString),
    Array(Vec<Json>),
    Object(Object),
}

impl Json {
    pub fn string(text: &str) -> Self {
        Self::String(JsonString::from(text))
    }

    pub fn uint(value: u64) -> Self {
        Self::Number(Number::from(value))
    }

    pub fn as_object(&self) -> Option<&Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_json_string(&self) -> Option<&JsonString> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    /// The string, when this is a string holding no lone surrogate.
    pub fn as_str(&self) -> Option<&str> {
        self.as_json_string().and_then(JsonString::as_str)
    }

    pub fn as_number(&self) -> Option<&Number> {
        match self {
            Self::Number(number) => Some(number),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The value as a `u64`, when it is an integer token in range. A float
    /// token such as `1.0` is not an integer here, as Python's
    /// `type(value) is int` would not be.
    pub fn as_u64(&self) -> Option<u64> {
        self.as_number().and_then(Number::as_u64)
    }
}

impl Json {
    pub fn as_object_mut(&mut self) -> Option<&mut Object> {
        match self {
            Self::Object(object) => Some(object),
            _ => None,
        }
    }

    pub fn as_array_mut(&mut self) -> Option<&mut Vec<Json>> {
        match self {
            Self::Array(items) => Some(items),
            _ => None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// A signed integer, as Python's `int` renders it.
    pub fn int(value: i64) -> Self {
        Self::Number(Number::from_valid(&value.to_string()))
    }
}

impl From<bool> for Json {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<String> for Json {
    fn from(text: String) -> Self {
        Self::string(&text)
    }
}

impl From<&String> for Json {
    fn from(text: &String) -> Self {
        Self::string(text)
    }
}

impl From<u64> for Json {
    fn from(value: u64) -> Self {
        Self::uint(value)
    }
}

impl From<usize> for Json {
    fn from(value: usize) -> Self {
        Self::uint(value as u64)
    }
}

impl From<i64> for Json {
    fn from(value: i64) -> Self {
        Self::int(value)
    }
}

impl From<Vec<Json>> for Json {
    fn from(items: Vec<Json>) -> Self {
        Self::Array(items)
    }
}

impl<T: Into<Json>> From<Option<T>> for Json {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Null, Into::into)
    }
}

impl From<Object> for Json {
    fn from(object: Object) -> Self {
        Self::Object(object)
    }
}

impl From<&str> for Json {
    fn from(text: &str) -> Self {
        Self::string(text)
    }
}

/// A JSON number token, kept as written.
///
/// Invariant: `lexeme` matches the JSON number grammar. `integer` is true for
/// a token with no fraction and no exponent, the tokens Python loads as `int`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Number {
    lexeme: Box<str>,
    integer: bool,
}

impl Number {
    /// A number token, or `None` when `lexeme` is not JSON number grammar.
    pub fn parse(lexeme: &str) -> Option<Self> {
        (number_length(lexeme.as_bytes()) == Some(lexeme.len())).then(|| Self::from_valid(lexeme))
    }

    pub(crate) fn from_valid(lexeme: &str) -> Self {
        let integer = !lexeme
            .bytes()
            .any(|byte| matches!(byte, b'.' | b'e' | b'E'));
        Self {
            lexeme: lexeme.into(),
            integer,
        }
    }

    pub fn lexeme(&self) -> &str {
        &self.lexeme
    }

    pub fn is_integer(&self) -> bool {
        self.integer
    }

    /// The integer's decimal digits as Python's `int` holds them: `-0` is `0`.
    /// `None` for a float token.
    pub fn integer_text(&self) -> Option<&str> {
        match (self.integer, &*self.lexeme) {
            (false, _) => None,
            (true, "-0") => Some("0"),
            (true, lexeme) => Some(lexeme),
        }
    }

    /// The value as a `u64`, for an integer token in range.
    pub fn as_u64(&self) -> Option<u64> {
        self.integer_text()?.parse().ok()
    }

    /// The nearest double, as Python's `float(lexeme)` rounds it.
    pub fn as_f64(&self) -> f64 {
        // Every lexeme is valid grammar, which `f64::from_str` accepts.
        self.lexeme.parse().unwrap_or(f64::NAN)
    }
}

impl From<u64> for Number {
    fn from(value: u64) -> Self {
        Self::from_valid(&value.to_string())
    }
}

/// The byte length of the JSON number token at the start of `bytes`.
pub(crate) fn number_length(bytes: &[u8]) -> Option<usize> {
    let digits = |from: usize| {
        bytes[from..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count()
    };
    let mut at = usize::from(bytes.first() == Some(&b'-'));
    match bytes.get(at) {
        Some(b'0') => at += 1,
        Some(b'1'..=b'9') => at += digits(at),
        _ => return None,
    }
    if bytes.get(at) == Some(&b'.') && bytes.get(at + 1).is_some_and(u8::is_ascii_digit) {
        at += 1 + digits(at + 1);
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(at + 1), Some(b'+' | b'-')));
        let run = digits(at + 1 + sign);
        if run > 0 {
            at += 1 + sign + run;
        }
    }
    Some(at)
}

/// A JSON string as a sequence of Unicode code points, lone surrogates
/// included.
///
/// Stored as WTF-8: UTF-8 in which a lone surrogate takes the three-byte form
/// UTF-8 forbids. The loader joins an escaped surrogate pair into one code
/// point, as Python does, so a stored high surrogate is never followed by a
/// stored low one. Byte order is therefore code point order, which is the
/// order Python sorts `str` keys in.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct JsonString(Box<[u8]>);

impl JsonString {
    pub(crate) fn from_wtf8(bytes: Vec<u8>) -> Self {
        Self(bytes.into_boxed_slice())
    }

    /// The text, unless it holds a lone surrogate (which a `str` cannot).
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.0).ok()
    }

    /// The text with each lone surrogate replaced by U+FFFD, for messages and
    /// pointers only.
    pub fn to_string_lossy(&self) -> String {
        match self.as_str() {
            Some(text) => text.to_owned(),
            None => self
                .code_points()
                .map(|point| char::from_u32(point).unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect(),
        }
    }

    pub fn code_points(&self) -> CodePoints<'_> {
        CodePoints { bytes: &self.0 }
    }

    pub(crate) fn wtf8(&self) -> &[u8] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<&str> for JsonString {
    fn from(text: &str) -> Self {
        Self(text.as_bytes().into())
    }
}

impl PartialEq<str> for JsonString {
    fn eq(&self, other: &str) -> bool {
        &*self.0 == other.as_bytes()
    }
}

impl PartialEq<&str> for JsonString {
    fn eq(&self, other: &&str) -> bool {
        &*self.0 == other.as_bytes()
    }
}

impl fmt::Debug for JsonString {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.to_string_lossy(), formatter)
    }
}

/// The code points of a [`JsonString`].
pub struct CodePoints<'a> {
    bytes: &'a [u8],
}

impl Iterator for CodePoints<'_> {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        let (&first, rest) = self.bytes.split_first()?;
        let (width, initial) = match first {
            0x00..=0x7f => (1, u32::from(first)),
            0xc0..=0xdf => (2, u32::from(first & 0x1f)),
            0xe0..=0xef => (3, u32::from(first & 0x0f)),
            _ => (4, u32::from(first & 0x07)),
        };
        let point = rest[..width - 1]
            .iter()
            .fold(initial, |point, byte| (point << 6) | u32::from(byte & 0x3f));
        self.bytes = &self.bytes[width..];
        Some(point)
    }
}

/// Appends `point` to `bytes` in WTF-8 (UTF-8 that also encodes surrogates).
pub(crate) fn push_code_point(bytes: &mut Vec<u8>, point: u32) {
    // Truncating casts below keep only the bits each UTF-8 byte carries.
    match point {
        0..=0x7f => bytes.push(point as u8),
        0x80..=0x7ff => bytes.extend([0xc0 | (point >> 6) as u8, 0x80 | (point & 0x3f) as u8]),
        0x800..=0xffff => bytes.extend([
            0xe0 | (point >> 12) as u8,
            0x80 | ((point >> 6) & 0x3f) as u8,
            0x80 | (point & 0x3f) as u8,
        ]),
        _ => bytes.extend([
            0xf0 | (point >> 18) as u8,
            0x80 | ((point >> 12) & 0x3f) as u8,
            0x80 | ((point >> 6) & 0x3f) as u8,
            0x80 | (point & 0x3f) as u8,
        ]),
    }
}

/// A JSON object whose members keep their document order (Python `dict`
/// order, which only message text that renders a whole object depends on).
///
/// Invariant: keys are unique. The loader refuses a duplicate key, and
/// [`Object::insert`] replaces an existing member in place.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Object(Vec<(JsonString, Json)>);

impl Object {
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn from_unique(members: Vec<(JsonString, Json)>) -> Self {
        Self(members)
    }

    /// Sets `key`, keeping its position when it already exists, as a Python
    /// `dict` assignment does.
    pub fn insert(&mut self, key: &str, value: impl Into<Json>) -> &mut Self {
        let value = value.into();
        match self.0.iter_mut().find(|(name, _)| name == key) {
            Some((_, slot)) => *slot = value,
            None => self.0.push((JsonString::from(key), value)),
        }
        self
    }

    /// The same object without `key`.
    pub fn without(&self, key: &str) -> Self {
        Self(
            self.0
                .iter()
                .filter(|(name, _)| name != key)
                .cloned()
                .collect(),
        )
    }

    /// The member named `key`; `None` when absent.
    pub fn get(&self, key: &str) -> Option<&Json> {
        self.0
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// The member named `key`, mutably; `None` when absent.
    pub fn get_mut(&mut self, key: &str) -> Option<&mut Json> {
        self.0
            .iter_mut()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// Removes `key`, returning its value, as Python's `dict.pop` does; the
    /// other members keep their order.
    pub fn remove(&mut self, key: &str) -> Option<Json> {
        let index = self.0.iter().position(|(name, _)| name == key)?;
        Some(self.0.remove(index).1)
    }

    /// Keys in document order, for a string key without lone surrogates.
    pub fn keys(&self) -> impl Iterator<Item = &JsonString> {
        self.0.iter().map(|(key, _)| key)
    }

    /// Members in document order, mutably.
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (&JsonString, &mut Json)> {
        self.0.iter_mut().map(|(key, value)| (&*key, value))
    }

    /// Members in document order.
    pub fn iter(&self) -> impl Iterator<Item = (&JsonString, &Json)> {
        self.0.iter().map(|(key, value)| (key, value))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Members sorted by key code point, the order canonical text uses.
    pub fn sorted(&self) -> Vec<(&JsonString, &Json)> {
        let mut members: Vec<_> = self.iter().collect();
        members.sort_unstable_by(|left, right| left.0.cmp(right.0));
        members
    }
}

impl FromIterator<(String, Json)> for Object {
    fn from_iter<T: IntoIterator<Item = (String, Json)>>(members: T) -> Self {
        let mut object = Self::new();
        for (key, value) in members {
            object.insert(&key, value);
        }
        object
    }
}

/// `pointer` extended by one RFC 6901 reference token.
pub fn child_pointer(pointer: &str, token: &str) -> String {
    let mut extended = String::with_capacity(pointer.len() + token.len() + 1);
    extended.push_str(pointer);
    extended.push('/');
    for character in token.chars() {
        match character {
            '~' => extended.push_str("~0"),
            '/' => extended.push_str("~1"),
            other => extended.push(other),
        }
    }
    extended
}

/// `pointer` extended by an array index.
pub fn index_pointer(pointer: &str, index: usize) -> String {
    format!("{pointer}/{index}")
}
