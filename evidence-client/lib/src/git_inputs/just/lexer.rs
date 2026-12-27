//! Tokens of a Just file outside recipe bodies, and of the `{{ … }}`
//! expressions inside them.
//!
//! The grammar is `just` 1.59's lexer. Body text is not tokenized here:
//! [`super::parse`] walks bodies itself and calls [`Lexer::token`] only
//! inside an interpolation.

use super::model::Problem;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Identifier,
    /// A complete `'…'`, `"…"`, or triple-quoted string.
    Str,
    Backtick,
    /// `f"…{{`, `}}…{{`, and `}}…"`: a format string's text around its
    /// expressions, whose own tokens lie between them. A format string
    /// without expressions is a lone [`Kind::FormatEnd`].
    FormatStart,
    FormatContinue,
    FormatEnd,
    Comment,
    /// Punctuation; compare the token's text.
    Symbol,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Token<'s> {
    pub kind: Kind,
    pub text: &'s str,
    pub start: usize,
    pub line: usize,
}

impl Token<'_> {
    pub fn end(&self) -> usize {
        self.start + self.text.len()
    }

    pub fn is(&self, symbol: &str) -> bool {
        self.kind == Kind::Symbol && self.text == symbol
    }

    pub fn is_word(&self, word: &str) -> bool {
        self.kind == Kind::Identifier && self.text == word
    }
}

/// Longest first, so `&&` is never read as two tokens.
const SYMBOLS: &[&str] = &[
    "&&", "||", "::", ":=", "==", "=~", "!=", "!~", "++", ":", "=", "!", "+", "$", "*", ",", "/", "?", "@", "(", ")",
    "[", "]", "{", "}",
];

/// The delimiter a string or backtick at the start of `text` opens with.
pub(super) fn delimiter(text: &str) -> Option<&'static str> {
    ["```", "\"\"\"", "'''", "`", "\"", "'"].into_iter().find(|delimiter| text.starts_with(delimiter))
}

pub(super) struct Lexer<'s> {
    pub path: &'s str,
    pub source: &'s str,
    pub position: usize,
    pub line: usize,
    /// Open `(`, `[`, `{`, and `f` for a format string's `{{`.
    open: Vec<char>,
}

impl<'s> Lexer<'s> {
    pub fn new(path: &'s str, source: &'s str) -> Self {
        let position = if source.starts_with('\u{feff}') { '\u{feff}'.len_utf8() } else { 0 };
        Self { path, source, position, line: 1, open: Vec::new() }
    }

    pub fn rest(&self) -> &'s str {
        &self.source[self.position..]
    }

    pub fn at_end(&self) -> bool {
        self.position == self.source.len()
    }

    /// Whether a line end here ends the logical line.
    pub fn nested(&self) -> bool {
        !self.open.is_empty()
    }

    pub fn problem(&self, line: usize, message: impl Into<String>) -> Problem {
        Problem { path: self.path.to_owned(), line, message: message.into() }
    }

    pub fn advance(&mut self, bytes: usize) -> &'s str {
        let text = &self.rest()[..bytes];
        self.line += text.matches('\n').count();
        self.position += bytes;
        text
    }

    /// Consume one line end, if the cursor is at one.
    pub fn line_end(&mut self) -> bool {
        let length = if self.rest().starts_with("\r\n") {
            2
        } else if self.rest().starts_with('\n') {
            1
        } else {
            return false;
        };
        self.advance(length);
        true
    }

    /// Skip blanks, escaped line ends, and (inside delimiters) line ends.
    pub fn skip_blank(&mut self, line_ends: bool) {
        loop {
            let rest = self.rest();
            if rest.starts_with([' ', '\t']) {
                self.advance(1);
            } else if rest.starts_with("\\\n") {
                self.advance(2);
            } else if rest.starts_with("\\\r\n") {
                self.advance(3);
            } else if !((line_ends || self.nested()) && self.line_end()) {
                return;
            }
        }
    }

    /// Lex one token into `out`; a format string adds all of its parts.
    /// The cursor must be at a token, never at a blank or a line end.
    pub fn token(&mut self, out: &mut Vec<Token<'s>>) -> Result<(), Problem> {
        let rest = self.rest();
        let first = rest.chars().next().ok_or_else(|| self.problem(self.line, "unexpected end of file"))?;
        if first.is_ascii_alphabetic() || first == '_' {
            let length = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
                .unwrap_or(rest.len());
            self.push(out, Kind::Identifier, length);
        } else if first == '#' {
            if self.nested() {
                return Err(self.problem(self.line, "comment inside delimiters"));
            }
            let length = rest.find('\n').map_or(rest.len(), |end| rest[..end].trim_end_matches('\r').len());
            self.push(out, Kind::Comment, length);
        } else if let Some(delimiter) = delimiter(rest) {
            let format = delimiter.as_bytes()[0] != b'`'
                && out.last().is_some_and(|last| last.is_word("f") && last.end() == self.position);
            self.string(out, delimiter, format)?;
        } else if let Some(symbol) = SYMBOLS.iter().find(|symbol| rest.starts_with(**symbol)) {
            match *symbol {
                "(" | "[" | "{" => self.open.push(first),
                ")" => self.close('(')?,
                "]" => self.close('[')?,
                "}" => self.close('{')?,
                _ => {}
            }
            self.push(out, Kind::Symbol, symbol.len());
        } else {
            return Err(self.problem(self.line, format!("unexpected character {first:?}")));
        }
        Ok(())
    }

    fn push(&mut self, out: &mut Vec<Token<'s>>, kind: Kind, length: usize) {
        let (start, line) = (self.position, self.line);
        let text = self.advance(length);
        out.push(Token { kind, text, start, line });
    }

    fn close(&mut self, open: char) -> Result<(), Problem> {
        if self.open.pop() == Some(open) {
            Ok(())
        } else {
            Err(self.problem(self.line, "mismatched closing delimiter"))
        }
    }

    fn string(&mut self, out: &mut Vec<Token<'s>>, delimiter: &str, format: bool) -> Result<(), Problem> {
        let opened = self.line;
        let mut offset = delimiter.len();
        let mut continuing = false;
        loop {
            let (end, expression) = self
                .string_end(offset, delimiter, format)
                .ok_or_else(|| self.problem(opened, "unterminated string or backtick"))?;
            if !expression {
                let kind = match (format, delimiter.as_bytes()[0]) {
                    (true, _) => Kind::FormatEnd,
                    (false, b'`') => Kind::Backtick,
                    (false, _) => Kind::Str,
                };
                self.push(out, kind, end + delimiter.len());
                return Ok(());
            }
            self.push(out, if continuing { Kind::FormatContinue } else { Kind::FormatStart }, end + 2);
            continuing = true;
            self.open.push('f');
            let depth = self.open.len();
            loop {
                self.skip_blank(true);
                if self.open.len() == depth && self.rest().starts_with("}}") {
                    break;
                }
                self.token(out)?;
            }
            self.open.pop();
            offset = 2;
        }
    }

    /// Where the string text starting `from` bytes past the cursor stops, and
    /// whether a format string's `{{` stopped it.
    fn string_end(&self, from: usize, delimiter: &str, format: bool) -> Option<(usize, bool)> {
        let rest = self.rest();
        let mut at = from;
        while at < rest.len() {
            let here = &rest[at..];
            if delimiter.starts_with('"') && here.starts_with('\\') {
                at += 1 + here[1..].chars().next()?.len_utf8();
            } else if format && here.starts_with("{{{{") {
                at += 4;
            } else if format && here.starts_with("{{") {
                return Some((at, true));
            } else if here.starts_with(delimiter) {
                return Some((at, false));
            } else {
                at += here.chars().next()?.len_utf8();
            }
        }
        None
    }
}
