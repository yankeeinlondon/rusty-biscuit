//! Rust tokens, only as fine as following routes and finding item macros
//! needs.

/// A token's place in the source is kept as a byte range and a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An identifier or keyword; a raw identifier keeps its `r#`.
    Ident,
    /// A string literal with its prefix and quotes.
    Str,
    /// A character, byte, number, or lifetime: never part of a route.
    Other,
    Punct,
    Open,
    Close,
}

#[derive(Debug, Clone, Copy)]
pub struct Token<'s> {
    pub kind: Kind,
    pub text: &'s str,
    pub line: usize,
    /// For a delimiter, the index of its partner.
    pub partner: usize,
}

impl Token<'_> {
    pub fn is(&self, text: &str) -> bool {
        !matches!(self.kind, Kind::Str | Kind::Other) && self.text == text
    }
}

/// Tokenize `source` and pair its delimiters. `Err` holds the line of an
/// unterminated literal or comment, or of an unbalanced delimiter.
pub fn tokenize(source: &str) -> Result<Vec<Token<'_>>, usize> {
    let bytes = source.as_bytes();
    let mut tokens: Vec<Token<'_>> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut line = 1;
    let mut at = 0;
    if source.starts_with('\u{feff}') {
        at = '\u{feff}'.len_utf8();
    }
    // A `#!` line is a shebang unless it starts an inner attribute.
    if source[at..].starts_with("#!") && !source[at + 2..].trim_start().starts_with('[') {
        at = end_of_line(bytes, at);
    }
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'\n' {
            line += 1;
            at += 1;
            continue;
        }
        if byte.is_ascii_whitespace() {
            at += 1;
            continue;
        }
        let start = at;
        let first_line = line;
        let kind = match byte {
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                at = end_of_line(bytes, at);
                continue;
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                at = block_comment(bytes, at).ok_or(line)?;
                line += lines(&bytes[start..at]);
                continue;
            }
            b'"' => {
                at = quoted(bytes, at, b'"').ok_or(line)?;
                Kind::Str
            }
            b'\'' => {
                at = character_or_lifetime(source, at).ok_or(line)?;
                Kind::Other
            }
            b'0'..=b'9' => {
                at = identifier_end(source, at);
                Kind::Other
            }
            b'(' | b'[' | b'{' => {
                at += 1;
                open.push(tokens.len());
                Kind::Open
            }
            b')' | b']' | b'}' => {
                at += 1;
                Kind::Close
            }
            b'_' | b'a'..=b'z' | b'A'..=b'Z' | 0x80.. => {
                at = identifier_end(source, at);
                if at == start {
                    // Not an identifier character, so not valid Rust here.
                    return Err(line);
                }
                match (&source[start..at], bytes.get(at)) {
                    ("b" | "c", Some(b'"')) => {
                        at = quoted(bytes, at, b'"').ok_or(line)?;
                        Kind::Str
                    }
                    ("b", Some(b'\'')) => {
                        at = quoted(bytes, at, b'\'').ok_or(line)?;
                        Kind::Other
                    }
                    ("r" | "br" | "cr", Some(b'"' | b'#')) => match raw_string(bytes, at) {
                        Some(end) => {
                            at = end.ok_or(line)?;
                            Kind::Str
                        }
                        None => {
                            at = identifier_end(source, at + 1);
                            Kind::Ident
                        }
                    },
                    _ => Kind::Ident,
                }
            }
            _ => {
                at += 1;
                Kind::Punct
            }
        };
        line += lines(&bytes[start..at]);
        let mut partner = 0;
        if kind == Kind::Close {
            partner = open.pop().ok_or(first_line)?;
            let expected = match tokens[partner].text {
                "(" => b')',
                "[" => b']',
                _ => b'}',
            };
            if byte != expected {
                return Err(first_line);
            }
            tokens[partner].partner = tokens.len();
        }
        tokens.push(Token { kind, text: &source[start..at], line: first_line, partner });
    }
    match open.pop() {
        Some(unclosed) => Err(tokens[unclosed].line),
        None => Ok(tokens),
    }
}

fn lines(bytes: &[u8]) -> usize {
    bytes.iter().filter(|&&byte| byte == b'\n').count()
}

fn end_of_line(bytes: &[u8], at: usize) -> usize {
    bytes[at..].iter().position(|&byte| byte == b'\n').map_or(bytes.len(), |length| at + length)
}

fn identifier_end(source: &str, at: usize) -> usize {
    source[at..].find(|c: char| !(c.is_alphanumeric() || c == '_')).map_or(source.len(), |length| at + length)
}

fn block_comment(bytes: &[u8], mut at: usize) -> Option<usize> {
    let mut depth = 0_usize;
    loop {
        match (bytes.get(at)?, bytes.get(at + 1)) {
            (b'/', Some(b'*')) => {
                depth += 1;
                at += 2;
            }
            (b'*', Some(b'/')) => {
                depth -= 1;
                at += 2;
                if depth == 0 {
                    return Some(at);
                }
            }
            _ => at += 1,
        }
    }
}

/// The end of a literal whose opening `quote` is at `at`.
fn quoted(bytes: &[u8], mut at: usize, quote: u8) -> Option<usize> {
    at += 1;
    loop {
        match *bytes.get(at)? {
            b'\\' => at += 2,
            byte => {
                at += 1;
                if byte == quote {
                    return Some(at);
                }
            }
        }
    }
}

/// The end of a raw string whose hashes or quote start at `at`; `None` when
/// this is a raw identifier, `Some(None)` when it is unterminated.
fn raw_string(bytes: &[u8], at: usize) -> Option<Option<usize>> {
    let hashes = bytes[at..].iter().take_while(|&&byte| byte == b'#').count();
    let mut at = at + hashes;
    if bytes.get(at) != Some(&b'"') {
        return None;
    }
    loop {
        at += 1;
        let Some(length) = bytes.get(at..).and_then(|rest| rest.iter().position(|&byte| byte == b'"')) else {
            return Some(None);
        };
        at += length;
        let closing = &bytes[at + 1..];
        if closing.len() >= hashes && closing[..hashes].iter().all(|&byte| byte == b'#') {
            return Some(Some(at + 1 + hashes));
        }
    }
}

fn character_or_lifetime(source: &str, at: usize) -> Option<usize> {
    let mut rest = source[at + 1..].chars();
    let first = rest.next()?;
    if first == '\\' || rest.next() == Some('\'') {
        return quoted(source.as_bytes(), at, b'\'');
    }
    let end = identifier_end(source, at + 1);
    (end > at + 1).then_some(end)
}

/// A string literal's value; `None` for a byte or C string, or an escape
/// Rust rejects.
pub(super) fn string_value(literal: &str) -> Option<String> {
    if let Some(raw) = literal.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        return Some(raw[hashes + 1..raw.len() - hashes - 1].to_owned());
    }
    let text = literal.strip_prefix('"')?.strip_suffix('"')?;
    let mut value = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            value.push(c);
            continue;
        }
        match chars.next()? {
            'n' => value.push('\n'),
            'r' => value.push('\r'),
            't' => value.push('\t'),
            '0' => value.push('\0'),
            '\n' => while chars.next_if(|c| c.is_whitespace()).is_some() {},
            c @ ('\\' | '"' | '\'') => value.push(c),
            // `\x` and `\u` never name a file here; treat them as unknown.
            _ => return None,
        }
    }
    Some(value)
}
