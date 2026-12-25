//! Tokenizer for the text inside `{{ … }}`.
//!
//! [`Lexer`] turns one expression's source into [`Token`]s for the
//! [parser](super::parser). Finding where expressions sit in a document is
//! [`scan`](super::scan)'s job (or the host's, when it must skip Markdown
//! code blocks).
//!
//! ## Examples
//!
//! ```
//! use simplified_schema::expression::lexer::{Lexer, Token};
//!
//! let mut lexer = Lexer::new("name || \"unknown\"");
//! let tokens = lexer.tokenize_all().unwrap();
//!
//! assert!(matches!(&tokens[0], Token::Variable(v) if v == "name"));
//! assert!(matches!(&tokens[1], Token::Pipe));
//! assert!(matches!(&tokens[2], Token::StringLiteral(s) if s == "unknown"));
//! ```

use crate::span::Spanned;
use std::fmt;

/// Token types for interpolation expressions.
#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    /// A variable reference (e.g., `foo`, `user.name`).
    ///
    /// Dotted paths are kept as single tokens for simpler AST representation.
    Variable(String),

    /// The `||` logical OR operator.
    Pipe,

    /// The question mark `?` for ternary condition.
    Question,

    /// The colon `:` for ternary else branch.
    Colon,

    /// Left parenthesis `(`.
    LParen,

    /// Right parenthesis `)`.
    RParen,

    /// Comma `,` for function arguments.
    Comma,

    /// Postfix dot `.` used between a non-identifier base and a member name.
    ///
    /// Plain dotted identifier paths (`foo.bar.baz`) are folded into a single
    /// [`Token::Variable`] by the lexer; this token is only emitted when a
    /// `.` cannot be absorbed into a variable, such as after `]` or `)`.
    Dot,

    /// Three adjacent dots, `...`, which only an object literal accepts, at
    /// the start of an entry (object spread).
    Ellipsis,

    /// Left bracket `[`.
    LBracket,

    /// Right bracket `]`.
    RBracket,

    /// Left brace `{`.
    LBrace,

    /// Right brace `}`.
    RBrace,

    /// Arithmetic plus `+`.
    Plus,

    /// Arithmetic minus / unary minus `-`.
    Minus,

    /// A callback arrow, `=>` or `->`. The two spellings are identical; the
    /// token span records which was authored. Only callback parsing accepts it.
    Arrow,

    /// Arithmetic multiplication `*`.
    Star,

    /// Arithmetic division `/`.
    Slash,

    /// Arithmetic remainder `%`.
    Percent,

    /// A string literal (content without quotes).
    StringLiteral(String),

    /// A numeric literal.
    NumberLiteral(f64),

    /// A boolean literal: `true` or `false`.
    BoolLiteral(bool),

    /// A comparison operator.
    CompOp(ComparisonOp),

    /// Unary logical not `!`.
    Bang,

    /// Logical AND `&&`.
    AndAnd,

    /// End of input.
    Eof,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Variable(name) => write!(f, "{}", name),
            Token::Pipe => write!(f, "|"),
            Token::Question => write!(f, "?"),
            Token::Colon => write!(f, ":"),
            Token::LParen => write!(f, "("),
            Token::RParen => write!(f, ")"),
            Token::Comma => write!(f, ","),
            Token::Dot => write!(f, "."),
            Token::Ellipsis => write!(f, "..."),
            Token::LBracket => write!(f, "["),
            Token::RBracket => write!(f, "]"),
            Token::LBrace => write!(f, "{{"),
            Token::RBrace => write!(f, "}}"),
            Token::Plus => write!(f, "+"),
            Token::Minus => write!(f, "-"),
            Token::Arrow => write!(f, "=>"),
            Token::Star => write!(f, "*"),
            Token::Slash => write!(f, "/"),
            Token::Percent => write!(f, "%"),
            Token::StringLiteral(s) => write!(f, "\"{}\"", s),
            Token::NumberLiteral(n) => write!(f, "{}", n),
            Token::BoolLiteral(b) => write!(f, "{}", b),
            Token::CompOp(op) => write!(f, "{}", op),
            Token::Bang => write!(f, "!"),
            Token::AndAnd => write!(f, "&&"),
            Token::Eof => write!(f, "<EOF>"),
        }
    }
}

/// Comparison operators supported in interpolation expressions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComparisonOp {
    /// Equal `==`
    Equal,
    /// Not equal `!=`
    NotEqual,
    /// Greater than `>`
    GreaterThan,
    /// Greater than or equal `>=`
    GreaterThanOrEqual,
    /// Less than `<`
    LessThan,
    /// Less than or equal `<=`
    LessThanOrEqual,
}

impl fmt::Display for ComparisonOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ComparisonOp::Equal => write!(f, "=="),
            ComparisonOp::NotEqual => write!(f, "!="),
            ComparisonOp::GreaterThan => write!(f, ">"),
            ComparisonOp::GreaterThanOrEqual => write!(f, ">="),
            ComparisonOp::LessThan => write!(f, "<"),
            ComparisonOp::LessThanOrEqual => write!(f, "<="),
        }
    }
}

/// Which syntax rule an expression broke. [`token`](Self::token) is the
/// `failure` fact of an `expression/malformed` event, whose template words the
/// explanation; adding a rule means adding its token to that template.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxRule {
    /// A token other than the one the grammar needs at this point.
    UnexpectedToken,
    /// The expression stops where the grammar needs more.
    UnexpectedEnd,
    /// A character no token starts with.
    UnexpectedCharacter,
    /// A single `|` where only `||` exists.
    BarePipe,
    /// A single `=` where only `==` and `=>` exist.
    BareEquals,
    /// A quoted string with no closing quote.
    UnterminatedString,
    /// A numeric literal the number grammar refuses.
    InvalidNumber,
    /// `items.0` in place of `items[0]`.
    NumericDotAccess,
    /// `...` inside an array literal.
    ArraySpread,
    /// A comma before a closing `]` or `}`.
    TrailingComma,
    /// An object literal that writes one key twice.
    DuplicateObjectKey,
    /// A callback parameter that is not one identifier or a field list.
    CallbackParameter,
    /// A `{}` field pattern naming no field.
    EmptyFieldPattern,
    /// A field pattern using an alias, rest, default, dotted name, or
    /// trailing comma.
    UnsupportedPattern,
    /// A field pattern that names one field twice.
    DuplicatePatternField,
}

impl SyntaxRule {
    /// The rule's snake_case event token.
    pub fn token(self) -> &'static str {
        match self {
            Self::UnexpectedToken => "unexpected_token",
            Self::UnexpectedEnd => "unexpected_end",
            Self::UnexpectedCharacter => "unexpected_character",
            Self::BarePipe => "bare_pipe",
            Self::BareEquals => "bare_equals",
            Self::UnterminatedString => "unterminated_string",
            Self::InvalidNumber => "invalid_number",
            Self::NumericDotAccess => "numeric_dot_access",
            Self::ArraySpread => "array_spread",
            Self::TrailingComma => "trailing_comma",
            Self::DuplicateObjectKey => "duplicate_object_key",
            Self::CallbackParameter => "callback_parameter",
            Self::EmptyFieldPattern => "empty_field_pattern",
            Self::UnsupportedPattern => "unsupported_pattern",
            Self::DuplicatePatternField => "duplicate_pattern_field",
        }
    }
}

/// The typed form of a syntax error: the rule and what the grammar needed
/// and met. The error's `message` stays the native wording; an event sends
/// these facts instead of it. Boxed so the errors that carry one stay small.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxFailure(Box<SyntaxFacts>);

impl std::ops::Deref for SyntaxFailure {
    type Target = SyntaxFacts;
    fn deref(&self) -> &SyntaxFacts { &self.0 }
}

impl std::ops::DerefMut for SyntaxFailure {
    fn deref_mut(&mut self) -> &mut SyntaxFacts { &mut self.0 }
}

/// The rule and operands of a [`SyntaxFailure`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxFacts {
    /// The rule that was broken.
    pub rule: SyntaxRule,
    /// What the grammar needed here, as the parser names it (`')'`,
    /// `expression`).
    pub expected: Option<String>,
    /// The token, character, literal, or name the rule refused, as written.
    pub found: Option<String>,
    /// Whether the failure concerns inline callback syntax or placement.
    pub invalid_callback: bool,
}

impl SyntaxFailure {
    /// A failure with no operands.
    pub fn of(rule: SyntaxRule) -> Self {
        Self(Box::new(SyntaxFacts { rule, expected: None, found: None, invalid_callback: false }))
    }

    /// The same failure naming what it refused.
    pub fn found(mut self, found: impl Into<String>) -> Self {
        self.found = Some(found.into());
        self
    }

    /// The same failure naming what the grammar needed.
    pub fn expected(mut self, expected: impl Into<String>) -> Self {
        self.expected = Some(expected.into());
        self
    }
}

/// Error that can occur during lexing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexerError {
    /// Human-readable error message.
    pub message: String,

    /// Byte position in the input where the error occurred.
    pub position: usize,

    /// The rule the input broke and its operands.
    pub failure: SyntaxFailure,
}

impl fmt::Display for LexerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at position {}", self.message, self.position)
    }
}

impl std::error::Error for LexerError {}

impl LexerError {
    /// Creates a new lexer error.
    fn new(message: impl Into<String>, position: usize, failure: SyntaxFailure) -> Self {
        Self {
            message: message.into(),
            position,
            failure,
        }
    }
}

/// Lexer for interpolation expression content.
///
/// Tokenizes the content between `{{` and `}}` into a stream of tokens.
///
/// ## Examples
///
/// ```
/// use simplified_schema::expression::{Lexer, Token, ComparisonOp};
///
/// let mut lexer = Lexer::new("count > 0 ? \"yes\" : \"no\"");
/// let tokens = lexer.tokenize_all().unwrap();
///
/// assert!(matches!(&tokens[0], Token::Variable(v) if v == "count"));
/// assert!(matches!(&tokens[1], Token::CompOp(ComparisonOp::GreaterThan)));
/// assert!(matches!(&tokens[2], Token::NumberLiteral(n) if *n == 0.0));
/// assert!(matches!(&tokens[3], Token::Question));
/// assert!(matches!(&tokens[4], Token::StringLiteral(s) if s == "yes"));
/// assert!(matches!(&tokens[5], Token::Colon));
/// assert!(matches!(&tokens[6], Token::StringLiteral(s) if s == "no"));
/// assert!(matches!(&tokens[7], Token::Eof));
/// ```
pub struct Lexer<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    /// Creates a new lexer for the given expression content.
    ///
    /// The input should be the content between `{{` and `}}`, not including
    /// the delimiters themselves.
    pub fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    /// Returns the next token from the input.
    ///
    /// Returns `Token::Eof` when the input is exhausted.
    ///
    /// ## Errors
    ///
    /// Returns an error for invalid syntax, such as unterminated strings.
    pub fn next_token(&mut self) -> Result<Token, LexerError> {
        self.skip_whitespace();

        if self.pos >= self.input.len() {
            return Ok(Token::Eof);
        }

        let start_pos = self.pos;
        let ch = self.current_char().unwrap();

        match ch {
            '|' => {
                self.advance();
                if self.current_char() == Some('|') {
                    self.advance();
                    Ok(Token::Pipe)
                } else {
                    Err(LexerError::new("Unexpected '|'. Use '||'.", start_pos, SyntaxFailure::of(SyntaxRule::BarePipe)))
                }
            }
            '&' => {
                self.advance();
                if self.current_char() == Some('&') {
                    self.advance();
                    Ok(Token::AndAnd)
                } else {
                    Err(LexerError::new("Unexpected character: '&'", start_pos, SyntaxFailure::of(SyntaxRule::UnexpectedCharacter).found("&")))
                }
            }
            '?' => {
                self.advance();
                Ok(Token::Question)
            }
            ':' => {
                self.advance();
                Ok(Token::Colon)
            }
            '(' => {
                self.advance();
                Ok(Token::LParen)
            }
            ')' => {
                self.advance();
                Ok(Token::RParen)
            }
            ',' => {
                self.advance();
                Ok(Token::Comma)
            }
            '.' => {
                if self.input[self.pos..].starts_with("...") {
                    self.pos += 3;
                    return Ok(Token::Ellipsis);
                }
                self.advance();
                Ok(Token::Dot)
            }
            '[' => {
                self.advance();
                Ok(Token::LBracket)
            }
            ']' => {
                self.advance();
                Ok(Token::RBracket)
            }
            '{' => {
                self.advance();
                Ok(Token::LBrace)
            }
            '}' => {
                self.advance();
                Ok(Token::RBrace)
            }
            '+' => {
                self.advance();
                Ok(Token::Plus)
            }
            '-' => {
                self.advance();
                // `->` is a callback arrow. Previously `-` followed by `>` could
                // never parse (a binary operand cannot start with `>`), so no
                // valid expression changes meaning.
                if self.current_char() == Some('>') {
                    self.advance();
                    Ok(Token::Arrow)
                } else {
                    Ok(Token::Minus)
                }
            }
            '*' => {
                self.advance();
                Ok(Token::Star)
            }
            '/' => {
                self.advance();
                Ok(Token::Slash)
            }
            '%' => {
                self.advance();
                Ok(Token::Percent)
            }
            '"' | '\'' => self.read_string(ch),
            '=' => {
                self.advance();
                if self.current_char() == Some('=') {
                    self.advance();
                    Ok(Token::CompOp(ComparisonOp::Equal))
                } else if self.current_char() == Some('>') {
                    self.advance();
                    Ok(Token::Arrow)
                } else {
                    Err(LexerError::new(
                        "Expected '=' after '=' for equality operator",
                        start_pos,
                        SyntaxFailure::of(SyntaxRule::BareEquals),
                    ))
                }
            }
            '!' => {
                self.advance();
                if self.current_char() == Some('=') {
                    self.advance();
                    Ok(Token::CompOp(ComparisonOp::NotEqual))
                } else {
                    Ok(Token::Bang)
                }
            }
            '>' => {
                self.advance();
                if self.current_char() == Some('=') {
                    self.advance();
                    Ok(Token::CompOp(ComparisonOp::GreaterThanOrEqual))
                } else {
                    Ok(Token::CompOp(ComparisonOp::GreaterThan))
                }
            }
            '<' => {
                self.advance();
                if self.current_char() == Some('=') {
                    self.advance();
                    Ok(Token::CompOp(ComparisonOp::LessThanOrEqual))
                } else {
                    Ok(Token::CompOp(ComparisonOp::LessThan))
                }
            }
            _ if ch.is_ascii_digit() => self.read_number(),
            _ if is_identifier_start(ch) => self.read_variable(),
            _ => Err(LexerError::new(
                format!("Unexpected character: '{}'", ch),
                start_pos,
                SyntaxFailure::of(SyntaxRule::UnexpectedCharacter).found(ch),
            )),
        }
    }

    /// Tokenizes all remaining input into a vector of tokens.
    ///
    /// The returned vector always ends with `Token::Eof`.
    ///
    /// ## Errors
    ///
    /// Returns the first error encountered during tokenization.
    pub fn tokenize_all(&mut self) -> Result<Vec<Token>, LexerError> {
        let mut tokens = Vec::new();

        loop {
            let token = self.next_token()?;
            let is_eof = matches!(token, Token::Eof);
            tokens.push(token);
            if is_eof {
                break;
            }
        }

        Ok(tokens)
    }

    /// Returns the current character without advancing.
    fn current_char(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    /// Returns the next character without advancing.
    fn peek_char(&self) -> Option<char> {
        let mut chars = self.input[self.pos..].chars();
        chars.next();
        chars.next()
    }

    /// Advances the position by one character.
    fn advance(&mut self) {
        if let Some(ch) = self.current_char() {
            self.pos += ch.len_utf8();
        }
    }

    /// Skips whitespace characters.
    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.current_char() {
            if ch.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    /// Reads a string literal (single or double quoted).
    fn read_string(&mut self, quote: char) -> Result<Token, LexerError> {
        let start_pos = self.pos;
        self.advance(); // Skip opening quote

        let mut value = String::new();

        loop {
            match self.current_char() {
                None => {
                    return Err(LexerError::new("Unterminated string literal", start_pos, SyntaxFailure::of(SyntaxRule::UnterminatedString)));
                }
                Some(ch) if ch == quote => {
                    self.advance(); // Skip closing quote
                    return Ok(Token::StringLiteral(value));
                }
                Some('\\') => {
                    self.advance();
                    match self.current_char() {
                        Some('n') => {
                            value.push('\n');
                            self.advance();
                        }
                        Some('t') => {
                            value.push('\t');
                            self.advance();
                        }
                        Some('r') => {
                            value.push('\r');
                            self.advance();
                        }
                        Some('\\') => {
                            value.push('\\');
                            self.advance();
                        }
                        Some(ch) if ch == quote => {
                            value.push(ch);
                            self.advance();
                        }
                        Some(ch) => {
                            // Unrecognized escape - keep as-is
                            value.push('\\');
                            value.push(ch);
                            self.advance();
                        }
                        None => {
                            return Err(LexerError::new(
                                "Unterminated string after escape",
                                self.pos,
                                SyntaxFailure::of(SyntaxRule::UnterminatedString),
                            ));
                        }
                    }
                }
                Some(ch) => {
                    value.push(ch);
                    self.advance();
                }
            }
        }
    }

    /// Reads a numeric literal.
    ///
    /// Numbers are always non-negative at the lexer level. Unary minus is
    /// handled in the parser so `5 - 3` tokenizes as three tokens rather than
    /// being collapsed into `5, -3`. The written digits are admitted before
    /// they become an `f64`, so a whole literal no `f64` holds exactly
    /// (`9007199254740993`) is a lexer error at the literal.
    fn read_number(&mut self) -> Result<Token, LexerError> {
        let start_pos = self.pos;
        let mut value = String::new();

        // Read integer part
        while let Some(ch) = self.current_char() {
            if ch.is_ascii_digit() {
                value.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        // Read decimal part
        if self.current_char() == Some('.') && self.peek_char().is_some_and(|c| c.is_ascii_digit())
        {
            value.push('.');
            self.advance();

            while let Some(ch) = self.current_char() {
                if ch.is_ascii_digit() {
                    value.push(ch);
                    self.advance();
                } else {
                    break;
                }
            }
        }

        match crate::numeric::admit_number_spelling(&value) {
            Ok(number) => Ok(Token::NumberLiteral(number)),
            Err(crate::numeric::NumberTextError::Admission(reason)) => Err(LexerError::new(
                format!("Invalid number: '{value}' {reason}"),
                start_pos,
                SyntaxFailure::of(SyntaxRule::InvalidNumber).found(value.clone()),
            )),
            Err(crate::numeric::NumberTextError::NotANumber) => {
                Err(LexerError::new(format!("Invalid number: '{}'", value), start_pos, SyntaxFailure::of(SyntaxRule::InvalidNumber).found(value.clone())))
            }
        }
    }

    /// Whether the `-` at the cursor continues the identifier being scanned.
    ///
    /// Only meaningful mid-identifier: a `-` joins iff the character after it
    /// continues an identifier, so `spec-name` is one name while `foo--bar`,
    /// `a- b`, and a trailing `-` stay operators. `read_number` never calls
    /// this, which is what keeps `4-2` a subtraction.
    fn dash_continues_identifier(&self) -> bool {
        self.current_char() == Some('-') && self.peek_char().is_some_and(is_identifier_char)
    }

    /// Reads a variable (identifier with optional dot-separated path).
    fn read_variable(&mut self) -> Result<Token, LexerError> {
        let mut name = String::new();

        // Read first identifier
        while let Some(ch) = self.current_char() {
            if is_identifier_char(ch) || self.dash_continues_identifier() {
                name.push(ch);
                self.advance();
            } else {
                break;
            }
        }

        // Read dotted path segments
        while self.current_char() == Some('.') {
            // Check if next char starts an identifier (not a number)
            if let Some(next) = self.peek_char() {
                if is_identifier_start(next) {
                    name.push('.');
                    self.advance(); // consume the dot

                    while let Some(ch) = self.current_char() {
                        if is_identifier_char(ch) || self.dash_continues_identifier() {
                            name.push(ch);
                            self.advance();
                        } else {
                            break;
                        }
                    }
                } else {
                    // Dot not followed by identifier - stop here
                    break;
                }
            } else {
                // Dot at end of input - stop
                break;
            }
        }

        Ok(match name.as_str() {
            "true" => Token::BoolLiteral(true),
            "false" => Token::BoolLiteral(false),
            _ => Token::Variable(name),
        })
    }
}

/// Tokenizes `input` into a vector of byte-spanned tokens.
///
/// Each [`Spanned<Token>`] carries the half-open byte range `[start, end)` of
/// the token in `input` (whitespace between tokens is not part of any span).
/// The final entry is always a zero-width `Token::Eof` at `input.len()`. This
/// is the span-aware companion to [`Lexer::tokenize_all`]: the recursive-descent
/// parser consumes this vector so every AST node can carry a source span, and
/// so parse errors report a byte offset rather than a token index.
///
/// ## Errors
///
/// Returns the first [`LexerError`] encountered, exactly as
/// [`Lexer::tokenize_all`] would.
pub fn lex_spanned(input: &str) -> Result<Vec<Spanned<Token>>, LexerError> {
    let mut lexer = Lexer::new(input);
    let mut tokens = Vec::new();
    loop {
        lexer.skip_whitespace();
        let start = lexer.pos;
        let token = lexer.next_token()?;
        let end = lexer.pos;
        let is_eof = matches!(token, Token::Eof);
        tokens.push(Spanned::new(token, start..end));
        if is_eof {
            break;
        }
    }
    Ok(tokens)
}

/// The byte offset where the identifier partial ending at `prefix.len()` begins.
///
/// This is the cursor-side companion to [`Lexer`]'s identifier rule, for
/// completion filtering over text that usually does not lex (it is still being
/// typed). It agrees with the lexer about where an identifier starts: an inner
/// `-` joins only between identifier characters of a name that began with a
/// letter or `_`, and `.` joins only before a letter or `_`. So `spec-na` yields
/// `spec-na`, `foo--bar` yields `bar`, `4-2` yields `2`, and `a -b` yields `b`.
///
/// Unlike the lexer, a trailing `-` or `.` directly after an identifier joins,
/// because the user is mid-typing: `spec-` yields `spec-` and `ctx.` yields
/// `ctx.`. `spec--` and `a -` yield an empty partial. Returns `prefix.len()`
/// when no partial precedes the cursor.
pub fn identifier_prefix_start(prefix: &str) -> usize {
    enum Word {
        None,
        Identifier,
        Number,
    }

    let run_start = prefix
        .char_indices()
        .rev()
        .find(|&(_, ch)| !(is_identifier_char(ch) || ch == '.' || ch == '-'))
        .map_or(0, |(index, ch)| index + ch.len_utf8());
    let run: Vec<(usize, char)> = prefix[run_start..]
        .char_indices()
        .map(|(index, ch)| (run_start + index, ch))
        .collect();

    let mut word = Word::None;
    let mut word_start = prefix.len();
    for (index, &(pos, ch)) in run.iter().enumerate() {
        let next = run.get(index + 1).map(|&(_, next)| next);
        let continues = match word {
            Word::Identifier => match ch {
                '.' => next.is_none_or(is_identifier_start),
                '-' => next.is_none_or(is_identifier_char),
                _ => is_identifier_char(ch),
            },
            Word::Number => {
                ch.is_ascii_digit() || (ch == '.' && next.is_some_and(|next| next.is_ascii_digit()))
            }
            Word::None => false,
        };
        if continues {
            continue;
        }
        if is_identifier_start(ch) {
            word = Word::Identifier;
            word_start = pos;
        } else if is_identifier_char(ch) {
            word = Word::Number;
            word_start = pos;
        } else {
            word = Word::None;
            word_start = pos + ch.len_utf8();
        }
    }
    word_start
}

/// Checks if a character can start an identifier.
fn is_identifier_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

/// Checks if a character can continue an identifier.
fn is_identifier_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    mod lexer_tokens {
        use super::*;

        #[test]
        fn tokenizes_simple_variable() {
            let mut lexer = Lexer::new("foo");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "foo"));
            assert!(matches!(&tokens[1], Token::Eof));
        }

        #[test]
        fn tokenizes_dotted_variable() {
            let mut lexer = Lexer::new("user.name");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "user.name"));
        }

        #[test]
        fn tokenizes_deeply_nested_variable() {
            let mut lexer = Lexer::new("ctx.user.profile.name");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "ctx.user.profile.name"));
        }

        #[test]
        fn tokenizes_fallback_operator() {
            let mut lexer = Lexer::new("foo || bar");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 4);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "foo"));
            assert!(matches!(&tokens[1], Token::Pipe));
            assert!(matches!(&tokens[2], Token::Variable(v) if v == "bar"));
        }

        #[test]
        fn tokenizes_ternary() {
            let mut lexer = Lexer::new("foo ? bar : baz");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 6);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "foo"));
            assert!(matches!(&tokens[1], Token::Question));
            assert!(matches!(&tokens[2], Token::Variable(v) if v == "bar"));
            assert!(matches!(&tokens[3], Token::Colon));
            assert!(matches!(&tokens[4], Token::Variable(v) if v == "baz"));
        }

        #[test]
        fn tokenizes_parentheses() {
            let mut lexer = Lexer::new("length(foo)");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 5);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "length"));
            assert!(matches!(&tokens[1], Token::LParen));
            assert!(matches!(&tokens[2], Token::Variable(v) if v == "foo"));
            assert!(matches!(&tokens[3], Token::RParen));
        }

        #[test]
        fn tokenizes_comma() {
            let mut lexer = Lexer::new("func(a, b)");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 7);
            assert!(matches!(&tokens[3], Token::Comma));
        }

        #[test]
        fn tokenizes_double_quoted_string() {
            let mut lexer = Lexer::new(r#""hello world""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::StringLiteral(s) if s == "hello world"));
        }

        #[test]
        fn tokenizes_single_quoted_string() {
            let mut lexer = Lexer::new("'hello world'");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::StringLiteral(s) if s == "hello world"));
        }

        #[test]
        fn tokenizes_string_with_escapes() {
            let mut lexer = Lexer::new(r#""hello\nworld""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(&tokens[0], Token::StringLiteral(s) if s == "hello\nworld"));
        }

        #[test]
        fn tokenizes_string_with_escaped_quote() {
            let mut lexer = Lexer::new(r#""say \"hello\"""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(&tokens[0], Token::StringLiteral(s) if s == "say \"hello\""));
        }

        #[test]
        fn tokenizes_integer() {
            let mut lexer = Lexer::new("42");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::NumberLiteral(n) if *n == 42.0));
        }

        #[test]
        fn tokenizes_negative_integer() {
            // Unary minus is parser-level. Lexer always emits Minus + positive number.
            let mut lexer = Lexer::new("-42");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 3);
            assert!(matches!(&tokens[0], Token::Minus));
            assert!(matches!(&tokens[1], Token::NumberLiteral(n) if *n == 42.0));
        }

        #[test]
        fn tokenizes_float() {
            let mut lexer = Lexer::new("3.15");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(
                matches!(&tokens[0], Token::NumberLiteral(n) if (*n - 3.15).abs() < f64::EPSILON)
            );
        }

        #[test]
        fn tokenizes_negative_float() {
            let mut lexer = Lexer::new("-3.15");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 3);
            assert!(matches!(&tokens[0], Token::Minus));
            assert!(
                matches!(&tokens[1], Token::NumberLiteral(n) if (*n - 3.15).abs() < f64::EPSILON)
            );
        }

        #[test]
        fn tokenizes_true_literal() {
            let mut lexer = Lexer::new("true");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::BoolLiteral(b) if *b));
        }

        #[test]
        fn tokenizes_false_literal() {
            let mut lexer = Lexer::new("false");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::BoolLiteral(b) if !*b));
        }

        #[test]
        fn tokenizes_bool_literal_in_expression() {
            let mut lexer = Lexer::new("enabled ? true : false");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 6);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "enabled"));
            assert!(matches!(&tokens[1], Token::Question));
            assert!(matches!(&tokens[2], Token::BoolLiteral(b) if *b));
            assert!(matches!(&tokens[3], Token::Colon));
            assert!(matches!(&tokens[4], Token::BoolLiteral(b) if !*b));
        }

        #[test]
        fn tokenizes_equality() {
            let mut lexer = Lexer::new("a == b");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 4);
            assert!(matches!(&tokens[1], Token::CompOp(ComparisonOp::Equal)));
        }

        #[test]
        fn tokenizes_inequality() {
            let mut lexer = Lexer::new("a != b");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(&tokens[1], Token::CompOp(ComparisonOp::NotEqual)));
        }

        #[test]
        fn tokenizes_unary_not() {
            let mut lexer = Lexer::new("!enabled");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 3);
            assert!(matches!(&tokens[0], Token::Bang));
            assert!(matches!(&tokens[1], Token::Variable(v) if v == "enabled"));
        }

        #[test]
        fn tokenizes_greater_than() {
            let mut lexer = Lexer::new("a > b");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(
                &tokens[1],
                Token::CompOp(ComparisonOp::GreaterThan)
            ));
        }

        #[test]
        fn tokenizes_greater_than_or_equal() {
            let mut lexer = Lexer::new("a >= b");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(
                &tokens[1],
                Token::CompOp(ComparisonOp::GreaterThanOrEqual)
            ));
        }

        #[test]
        fn tokenizes_less_than() {
            let mut lexer = Lexer::new("a < b");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(&tokens[1], Token::CompOp(ComparisonOp::LessThan)));
        }

        #[test]
        fn tokenizes_less_than_or_equal() {
            let mut lexer = Lexer::new("a <= b");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(
                &tokens[1],
                Token::CompOp(ComparisonOp::LessThanOrEqual)
            ));
        }

        #[test]
        fn tokenizes_arithmetic_operators() {
            let mut lexer = Lexer::new("a + b - c * d / e % f");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(&tokens[1], Token::Plus));
            assert!(matches!(&tokens[3], Token::Minus));
            assert!(matches!(&tokens[5], Token::Star));
            assert!(matches!(&tokens[7], Token::Slash));
            assert!(matches!(&tokens[9], Token::Percent));
        }

        #[test]
        fn tokenizes_arithmetic_no_space() {
            let mut lexer = Lexer::new("5-3");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 4);
            assert!(matches!(&tokens[0], Token::NumberLiteral(n) if *n == 5.0));
            assert!(matches!(&tokens[1], Token::Minus));
            assert!(matches!(&tokens[2], Token::NumberLiteral(n) if *n == 3.0));
        }

        #[test]
        fn tokenizes_brackets() {
            let mut lexer = Lexer::new("items[0]");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 5);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "items"));
            assert!(matches!(&tokens[1], Token::LBracket));
            assert!(matches!(&tokens[2], Token::NumberLiteral(n) if *n == 0.0));
            assert!(matches!(&tokens[3], Token::RBracket));
        }

        #[test]
        fn tokenizes_negative_index() {
            let mut lexer = Lexer::new("items[-1]");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 6);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "items"));
            assert!(matches!(&tokens[1], Token::LBracket));
            assert!(matches!(&tokens[2], Token::Minus));
            assert!(matches!(&tokens[3], Token::NumberLiteral(n) if *n == 1.0));
            assert!(matches!(&tokens[4], Token::RBracket));
        }

        #[test]
        fn tokenizes_string_index() {
            let mut lexer = Lexer::new(r#"config["key"]"#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 5);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "config"));
            assert!(matches!(&tokens[1], Token::LBracket));
            assert!(matches!(&tokens[2], Token::StringLiteral(s) if s == "key"));
            assert!(matches!(&tokens[3], Token::RBracket));
        }

        #[test]
        fn tokenizes_postfix_dot_after_paren() {
            // Plain dotted paths are folded into Variable; standalone Dot is
            // emitted only when the dot can't be absorbed (e.g., after `)`).
            let mut lexer = Lexer::new("(foo).bar");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(&tokens[0], Token::LParen));
            assert!(matches!(&tokens[1], Token::Variable(v) if v == "foo"));
            assert!(matches!(&tokens[2], Token::RParen));
            assert!(matches!(&tokens[3], Token::Dot));
            assert!(matches!(&tokens[4], Token::Variable(v) if v == "bar"));
        }

        #[test]
        fn tokenizes_postfix_dot_after_bracket() {
            let mut lexer = Lexer::new("items[0].name");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(&tokens[0], Token::Variable(v) if v == "items"));
            assert!(matches!(&tokens[1], Token::LBracket));
            assert!(matches!(&tokens[2], Token::NumberLiteral(_)));
            assert!(matches!(&tokens[3], Token::RBracket));
            assert!(matches!(&tokens[4], Token::Dot));
            assert!(matches!(&tokens[5], Token::Variable(v) if v == "name"));
        }

        #[test]
        fn tokenizes_dotted_variable_then_bracket() {
            let mut lexer = Lexer::new("foo.bar[0]");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 5);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "foo.bar"));
            assert!(matches!(&tokens[1], Token::LBracket));
        }

        #[test]
        fn tokenizes_dot_followed_by_digit() {
            // foo.0 — dot is not absorbed into the variable because `0` is not
            // an identifier start. Lexer emits Dot + NumberLiteral.
            let mut lexer = Lexer::new("foo.0");
            let tokens = lexer.tokenize_all().unwrap();

            assert!(matches!(&tokens[0], Token::Variable(v) if v == "foo"));
            assert!(matches!(&tokens[1], Token::Dot));
            assert!(matches!(&tokens[2], Token::NumberLiteral(n) if *n == 0.0));
        }
    }

    mod lexer_complex_expressions {
        use super::*;

        #[test]
        fn tokenizes_fallback_with_string() {
            let mut lexer = Lexer::new(r#"color || "unknown""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 4);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "color"));
            assert!(matches!(&tokens[1], Token::Pipe));
            assert!(matches!(&tokens[2], Token::StringLiteral(s) if s == "unknown"));
            assert!(matches!(&tokens[3], Token::Eof));
        }

        #[test]
        fn tokenizes_double_pipe_as_fallback() {
            let mut lexer = Lexer::new(r#"plan || "plan.md""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 4);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "plan"));
            assert!(matches!(&tokens[1], Token::Pipe));
            assert!(matches!(&tokens[2], Token::StringLiteral(s) if s == "plan.md"));
            assert!(matches!(&tokens[3], Token::Eof));
        }

        #[test]
        fn tokenizes_ternary_with_strings() {
            let mut lexer = Lexer::new(r#"color ? "known" : "unknown""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 6);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "color"));
            assert!(matches!(&tokens[1], Token::Question));
            assert!(matches!(&tokens[2], Token::StringLiteral(s) if s == "known"));
            assert!(matches!(&tokens[3], Token::Colon));
            assert!(matches!(&tokens[4], Token::StringLiteral(s) if s == "unknown"));
        }

        #[test]
        fn tokenizes_comparison_ternary() {
            let mut lexer = Lexer::new(r#"count > 0 ? "has items" : "empty""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 8);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "count"));
            assert!(matches!(
                &tokens[1],
                Token::CompOp(ComparisonOp::GreaterThan)
            ));
            assert!(matches!(&tokens[2], Token::NumberLiteral(n) if *n == 0.0));
            assert!(matches!(&tokens[3], Token::Question));
            assert!(matches!(&tokens[4], Token::StringLiteral(s) if s == "has items"));
            assert!(matches!(&tokens[5], Token::Colon));
            assert!(matches!(&tokens[6], Token::StringLiteral(s) if s == "empty"));
        }

        #[test]
        fn tokenizes_function_call() {
            let mut lexer = Lexer::new("length(items)");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 5);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "length"));
            assert!(matches!(&tokens[1], Token::LParen));
            assert!(matches!(&tokens[2], Token::Variable(v) if v == "items"));
            assert!(matches!(&tokens[3], Token::RParen));
        }

        #[test]
        fn tokenizes_function_with_default() {
            let mut lexer = Lexer::new("number(value, 0)");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 7);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "number"));
            assert!(matches!(&tokens[1], Token::LParen));
            assert!(matches!(&tokens[2], Token::Variable(v) if v == "value"));
            assert!(matches!(&tokens[3], Token::Comma));
            assert!(matches!(&tokens[4], Token::NumberLiteral(n) if *n == 0.0));
            assert!(matches!(&tokens[5], Token::RParen));
        }

        #[test]
        fn tokenizes_context_variable() {
            let mut lexer = Lexer::new("ctx.today");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "ctx.today"));
        }

        #[test]
        fn tokenizes_env_variable() {
            let mut lexer = Lexer::new("env.HOME");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "env.HOME"));
        }

        #[test]
        fn tokenizes_env_with_fallback() {
            let mut lexer = Lexer::new(r#"env.FAVORITE_COLOR || "unknown""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 4);
            assert!(matches!(
                &tokens[0],
                Token::Variable(v) if v == "env.FAVORITE_COLOR"
            ));
            assert!(matches!(&tokens[1], Token::Pipe));
            assert!(matches!(&tokens[2], Token::StringLiteral(s) if s == "unknown"));
        }
    }

    mod lexer_errors {
        use super::*;

        #[test]
        fn error_unterminated_string() {
            let mut lexer = Lexer::new(r#""hello"#);
            let result = lexer.tokenize_all();

            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(err.message.contains("Unterminated string"));
        }

        #[test]
        fn error_unexpected_character() {
            let mut lexer = Lexer::new("@invalid");
            let result = lexer.tokenize_all();

            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(err.message.contains("Unexpected character"));
        }

        #[test]
        fn error_single_equals() {
            let mut lexer = Lexer::new("a = b");
            let result = lexer.tokenize_all();

            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(err.message.contains("Expected '='"));
        }

        #[test]
        fn error_single_bang() {
            let mut lexer = Lexer::new("!foo");
            let result = lexer.tokenize_all();

            assert!(result.is_ok());
            let tokens = result.unwrap();
            assert!(matches!(&tokens[0], Token::Bang));
            assert!(matches!(&tokens[1], Token::Variable(v) if v == "foo"));
        }

        #[test]
        fn error_bare_pipe() {
            let err = Lexer::new("foo | bar").tokenize_all().unwrap_err();

            assert_eq!(err.message, "Unexpected '|'. Use '||'.");
            assert_eq!(err.position, 4);
        }

        #[test]
        fn string_literal_with_pipe_is_ok() {
            let mut lexer = Lexer::new(r#""a | b""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0],
                Token::StringLiteral(s) if s == "a | b"
            ));
        }

        #[test]
        fn string_literal_with_double_pipe_is_ok() {
            let mut lexer = Lexer::new(r#""a || b""#);
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(
                &tokens[0],
                Token::StringLiteral(s) if s == "a || b"
            ));
        }
    }

    mod lexer_whitespace {
        use super::*;

        #[test]
        fn handles_leading_whitespace() {
            let mut lexer = Lexer::new("   foo");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "foo"));
        }

        #[test]
        fn handles_trailing_whitespace() {
            let mut lexer = Lexer::new("foo   ");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 2);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "foo"));
        }

        #[test]
        fn handles_no_whitespace() {
            let mut lexer = Lexer::new("a||b?c:d");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 8);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "a"));
            assert!(matches!(&tokens[1], Token::Pipe));
            assert!(matches!(&tokens[2], Token::Variable(v) if v == "b"));
            assert!(matches!(&tokens[3], Token::Question));
            assert!(matches!(&tokens[4], Token::Variable(v) if v == "c"));
            assert!(matches!(&tokens[5], Token::Colon));
            assert!(matches!(&tokens[6], Token::Variable(v) if v == "d"));
        }

        #[test]
        fn handles_mixed_whitespace() {
            let mut lexer = Lexer::new("  foo  ||  bar  ");
            let tokens = lexer.tokenize_all().unwrap();

            assert_eq!(tokens.len(), 4);
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "foo"));
            assert!(matches!(&tokens[1], Token::Pipe));
            assert!(matches!(&tokens[2], Token::Variable(v) if v == "bar"));
        }
    }

    mod token_display {
        use super::*;

        #[test]
        fn variable_display() {
            assert_eq!(Token::Variable("foo".to_string()).to_string(), "foo");
        }

        #[test]
        fn operators_display() {
            assert_eq!(Token::Pipe.to_string(), "|");
            assert_eq!(Token::Question.to_string(), "?");
            assert_eq!(Token::Colon.to_string(), ":");
            assert_eq!(Token::LParen.to_string(), "(");
            assert_eq!(Token::RParen.to_string(), ")");
            assert_eq!(Token::Comma.to_string(), ",");
        }

        #[test]
        fn literals_display() {
            assert_eq!(
                Token::StringLiteral("hello".to_string()).to_string(),
                "\"hello\""
            );
            assert_eq!(Token::NumberLiteral(42.0).to_string(), "42");
            assert_eq!(Token::BoolLiteral(true).to_string(), "true");
            assert_eq!(Token::BoolLiteral(false).to_string(), "false");
        }

        #[test]
        fn comparison_ops_display() {
            assert_eq!(ComparisonOp::Equal.to_string(), "==");
            assert_eq!(ComparisonOp::NotEqual.to_string(), "!=");
            assert_eq!(ComparisonOp::GreaterThan.to_string(), ">");
            assert_eq!(ComparisonOp::GreaterThanOrEqual.to_string(), ">=");
            assert_eq!(ComparisonOp::LessThan.to_string(), "<");
            assert_eq!(ComparisonOp::LessThanOrEqual.to_string(), "<=");
        }

        #[test]
        fn arithmetic_tokens_display() {
            assert_eq!(Token::Plus.to_string(), "+");
            assert_eq!(Token::Minus.to_string(), "-");
            assert_eq!(Token::Star.to_string(), "*");
            assert_eq!(Token::Slash.to_string(), "/");
            assert_eq!(Token::Percent.to_string(), "%");
        }

        #[test]
        fn bracket_and_dot_tokens_display() {
            assert_eq!(Token::LBracket.to_string(), "[");
            assert_eq!(Token::RBracket.to_string(), "]");
            assert_eq!(Token::Dot.to_string(), ".");
        }

        #[test]
        fn eof_display() {
            assert_eq!(Token::Eof.to_string(), "<EOF>");
        }
    }

    mod lexer_error_display {
        use super::*;

        #[test]
        fn error_display() {
            let err = LexerError::new("Test error", 5, SyntaxFailure::of(SyntaxRule::UnexpectedToken));
            assert_eq!(err.to_string(), "Test error at position 5");
        }
    }

    mod spanned_lexing {
        use super::*;

        #[test]
        fn spans_are_byte_ranges_excluding_whitespace() {
            let tokens = lex_spanned("  foo  ||  bar  ").unwrap();
            // foo, ||, bar, Eof
            assert_eq!(tokens.len(), 4);
            assert_eq!(tokens[0].span, 2..5);
            assert!(matches!(&tokens[0].value, Token::Variable(v) if v == "foo"));
            assert_eq!(tokens[1].span, 7..9);
            assert!(matches!(&tokens[1].value, Token::Pipe));
            assert_eq!(tokens[2].span, 11..14);
            assert!(matches!(&tokens[2].value, Token::Variable(v) if v == "bar"));
        }

        #[test]
        fn trailing_eof_is_zero_width_at_input_end() {
            let input = "foo";
            let tokens = lex_spanned(input).unwrap();
            let last = tokens.last().unwrap();
            assert!(matches!(last.value, Token::Eof));
            assert_eq!(last.span, input.len()..input.len());
        }

        #[test]
        fn multibyte_variable_span_is_byte_accurate() {
            // "é" is two bytes, so the following `.foo` folds into one Variable
            // whose span runs from byte 0 to the input length.
            let input = "café.foo";
            let tokens = lex_spanned(input).unwrap();
            assert!(matches!(&tokens[0].value, Token::Variable(v) if v == "café.foo"));
            assert_eq!(tokens[0].span, 0..input.len());
        }

        #[test]
        fn double_pipe_spans_two_bytes() {
            let tokens = lex_spanned("a || b").unwrap();
            assert!(matches!(&tokens[1].value, Token::Pipe));
            assert_eq!(tokens[1].span, 2..4);
        }

        #[test]
        fn propagates_lexer_error() {
            let err = lex_spanned("@bad").unwrap_err();
            assert!(err.message.contains("Unexpected character"));
        }
    }

    /// Requirement 1 of the dasherized-identifiers spec: `-` continues an
    /// identifier iff the scan is mid-identifier and the next character
    /// continues one.
    mod dash_continuation {
        use super::*;
        use Token::*;

        fn tokens(input: &str) -> Vec<Token> {
            lex_spanned(input)
                .unwrap_or_else(|error| panic!("{input:?} should lex: {error:?}"))
                .into_iter()
                .map(|spanned| spanned.value)
                .collect()
        }

        fn var(name: &str) -> Token {
            Variable(name.to_string())
        }

        #[test]
        fn kebab_names_lex_as_one_variable() {
            for name in [
                "spec-name",
                "depends-on",
                "argument-hint",
                "l2-environments",
                "phase-2",
                "level-3",
                "a-b-c",
                "snake_and-kebab",
            ] {
                assert_eq!(tokens(name), vec![var(name), Eof], "for {name:?}");
            }
        }

        #[test]
        fn kebab_segment_inside_a_dotted_path_joins() {
            assert_eq!(tokens("fm.spec-name"), vec![var("fm.spec-name"), Eof]);
            assert_eq!(tokens("a-b.c-d.e"), vec![var("a-b.c-d.e"), Eof]);
        }

        #[test]
        fn breaking_rows_now_lex_as_one_identifier() {
            // `iteration-1`, `false-1`, and `true-value` were subtraction (or a
            // parse error) before the change. Boolean reclassification applies
            // only to the complete token, so the joined names stay Variables.
            assert_eq!(tokens("iteration-1"), vec![var("iteration-1"), Eof]);
            assert_eq!(tokens("false-1"), vec![var("false-1"), Eof]);
            assert_eq!(tokens("true-value"), vec![var("true-value"), Eof]);
            assert_eq!(tokens("true"), vec![BoolLiteral(true), Eof]);
            assert_eq!(tokens("false"), vec![BoolLiteral(false), Eof]);
        }

        #[test]
        fn spaced_or_half_spaced_dash_is_subtraction() {
            for input in ["a - b", "a -b", "a- b"] {
                assert_eq!(tokens(input), vec![var("a"), Minus, var("b"), Eof], "for {input:?}");
            }
            assert_eq!(
                tokens("false - 1"),
                vec![BoolLiteral(false), Minus, NumberLiteral(1.0), Eof]
            );
            assert_eq!(
                tokens("iteration - 1"),
                vec![var("iteration"), Minus, NumberLiteral(1.0), Eof]
            );
        }

        #[test]
        fn dash_after_a_non_identifier_operand_is_subtraction() {
            assert_eq!(
                tokens("4-2"),
                vec![NumberLiteral(4.0), Minus, NumberLiteral(2.0), Eof]
            );
            assert_eq!(
                tokens("f(x)-1"),
                vec![var("f"), LParen, var("x"), RParen, Minus, NumberLiteral(1.0), Eof]
            );
            assert_eq!(
                tokens("arr[0]-1"),
                vec![var("arr"), LBracket, NumberLiteral(0.0), RBracket, Minus, NumberLiteral(1.0), Eof]
            );
            assert_eq!(
                tokens("(a)-1"),
                vec![LParen, var("a"), RParen, Minus, NumberLiteral(1.0), Eof]
            );
            assert_eq!(
                tokens(r#""x"-1"#),
                vec![StringLiteral("x".to_string()), Minus, NumberLiteral(1.0), Eof]
            );
        }

        #[test]
        fn unary_minus_is_unchanged() {
            assert_eq!(tokens("-5"), vec![Minus, NumberLiteral(5.0), Eof]);
            assert_eq!(tokens("a * -1"), vec![var("a"), Star, Minus, NumberLiteral(1.0), Eof]);
        }

        #[test]
        fn double_dash_does_not_join() {
            // The first `-` is followed by `-`, which cannot continue an
            // identifier; the second follows an operator, not an identifier.
            assert_eq!(
                tokens("foo--bar"),
                vec![var("foo"), Minus, Minus, var("bar"), Eof]
            );
        }

        #[test]
        fn trailing_dash_does_not_join() {
            assert_eq!(tokens("spec-"), vec![var("spec"), Minus, Eof]);
            assert_eq!(tokens("fm.spec-"), vec![var("fm.spec"), Minus, Eof]);
            assert_eq!(tokens("spec- "), vec![var("spec"), Minus, Eof]);
        }

        #[test]
        fn unicode_identifier_characters_join() {
            assert_eq!(tokens("café-name"), vec![var("café-name"), Eof]);
            assert_eq!(tokens("name-café"), vec![var("name-café"), Eof]);
        }

        #[test]
        fn joined_span_covers_the_whole_dashed_name() {
            let input = "  fm.spec-name - café-x ";
            let spanned = lex_spanned(input).unwrap();
            assert_eq!(spanned[0].value, var("fm.spec-name"));
            assert_eq!(&input[spanned[0].span.clone()], "fm.spec-name");
            assert_eq!(spanned[1].value, Minus);
            assert_eq!(spanned[2].value, var("café-x"));
            assert_eq!(&input[spanned[2].span.clone()], "café-x");
        }

        #[test]
        fn logical_operators_join_the_same_way() {
            let values: Vec<Token> = lex_spanned("depends-on && !is-draft")
                .unwrap()
                .into_iter()
                .map(|spanned| spanned.value)
                .collect();
            assert_eq!(values, vec![var("depends-on"), AndAnd, Bang, var("is-draft"), Eof]);
        }
    }

    mod identifier_prefix {
        use super::*;

        fn partial(prefix: &str) -> &str {
            &prefix[identifier_prefix_start(prefix)..]
        }

        #[test]
        fn plain_and_dotted_partials_are_unchanged() {
            assert_eq!(partial("{{ tit"), "tit");
            assert_eq!(partial("{{ ctx.to"), "ctx.to");
            assert_eq!(partial("{{ ctx."), "ctx.");
            assert_eq!(partial("as_csv(ctx.pa"), "ctx.pa");
            assert_eq!(partial("len"), "len");
            assert_eq!(partial("{{ 42"), "42");
        }

        #[test]
        fn kebab_partials_join() {
            assert_eq!(partial("{{ spec-na"), "spec-na");
            assert_eq!(partial("{{ fm.spec-na"), "fm.spec-na");
            assert_eq!(partial("{{ phase-2"), "phase-2");
            assert_eq!(partial("{{ café-na"), "café-na");
        }

        #[test]
        fn trailing_dash_joins_for_filtering_only_after_an_identifier() {
            assert_eq!(partial("{{ spec-"), "spec-");
            assert_eq!(partial("{{ spec--"), "");
            assert_eq!(partial("{{ a -"), "");
            assert_eq!(partial("{{ 4-"), "");
        }

        #[test]
        fn non_joining_dashes_split_the_partial() {
            assert_eq!(partial("{{ foo--bar"), "bar");
            assert_eq!(partial("{{ a -b"), "b");
            assert_eq!(partial("{{ a- b"), "b");
            assert_eq!(partial("{{ a - b"), "b");
            assert_eq!(partial("{{ 4-2"), "2");
            assert_eq!(partial("{{ f(x)-y"), "y");
        }

        #[test]
        fn empty_partial_sits_at_the_end() {
            for prefix in ["", "{{ ", "{{ a ", "x(", "{{ a -"] {
                assert_eq!(identifier_prefix_start(prefix), prefix.len(), "for {prefix:?}");
            }
        }

        #[test]
        fn multibyte_separator_does_not_split_a_char_boundary() {
            // `—` (em dash) is three bytes and not an identifier character.
            assert_eq!(partial("x—spec-na"), "spec-na");
        }

        #[test]
        fn agrees_with_the_lexer_on_complete_names() {
            for input in ["spec-name", "fm.spec-name", "a-b-c", "iteration-1", "café-name"] {
                let first = lex_spanned(input).unwrap()[0].clone();
                assert_eq!(first.span, 0..input.len(), "lexer for {input:?}");
                assert_eq!(identifier_prefix_start(input), 0, "prefix for {input:?}");
            }
            for input in ["foo--bar", "a - b", "4-2"] {
                let tokens = lex_spanned(input).unwrap();
                let last = &tokens[tokens.len() - 2];
                assert_eq!(identifier_prefix_start(input), last.span.start, "for {input:?}");
            }
        }
    }

    mod logical_operator_tokens {
        use super::*;

        #[test]
        fn double_pipe_is_pipe() {
            let tokens = Lexer::new("a || b").tokenize_all().unwrap();
            assert!(matches!(&tokens[1], Token::Pipe));
        }

        #[test]
        fn double_amp_is_and_and() {
            let tokens = Lexer::new("a && b").tokenize_all().unwrap();
            assert!(matches!(&tokens[1], Token::AndAnd));
        }

        #[test]
        fn single_amp_errors() {
            assert!(Lexer::new("a & b").tokenize_all().is_err());
        }

        #[test]
        fn mixed_operators_tokens() {
            let tokens = Lexer::new("a && b || c").tokenize_all().unwrap();
            assert!(matches!(&tokens[0], Token::Variable(v) if v == "a"));
            assert!(matches!(&tokens[1], Token::AndAnd));
            assert!(matches!(&tokens[2], Token::Variable(v) if v == "b"));
            assert!(matches!(&tokens[3], Token::Pipe));
            assert!(matches!(&tokens[4], Token::Variable(v) if v == "c"));
        }
    }
}
