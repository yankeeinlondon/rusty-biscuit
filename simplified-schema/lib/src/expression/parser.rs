//! Parser for interpolation expressions.
//!
//! This module provides a recursive descent parser that converts tokens
//! from the lexer into an AST. The parser implements the following grammar:
//!
//! ```text
//! expression     = ternary
//! ternary        = logical_or ("?" ternary ":" ternary)?
//! logical_or     = logical_and ("||" logical_and)*
//! logical_and    = comparison ("&&" comparison)*
//! comparison     = additive (comp_op additive)?
//! additive       = multiplicative (("+" | "-") multiplicative)*
//! multiplicative = unary (("*" | "/" | "%") unary)*
//! unary          = "!" unary | "-" unary | postfix
//! postfix        = primary ( "[" expression "]" | "." IDENT )*
//! primary        = literal | variable | function_call | "(" expression ")" | array | object
//! array          = "[" (expression ("," expression)*)? "]"
//! object         = "{" (entry ("," entry)*)? "}"
//! entry          = "..." expression | key ":" expression | IDENT
//! key            = IDENT | STRING
//! function_call  = variable "(" args? ")"
//! args           = argument ("," argument)*
//! argument       = expression | pattern ("=>" | "->") expression
//! literal        = STRING | NUMBER | BOOL
//! ```
//!
//! ## Operator Precedence
//!
//! Precedence from highest to lowest:
//! 1. **Primary / postfix access** - literals, variables, function calls, `foo[0]`, `foo.bar`, `(expr)`
//! 2. **Unary** - `!x`, `-x`
//! 3. **Multiplicative** - `*`, `/`, `%`
//! 4. **Additive** - `+`, `-`
//! 5. **Comparison** - `==`, `!=`, `>`, `>=`, `<`, `<=`
//! 6. **Logical AND** - `&&`
//! 7. **Logical OR** - `||`
//! 8. **Ternary** - `? :` (right-associative)
//!
//! ## Examples
//!
//! ```
//! use simplified_schema::expression::{parse, Expr};
//!
//! // Simple variable
//! let expr = parse("foo").unwrap();
//! assert!(matches!(expr, Expr::Variable(name) if name == "foo"));
//!
//! // Logical OR
//! let expr = parse(r#"foo || "default""#).unwrap();
//! assert!(matches!(expr, Expr::LogicalOr { .. }));
//!
//! // Ternary
//! let expr = parse(r#"x ? "yes" : "no""#).unwrap();
//! assert!(matches!(expr, Expr::Ternary { .. }));
//!
//! // Nested ternary (right-associative)
//! let expr = parse(r#"a ? b ? c : d : e"#).unwrap();
//! assert!(matches!(expr, Expr::Ternary { .. }));
//! ```

use super::{
    ast::{
        BinaryOp, Callback, Expr, SpannedBindingPattern, SpannedCallArgument, SpannedCallback, SpannedExpr, SpannedExprKind,
        SpannedObjectEntry,
    },
    lexer::{LexerError, SyntaxFailure, SyntaxRule, Token, lex_spanned},
};
use crate::span::Spanned;
use std::collections::HashSet;
use std::fmt;

#[cfg(test)]
use super::lexer::ComparisonOp;

/// Error that can occur during parsing.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    /// Human-readable error message.
    pub message: String,

    /// Byte offset in the input where the error occurred (the start of the
    /// offending token, or the input length at end-of-input).
    pub position: usize,

    /// The rule the input broke, its operands, and whether it concerns
    /// inline callback syntax or placement. Kept behind the failure's box so
    /// this error stays 40 bytes for the host enums that embed it.
    pub failure: SyntaxFailure,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at position {}", self.message, self.position)
    }
}

impl std::error::Error for ParseError {}

impl ParseError {
    /// The dedicated callback diagnostic identity, when callback syntax
    /// caused this failure. Ordinary syntax errors keep the consumer's
    /// existing expression diagnostic.
    pub fn diagnostic_code(&self) -> Option<&'static str> {
        self.failure.invalid_callback.then_some(INVALID_CALLBACK_CODE)
    }

    fn in_callback(mut self) -> Self {
        self.failure.invalid_callback = true;
        self
    }

    /// Creates a new parse error.
    fn new(message: impl Into<String>, position: usize, failure: SyntaxFailure) -> Self {
        Self {
            message: message.into(),
            position,
            failure,
        }
    }

    /// Creates a parse error for an unexpected token.
    fn unexpected(expected: &str, found: &Token, position: usize) -> Self {
        let failure = match found {
            Token::Eof => SyntaxFailure::of(SyntaxRule::UnexpectedEnd),
            other => SyntaxFailure::of(SyntaxRule::UnexpectedToken).found(other.to_string()),
        };
        Self::new(
            format!("Expected {}, found '{}'", expected, found),
            position,
            failure.expected(expected),
        )
    }
}

impl From<LexerError> for ParseError {
    fn from(err: LexerError) -> Self {
        ParseError {
            message: err.message,
            position: err.position,
            failure: err.failure,
        }
    }
}

/// Parser for interpolation expressions.
///
/// Converts a byte-spanned token stream into a [`SpannedExpr`] AST via recursive
/// descent. The span-erased [`Expr`] the compose evaluator consumes is derived
/// from that spanned tree ([`SpannedExpr::erase`]), so there is a single grammar
/// and the two forms can never disagree.
pub struct Parser<'a> {
    /// Retained so the parser type stays lifetime-parameterized over the source.
    _input: &'a str,
    /// Pre-lexed, byte-spanned token stream (always ends with `Token::Eof`).
    tokens: Vec<Spanned<Token>>,
    /// Index of the current token within `tokens`.
    idx: usize,
}

impl<'a> Parser<'a> {
    /// Creates a new parser for the given expression.
    ///
    /// ## Errors
    ///
    /// Returns an error if the lexer fails to tokenize the input.
    pub fn new(input: &'a str) -> Result<Self, ParseError> {
        crate::note_work!(ExpressionParse);
        let tokens = lex_spanned(input)?;
        Ok(Self {
            _input: input,
            tokens,
            idx: 0,
        })
    }

    /// Parses the expression and returns the span-erased AST.
    ///
    /// Equivalent to `self.parse_spanned()?.erase()`; retained as the
    /// compose-facing entry point.
    ///
    /// ## Errors
    ///
    /// Returns an error for invalid syntax.
    pub fn parse(&mut self) -> Result<Expr, ParseError> {
        Ok(self.parse_spanned()?.erase())
    }

    /// Parses the expression and returns the span-carrying AST.
    ///
    /// ## Errors
    ///
    /// Returns an error for invalid syntax.
    pub fn parse_spanned(&mut self) -> Result<SpannedExpr, ParseError> {
        let has_callback = self.tokens.iter().any(|token| matches!(token.value, Token::Arrow));
        let expr = self.parse_expression().map_err(|error| {
            if has_callback { error.in_callback() } else { error }
        })?;

        // Ensure we consumed all input
        if !matches!(self.current(), Token::Eof) {
            let error = ParseError::unexpected("end of expression", self.current(), self.position());
            return Err(if has_callback { error.in_callback() } else { error });
        }

        Ok(expr)
    }

    /// Parses `pattern arrow body` and requires the whole input to be consumed.
    ///
    /// The body is one complete expression, so ternaries and nested calls
    /// belong to it; a second arrow is surplus text and is rejected.
    ///
    /// ## Errors
    ///
    /// Returns an error for a malformed pattern, a missing arrow, a missing or
    /// malformed body, or surplus text.
    pub fn parse_callback_spanned(&mut self) -> Result<SpannedCallback, ParseError> {
        let callback = self.parse_callback_argument().map_err(ParseError::in_callback)?;
        if !matches!(self.current(), Token::Eof) {
            return Err(ParseError::unexpected(
                "end of callback",
                self.current(),
                self.position(),
            ).in_callback());
        }
        Ok(callback)
    }

    fn parse_callback_argument(&mut self) -> Result<SpannedCallback, ParseError> {
        let start = self.position();
        let pattern = self.parse_binding_pattern()?;
        let pattern_span = start..self.tokens[self.idx - 1].span.end;
        let arrow = self.expect(&Token::Arrow, "'=>' or '->'")?;
        let body = self.parse_expression()?;
        Ok(SpannedCallback { pattern, pattern_span, arrow: arrow.span, body })
    }

    fn parse_call_argument(&mut self) -> Result<SpannedCallArgument, ParseError> {
        let saved = self.idx;
        if self.parse_binding_pattern().is_ok() && matches!(self.current(), Token::Arrow) {
            self.idx = saved;
            return self.parse_callback_argument().map(SpannedCallArgument::Callback);
        }
        self.idx = saved;
        self.parse_expression().map(SpannedCallArgument::Value)
    }

    /// Parses an identifier or a nonempty, distinct, shorthand field list.
    fn parse_binding_pattern(&mut self) -> Result<SpannedBindingPattern, ParseError> {
        let first = self.advance();
        match first.value {
            Token::Variable(name) => {
                if name.contains('.') {
                    return Err(ParseError::new(
                        format!("callback parameter {name:?} must be a single identifier"),
                        first.span.start,
                        SyntaxFailure::of(SyntaxRule::CallbackParameter).found(name.clone()),
                    ));
                }
                Ok(SpannedBindingPattern::Identifier(Spanned::new(name, first.span)))
            }
            Token::LBrace => {
                let mut fields: Vec<Spanned<String>> = Vec::new();
                loop {
                    let field = self.advance();
                    let Token::Variable(name) = field.value else {
                        let (message, failure) = if matches!(field.value, Token::RBrace) && fields.is_empty() {
                            ("a field pattern needs at least one field".to_string(), SyntaxFailure::of(SyntaxRule::EmptyFieldPattern))
                        } else {
                            (
                                format!(
                                    "Expected pattern field name, found '{}'; aliases, rest, defaults, and trailing commas are not supported",
                                    field.value
                                ),
                                SyntaxFailure::of(SyntaxRule::UnsupportedPattern).found(field.value.to_string()),
                            )
                        };
                        return Err(ParseError::new(message, field.span.start, failure));
                    };
                    if name.contains('.') {
                        return Err(ParseError::new(
                            format!("pattern field {name:?} must be a single identifier"),
                            field.span.start,
                            SyntaxFailure::of(SyntaxRule::UnsupportedPattern).found(name.clone()),
                        ));
                    }
                    if fields.iter().any(|existing| existing.value == name) {
                        return Err(ParseError::new(
                            format!("duplicate pattern field {name:?}"),
                            field.span.start,
                            SyntaxFailure::of(SyntaxRule::DuplicatePatternField).found(name.clone()),
                        ));
                    }
                    fields.push(Spanned::new(name, field.span));
                    match self.current() {
                        Token::Comma => {
                            self.advance();
                        }
                        Token::RBrace => {
                            self.advance();
                            break;
                        }
                        other => {
                            return Err(ParseError::new(
                                format!(
                                    "Expected ',' or '}}', found '{other}'; aliases, rest, and defaults are not supported"
                                ),
                                self.position(),
                                SyntaxFailure::of(SyntaxRule::UnsupportedPattern).found(other.to_string()),
                            ));
                        }
                    }
                }
                Ok(SpannedBindingPattern::Fields(fields))
            }
            other => Err(ParseError::unexpected(
                "callback parameter (identifier or {fields})",
                &other,
                first.span.start,
            )),
        }
    }

    /// Returns the current token.
    fn current(&self) -> &Token {
        &self.tokens[self.idx].value
    }

    /// Returns the byte offset of the current token (its span start), used for
    /// error reporting.
    fn position(&self) -> usize {
        self.tokens[self.idx].span.start
    }

    /// Advances past the current token, returning the consumed spanned token.
    ///
    /// The index saturates at the trailing `Token::Eof`, so repeated calls at
    /// end-of-input keep returning `Eof`.
    fn advance(&mut self) -> Spanned<Token> {
        let consumed = self.tokens[self.idx].clone();
        if self.idx + 1 < self.tokens.len() {
            self.idx += 1;
        }
        consumed
    }

    /// Checks if the current token matches the expected token (by discriminant).
    fn check(&self, expected: &Token) -> bool {
        std::mem::discriminant(self.current()) == std::mem::discriminant(expected)
    }

    /// Consumes the current token if it matches, otherwise returns an error.
    fn expect(&mut self, expected: &Token, description: &str) -> Result<Spanned<Token>, ParseError> {
        if self.check(expected) {
            Ok(self.advance())
        } else {
            Err(ParseError::unexpected(
                description,
                self.current(),
                self.position(),
            ))
        }
    }

    /// Parses the top-level expression (ternary has lowest precedence).
    fn parse_expression(&mut self) -> Result<SpannedExpr, ParseError> {
        self.parse_ternary()
    }

    /// Parses a ternary expression: `logical_or ("?" ternary ":" ternary)?`.
    ///
    /// Branches are parsed recursively so nested ternaries are supported
    /// without extra parentheses: `a ? b ? c : d : e`.
    fn parse_ternary(&mut self) -> Result<SpannedExpr, ParseError> {
        let expr = self.parse_logical_or()?;

        if matches!(self.current(), Token::Question) {
            self.advance(); // consume ?
            let then_branch = self.parse_ternary()?;

            self.expect(&Token::Colon, "':'")?;
            let else_branch = self.parse_ternary()?;

            let span = expr.span.start..else_branch.span.end;
            return Ok(SpannedExpr::new(
                SpannedExprKind::Ternary {
                    condition: Box::new(expr),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(else_branch),
                },
                span,
            ));
        }

        Ok(expr)
    }

    /// Parses a logical AND expression: `comparison ("&&" comparison)*`.
    ///
    /// Infix `a && b` is lowered into the function-call AST as `and(a, b)`,
    /// so it returns a boolean, unlike `||`, which keeps its own node.
    fn parse_logical_and(&mut self) -> Result<SpannedExpr, ParseError> {
        let mut expr = self.parse_comparison()?;

        while matches!(self.current(), Token::AndAnd) {
            self.advance(); // consume &&
            let rhs = self.parse_comparison()?;
            let span = expr.span.start..rhs.span.end;
            expr = SpannedExpr::new(
                SpannedExprKind::FunctionCall {
                    name: "and".to_string(),
                    args: vec![expr, rhs],
                },
                span,
            );
        }

        Ok(expr)
    }

    /// Parses a logical OR expression: `logical_and ("||" logical_and)*`.
    ///
    /// Left-associative; the node returns the operand that decided the result.
    fn parse_logical_or(&mut self) -> Result<SpannedExpr, ParseError> {
        let mut expr = self.parse_logical_and()?;

        while matches!(self.current(), Token::Pipe) {
            self.advance(); // consume ||
            let right = self.parse_logical_and()?;
            let span = expr.span.start..right.span.end;
            expr = SpannedExpr::new(
                SpannedExprKind::LogicalOr {
                    left: Box::new(expr),
                    right: Box::new(right),
                },
                span,
            );
        }

        Ok(expr)
    }

    /// Parses a comparison expression: `additive (comp_op additive)?`.
    fn parse_comparison(&mut self) -> Result<SpannedExpr, ParseError> {
        let left = self.parse_additive()?;

        if let &Token::CompOp(op) = self.current() {
            self.advance(); // consume operator
            let right = self.parse_additive()?;
            let span = left.span.start..right.span.end;
            return Ok(SpannedExpr::new(
                SpannedExprKind::Comparison {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                span,
            ));
        }

        Ok(left)
    }

    /// Parses an additive expression: `multiplicative (("+" | "-") multiplicative)*`.
    ///
    /// Left-associative — `a - b - c` parses as `(a - b) - c`.
    fn parse_additive(&mut self) -> Result<SpannedExpr, ParseError> {
        let mut expr = self.parse_multiplicative()?;

        loop {
            let op = match self.current() {
                Token::Plus => BinaryOp::Add,
                Token::Minus => BinaryOp::Sub,
                _ => break,
            };
            self.advance(); // consume operator
            let rhs = self.parse_multiplicative()?;
            let span = expr.span.start..rhs.span.end;
            expr = SpannedExpr::new(
                SpannedExprKind::Binary {
                    op,
                    left: Box::new(expr),
                    right: Box::new(rhs),
                },
                span,
            );
        }

        Ok(expr)
    }

    /// Parses a multiplicative expression: `unary (("*" | "/" | "%") unary)*`.
    ///
    /// Left-associative — `a / b / c` parses as `(a / b) / c`.
    fn parse_multiplicative(&mut self) -> Result<SpannedExpr, ParseError> {
        let mut expr = self.parse_unary()?;

        loop {
            let op = match self.current() {
                Token::Star => BinaryOp::Mul,
                Token::Slash => BinaryOp::Div,
                Token::Percent => BinaryOp::Mod,
                _ => break,
            };
            self.advance(); // consume operator
            let rhs = self.parse_unary()?;
            let span = expr.span.start..rhs.span.end;
            expr = SpannedExpr::new(
                SpannedExprKind::Binary {
                    op,
                    left: Box::new(expr),
                    right: Box::new(rhs),
                },
                span,
            );
        }

        Ok(expr)
    }

    /// Parses unary expressions: `"!" unary | "-" unary | postfix`.
    fn parse_unary(&mut self) -> Result<SpannedExpr, ParseError> {
        if matches!(self.current(), Token::Bang) {
            let op = self.advance();
            let expr = self.parse_unary()?;
            let span = op.span.start..expr.span.end;
            return Ok(SpannedExpr::new(SpannedExprKind::UnaryNot(Box::new(expr)), span));
        }
        if matches!(self.current(), Token::Minus) {
            let op = self.advance();
            let expr = self.parse_unary()?;
            let span = op.span.start..expr.span.end;
            return Ok(SpannedExpr::new(
                SpannedExprKind::UnaryMinus(Box::new(expr)),
                span,
            ));
        }
        self.parse_postfix()
    }

    /// Parses postfix access chains: `primary ( "[" expression "]" | "." IDENT )*`.
    ///
    /// Bracket access supports any expression as the index (numbers, negative
    /// numbers via unary minus, string literals, or computed indexes). Postfix
    /// dot is only emitted by the lexer when the dot cannot be folded into a
    /// `Variable` token, so it appears after `]`, `)`, or function-call return.
    fn parse_postfix(&mut self) -> Result<SpannedExpr, ParseError> {
        let mut expr = self.parse_primary()?;

        loop {
            match self.current() {
                Token::LBracket => {
                    self.advance(); // consume [
                    let index = self.parse_expression()?;
                    let close = self.expect(&Token::RBracket, "']'")?;
                    let span = expr.span.start..close.span.end;
                    expr = SpannedExpr::new(
                        SpannedExprKind::Index {
                            base: Box::new(expr),
                            index: Box::new(index),
                        },
                        span,
                    );
                }
                Token::Dot => {
                    self.advance(); // consume .
                    match self.current().clone() {
                        Token::Variable(name) => {
                            let name_tok = self.advance();
                            let span = expr.span.start..name_tok.span.end;
                            expr = SpannedExpr::new(
                                SpannedExprKind::MemberAccess {
                                    base: Box::new(expr),
                                    name,
                                },
                                span,
                            );
                        }
                        Token::NumberLiteral(_) => {
                            return Err(ParseError::new(
                                "Numeric dot access is not supported (use bracket indexing for arrays)",
                                self.position(),
                                SyntaxFailure::of(SyntaxRule::NumericDotAccess),
                            ));
                        }
                        other => {
                            return Err(ParseError::unexpected(
                                "identifier after '.'",
                                &other,
                                self.position(),
                            ));
                        }
                    }
                }
                _ => break,
            }
        }

        Ok(expr)
    }

    /// Parses a primary expression: literal, variable, function call, or parenthesized expression.
    fn parse_primary(&mut self) -> Result<SpannedExpr, ParseError> {
        // Clone the current token so ownership of its payload/span is released
        // from `self` before the arms advance the cursor.
        let current = self.tokens[self.idx].clone();
        match current.value {
            Token::StringLiteral(s) => {
                self.advance();
                Ok(SpannedExpr::new(SpannedExprKind::StringLiteral(s), current.span))
            }
            Token::NumberLiteral(n) => {
                self.advance();
                Ok(SpannedExpr::new(SpannedExprKind::NumberLiteral(n), current.span))
            }
            Token::BoolLiteral(b) => {
                self.advance();
                Ok(SpannedExpr::new(SpannedExprKind::BoolLiteral(b), current.span))
            }
            Token::Variable(name) => {
                self.advance();

                // Check for function call
                if matches!(self.current(), Token::LParen) {
                    self.parse_function_call(name, current.span.start)
                } else {
                    Ok(SpannedExpr::new(SpannedExprKind::Variable(name), current.span))
                }
            }
            Token::LParen => {
                self.advance(); // consume (
                let expr = self.parse_expression()?;
                let close = self.expect(&Token::RParen, "')'")?;
                let span = current.span.start..close.span.end;
                Ok(SpannedExpr::new(SpannedExprKind::Paren(Box::new(expr)), span))
            }
            Token::LBracket => self.parse_array_literal(current.span.start),
            Token::LBrace => self.parse_object_literal(current.span.start),
            _ => Err(ParseError::unexpected(
                "expression",
                self.current(),
                self.position(),
            )),
        }
    }

    fn parse_array_literal(&mut self, start: usize) -> Result<SpannedExpr, ParseError> {
        self.advance();
        let mut items = Vec::new();
        if !matches!(self.current(), Token::RBracket) {
            loop {
                if matches!(self.current(), Token::Ellipsis) {
                    return Err(ParseError::new(
                        "array spread is not supported; `...` is accepted only in an object literal",
                        self.position(),
                        SyntaxFailure::of(SyntaxRule::ArraySpread),
                    ));
                }
                items.push(self.parse_expression()?);
                if !matches!(self.current(), Token::Comma) {
                    break;
                }
                self.advance();
                if matches!(self.current(), Token::RBracket) {
                    return Err(ParseError::new(
                        "trailing commas are not supported",
                        self.position(),
                        SyntaxFailure::of(SyntaxRule::TrailingComma),
                    ));
                }
            }
        }
        let close = self.expect(&Token::RBracket, "']'")?;
        Ok(SpannedExpr::new(
            SpannedExprKind::ArrayLiteral(items),
            start..close.span.end,
        ))
    }

    fn parse_object_literal(&mut self, start: usize) -> Result<SpannedExpr, ParseError> {
        self.advance();
        let mut entries = Vec::new();
        let mut keys = HashSet::new();
        if !matches!(self.current(), Token::RBrace) {
            loop {
                if matches!(self.current(), Token::Ellipsis) {
                    self.advance();
                    let operand = self.parse_expression()?;
                    entries.push(SpannedObjectEntry::Spread { operand });
                    if !matches!(self.current(), Token::Comma) {
                        break;
                    }
                    self.advance();
                    if matches!(self.current(), Token::RBrace) {
                        return Err(ParseError::new(
                            "trailing commas are not supported",
                            self.position(),
                            SyntaxFailure::of(SyntaxRule::TrailingComma),
                        ));
                    }
                    continue;
                }
                let key_token = self.advance();
                let is_identifier_key = matches!(key_token.value, Token::Variable(_));
                let (key, key_span) = match key_token.value {
                    Token::Variable(key)
                        if !key.contains('.')
                            && key
                                .chars()
                                .next()
                                .is_some_and(|first| first.is_ascii_alphabetic() || first == '_') =>
                    {
                        (key, key_token.span)
                    }
                    Token::StringLiteral(key) => (key, key_token.span),
                    found => {
                        return Err(ParseError::unexpected(
                            "object key",
                            &found,
                            key_token.span.start,
                        ));
                    }
                };
                if !keys.insert(key.clone()) {
                    return Err(ParseError::new(
                        format!("duplicate object key {key:?}"),
                        key_span.start,
                        SyntaxFailure::of(SyntaxRule::DuplicateObjectKey).found(key.clone()),
                    ));
                }
                // `{a, b}` lowers to `{a: a, b: b}`; quoted keys have no shorthand.
                let value = if is_identifier_key
                    && matches!(self.current(), Token::Comma | Token::RBrace)
                {
                    SpannedExpr::new(SpannedExprKind::Variable(key.clone()), key_span.clone())
                } else {
                    self.expect(&Token::Colon, "':'")?;
                    self.parse_expression()?
                };
                entries.push(SpannedObjectEntry::Field {
                    key: Spanned::new(key, key_span),
                    value,
                });
                if !matches!(self.current(), Token::Comma) {
                    break;
                }
                self.advance();
                if matches!(self.current(), Token::RBrace) {
                    return Err(ParseError::new(
                        "trailing commas are not supported",
                        self.position(),
                        SyntaxFailure::of(SyntaxRule::TrailingComma),
                    ));
                }
            }
        }
        let close = self.expect(&Token::RBrace, "'}'")?;
        Ok(SpannedExpr::new(
            SpannedExprKind::ObjectLiteral(entries),
            start..close.span.end,
        ))
    }

    /// Parses a function call: `name "(" args? ")"`
    ///
    /// The function name has already been consumed; `name_start` is the byte
    /// offset of the name token so the call's span covers `name(...)`.
    fn parse_function_call(
        &mut self,
        name: String,
        name_start: usize,
    ) -> Result<SpannedExpr, ParseError> {
        self.advance(); // consume (

        let mut args = Vec::new();

        // Handle empty args
        if !matches!(self.current(), Token::RParen) {
            args.push(self.parse_call_argument()?);

            while matches!(self.current(), Token::Comma) {
                self.advance(); // consume ,
                args.push(self.parse_call_argument()?);
            }
        }

        let close = self.expect(&Token::RParen, "')'")?;
        let span = name_start..close.span.end;
        let kind = if args.iter().any(|arg| matches!(arg, SpannedCallArgument::Callback(_))) {
            SpannedExprKind::CallbackCall { name, args }
        } else {
            SpannedExprKind::FunctionCall {
                name,
                args: args.into_iter().map(|arg| match arg {
                    SpannedCallArgument::Value(value) => value,
                    SpannedCallArgument::Callback(_) => unreachable!("callback arguments were handled above"),
                }).collect(),
            }
        };
        Ok(SpannedExpr::new(kind, span))
    }
}

/// Convenience function to parse an expression string into the span-erased AST.
///
/// ## Examples
///
/// ```
/// use simplified_schema::expression::{parse, Expr};
///
/// let expr = parse("foo || \"default\"").unwrap();
/// assert!(matches!(expr, Expr::LogicalOr { .. }));
/// ```
///
/// ## Errors
///
/// Returns an error for invalid syntax.
pub fn parse(input: &str) -> Result<Expr, ParseError> {
    Parser::new(input)?.parse()
}

/// Parses an expression string into the span-carrying [`SpannedExpr`] AST.
///
/// This is the primary parse: [`parse`] is exactly `parse_spanned(input)?.erase()`.
/// Use it when byte spans are needed (e.g. a language server mapping a cursor
/// or sub-expression back to source); every span is a byte-offset range into
/// `input`.
///
/// ## Examples
///
/// ```
/// use simplified_schema::expression::{parse_spanned, SpannedExprKind};
///
/// let expr = parse_spanned("foo || \"bar\"").unwrap();
/// assert_eq!(expr.span, 0..12);
/// assert!(matches!(expr.kind, SpannedExprKind::LogicalOr { .. }));
/// ```
///
/// ## Errors
///
/// Returns an error for invalid syntax.
pub fn parse_spanned(input: &str) -> Result<SpannedExpr, ParseError> {
    Parser::new(input)?.parse_spanned()
}

/// Diagnostic code for callback grammar errors and protected parameter names.
pub const INVALID_CALLBACK_CODE: &str = "dm.expression.invalid_callback";

/// Parses a callback (`pattern => body` or `pattern -> body`) into the
/// span-erased [`Callback`].
///
/// The pattern is one identifier or a nonempty `{a, b}` field list; the body
/// is one complete expression.
///
/// ## Errors
///
/// Returns an error for invalid syntax, including aliases, rest, defaults,
/// empty or duplicate fields, a missing arrow, or surplus text.
pub fn parse_callback(input: &str) -> Result<Callback, ParseError> {
    parse_callback_spanned(input).map(|callback| callback.erase())
}

/// Parses a callback into the span-carrying [`SpannedCallback`]; see
/// [`parse_callback`]. All spans are byte offsets into `input`.
///
/// ## Errors
///
/// Same as [`parse_callback`].
pub fn parse_callback_spanned(input: &str) -> Result<SpannedCallback, ParseError> {
    Parser::new(input)?.parse_callback_spanned()
}

/// Precedence table shared with the host's operator catalog.
///
/// Each entry is `(name, operators)` ordered from highest precedence to
/// lowest. Darkmatter's expression `semantics` catalog mirrors this table (a
/// Darkmatter test compares the two) so the parser remains the single source
/// of truth for precedence while the report surface can iterate it.
#[doc(hidden)]
pub const PRECEDENCE_TABLE: &[(&str, &str)] = &[
    ("Primary / member access", "literals, variables, function calls, `foo.bar`, `foo[0]`, `(expr)`"),
    ("Unary", "`!`, `-`"),
    ("Multiplicative", "`*`, `/`, `%`"),
    ("Additive", "`+`, `-`"),
    ("Comparison", "`==`, `!=`, `>`, `>=`, `<`, `<=`"),
    ("Logical AND", "`&&`"),
    ("Logical OR", "`||`"),
    ("Ternary", "`? :`"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expression::ast::ObjectEntry;

    fn field(key: &str, value: Expr) -> ObjectEntry {
        ObjectEntry::Field { key: key.to_string(), value }
    }

    mod callbacks {
        use super::*;
        use crate::expression::BindingPattern;

        fn var(name: &str) -> Expr {
            Expr::Variable(name.to_string())
        }

        #[test]
        fn both_arrows_parse_identically() {
            let fat = parse_callback("person => person.name").unwrap();
            let thin = parse_callback("person -> person.name").unwrap();
            assert_eq!(fat, thin);
            assert_eq!(fat.pattern, BindingPattern::Identifier("person".into()));
            assert_eq!(fat.body, var("person.name"));
        }

        #[test]
        fn spans_cover_pattern_arrow_and_body() {
            let callback = parse_callback_spanned("p -> p.age").unwrap();
            assert_eq!(callback.arrow, 2..4);
            assert_eq!(callback.body.span, 5..10);
            match &callback.pattern {
                SpannedBindingPattern::Identifier(name) => assert_eq!(name.span, 0..1),
                other => panic!("unexpected pattern {other:?}"),
            }
        }

        #[test]
        fn body_may_be_ternary_with_nested_calls() {
            let callback = parse_callback("x => x.a > 1 ? upper(trim(x.b)) : lower(x.c)").unwrap();
            assert!(matches!(callback.body, Expr::Ternary { .. }));
        }

        #[test]
        fn arrows_inside_strings_are_not_split() {
            let callback = parse_callback(r#"x => "a => b -> c""#).unwrap();
            assert_eq!(callback.body, Expr::StringLiteral("a => b -> c".to_string()));
        }

        #[test]
        fn dashed_identifiers_work_in_pattern_and_body() {
            let callback = parse_callback("my-item->my-item.first-name").unwrap();
            assert_eq!(callback.pattern, BindingPattern::Identifier("my-item".into()));
            assert_eq!(callback.body, var("my-item.first-name"));
        }

        #[test]
        fn field_pattern_preserves_order() {
            let callback = parse_callback("{ value, key } => key").unwrap();
            assert_eq!(
                callback.pattern,
                BindingPattern::Fields(vec!["value".into(), "key".into()])
            );
        }

        #[test]
        fn object_shorthand_body_lowers_in_order() {
            let callback = parse_callback("{key,value} => {value, key, n: 1}").unwrap();
            let Expr::ObjectLiteral(entries) = callback.body else {
                panic!("expected object literal");
            };
            let keys: Vec<_> = entries
                .iter()
                .map(|entry| match entry {
                    ObjectEntry::Field { key, .. } => key.as_str(),
                    ObjectEntry::Spread { .. } => panic!("no spread written"),
                })
                .collect();
            assert_eq!(keys, ["value", "key", "n"]);
            assert_eq!(*entries[0].value(), var("value"));
        }

        #[test]
        fn object_shorthand_matches_explicit_form() {
            assert_eq!(parse("{a, b}").unwrap(), parse("{a: a, b: b}").unwrap());
        }

        #[test]
        fn object_shorthand_keeps_duplicate_and_trailing_comma_rejection() {
            assert!(parse("{a, a}").is_err());
            assert!(parse("{a, a: 1}").is_err());
            assert!(parse("{a,}").is_err());
        }

        #[test]
        fn quoted_keys_have_no_shorthand() {
            assert!(parse(r#"{"a", b}"#).is_err());
        }

        #[test]
        fn ordinary_parse_rejects_arrows_in_value_positions() {
            for input in [
                "x => x",
                "x -> x",
                "[x -> x]",
                "{a: x => x}",
                "a ? x => x : 1",
                "a => b",
            ] {
                assert!(parse(input).is_err(), "{input:?} should be rejected");
            }
        }

        #[test]
        fn nested_callbacks_require_call_argument_positions() {
            assert!(parse_callback("x => y => y").is_err());
            assert!(parse_callback("x => f(y -> y)").is_ok());
        }

        #[test]
        fn call_arguments_preserve_callback_spans_and_erasure() {
            let source = "map(items, {key, value} -> value ? key : 'none')";
            let spanned = parse_spanned(source).unwrap();
            assert_eq!(spanned.erase(), parse(source).unwrap());
            let SpannedExprKind::CallbackCall { name, args } = &spanned.kind else {
                panic!("expected callback call");
            };
            assert_eq!(name, "map");
            assert_eq!(args.len(), 2);
            assert_eq!(args[0].span(), 4..9);
            let SpannedCallArgument::Callback(callback) = &args[1] else {
                panic!("expected callback argument");
            };
            assert_eq!(&source[callback.pattern_span.clone()], "{key, value}");
            assert_eq!(&source[callback.arrow.clone()], "->");
            assert_eq!(&source[callback.body.span.clone()], "value ? key : 'none'");
            assert_eq!(&source[args[1].span()], "{key, value} -> value ? key : 'none'");
        }

        #[test]
        fn nested_callbacks_and_commas_have_one_grammar() {
            for source in [
                "map([1, 2], x => filter([x, 3], y -> y > x))",
                "map([1], x -> x > 0 ? min(x, 2) : max(x, 3))",
                "f(x => x, y -> y, 3)",
                "map([1], my-item->my-item - 1)",
                "map({a: 1}, {key,value} => {key, value})",
                "map([1], x => 'a => b -> c')",
            ] {
                let parsed = parse_spanned(source).unwrap();
                assert_eq!(parsed.erase(), parse(source).unwrap(), "{source}");
                assert_eq!(parse(&parsed.erase().to_string()).unwrap(), parsed.erase(), "{source}");
            }
        }

        #[test]
        fn callbacks_cannot_escape_argument_positions() {
            for source in [
                "map([1], x => y => y)",
                "map([1], x => [y => y])",
                "map([1], x => {f: y -> y})",
                "map([1], x => 1 + y => y)",
                "map([1], x => true ? y => y : 1)",
                "map([1], (x, y) => x)",
                "map([1], () -> 1)",
                "map([1], {} => 1)",
                "map([1], {x, x} -> x)",
                "map([1], {x: y} => y)",
            ] {
                assert_eq!(parse(source).unwrap_err().diagnostic_code(), Some(INVALID_CALLBACK_CODE), "{source}");
            }
        }

        #[test]
        fn incomplete_callback_reports_the_shared_parser_location() {
            for source in ["map([1], x =>", "map([1], {x,", "map([1], x -> )"] {
                let error = parse_spanned(source).unwrap_err();
                assert!(error.position <= source.len(), "{source}: {error}");
                assert_eq!(parse(source).unwrap_err(), error);
            }
        }

        #[test]
        fn malformed_fields_are_rejected() {
            for input in ["{a,} => a", "{,a} => a", "{a b} => a", "{a => a", "{1} => 1", "{\"a\"} => 1", "{a.b} => 1"] {
                assert!(parse_callback(input).is_err(), "{input:?}");
            }
        }

        #[test]
        fn aliases_rest_and_defaults_are_rejected() {
            for input in ["{a: b} => b", "{a, ...rest} => a", "{...rest} => rest", "{a = 1} => a", "{a: b = 1} => b"] {
                assert!(parse_callback(input).is_err(), "{input:?}");
            }
        }

        #[test]
        fn empty_and_unsupported_patterns_are_rejected() {
            for input in ["{} => 1", "[a] => a", "(a) => a", "a, b => a", "a.b => a", "1 => 1", "=> 1"] {
                assert!(parse_callback(input).is_err(), "{input:?}");
            }
        }

        #[test]
        fn duplicate_fields_are_rejected() {
            let error = parse_callback("{a, b, a} => a").unwrap_err();
            assert!(error.message.contains("duplicate"), "{error}");
            assert_eq!(error.position, 7);
        }

        #[test]
        fn missing_arrow_or_body_is_rejected() {
            for input in ["", "x", "x x", "x =", "x >", "x =>", "x ->", "{a}"] {
                assert!(parse_callback(input).is_err(), "{input:?}");
            }
        }

        #[test]
        fn surplus_text_is_rejected() {
            for input in ["x => x y", "x => x )", "x => x => x", "x => x,"] {
                assert!(parse_callback(input).is_err(), "{input:?}");
            }
        }

        #[test]
        fn subtraction_and_comparison_are_unchanged() {
            assert!(matches!(parse("a - b").unwrap(), Expr::Binary { .. }));
            assert!(matches!(parse("a - 1").unwrap(), Expr::Binary { .. }));
            assert!(matches!(parse("a - -b").unwrap(), Expr::Binary { .. }));
            assert!(matches!(parse("a > b").unwrap(), Expr::Comparison { .. }));
            assert!(matches!(parse("a >= b").unwrap(), Expr::Comparison { .. }));
            assert!(matches!(parse("a == b").unwrap(), Expr::Comparison { .. }));
            assert!(parse("a - > b").is_err());
            assert!(parse("a && b > 1 || c").is_ok());
        }
    }

    mod simple_expressions {
        use super::*;

        #[test]
        fn parses_simple_variable() {
            let expr = parse("foo").unwrap();
            assert!(matches!(expr, Expr::Variable(name) if name == "foo"));
        }

        #[test]
        fn parses_dotted_variable() {
            let expr = parse("user.name").unwrap();
            assert!(matches!(expr, Expr::Variable(name) if name == "user.name"));
        }

        #[test]
        fn parses_context_variable() {
            let expr = parse("ctx.today").unwrap();
            assert!(matches!(expr, Expr::Variable(name) if name == "ctx.today"));
        }

        #[test]
        fn parses_env_variable() {
            let expr = parse("env.HOME").unwrap();
            assert!(matches!(expr, Expr::Variable(name) if name == "env.HOME"));
        }

        #[test]
        fn parses_unary_not() {
            let expr = parse("!missing").unwrap();
            assert!(matches!(expr, Expr::UnaryNot(_)));
        }

        #[test]
        fn parses_string_literal() {
            let expr = parse(r#""hello world""#).unwrap();
            assert!(matches!(expr, Expr::StringLiteral(s) if s == "hello world"));
        }

        #[test]
        fn parses_single_quoted_string() {
            let expr = parse("'hello'").unwrap();
            assert!(matches!(expr, Expr::StringLiteral(s) if s == "hello"));
        }

        #[test]
        fn parses_integer() {
            let expr = parse("42").unwrap();
            assert!(matches!(expr, Expr::NumberLiteral(n) if n == 42.0));
        }

        #[test]
        fn parses_float() {
            let expr = parse("3.15").unwrap();
            match expr {
                Expr::NumberLiteral(n) => assert!((n - 3.15).abs() < f64::EPSILON),
                _ => panic!("Expected NumberLiteral"),
            }
        }

        #[test]
        fn parses_negative_number() {
            // Negative numbers are now represented as UnaryMinus over a positive literal.
            let expr = parse("-42").unwrap();
            match expr {
                Expr::UnaryMinus(inner) => {
                    assert!(matches!(*inner, Expr::NumberLiteral(n) if n == 42.0));
                }
                other => panic!("Expected UnaryMinus, got {other:?}"),
            }
        }

        #[test]
        fn parses_true_literal() {
            let expr = parse("true").unwrap();
            assert!(matches!(expr, Expr::BoolLiteral(b) if b));
        }

        #[test]
        fn parses_false_literal() {
            let expr = parse("false").unwrap();
            assert!(matches!(expr, Expr::BoolLiteral(b) if !b));
        }

        #[test]
        fn parses_ternary_with_bool_literals() {
            let expr = parse("enabled ? true : false").unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "enabled"));
                    assert!(matches!(*then_branch, Expr::BoolLiteral(true)));
                    assert!(matches!(*else_branch, Expr::BoolLiteral(false)));
                }
                _ => panic!("Expected Ternary"),
            }
        }
    }

    mod logical_or_expressions {
        use super::*;

        #[test]
        fn parses_logical_or() {
            let expr = parse(r#"foo || "default""#).unwrap();
            match expr {
                Expr::LogicalOr { left, right } => {
                    assert!(matches!(*left, Expr::Variable(ref n) if n == "foo"));
                    assert!(matches!(*right, Expr::StringLiteral(ref s) if s == "default"));
                }
                _ => panic!("Expected LogicalOr"),
            }
        }

        #[test]
        fn parses_logical_or_with_variable() {
            let expr = parse("foo || bar").unwrap();
            match expr {
                Expr::LogicalOr { left, right } => {
                    assert!(matches!(*left, Expr::Variable(ref n) if n == "foo"));
                    assert!(matches!(*right, Expr::Variable(ref n) if n == "bar"));
                }
                _ => panic!("Expected LogicalOr"),
            }
        }

        #[test]
        fn parses_chained_logical_or() {
            // foo || bar || baz parses as ((foo || bar) || baz)
            let expr = parse("foo || bar || baz").unwrap();
            match expr {
                Expr::LogicalOr { left, right } => {
                    // The right operand is baz
                    assert!(matches!(*right, Expr::Variable(ref n) if n == "baz"));
                    // The left operand is (foo || bar)
                    match *left {
                        Expr::LogicalOr {
                            left: p2,
                            right: f2,
                        } => {
                            assert!(matches!(*p2, Expr::Variable(ref n) if n == "foo"));
                            assert!(matches!(*f2, Expr::Variable(ref n) if n == "bar"));
                        }
                        _ => panic!("Expected nested LogicalOr"),
                    }
                }
                _ => panic!("Expected LogicalOr"),
            }
        }

        #[test]
        fn parses_env_logical_or() {
            let expr = parse(r#"env.FAVORITE_COLOR || "unknown""#).unwrap();
            match expr {
                Expr::LogicalOr { left, right } => {
                    assert!(matches!(*left, Expr::Variable(ref n) if n == "env.FAVORITE_COLOR"));
                    assert!(matches!(*right, Expr::StringLiteral(ref s) if s == "unknown"));
                }
                _ => panic!("Expected LogicalOr"),
            }
        }

        #[test]
        fn parses_double_pipe_as_logical_or() {
            let expr = parse(r#"plan || "plan.md""#).unwrap();
            match expr {
                Expr::LogicalOr { left, right } => {
                    assert!(matches!(*left, Expr::Variable(ref n) if n == "plan"));
                    assert!(matches!(*right, Expr::StringLiteral(ref s) if s == "plan.md"));
                }
                _ => panic!("Expected LogicalOr"),
            }
        }
    }

    mod ternary_expressions {
        use super::*;

        #[test]
        fn parses_ternary() {
            let expr = parse(r#"x ? "yes" : "no""#).unwrap();
            assert!(matches!(expr, Expr::Ternary { .. }));
        }

        #[test]
        fn parses_ternary_details() {
            let expr = parse(r#"active ? "on" : "off""#).unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "active"));
                    assert!(matches!(*then_branch, Expr::StringLiteral(ref s) if s == "on"));
                    assert!(matches!(*else_branch, Expr::StringLiteral(ref s) if s == "off"));
                }
                _ => panic!("Expected Ternary"),
            }
        }

        #[test]
        fn parses_ternary_with_variables() {
            let expr = parse("x ? y : z").unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "x"));
                    assert!(matches!(*then_branch, Expr::Variable(ref n) if n == "y"));
                    assert!(matches!(*else_branch, Expr::Variable(ref n) if n == "z"));
                }
                _ => panic!("Expected Ternary"),
            }
        }

        #[test]
        fn parses_ternary_with_logical_or_in_branches() {
            // x ? (a || b) : (c || d)
            let expr = parse(r#"x ? a || b : c || d"#).unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "x"));
                    assert!(matches!(*then_branch, Expr::LogicalOr { .. }));
                    assert!(matches!(*else_branch, Expr::LogicalOr { .. }));
                }
                _ => panic!("Expected Ternary"),
            }
        }

        #[test]
        fn parses_nested_ternary_in_true_branch() {
            // a ? b ? c : d : e parses as a ? (b ? c : d) : e
            let expr = parse("a ? b ? c : d : e").unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "a"));
                    assert!(matches!(*else_branch, Expr::Variable(ref n) if n == "e"));
                    // then_branch should itself be a ternary
                    match *then_branch {
                        Expr::Ternary {
                            condition: inner_cond,
                            then_branch: inner_then,
                            else_branch: inner_else,
                        } => {
                            assert!(matches!(*inner_cond, Expr::Variable(ref n) if n == "b"));
                            assert!(matches!(*inner_then, Expr::Variable(ref n) if n == "c"));
                            assert!(matches!(*inner_else, Expr::Variable(ref n) if n == "d"));
                        }
                        _ => panic!("Expected nested Ternary in then_branch"),
                    }
                }
                _ => panic!("Expected Ternary"),
            }
        }

        #[test]
        fn parses_nested_ternary_in_false_branch() {
            // a ? b : c ? d : e parses as a ? b : (c ? d : e)
            let expr = parse("a ? b : c ? d : e").unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "a"));
                    assert!(matches!(*then_branch, Expr::Variable(ref n) if n == "b"));
                    // else_branch should itself be a ternary
                    match *else_branch {
                        Expr::Ternary {
                            condition: inner_cond,
                            then_branch: inner_then,
                            else_branch: inner_else,
                        } => {
                            assert!(matches!(*inner_cond, Expr::Variable(ref n) if n == "c"));
                            assert!(matches!(*inner_then, Expr::Variable(ref n) if n == "d"));
                            assert!(matches!(*inner_else, Expr::Variable(ref n) if n == "e"));
                        }
                        _ => panic!("Expected nested Ternary in else_branch"),
                    }
                }
                _ => panic!("Expected Ternary"),
            }
        }

        #[test]
        fn parses_parenthesized_nested_ternary() {
            // a ? (b ? c : d) : e
            let expr = parse("a ? (b ? c : d) : e").unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "a"));
                    assert!(matches!(*else_branch, Expr::Variable(ref n) if n == "e"));
                    match *then_branch {
                        Expr::Paren(inner) => match *inner {
                            Expr::Ternary {
                                condition: inner_cond,
                                then_branch: inner_then,
                                else_branch: inner_else,
                            } => {
                                assert!(matches!(*inner_cond, Expr::Variable(ref n) if n == "b"));
                                assert!(matches!(*inner_then, Expr::Variable(ref n) if n == "c"));
                                assert!(matches!(*inner_else, Expr::Variable(ref n) if n == "d"));
                            }
                            _ => panic!("Expected nested Ternary inside Paren"),
                        },
                        _ => panic!("Expected Paren wrapping nested Ternary in then_branch"),
                    }
                }
                _ => panic!("Expected Ternary"),
            }
        }

        #[test]
        fn parses_deeply_nested_ternary() {
            // a ? b ? c ? d : e : f : g
            let expr = parse("a ? b ? c ? d : e : f : g").unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "a"));
                    assert!(matches!(*else_branch, Expr::Variable(ref n) if n == "g"));
                    match *then_branch {
                        Expr::Ternary {
                            condition: inner_cond,
                            then_branch: inner_then,
                            else_branch: inner_else,
                        } => {
                            assert!(matches!(*inner_cond, Expr::Variable(ref n) if n == "b"));
                            assert!(matches!(*inner_else, Expr::Variable(ref n) if n == "f"));
                            match *inner_then {
                                Expr::Ternary {
                                    condition: deepest_cond,
                                    then_branch: deepest_then,
                                    else_branch: deepest_else,
                                } => {
                                    assert!(
                                        matches!(*deepest_cond, Expr::Variable(ref n) if n == "c")
                                    );
                                    assert!(
                                        matches!(*deepest_then, Expr::Variable(ref n) if n == "d")
                                    );
                                    assert!(
                                        matches!(*deepest_else, Expr::Variable(ref n) if n == "e")
                                    );
                                }
                                _ => panic!("Expected deepest Ternary"),
                            }
                        }
                        _ => panic!("Expected nested Ternary in then_branch"),
                    }
                }
                _ => panic!("Expected Ternary"),
            }
        }
    }

    mod comparison_expressions {
        use super::*;

        #[test]
        fn parses_equality() {
            let expr = parse("a == b").unwrap();
            match expr {
                Expr::Comparison { left, op, right } => {
                    assert!(matches!(*left, Expr::Variable(ref n) if n == "a"));
                    assert_eq!(op, ComparisonOp::Equal);
                    assert!(matches!(*right, Expr::Variable(ref n) if n == "b"));
                }
                _ => panic!("Expected Comparison"),
            }
        }

        #[test]
        fn parses_inequality() {
            let expr = parse("a != b").unwrap();
            match expr {
                Expr::Comparison { op, .. } => {
                    assert_eq!(op, ComparisonOp::NotEqual);
                }
                _ => panic!("Expected Comparison"),
            }
        }

        #[test]
        fn parses_greater_than() {
            let expr = parse("count > 0").unwrap();
            match expr {
                Expr::Comparison { left, op, right } => {
                    assert!(matches!(*left, Expr::Variable(ref n) if n == "count"));
                    assert_eq!(op, ComparisonOp::GreaterThan);
                    assert!(matches!(*right, Expr::NumberLiteral(n) if n == 0.0));
                }
                _ => panic!("Expected Comparison"),
            }
        }

        #[test]
        fn parses_greater_than_or_equal() {
            let expr = parse("x >= y").unwrap();
            match expr {
                Expr::Comparison { op, .. } => {
                    assert_eq!(op, ComparisonOp::GreaterThanOrEqual);
                }
                _ => panic!("Expected Comparison"),
            }
        }

        #[test]
        fn parses_less_than() {
            let expr = parse("a < b").unwrap();
            match expr {
                Expr::Comparison { op, .. } => {
                    assert_eq!(op, ComparisonOp::LessThan);
                }
                _ => panic!("Expected Comparison"),
            }
        }

        #[test]
        fn parses_comparison_with_string() {
            let expr = parse(r#"color == "red""#).unwrap();
            match expr {
                Expr::Comparison { left, op, right } => {
                    assert!(matches!(*left, Expr::Variable(ref n) if n == "color"));
                    assert_eq!(op, ComparisonOp::Equal);
                    assert!(matches!(*right, Expr::StringLiteral(ref s) if s == "red"));
                }
                _ => panic!("Expected Comparison"),
            }
        }
    }

    mod combined_expressions {
        use super::*;

        #[test]
        fn parses_comparison_ternary() {
            let expr = parse(r#"a == b ? "equal" : "different""#).unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Comparison { .. }));
                    assert!(matches!(*then_branch, Expr::StringLiteral(ref s) if s == "equal"));
                    assert!(matches!(*else_branch, Expr::StringLiteral(ref s) if s == "different"));
                }
                _ => panic!("Expected Ternary"),
            }
        }

        #[test]
        fn parses_count_ternary() {
            let expr = parse(r#"count > 0 ? "has items" : "empty""#).unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    match *condition {
                        Expr::Comparison { left, op, right } => {
                            assert!(matches!(*left, Expr::Variable(ref n) if n == "count"));
                            assert_eq!(op, ComparisonOp::GreaterThan);
                            assert!(matches!(*right, Expr::NumberLiteral(n) if n == 0.0));
                        }
                        _ => panic!("Expected Comparison in condition"),
                    }
                    assert!(matches!(*then_branch, Expr::StringLiteral(ref s) if s == "has items"));
                    assert!(matches!(*else_branch, Expr::StringLiteral(ref s) if s == "empty"));
                }
                _ => panic!("Expected Ternary"),
            }
        }

        #[test]
        fn parses_complex_nested() {
            // Test: foo || bar ? "truthy" : "falsy"
            // This should parse as: (foo || bar) ? "truthy" : "falsy"
            // But actually per precedence: foo || (bar ? "truthy" : "falsy")
            // Wait, ternary has lowest precedence, so:
            // ternary parses logical OR first, which consumes foo || bar
            // then sees ?, so the condition is (foo || bar)
            let expr = parse(r#"foo || bar ? "truthy" : "falsy""#).unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    // Condition should be foo || bar
                    assert!(matches!(*condition, Expr::LogicalOr { .. }));
                    assert!(matches!(*then_branch, Expr::StringLiteral(ref s) if s == "truthy"));
                    assert!(matches!(*else_branch, Expr::StringLiteral(ref s) if s == "falsy"));
                }
                _ => panic!("Expected Ternary"),
            }
        }
    }

    mod function_calls {
        use super::*;

        #[test]
        fn parses_function_call_no_args() {
            let expr = parse("now()").unwrap();
            match expr {
                Expr::FunctionCall { name, args } => {
                    assert_eq!(name, "now");
                    assert!(args.is_empty());
                }
                _ => panic!("Expected FunctionCall"),
            }
        }

        #[test]
        fn parses_function_call_one_arg() {
            let expr = parse("length(items)").unwrap();
            match expr {
                Expr::FunctionCall { name, args } => {
                    assert_eq!(name, "length");
                    assert_eq!(args.len(), 1);
                    assert!(matches!(&args[0], Expr::Variable(n) if n == "items"));
                }
                _ => panic!("Expected FunctionCall"),
            }
        }

        #[test]
        fn parses_function_call_multiple_args() {
            let expr = parse("number(value, 0)").unwrap();
            match expr {
                Expr::FunctionCall { name, args } => {
                    assert_eq!(name, "number");
                    assert_eq!(args.len(), 2);
                    assert!(matches!(&args[0], Expr::Variable(n) if n == "value"));
                    assert!(matches!(&args[1], Expr::NumberLiteral(n) if *n == 0.0));
                }
                _ => panic!("Expected FunctionCall"),
            }
        }

        #[test]
        fn parses_function_with_string_arg() {
            let expr = parse(r#"format(date, "YYYY-MM-DD")"#).unwrap();
            match expr {
                Expr::FunctionCall { name, args } => {
                    assert_eq!(name, "format");
                    assert_eq!(args.len(), 2);
                    assert!(matches!(&args[0], Expr::Variable(n) if n == "date"));
                    assert!(matches!(&args[1], Expr::StringLiteral(s) if s == "YYYY-MM-DD"));
                }
                _ => panic!("Expected FunctionCall"),
            }
        }

        #[test]
        fn parses_nested_function_call() {
            let expr = parse("upper(lower(text))").unwrap();
            match expr {
                Expr::FunctionCall { name, args } => {
                    assert_eq!(name, "upper");
                    assert_eq!(args.len(), 1);
                    match &args[0] {
                        Expr::FunctionCall { name: inner, args } => {
                            assert_eq!(inner, "lower");
                            assert_eq!(args.len(), 1);
                        }
                        _ => panic!("Expected nested FunctionCall"),
                    }
                }
                _ => panic!("Expected FunctionCall"),
            }
        }

        #[test]
        fn parses_function_with_expression_arg() {
            // length(items || defaults)
            let expr = parse("length(items || defaults)").unwrap();
            match expr {
                Expr::FunctionCall { name, args } => {
                    assert_eq!(name, "length");
                    assert_eq!(args.len(), 1);
                    assert!(matches!(&args[0], Expr::LogicalOr { .. }));
                }
                _ => panic!("Expected FunctionCall"),
            }
        }
    }

    mod parentheses {
        use super::*;

        #[test]
        fn parses_parenthesized_expression() {
            let expr = parse("(foo)").unwrap();
            assert!(
                matches!(expr, Expr::Paren(inner) if matches!(*inner, Expr::Variable(ref name) if name == "foo"))
            );
        }

        #[test]
        fn parses_nested_parentheses() {
            let expr = parse("((foo))").unwrap();
            match expr {
                Expr::Paren(outer) => match *outer {
                    Expr::Paren(inner) => {
                        assert!(matches!(*inner, Expr::Variable(ref name) if name == "foo"));
                    }
                    _ => panic!("Expected inner Paren"),
                },
                _ => panic!("Expected Paren"),
            }
        }

        #[test]
        fn parses_parenthesized_logical_or() {
            let expr = parse("(foo || bar)").unwrap();
            assert!(matches!(expr, Expr::Paren(inner) if matches!(*inner, Expr::LogicalOr { .. })));
        }

        #[test]
        fn parses_parentheses_in_ternary() {
            // (a || b) ? c : d
            let expr = parse("(a || b) ? c : d").unwrap();
            match expr {
                Expr::Ternary { condition, .. } => {
                    assert!(
                        matches!(*condition, Expr::Paren(inner) if matches!(*inner, Expr::LogicalOr { .. }))
                    );
                }
                _ => panic!("Expected Ternary"),
            }
        }
    }

    mod error_cases {
        use super::*;

        #[test]
        fn error_empty_input() {
            let result = parse("");
            assert!(result.is_err());
        }

        #[test]
        fn error_bare_pipe() {
            let err = parse(r#"foo | "default""#).unwrap_err();
            assert_eq!(err.message, "Unexpected '|'. Use '||'.");
        }

        #[test]
        fn error_unclosed_paren() {
            let result = parse("(foo");
            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(err.message.contains("')'"));
        }

        #[test]
        fn error_extra_paren() {
            let result = parse("foo)");
            assert!(result.is_err());
        }

        #[test]
        fn error_missing_ternary_colon() {
            let result = parse(r#"x ? "yes""#);
            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(err.message.contains("':'"));
        }

        #[test]
        fn error_missing_ternary_else() {
            let result = parse("x ? y :");
            assert!(result.is_err());
        }

        #[test]
        fn error_paren_around_bare_colon_in_ternary() {
            // a ? (b : c) — colon inside parentheses without matching ?
            let result = parse("a ? (b : c)");
            assert!(result.is_err(), "colon inside parens without ? should fail");
        }

        #[test]
        fn error_unmatched_paren_in_ternary() {
            // a ? b) : c
            let result = parse("a ? b) : c");
            assert!(result.is_err(), "unmatched ')' should fail");
        }

        #[test]
        fn error_unbalanced_paren_in_nested_ternary() {
            // a ? (b ? c : d
            let result = parse("a ? (b ? c : d");
            assert!(result.is_err(), "missing closing ')' should fail");
            let err = result.unwrap_err();
            assert!(err.message.contains("')'"));
        }

        #[test]
        fn error_trailing_pipe() {
            let result = parse("foo ||");
            assert!(result.is_err());
        }

        #[test]
        fn error_leading_pipe() {
            let result = parse("|| foo");
            assert!(result.is_err());
        }

        #[test]
        fn error_unclosed_function() {
            let result = parse("length(foo");
            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(err.message.contains("')'"));
        }

        #[test]
        fn error_lexer_propagation() {
            // Test that lexer errors are properly converted
            let result = parse(r#""unclosed"#);
            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(err.message.contains("Unterminated"));
        }

        #[test]
        fn error_invalid_token() {
            let result = parse("@invalid");
            assert!(result.is_err());
        }

        #[test]
        fn error_trailing_content() {
            let result = parse("foo bar");
            assert!(result.is_err());
            let err = result.unwrap_err();
            assert!(err.message.contains("end of expression"));
        }

        #[test]
        fn error_invalid_groupings_from_spec() {
            // a group can not encapsulate both the true and false path of the top level comparison
            assert!(parse("a ? ( b ? 'tt' : 'tf' : c ? 'ft' : 'ff' )").is_err());

            // unbalanced: missing closing
            assert!(parse("a ? ( b ? 'tt' : 'tf' : c ? 'ft' : 'ff'").is_err());

            // unbalanced: missing opening (parenthesis must wrap a complete pattern)
            assert!(parse("a ? b ? 'tt' : 'tf' : c ? ('ft' : 'ff')").is_err());

            // parenthesis must wrap a complete pattern
            assert!(parse("a ? b ? ( 'tt' : 'tf' ) : c ? ( 'ft' : 'ff' )").is_err());

            // parenthesis encapsulates part of top level but not full
            assert!(parse("a ? b ( ? 'tt' : 'tf' ) : c ( ? 'ft' : 'ff' )").is_err());
        }
    }

    mod parse_error_display {
        use super::*;

        #[test]
        fn error_display() {
            let err = ParseError::new("Test error", 5, SyntaxFailure::of(SyntaxRule::UnexpectedToken));
            assert_eq!(err.to_string(), "Test error at position 5");
        }

        #[test]
        fn error_unexpected() {
            let err = ParseError::unexpected("expression", &Token::Pipe, 3);
            assert_eq!(
                err.to_string(),
                "Expected expression, found '|' at position 3"
            );
        }
    }

    mod roundtrip {
        use super::*;

        #[test]
        fn roundtrip_simple_variable() {
            let input = "foo";
            let expr = parse(input).unwrap();
            assert_eq!(expr.to_string(), "foo");
        }

        #[test]
        fn roundtrip_bool_literal() {
            let expr = parse("true").unwrap();
            assert_eq!(expr.to_string(), "true");
            let expr = parse("false").unwrap();
            assert_eq!(expr.to_string(), "false");
        }

        #[test]
        fn roundtrip_parenthesized_variable() {
            let expr = parse("(foo)").unwrap();
            assert_eq!(expr.to_string(), "(foo)");
        }

        #[test]
        fn roundtrip_parenthesized_logical_or() {
            let expr = parse(r#"(foo || "default")"#).unwrap();
            assert_eq!(expr.to_string(), "(foo || \"default\")");
        }

        #[test]
        fn roundtrip_logical_or() {
            let expr = parse(r#"foo || "default""#).unwrap();
            assert_eq!(expr.to_string(), "foo || \"default\"");
        }

        #[test]
        fn roundtrip_ternary() {
            let expr = parse(r#"x ? "yes" : "no""#).unwrap();
            assert_eq!(expr.to_string(), "x ? \"yes\" : \"no\"");
        }

        #[test]
        fn roundtrip_comparison() {
            let expr = parse("count > 0").unwrap();
            assert_eq!(expr.to_string(), "count > 0");
        }

        #[test]
        fn roundtrip_function() {
            let expr = parse("length(items)").unwrap();
            assert_eq!(expr.to_string(), "length(items)");
        }
    }

    mod arithmetic {
        use super::*;
        use crate::expression::ast::BinaryOp;

        fn extract_binary(expr: &Expr) -> (BinaryOp, &Expr, &Expr) {
            match expr {
                Expr::Binary { op, left, right } => (*op, left.as_ref(), right.as_ref()),
                other => panic!("expected Binary, got {other:?}"),
            }
        }

        #[test]
        fn parses_addition() {
            let (op, left, right) = {
                let expr = parse("a + b").unwrap();
                let (op, l, r) = extract_binary(&expr);
                (op, l.clone(), r.clone())
            };
            assert_eq!(op, BinaryOp::Add);
            assert!(matches!(left, Expr::Variable(ref n) if n == "a"));
            assert!(matches!(right, Expr::Variable(ref n) if n == "b"));
        }

        #[test]
        fn parses_all_arithmetic_ops() {
            for (src, expected) in [
                ("a + b", BinaryOp::Add),
                ("a - b", BinaryOp::Sub),
                ("a * b", BinaryOp::Mul),
                ("a / b", BinaryOp::Div),
                ("a % b", BinaryOp::Mod),
            ] {
                let expr = parse(src).unwrap();
                let (op, _, _) = extract_binary(&expr);
                assert_eq!(op, expected, "for source {src}");
            }
        }

        #[test]
        fn subtraction_is_left_associative() {
            // a - b - c parses as (a - b) - c
            let expr = parse("a - b - c").unwrap();
            let (outer_op, outer_left, outer_right) = extract_binary(&expr);
            assert_eq!(outer_op, BinaryOp::Sub);
            assert!(matches!(outer_right, Expr::Variable(n) if n == "c"));
            let (inner_op, inner_left, inner_right) = extract_binary(outer_left);
            assert_eq!(inner_op, BinaryOp::Sub);
            assert!(matches!(inner_left, Expr::Variable(n) if n == "a"));
            assert!(matches!(inner_right, Expr::Variable(n) if n == "b"));
        }

        #[test]
        fn division_is_left_associative() {
            // a / b / c parses as (a / b) / c
            let expr = parse("a / b / c").unwrap();
            let (outer_op, outer_left, outer_right) = extract_binary(&expr);
            assert_eq!(outer_op, BinaryOp::Div);
            assert!(matches!(outer_right, Expr::Variable(n) if n == "c"));
            let (inner_op, _, _) = extract_binary(outer_left);
            assert_eq!(inner_op, BinaryOp::Div);
        }

        #[test]
        fn logical_or_is_left_associative() {
            // a || b || c parses as (a || b) || c
            let expr = parse("a || b || c").unwrap();
            match expr {
                Expr::LogicalOr { left, right } => {
                    assert!(matches!(*right, Expr::Variable(ref n) if n == "c"));
                    assert!(matches!(*left, Expr::LogicalOr { .. }));
                }
                other => panic!("expected LogicalOr, got {other:?}"),
            }
        }

        #[test]
        fn multiplicative_binds_tighter_than_additive() {
            // a + b * c parses as a + (b * c)
            let expr = parse("a + b * c").unwrap();
            let (top_op, top_left, top_right) = extract_binary(&expr);
            assert_eq!(top_op, BinaryOp::Add);
            assert!(matches!(top_left, Expr::Variable(n) if n == "a"));
            let (inner_op, _, _) = extract_binary(top_right);
            assert_eq!(inner_op, BinaryOp::Mul);
        }

        #[test]
        fn additive_binds_tighter_than_comparison() {
            // a + b <= c parses as (a + b) <= c
            let expr = parse("a + b <= c").unwrap();
            match expr {
                Expr::Comparison { left, op, right } => {
                    assert_eq!(op, ComparisonOp::LessThanOrEqual);
                    let (inner_op, _, _) = extract_binary(left.as_ref());
                    assert_eq!(inner_op, BinaryOp::Add);
                    assert!(matches!(*right, Expr::Variable(ref n) if n == "c"));
                }
                other => panic!("expected Comparison, got {other:?}"),
            }
        }

        #[test]
        fn comparison_binds_tighter_than_logical_or() {
            // a + b * c <= d || e parses as ((a + b * c) <= d) || e
            let expr = parse("a + b * c <= d || e").unwrap();
            match expr {
                Expr::LogicalOr { left, right } => {
                    assert!(matches!(*right, Expr::Variable(ref n) if n == "e"));
                    assert!(matches!(*left, Expr::Comparison { .. }));
                }
                other => panic!("expected LogicalOr, got {other:?}"),
            }
        }

        #[test]
        fn unary_minus_on_variable() {
            let expr = parse("-a").unwrap();
            match expr {
                Expr::UnaryMinus(inner) => {
                    assert!(matches!(*inner, Expr::Variable(ref n) if n == "a"));
                }
                other => panic!("expected UnaryMinus, got {other:?}"),
            }
        }

        #[test]
        fn unary_minus_in_subtraction_no_space() {
            // 5-3 is left=5, op=Sub, right=3
            let expr = parse("5-3").unwrap();
            let (op, left, right) = extract_binary(&expr);
            assert_eq!(op, BinaryOp::Sub);
            assert!(matches!(left, Expr::NumberLiteral(n) if *n == 5.0));
            assert!(matches!(right, Expr::NumberLiteral(n) if *n == 3.0));
        }

        #[test]
        fn unary_minus_after_operator() {
            // 5 + -3 is 5 + (-3)
            let expr = parse("5 + -3").unwrap();
            let (op, _, right) = extract_binary(&expr);
            assert_eq!(op, BinaryOp::Add);
            assert!(matches!(right, Expr::UnaryMinus(_)));
        }
    }

    mod bracket_access {
        use super::*;

        #[test]
        fn parses_simple_index() {
            let expr = parse("items[0]").unwrap();
            match expr {
                Expr::Index { base, index } => {
                    assert!(matches!(*base, Expr::Variable(ref n) if n == "items"));
                    assert!(matches!(*index, Expr::NumberLiteral(n) if n == 0.0));
                }
                other => panic!("expected Index, got {other:?}"),
            }
        }

        #[test]
        fn parses_negative_index() {
            let expr = parse("items[-1]").unwrap();
            match expr {
                Expr::Index { base, index } => {
                    assert!(matches!(*base, Expr::Variable(ref n) if n == "items"));
                    match *index {
                        Expr::UnaryMinus(inner) => {
                            assert!(matches!(*inner, Expr::NumberLiteral(n) if n == 1.0));
                        }
                        other => panic!("expected UnaryMinus index, got {other:?}"),
                    }
                }
                other => panic!("expected Index, got {other:?}"),
            }
        }

        #[test]
        fn parses_string_key() {
            let expr = parse(r#"config["key"]"#).unwrap();
            match expr {
                Expr::Index { base, index } => {
                    assert!(matches!(*base, Expr::Variable(ref n) if n == "config"));
                    assert!(matches!(*index, Expr::StringLiteral(ref s) if s == "key"));
                }
                other => panic!("expected Index, got {other:?}"),
            }
        }

        #[test]
        fn parses_chained_bracket_access() {
            // config["key"][0]
            let expr = parse(r#"config["key"][0]"#).unwrap();
            match expr {
                Expr::Index { base, index } => {
                    assert!(matches!(*index, Expr::NumberLiteral(n) if n == 0.0));
                    assert!(matches!(*base, Expr::Index { .. }));
                }
                other => panic!("expected outer Index, got {other:?}"),
            }
        }

        #[test]
        fn parses_index_then_member_access() {
            // items[-1].name
            let expr = parse("items[-1].name").unwrap();
            match expr {
                Expr::MemberAccess { base, name } => {
                    assert_eq!(name, "name");
                    assert!(matches!(*base, Expr::Index { .. }));
                }
                other => panic!("expected MemberAccess, got {other:?}"),
            }
        }

        #[test]
        fn member_access_after_paren() {
            let expr = parse("(foo).bar").unwrap();
            match expr {
                Expr::MemberAccess { base, name } => {
                    assert_eq!(name, "bar");
                    assert!(matches!(*base, Expr::Paren(_)));
                }
                other => panic!("expected MemberAccess, got {other:?}"),
            }
        }

        #[test]
        fn dotted_variable_then_bracket() {
            // foo.bar[0] — dotted path is a single Variable, followed by Index.
            let expr = parse("foo.bar[0]").unwrap();
            match expr {
                Expr::Index { base, index } => {
                    assert!(matches!(*base, Expr::Variable(ref n) if n == "foo.bar"));
                    assert!(matches!(*index, Expr::NumberLiteral(n) if n == 0.0));
                }
                other => panic!("expected Index, got {other:?}"),
            }
        }

        #[test]
        fn rejects_numeric_dot_access() {
            let result = parse("foo.0");
            assert!(result.is_err(), "foo.0 should be rejected");
            let err = result.unwrap_err();
            assert!(
                err.message.contains("Numeric dot access"),
                "expected numeric-dot-access error, got: {}",
                err.message
            );
        }
    }

    mod ternary_associativity {
        use super::*;

        #[test]
        fn ternary_is_right_associative_for_else_branch() {
            // a ? b : c ? d : e parses as a ? b : (c ? d : e)
            let expr = parse("a ? b : c ? d : e").unwrap();
            match expr {
                Expr::Ternary {
                    condition,
                    then_branch,
                    else_branch,
                } => {
                    assert!(matches!(*condition, Expr::Variable(ref n) if n == "a"));
                    assert!(matches!(*then_branch, Expr::Variable(ref n) if n == "b"));
                    assert!(matches!(*else_branch, Expr::Ternary { .. }));
                }
                other => panic!("expected Ternary, got {other:?}"),
            }
        }
    }

    mod logical_operators {
        use super::*;

        fn extract_call(expr: &Expr) -> (&str, &[Expr]) {
            match expr {
                Expr::FunctionCall { name, args } => (name.as_str(), args.as_slice()),
                other => panic!("expected FunctionCall, got {other:?}"),
            }
        }

        fn extract_or(expr: &Expr) -> (&Expr, &Expr) {
            match expr {
                Expr::LogicalOr { left, right } => (left, right),
                other => panic!("expected LogicalOr, got {other:?}"),
            }
        }

        fn unparen(expr: &Expr) -> &Expr {
            match expr {
                Expr::Paren(inner) => inner,
                other => panic!("expected Paren, got {other:?}"),
            }
        }

        #[test]
        fn parses_infix_and() {
            let expr = parse("a && b").unwrap();
            let (name, args) = extract_call(&expr);
            assert_eq!(name, "and");
            assert_eq!(args.len(), 2);
            assert!(matches!(&args[0], Expr::Variable(n) if n == "a"));
            assert!(matches!(&args[1], Expr::Variable(n) if n == "b"));
        }

        #[test]
        fn parses_infix_or_as_logical_or_node() {
            // `||` keeps its own node; it is never lowered to `or(a, b)`.
            let expr = parse("a || b").unwrap();
            let (left, right) = extract_or(&expr);
            assert!(matches!(left, Expr::Variable(n) if n == "a"));
            assert!(matches!(right, Expr::Variable(n) if n == "b"));
        }

        #[test]
        fn and_binds_tighter_than_or_left() {
            // a && b || c parses as (a && b) || c
            let expr = parse("a && b || c").unwrap();
            let (left, right) = extract_or(&expr);
            let (inner, inner_args) = extract_call(left);
            assert_eq!(inner, "and");
            assert!(matches!(&inner_args[0], Expr::Variable(n) if n == "a"));
            assert!(matches!(&inner_args[1], Expr::Variable(n) if n == "b"));
            assert!(matches!(right, Expr::Variable(n) if n == "c"));
        }

        #[test]
        fn and_binds_tighter_than_or_right() {
            // a || b && c parses as a || (b && c)
            let expr = parse("a || b && c").unwrap();
            let (left, right) = extract_or(&expr);
            assert!(matches!(left, Expr::Variable(n) if n == "a"));
            let (inner, inner_args) = extract_call(right);
            assert_eq!(inner, "and");
            assert!(matches!(&inner_args[0], Expr::Variable(n) if n == "b"));
            assert!(matches!(&inner_args[1], Expr::Variable(n) if n == "c"));
        }

        #[test]
        fn parenthesized_or_then_and() {
            // (a || b) && c parses as and(Paren(a || b), c)
            let expr = parse("(a || b) && c").unwrap();
            let (outer, args) = extract_call(&expr);
            assert_eq!(outer, "and");
            assert_eq!(args.len(), 2);
            let (left, right) = extract_or(unparen(&args[0]));
            assert!(matches!(left, Expr::Variable(n) if n == "a"));
            assert!(matches!(right, Expr::Variable(n) if n == "b"));
            assert!(matches!(&args[1], Expr::Variable(n) if n == "c"));
        }

        #[test]
        fn or_inside_or() {
            // a || (b || c) — chained OR
            let expr = parse("a || (b || c)").unwrap();
            let (left, right) = extract_or(&expr);
            assert!(matches!(left, Expr::Variable(n) if n == "a"));
            let (inner_left, inner_right) = extract_or(unparen(right));
            assert!(matches!(inner_left, Expr::Variable(n) if n == "b"));
            assert!(matches!(inner_right, Expr::Variable(n) if n == "c"));
        }

        #[test]
        fn and_binds_tighter_than_ternary() {
            // Mirrors the real `ready` frontmatter shape `x && y ? a : b`:
            // `&&` binds tighter than `?:`, so the condition is `and(x, y)`.
            let expr = parse("x && y ? a : b").unwrap();
            let Expr::Ternary { condition, .. } = expr else {
                panic!("expected ternary, got {expr:?}");
            };
            let (name, args) = extract_call(&condition);
            assert_eq!(name, "and");
            assert_eq!(args.len(), 2);
        }

        #[test]
        fn chained_and_left_associative() {
            // a && b && c parses as and(and(a, b), c)
            let expr = parse("a && b && c").unwrap();
            let (outer, args) = extract_call(&expr);
            assert_eq!(outer, "and");
            assert_eq!(args.len(), 2);
            let (inner, inner_args) = extract_call(&args[0]);
            assert_eq!(inner, "and");
            assert!(matches!(&inner_args[0], Expr::Variable(n) if n == "a"));
            assert!(matches!(&inner_args[1], Expr::Variable(n) if n == "b"));
            assert!(matches!(&args[1], Expr::Variable(n) if n == "c"));
        }

        #[test]
        fn chained_or_left_associative() {
            // a || b || c parses as (a || b) || c
            let expr = parse("a || b || c").unwrap();
            let (left, right) = extract_or(&expr);
            assert!(matches!(right, Expr::Variable(n) if n == "c"));
            let (inner_left, inner_right) = extract_or(left);
            assert!(matches!(inner_left, Expr::Variable(n) if n == "a"));
            assert!(matches!(inner_right, Expr::Variable(n) if n == "b"));
        }

        #[test]
        fn or_function_call_still_parses_as_a_call() {
            // The named `or(...)` function is unchanged and stays distinct
            // from the infix operator's node.
            let expr = parse("or(a, b)").unwrap();
            let (name, args) = extract_call(&expr);
            assert_eq!(name, "or");
            assert_eq!(args.len(), 2);
        }
    }

    /// Span-erasure equivalence + span-correctness for the spanned parser.
    ///
    /// The single-grammar contract is that `parse` is exactly
    /// `parse_spanned(_).erase()`; these are the goldens that pin it. Every
    /// expression fixture in this module already exercises the erased path via
    /// [`parse`] (which lowers from the spanned parser),
    /// so this module adds the erasure-equivalence corpus plus concrete byte
    /// spans.
    /// Requirement 1 of the dasherized-identifiers spec at the parser level.
    mod dasherized_identifiers {
        use super::*;
        use crate::expression::ast::BinaryOp;

        fn assert_subtraction(src: &str) {
            match parse(src).unwrap_or_else(|error| panic!("{src:?} should parse: {error}")) {
                Expr::Binary { op: BinaryOp::Sub, .. } => {}
                other => panic!("{src:?} should lower to subtraction, got {other:?}"),
            }
        }

        #[test]
        fn kebab_name_lowers_to_one_variable_spanning_the_whole_name() {
            for src in ["spec-name", "fm.spec-name", "iteration-1", "false-1", "true-value"] {
                let spanned = parse_spanned(src).unwrap();
                assert!(
                    matches!(&spanned.kind, SpannedExprKind::Variable(name) if name == src),
                    "{src:?} should be one Variable, got {:?}",
                    spanned.kind
                );
                assert_eq!((spanned.span.start, spanned.span.end), (0, src.len()), "for {src:?}");
            }
        }

        #[test]
        fn subtraction_forms_still_lower_to_binary() {
            for src in [
                "iteration - 1",
                "a - b",
                "a -b",
                "a- b",
                "4-2",
                "f(x)-1",
                "arr[0]-1",
                "(a)-1",
                r#""x"-1"#,
                "false - 1",
                "_iter_count - 1",
            ] {
                assert_subtraction(src);
            }
        }

        #[test]
        fn double_dash_is_subtraction_of_a_negation() {
            match parse("foo--bar").unwrap() {
                Expr::Binary { op: BinaryOp::Sub, left, right } => {
                    assert_eq!(*left, Expr::Variable("foo".to_string()));
                    assert_eq!(*right, Expr::UnaryMinus(Box::new(Expr::Variable("bar".to_string()))));
                }
                other => panic!("expected foo - (-bar), got {other:?}"),
            }
        }

        #[test]
        fn trailing_dash_is_a_parse_error() {
            assert!(parse("spec-").is_err());
        }

        #[test]
        fn kebab_names_work_as_operands_and_arguments() {
            assert_eq!(
                parse("spec-name || default-name").unwrap(),
                Expr::LogicalOr {
                    left: Box::new(Expr::Variable("spec-name".to_string())),
                    right: Box::new(Expr::Variable("default-name".to_string())),
                }
            );
            match parse("upper(spec-name)").unwrap() {
                Expr::FunctionCall { name, args } => {
                    assert_eq!(name, "upper");
                    assert_eq!(args, vec![Expr::Variable("spec-name".to_string())]);
                }
                other => panic!("expected a call, got {other:?}"),
            }
            match parse("phase-2 - 1").unwrap() {
                Expr::Binary { op: BinaryOp::Sub, left, .. } => {
                    assert_eq!(*left, Expr::Variable("phase-2".to_string()));
                }
                other => panic!("expected phase-2 - 1, got {other:?}"),
            }
        }

        #[test]
        fn kebab_identifier_is_an_unquoted_object_key() {
            assert_eq!(
                parse("{ spec-name: 1, snake_key: 2 }").unwrap(),
                Expr::ObjectLiteral(vec![
                    field("spec-name", Expr::NumberLiteral(1.0)),
                    field("snake_key", Expr::NumberLiteral(2.0)),
                ])
            );
            assert_eq!(
                parse(r#"{ "spec-name": 1 }"#).unwrap(),
                Expr::ObjectLiteral(vec![field("spec-name", Expr::NumberLiteral(1.0))])
            );
        }

        #[test]
        fn unquoted_and_quoted_kebab_keys_are_the_same_key() {
            let error = parse(r#"{ spec-name: 1, "spec-name": 2 }"#).unwrap_err();
            assert!(error.to_string().contains("duplicate object key"), "{error}");
        }

        #[test]
        fn keys_the_guard_rejects_still_need_quotes() {
            // A dotted key, a non-ASCII first character, and a leading digit
            // are all outside the unquoted-key guard.
            for src in ["{ fm.spec-name: 1 }", "{ été-name: 1 }", "{ 2-name: 1 }", "{ foo--bar: 1 }"] {
                assert!(parse(src).is_err(), "{src:?} should require a quoted key");
            }
            for key in ["fm.spec-name", "été-name", "2-name", "foo--bar"] {
                let src = format!(r#"{{ "{key}": 1 }}"#);
                assert_eq!(
                    parse(&src).unwrap(),
                    Expr::ObjectLiteral(vec![field(key, Expr::NumberLiteral(1.0))]),
                    "for {src:?}"
                );
            }
        }
    }

    mod object_spread {
        use super::*;

        fn spread(operand: Expr) -> ObjectEntry {
            ObjectEntry::Spread { operand }
        }

        fn var(name: &str) -> Expr {
            Expr::Variable(name.to_string())
        }

        #[test]
        fn entries_keep_written_order() {
            assert_eq!(
                parse("{ ...defaults, color: 'blue', ...overrides, id }").unwrap(),
                Expr::ObjectLiteral(vec![
                    spread(var("defaults")),
                    field("color", Expr::StringLiteral("blue".to_string())),
                    spread(var("overrides")),
                    field("id", var("id")),
                ])
            );
        }

        #[test]
        fn spread_operand_is_a_whole_expression() {
            assert_eq!(
                parse("{ ...a || b, ...load_data('x.yaml') }").unwrap(),
                Expr::ObjectLiteral(vec![
                    spread(Expr::LogicalOr {
                        left: Box::new(var("a")),
                        right: Box::new(var("b")),
                    }),
                    spread(Expr::FunctionCall {
                        name: "load_data".to_string(),
                        args: vec![Expr::StringLiteral("x.yaml".to_string())],
                    }),
                ])
            );
        }

        #[test]
        fn spread_may_repeat_a_written_key() {
            // A spread supplies keys only at evaluation; it never conflicts
            // with a written field at parse time.
            assert!(parse("{ a: 1, ...a, a2: 2 }").is_ok());
            assert!(parse("{ ...a, ...a }").is_ok());
        }

        #[test]
        fn written_duplicates_separated_by_a_spread_are_rejected() {
            for (src, position) in [
                ("{ a: 1, ...rest, a: 2 }", 17),
                ("{ a, ...rest, a }", 14),
                ("{ a, ...rest, \"a\": 2 }", 14),
            ] {
                let error = parse(src).unwrap_err();
                assert!(error.message.contains("duplicate object key \"a\""), "{src}: {error}");
                assert_eq!(error.position, position, "{src}");
            }
        }

        #[test]
        fn nested_spreads_parse_inside_operands_and_values() {
            let expr = parse("{ ...{ ...inner, k: 1 }, outer: { ...x } }").unwrap();
            assert_eq!(
                expr,
                Expr::ObjectLiteral(vec![
                    spread(Expr::ObjectLiteral(vec![spread(var("inner")), field("k", Expr::NumberLiteral(1.0))])),
                    field("outer", Expr::ObjectLiteral(vec![spread(var("x"))])),
                ])
            );
        }

        #[test]
        fn spread_is_rejected_outside_an_object_entry() {
            for (src, position) in [("...a", 0), ("[...a]", 1), ("[1, ...a]", 4), ("f(...a)", 2), ("{ k: ...a }", 5), ("{ ... }", 6)] {
                let error = parse(src).unwrap_err();
                assert_eq!(error.position, position, "{src}: {error}");
            }
            let error = parse("[...items]").unwrap_err();
            assert!(error.message.contains("array spread is not supported"), "{error}");
        }

        #[test]
        fn malformed_spread_entries_are_rejected() {
            for src in ["{ ...a, }", "{ ...a b }", "{ ..a }", "{ .... a }", "{ ...a: 1 }"] {
                assert!(parse(src).is_err(), "{src:?} should not parse");
            }
        }

        #[test]
        fn spread_spans_cover_the_operand_and_keys_keep_theirs() {
            let src = "{ ...base, color: 'blue' }";
            let expr = parse_spanned(src).unwrap();
            assert_eq!(expr.span, 0..src.len());
            let SpannedExprKind::ObjectLiteral(entries) = &expr.kind else {
                panic!("object literal, got {expr:?}");
            };
            let SpannedObjectEntry::Spread { operand } = &entries[0] else {
                panic!("spread first, got {:?}", entries[0]);
            };
            assert_eq!(&src[operand.span.clone()], "base");
            let SpannedObjectEntry::Field { key, value } = &entries[1] else {
                panic!("field second, got {:?}", entries[1]);
            };
            assert_eq!(&src[key.span.clone()], "color");
            assert_eq!(&src[value.span.clone()], "'blue'");
            assert_eq!(entries[0].value().span, operand.span);
        }
    }

    mod spanned {
        use super::*;

        /// Corpus spanning every grammar production.
        const CORPUS: &[&str] = &[
            "foo",
            "user.name",
            "ctx.today",
            "env.HOME",
            "42",
            "-42",
            "3.15",
            "true",
            "false",
            "!enabled",
            r#""hello world""#,
            r#"foo || "default""#,
            "foo || bar || baz",
            r#"x ? "yes" : "no""#,
            "a ? b ? c : d : e",
            "a ? b : c ? d : e",
            "count > 0",
            r#"count > 0 ? "has items" : "empty""#,
            "a + b * c",
            "a + b <= c",
            "a - b - c",
            "items[0]",
            "items[-1]",
            r#"config["key"]"#,
            "items[-1].name",
            "(foo).bar",
            "length(items)",
            "number(value, 0)",
            "upper(lower(text))",
            "(a || b)",
            "a && b",
            "x && y ? a : b",
            "a && b || c",
            "(a || b) && c",
            "a || (b || c)",
            "{...base, color: 'blue'}",
            "{...a, ...b, k}",
        ];

        #[test]
        fn erasure_matches_parse() {
            for src in CORPUS {
                let erased = parse_spanned(src).unwrap().erase();
                let direct = parse(src).unwrap();
                assert_eq!(erased, direct, "erasure mismatch for {src:?}");
            }
        }

        #[test]
        fn parse_errors_agree_between_spanned_and_erased() {
            for src in ["", "foo bar", "(foo", "x ? y", "@bad", "foo ||"] {
                assert_eq!(
                    parse(src).is_err(),
                    parse_spanned(src).is_err(),
                    "error-parity mismatch for {src:?}"
                );
            }
        }

        #[test]
        fn whole_expression_span_covers_source() {
            let expr = parse_spanned(r#"foo || "bar""#).unwrap();
            assert_eq!(expr.span, 0..12);
        }

        #[test]
        fn variable_span_is_the_identifier() {
            let expr = parse_spanned("  foo  ").unwrap();
            // Leading/trailing whitespace is not part of the token span.
            assert_eq!(expr.span, 2..5);
            assert!(matches!(expr.kind, SpannedExprKind::Variable(ref n) if n == "foo"));
        }

        #[test]
        fn binary_operand_spans_are_precise() {
            // "a + b" — the whole node spans 0..5, left operand 0..1, right 4..5.
            let expr = parse_spanned("a + b").unwrap();
            assert_eq!(expr.span, 0..5);
            let SpannedExprKind::Binary { left, right, .. } = &expr.kind else {
                panic!("expected Binary, got {:?}", expr.kind);
            };
            assert_eq!(left.span, 0..1);
            assert_eq!(right.span, 4..5);
        }

        #[test]
        fn ternary_child_spans_are_precise() {
            let src = r#"c ? "y" : "n""#;
            let expr = parse_spanned(src).unwrap();
            let SpannedExprKind::Ternary {
                condition,
                then_branch,
                else_branch,
            } = &expr.kind
            else {
                panic!("expected Ternary, got {:?}", expr.kind);
            };
            assert_eq!(&src[condition.span.clone()], "c");
            assert_eq!(&src[then_branch.span.clone()], "\"y\"");
            assert_eq!(&src[else_branch.span.clone()], "\"n\"");
        }

        #[test]
        fn function_call_span_covers_name_through_close_paren() {
            let src = "length(items)";
            let expr = parse_spanned(src).unwrap();
            assert_eq!(expr.span, 0..src.len());
            let SpannedExprKind::FunctionCall { args, .. } = &expr.kind else {
                panic!("expected FunctionCall, got {:?}", expr.kind);
            };
            assert_eq!(&src[args[0].span.clone()], "items");
        }

        #[test]
        fn and_lowering_span_covers_both_operands() {
            let src = "a && b";
            let expr = parse_spanned(src).unwrap();
            assert_eq!(expr.span, 0..src.len());
            assert!(matches!(
                expr.kind,
                SpannedExprKind::FunctionCall { ref name, .. } if name == "and"
            ));
        }

        #[test]
        fn parse_error_position_is_a_byte_offset() {
            // "foo bar" — the parser consumes `foo` (0..3) then errors on the
            // stray `bar` token, whose byte offset is 4 (not a token index).
            let err = parse_spanned("foo bar").unwrap_err();
            assert_eq!(err.position, 4);
        }
    }

    /// DMLS projects literal-block (`|-`) expression diagnostics through raw
    /// source coordinates, which carry the block's YAML indentation. That
    /// projection is only sound while the parser treats the indentation as
    /// insignificant expression whitespace, so these pin that property on
    /// the pre-fix incident fixtures (captured from `cd6e036c4^`).
    mod raw_literal_block_indentation {
        use super::*;

        const REVIEW_SPEC_INLINE: &str = include_str!(
            "../../../../claudine/cli/tests/fixtures/nested_span_regression/review-spec-inline.md"
        );
        const COMMIT: &str = include_str!(
            "../../../../claudine/cli/tests/fixtures/nested_span_regression/commit.md"
        );

        /// Returns `(raw, decoded)` inner expression text for every `|-`
        /// block scalar under `key`: `raw` keeps the authored indentation,
        /// `decoded` strips the block's indentation as YAML does.
        fn literal_block_expressions(source: &str, key: &str) -> Vec<(String, String)> {
            let header = format!("{key}: |-");
            let lines: Vec<&str> = source.lines().collect();
            let mut found = Vec::new();
            for (index, line) in lines.iter().enumerate() {
                if line.trim_start() != header {
                    continue;
                }
                let owner_indent = line.len() - line.trim_start().len();
                let block: Vec<&str> = lines[index + 1..]
                    .iter()
                    .copied()
                    .take_while(|l| l.len() - l.trim_start().len() > owner_indent)
                    .collect();
                let block_indent = block[0].len() - block[0].trim_start().len();
                let raw = block.join("\n");
                let decoded = block
                    .iter()
                    .map(|l| &l[block_indent..])
                    .collect::<Vec<_>>()
                    .join("\n");
                found.push((inner(&raw), inner(&decoded)));
            }
            found
        }

        fn inner(block: &str) -> String {
            let open = block.find("{{").expect("block opens a span") + 2;
            let close = block.rfind("}}").expect("block closes a span");
            block[open..close].to_string()
        }

        fn assert_indentation_is_insignificant(raw: &str, decoded: &str) {
            assert_ne!(raw, decoded, "fixture must actually carry indentation");
            assert_eq!(parse(raw).unwrap(), parse(decoded).unwrap());
            let spanned = parse_spanned(raw).unwrap();
            assert_eq!(spanned.erase(), parse(decoded).unwrap());
            let trimmed = raw.trim();
            let start = raw.find(trimmed).unwrap();
            assert_eq!(spanned.span, start..start + trimmed.len());
        }

        #[test]
        fn review_spec_inline_say_blocks_parse_identically_raw_and_decoded() {
            let blocks = literal_block_expressions(REVIEW_SPEC_INLINE, "say");
            assert_eq!(blocks.len(), 2, "success.say and failure.say");
            for (raw, decoded) in &blocks {
                assert_indentation_is_insignificant(raw, decoded);
            }
        }

        #[test]
        fn commit_resides_in_block_parses_identically_raw_and_decoded() {
            let blocks = literal_block_expressions(COMMIT, "resides_in");
            assert_eq!(blocks.len(), 1);
            let (raw, decoded) = &blocks[0];
            assert_indentation_is_insignificant(raw, decoded);
        }
    }
}
