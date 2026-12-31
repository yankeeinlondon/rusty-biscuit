//! The strict loader: `schema.loads_strict` over strict UTF-8 decoding.
//!
//! Accepts and rejects what the Python accepts and rejects, with three
//! deliberate bounds: a float lexeme that overflows a double is refused as
//! `nonfinite-number` (Python loads `inf`), nesting deeper than [`MAX_DEPTH`]
//! is refused as `syntax` (Python allows about 10,000 levels), and input over
//! the caller's byte limit is refused as `document-too-large` before parsing.
//! An integer of more than [`MAX_INTEGER_DIGITS`] digits is refused as
//! `syntax`, where Python 3.12's integer-conversion limit also refuses it.
//!
//! The parser keeps an explicit stack, so the nesting limit, not the thread's
//! stack size, bounds what it can read.

use super::Problem;
use super::python::repr_string;
use super::value::{
    Json, JsonString, Number, Object, child_pointer, index_pointer, number_length, push_code_point,
};

/// Deepest nesting the loader reads. Evidence documents nest fewer than ten
/// levels.
pub const MAX_DEPTH: usize = 1000;

/// CPython's default `sys.get_int_max_str_digits()`; `json.loads` raises past
/// it.
pub const MAX_INTEGER_DIGITS: usize = 4300;

/// Every code a loader problem carries. The first seven are the names the
/// TypeScript port used; `document-too-large` is this client's byte bound.
pub const LOADER_PROBLEM_CODES: &[&str] = &[
    "invalid-utf8",
    "byte-order-mark",
    "empty-document",
    "syntax",
    "duplicate-key",
    "nonfinite-number",
    "trailing-content",
    "document-too-large",
];

/// Parses exactly one JSON document of at most `max_bytes` bytes.
///
/// # Errors
///
/// One located [`Problem`] whose code is one of [`LOADER_PROBLEM_CODES`]:
/// invalid UTF-8, a byte order mark, blank input, a duplicate key at any
/// depth, `NaN`/`Infinity` or an overflowing float, anything after the
/// document (including a second document), and every JSON syntax error,
/// comments and trailing commas included.
pub fn load_strict(bytes: &[u8], max_bytes: usize) -> Result<Json, Problem> {
    if bytes.len() > max_bytes {
        return Err(Problem::new(
            "document-too-large",
            "",
            format!(
                "the document is {} bytes, over the {max_bytes}-byte limit",
                bytes.len()
            ),
        ));
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Err(Problem::new(
            "invalid-utf8",
            "",
            "the document is not valid UTF-8".to_owned(),
        ));
    };
    if text.starts_with('\u{feff}') {
        return Err(Problem::new(
            "byte-order-mark",
            "",
            "the document starts with a UTF-8 byte order mark".to_owned(),
        ));
    }
    Parser {
        text,
        position: 0,
        stack: Vec::new(),
    }
    .document()
}

enum Frame {
    /// `reading` is true while an element is being parsed, so a problem
    /// inside it is located at its index.
    Array { items: Vec<Json>, reading: bool },
    /// `key` is the member whose value is being read.
    Object {
        members: Vec<(JsonString, Json)>,
        key: Option<JsonString>,
    },
}

struct Parser<'a> {
    text: &'a str,
    position: usize,
    stack: Vec<Frame>,
}

/// Where a value starts: a finished scalar or empty container, or an opened
/// container that later input completes.
enum Start {
    Value(Json),
    Opened,
}

impl Parser<'_> {
    fn bytes(&self) -> &[u8] {
        self.text.as_bytes()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes().get(self.position).copied()
    }

    fn document(mut self) -> Result<Json, Problem> {
        self.skip_whitespace();
        if self.position == self.text.len() {
            return Err(Problem::new(
                "empty-document",
                "",
                "the document is empty or only whitespace".to_owned(),
            ));
        }
        let value = self.value()?;
        self.skip_whitespace();
        if self.position != self.text.len() {
            return Err(Problem::new(
                "trailing-content",
                "",
                format!("content follows the document at {}", self.at()),
            ));
        }
        Ok(value)
    }

    fn value(&mut self) -> Result<Json, Problem> {
        'value: loop {
            let mut finished = match self.start()? {
                Start::Value(value) => value,
                Start::Opened => continue 'value,
            };
            loop {
                self.skip_whitespace();
                let next = self.peek();
                let Some(frame) = self.stack.last_mut() else {
                    return Ok(finished);
                };
                let close = match frame {
                    Frame::Array { items, reading } => {
                        items.push(finished);
                        *reading = false;
                        b']'
                    }
                    Frame::Object { members, key } => {
                        if let Some(key) = key.take() {
                            members.push((key, finished));
                        }
                        b'}'
                    }
                };
                match next {
                    Some(b',') => {
                        self.position += 1;
                        match self.stack.last_mut() {
                            Some(Frame::Array { reading, .. }) => *reading = true,
                            _ => self.member_key()?,
                        }
                        continue 'value;
                    }
                    Some(byte) if byte == close => {
                        self.position += 1;
                        finished = match self.stack.pop() {
                            Some(Frame::Array { items, .. }) => Json::Array(items),
                            Some(Frame::Object { members, .. }) => self.close_object(members)?,
                            None => unreachable!("a frame was just read"),
                        };
                    }
                    _ => return Err(self.syntax("expecting ',' delimiter")),
                }
            }
        }
    }

    fn start(&mut self) -> Result<Start, Problem> {
        self.skip_whitespace();
        let rest = &self.text[self.position..];
        let value = match self.peek() {
            Some(b'{') => {
                self.open()?;
                self.skip_whitespace();
                if self.peek() == Some(b'}') {
                    self.position += 1;
                    return Ok(Start::Value(Json::Object(Object::new())));
                }
                self.stack.push(Frame::Object {
                    members: Vec::new(),
                    key: None,
                });
                self.member_key()?;
                return Ok(Start::Opened);
            }
            Some(b'[') => {
                self.open()?;
                self.skip_whitespace();
                if self.peek() == Some(b']') {
                    self.position += 1;
                    return Ok(Start::Value(Json::Array(Vec::new())));
                }
                self.stack.push(Frame::Array {
                    items: Vec::new(),
                    reading: true,
                });
                return Ok(Start::Opened);
            }
            Some(b'"') => Json::String(self.string()?),
            Some(b't') if rest.starts_with("true") => self.literal(4, Json::Bool(true)),
            Some(b'f') if rest.starts_with("false") => self.literal(5, Json::Bool(false)),
            Some(b'n') if rest.starts_with("null") => self.literal(4, Json::Null),
            Some(b'N') if rest.starts_with("NaN") => {
                return Err(self.nonfinite("NaN is not a JSON number"));
            }
            Some(b'I') if rest.starts_with("Infinity") => {
                return Err(self.nonfinite("Infinity is not a JSON number"));
            }
            Some(b'-') if rest.starts_with("-Infinity") => {
                return Err(self.nonfinite("-Infinity is not a JSON number"));
            }
            Some(b'-' | b'0'..=b'9') => self.number()?,
            _ => return Err(self.syntax("expecting a value")),
        };
        Ok(Start::Value(value))
    }

    /// Checks the depth a new container would reach and consumes its bracket.
    fn open(&mut self) -> Result<(), Problem> {
        if self.stack.len() + 1 > MAX_DEPTH {
            return Err(self.syntax(&format!(
                "the document nests deeper than {MAX_DEPTH} levels"
            )));
        }
        self.position += 1;
        Ok(())
    }

    /// Reads `"key":` into the innermost object frame.
    fn member_key(&mut self) -> Result<(), Problem> {
        self.skip_whitespace();
        if self.peek() != Some(b'"') {
            return Err(self.syntax("expecting a property name enclosed in double quotes"));
        }
        let name = self.string()?;
        if let Some(Frame::Object { key, .. }) = self.stack.last_mut() {
            *key = Some(name);
        }
        self.skip_whitespace();
        if self.peek() != Some(b':') {
            return Err(self.syntax("expecting ':' delimiter"));
        }
        self.position += 1;
        Ok(())
    }

    /// Python's `object_pairs_hook` sees the pairs only once the object
    /// closes, so an error inside a later member is reported before a
    /// duplicate; the duplicate reported is the first pair whose key was
    /// already seen.
    fn close_object(&self, members: Vec<(JsonString, Json)>) -> Result<Json, Problem> {
        let mut order: Vec<usize> = (0..members.len()).collect();
        order.sort_by(|&left, &right| {
            members[left]
                .0
                .cmp(&members[right].0)
                .then(left.cmp(&right))
        });
        let duplicate = order
            .windows(2)
            .filter(|pair| members[pair[0]].0 == members[pair[1]].0)
            .map(|pair| pair[1])
            .min();
        if let Some(index) = duplicate {
            let key = &members[index].0;
            return Err(Problem::new(
                "duplicate-key",
                &child_pointer(&self.pointer(), &key.to_string_lossy()),
                format!("duplicate key {}", repr_string(key)),
            ));
        }
        Ok(Json::Object(Object::from_unique(members)))
    }

    fn string(&mut self) -> Result<JsonString, Problem> {
        self.position += 1;
        let mut result = Vec::new();
        loop {
            let start = self.position;
            let run = self.bytes()[start..]
                .iter()
                .take_while(|&&byte| byte != b'"' && byte != b'\\' && byte >= 0x20)
                .count();
            result.extend_from_slice(&self.bytes()[start..start + run]);
            self.position += run;
            match self.peek() {
                None => return Err(self.syntax("unterminated string")),
                Some(b'"') => {
                    self.position += 1;
                    return Ok(JsonString::from_wtf8(result));
                }
                Some(b'\\') => self.escape(&mut result)?,
                Some(_) => return Err(self.syntax("invalid control character in a string")),
            }
        }
    }

    fn escape(&mut self, result: &mut Vec<u8>) -> Result<(), Problem> {
        let simple = match self.bytes().get(self.position + 1) {
            Some(b'"') => b'"',
            Some(b'\\') => b'\\',
            Some(b'/') => b'/',
            Some(b'b') => 0x08,
            Some(b'f') => 0x0c,
            Some(b'n') => b'\n',
            Some(b'r') => b'\r',
            Some(b't') => b'\t',
            Some(b'u') => {
                let mut point = self.hex4(self.position + 2)?;
                self.position += 6;
                // Adjacent escapes forming a surrogate pair become one astral
                // code point, as in Python; a lone surrogate is kept.
                if (0xd800..=0xdbff).contains(&point)
                    && self.text[self.position..].starts_with("\\u")
                {
                    let low = self.hex4(self.position + 2)?;
                    if (0xdc00..=0xdfff).contains(&low) {
                        point = 0x10000 + (((point - 0xd800) << 10) | (low - 0xdc00));
                        self.position += 6;
                    }
                }
                push_code_point(result, point);
                return Ok(());
            }
            _ => return Err(self.syntax("invalid escape")),
        };
        result.push(simple);
        self.position += 2;
        Ok(())
    }

    fn hex4(&self, from: usize) -> Result<u32, Problem> {
        self.text
            .get(from..from + 4)
            .filter(|digits| digits.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .ok_or_else(|| self.syntax("invalid \\uXXXX escape"))
    }

    fn number(&mut self) -> Result<Json, Problem> {
        let Some(length) = number_length(&self.bytes()[self.position..]) else {
            return Err(self.syntax("expecting a value"));
        };
        let number = Number::from_valid(&self.text[self.position..self.position + length]);
        if number.is_integer() {
            let digits = length - usize::from(number.lexeme().starts_with('-'));
            if digits > MAX_INTEGER_DIGITS {
                return Err(self.syntax(&format!(
                    "an integer of {digits} digits exceeds the {MAX_INTEGER_DIGITS}-digit limit"
                )));
            }
        } else if number.as_f64().is_infinite() {
            return Err(self.nonfinite(&format!(
                "{} overflows a double at {}",
                number.lexeme(),
                self.at()
            )));
        }
        self.position += length;
        Ok(Json::Number(number))
    }

    fn literal(&mut self, length: usize, value: Json) -> Json {
        self.position += length;
        value
    }

    fn skip_whitespace(&mut self) {
        let run = self.bytes()[self.position..]
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
            .count();
        self.position += run;
    }

    /// The pointer of the value being read.
    fn pointer(&self) -> String {
        let mut pointer = String::new();
        for frame in &self.stack {
            match frame {
                Frame::Array {
                    items,
                    reading: true,
                } => pointer = index_pointer(&pointer, items.len()),
                Frame::Object { key: Some(key), .. } => {
                    pointer = child_pointer(&pointer, &key.to_string_lossy())
                }
                _ => return pointer,
            }
        }
        pointer
    }

    /// `line L column C` in code points, as Python's `JSONDecodeError` counts.
    fn at(&self) -> String {
        let before = &self.text[..self.position];
        let line = before.matches('\n').count() + 1;
        let column = match before.rfind('\n') {
            Some(newline) => before[newline + 1..].chars().count() + 1,
            None => before.chars().count() + 1,
        };
        format!("line {line} column {column}")
    }

    fn syntax(&self, message: &str) -> Problem {
        Problem::new(
            "syntax",
            &self.pointer(),
            format!("{message} at {}", self.at()),
        )
    }

    fn nonfinite(&self, message: &str) -> Problem {
        Problem::new("nonfinite-number", &self.pointer(), message.to_owned())
    }
}
