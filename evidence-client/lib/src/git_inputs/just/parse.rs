//! One Just file's text to its [`Item`]s.
//!
//! The parser accepts what `just` 1.59 accepts, and a little more: it does
//! not reject an unknown setting or attribute, which are kept as text, so a
//! newer `just` syntax of those kinds still compares. Nothing is evaluated.

use super::lexer::{Kind, Lexer, Token, delimiter};
use super::model::{
    Alias, Assignment, Attribute, Dependency, Fragment, Function, Inclusion, Item, Line, Parameter, ParameterKind, Problem,
    Recipe, References, Setting, Unexport,
};

/// Parse `source`, the file at `path`.
///
/// # Errors
///
/// The first construct that is not Just syntax.
pub fn parse(path: &str, source: &str) -> Result<Vec<Item>, Problem> {
    let mut lexer = Lexer::new(path, source);
    let mut items = Vec::new();
    let mut attributes = Vec::new();
    while !lexer.at_end() {
        let line = lexer.line;
        if lexer.rest().starts_with([' ', '\t']) {
            lexer.skip_blank(false);
            if !lexer.at_end() && !lexer.rest().starts_with(['\n', '\r', '#']) {
                return Err(lexer.problem(line, "unexpected indentation"));
            }
        }
        let tokens = logical_line(&mut lexer)?;
        if tokens.is_empty() {
            if !attributes.is_empty() {
                return Err(lexer.problem(line, "attributes must be followed by an item"));
            }
            continue;
        }
        let mut parser = Parser { lexer: &lexer, tokens: &tokens, next: 0 };
        if tokens[0].is("[") {
            parser.attributes(&mut attributes)?;
            continue;
        }
        let mut item = parser.item(std::mem::take(&mut attributes))?;
        if let Item::Recipe(recipe) = &mut item {
            recipe.body = body(&mut lexer)?;
        }
        items.push(item);
    }
    if attributes.is_empty() {
        Ok(items)
    } else {
        Err(lexer.problem(lexer.line, "attributes must be followed by an item"))
    }
}

/// The tokens up to the line end outside delimiters, without a comment.
fn logical_line<'s>(lexer: &mut Lexer<'s>) -> Result<Vec<Token<'s>>, Problem> {
    let mut tokens = Vec::new();
    loop {
        lexer.skip_blank(false);
        if lexer.at_end() {
            if lexer.nested() {
                return Err(lexer.problem(lexer.line, "unclosed delimiter"));
            }
            break;
        }
        if lexer.line_end() {
            break;
        }
        lexer.token(&mut tokens)?;
    }
    tokens.retain(|token| token.kind != Kind::Comment);
    Ok(tokens)
}

/// A recipe's body: the indented lines at the cursor.
fn body(lexer: &mut Lexer<'_>) -> Result<Vec<Line>, Problem> {
    let mut lines: Vec<Line> = Vec::new();
    let mut indentation: Option<&str> = None;
    while !lexer.at_end() {
        let rest = lexer.rest();
        let blank = rest.len() - rest.trim_start_matches([' ', '\t']).len();
        let after = &rest[blank..];
        if after.is_empty() || after.starts_with('\n') || after.starts_with("\r\n") {
            lexer.advance(blank);
            lexer.line_end();
            lines.push(Line::default());
            continue;
        }
        if blank == 0 {
            break;
        }
        let indent = *indentation.get_or_insert(&rest[..blank]);
        if !rest.starts_with(indent) {
            return Err(lexer.problem(lexer.line, "inconsistent indentation"));
        }
        lexer.advance(indent.len());
        lines.push(body_line(lexer)?);
    }
    if indentation.is_none() {
        return Ok(Vec::new());
    }
    while lines.last().is_some_and(|line| line.fragments.is_empty()) {
        lines.pop();
    }
    Ok(lines)
}

fn body_line(lexer: &mut Lexer<'_>) -> Result<Line, Problem> {
    let mut fragments = Vec::new();
    loop {
        let rest = lexer.rest();
        let mut end = 0;
        while end < rest.len() && !rest[end..].starts_with('\n') && !rest[end..].starts_with("\r\n") {
            if rest[end..].starts_with("{{{{") {
                end += 4;
            } else if rest[end..].starts_with("{{") {
                break;
            } else {
                end += rest[end..].chars().next().map_or(1, char::len_utf8);
            }
        }
        if end > 0 {
            fragments.push(Fragment::Text(lexer.advance(end).to_owned()));
        }
        if !lexer.rest().starts_with("{{") {
            lexer.line_end();
            return Ok(Line { fragments });
        }
        let (start, line) = (lexer.position, lexer.line);
        lexer.advance(2);
        let mut tokens = Vec::new();
        loop {
            lexer.skip_blank(true);
            if !lexer.nested() && lexer.rest().starts_with("}}") {
                lexer.advance(2);
                break;
            }
            if lexer.at_end() {
                return Err(lexer.problem(line, "unterminated interpolation"));
            }
            lexer.token(&mut tokens)?;
        }
        fragments.push(Fragment::Interpolation {
            text: lexer.source[start..lexer.position].to_owned(),
            references: references(&tokens),
        });
    }
}

/// The source text of `tokens`, each run of blanks between two of them
/// written as one space.
fn render(tokens: &[Token<'_>]) -> String {
    let mut text = String::new();
    for (index, token) in tokens.iter().enumerate() {
        if index > 0 && tokens[index - 1].end() != token.start {
            text.push(' ');
        }
        text.push_str(token.text);
    }
    text
}

/// Every name `tokens` read. `if`, `else`, and `assert` are syntax; `x` and `f` against
/// a string are its prefix.
fn references(tokens: &[Token<'_>]) -> References {
    let mut found = References::default();
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != Kind::Identifier {
            continue;
        }
        let next = tokens.get(index + 1);
        let prefix = next.is_some_and(|next| {
            next.start == token.end()
                && ((token.text == "x" && next.kind == Kind::Str)
                    || (token.text == "f" && matches!(next.kind, Kind::FormatStart | Kind::FormatEnd)))
        });
        let call = next.is_some_and(|next| next.is("("));
        let keyword = token.text == "if"
            || (token.text == "assert" && call)
            || (token.text == "else" && index > 0 && tokens[index - 1].is("}"));
        if prefix || keyword {
            continue;
        }
        let names = if call { &mut found.functions } else { &mut found.variables };
        names.insert(token.text.to_owned());
    }
    found
}

struct Parser<'t, 's> {
    lexer: &'t Lexer<'s>,
    tokens: &'t [Token<'s>],
    next: usize,
}

impl<'t, 's> Parser<'t, 's> {
    fn peek(&self) -> Option<&'t Token<'s>> {
        self.tokens.get(self.next)
    }

    fn line(&self) -> usize {
        self.peek().or(self.tokens.last()).map_or(self.lexer.line, |token| token.line)
    }

    fn unexpected(&self) -> Problem {
        let found = self.peek().map_or("the end of the line".to_owned(), |token| format!("`{}`", token.text));
        self.lexer.problem(self.line(), format!("unexpected {found}"))
    }

    fn accept(&mut self, symbol: &str) -> bool {
        let found = self.peek().is_some_and(|token| token.is(symbol));
        self.next += usize::from(found);
        found
    }

    fn expect(&mut self, symbol: &str) -> Result<(), Problem> {
        if self.accept(symbol) { Ok(()) } else { Err(self.unexpected()) }
    }

    fn name(&mut self) -> Result<&'s str, Problem> {
        match self.peek() {
            Some(token) if token.kind == Kind::Identifier => {
                self.next += 1;
                Ok(token.text)
            }
            _ => Err(self.unexpected()),
        }
    }

    fn name_path(&mut self) -> Result<Vec<String>, Problem> {
        let mut path = vec![self.name()?.to_owned()];
        while self.accept("::") {
            path.push(self.name()?.to_owned());
        }
        Ok(path)
    }

    /// The kinds of the first tokens, with `keyword` first.
    fn begins(&self, keyword: &str, then: &[&str]) -> bool {
        self.tokens[0].is_word(keyword)
            && then.iter().enumerate().all(|(index, wanted)| {
                self.tokens.get(index + 1).is_some_and(|token| match *wanted {
                    "name" => token.kind == Kind::Identifier,
                    "string" => token.kind == Kind::Str,
                    symbol => token.is(symbol),
                })
            })
    }

    fn end(&self) -> Result<(), Problem> {
        if self.next == self.tokens.len() { Ok(()) } else { Err(self.unexpected()) }
    }

    /// The index after the bracket group opening at the cursor.
    fn group_end(&self) -> Result<usize, Problem> {
        let mut depth = 0_usize;
        for (index, token) in self.tokens.iter().enumerate().skip(self.next) {
            if token.kind != Kind::Symbol {
                continue;
            }
            match token.text {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(index + 1);
                    }
                }
                _ => {}
            }
        }
        Err(self.unexpected())
    }

    fn attributes(&mut self, out: &mut Vec<Attribute>) -> Result<(), Problem> {
        self.expect("[")?;
        loop {
            let start = self.next;
            let name = self.name()?.to_owned();
            if self.accept(":") {
                while self.peek().is_some_and(|token| !token.is(",") && !token.is("]")) {
                    self.value()?;
                    // An operator joins the next value to this one.
                    if self.peek().is_some_and(|token| token.is("+") || token.is("/")) {
                        self.next += 1;
                    }
                }
            } else if self.peek().is_some_and(|token| token.is("(")) {
                self.next = self.group_end()?;
            }
            let tokens = &self.tokens[start..self.next];
            out.push(Attribute { name, text: render(tokens), references: references(&tokens[1..]) });
            if !self.accept(",") {
                break;
            }
        }
        self.expect("]")?;
        self.end()
    }

    /// Skip one value: what a parameter default may be without parentheses.
    fn value(&mut self) -> Result<(), Problem> {
        while self.accept("!") {}
        let Some(token) = self.peek() else { return Err(self.unexpected()) };
        match token.kind {
            Kind::Str | Kind::Backtick | Kind::FormatEnd => self.next += 1,
            Kind::FormatStart => {
                let mut depth = 0_usize;
                loop {
                    match self.peek().ok_or_else(|| self.unexpected())?.kind {
                        Kind::FormatStart => depth += 1,
                        // A format string without expressions has no start.
                        Kind::FormatEnd if !self.tokens[self.next].text.starts_with("}}") => {}
                        Kind::FormatEnd => depth -= 1,
                        _ => {}
                    }
                    self.next += 1;
                    if depth == 0 {
                        break;
                    }
                }
            }
            Kind::Identifier => {
                self.next += 1;
                let prefixed = self.peek().is_some_and(|next| {
                    next.start == token.end() && matches!(next.kind, Kind::Str | Kind::FormatStart | Kind::FormatEnd)
                });
                if prefixed {
                    self.value()?;
                } else if self.peek().is_some_and(|next| next.is("(")) {
                    self.next = self.group_end()?;
                }
            }
            Kind::Symbol if token.is("(") || token.is("[") => self.next = self.group_end()?,
            _ => return Err(self.unexpected()),
        }
        Ok(())
    }

    fn string(&mut self) -> Result<String, Problem> {
        let Some(token) = self.peek().filter(|token| token.kind == Kind::Str) else {
            return Err(self.unexpected());
        };
        self.next += 1;
        cook(token.text).ok_or_else(|| self.lexer.problem(token.line, "invalid escape sequence"))
    }

    fn item(&mut self, attributes: Vec<Attribute>) -> Result<Item, Problem> {
        let line = self.line();
        let text = render(self.tokens);
        let count = self.tokens.len();
        let assignment_at = |index: usize| self.tokens.get(index).is_some_and(|token| token.is(":="));

        if self.begins("alias", &["name", ":="]) {
            self.next = 1;
            let name = self.name()?.to_owned();
            self.expect(":=")?;
            let target = self.name_path()?;
            self.end()?;
            return Ok(Item::Alias(Alias { name, target, attributes, line }));
        }
        let modifier = ["eager", "export"].into_iter().find(|keyword| self.begins(keyword, &["name", ":="]));
        if modifier.is_some() || (self.tokens[0].kind == Kind::Identifier && assignment_at(1)) {
            self.next = usize::from(modifier.is_some());
            let name = self.name()?.to_owned();
            self.expect(":=")?;
            if self.peek().is_none() {
                return Err(self.unexpected());
            }
            return Ok(Item::Assignment(Assignment {
                name,
                export: modifier == Some("export"),
                eager: modifier == Some("eager"),
                attributes,
                text,
                references: references(&self.tokens[self.next..]),
                line,
            }));
        }
        if self.begins("unexport", &["name"]) && count == 2 {
            return Ok(Item::Unexport(Unexport { name: self.tokens[1].text.to_owned(), attributes, line }));
        }
        if self.begins("import", &["string"]) || self.begins("import", &["name", "string"]) || self.begins("import", &["?"])
        {
            self.next = 1;
            let optional = self.accept("?");
            let path = Some(self.inclusion_path()?);
            self.end()?;
            return Ok(Item::Inclusion(Inclusion { module: None, path, optional, attributes, line }));
        }
        if (self.begins("mod", &["name"]) && count == 2)
            || self.begins("mod", &["name", "string"])
            || self.begins("mod", &["name", "name", "string"])
            || self.begins("mod", &["?"])
        {
            self.next = 1;
            let optional = self.accept("?");
            let module = Some(self.name()?.to_owned());
            let path = if self.peek().is_some() { Some(self.inclusion_path()?) } else { None };
            self.end()?;
            return Ok(Item::Inclusion(Inclusion { module, path, optional, attributes, line }));
        }
        if self.begins("set", &["name"]) && (count == 2 || assignment_at(2)) {
            let value = self.tokens.get(3..).unwrap_or_default();
            return Ok(Item::Setting(Setting {
                name: self.tokens[1].text.to_owned(),
                attributes,
                text,
                enabled: count == 2 || (value.len() == 1 && value[0].is_word("true")),
                references: if value.len() == 1 && (value[0].is_word("true") || value[0].is_word("false")) {
                    References::default()
                } else {
                    references(value)
                },
                line,
            }));
        }
        if self.tokens[0].kind == Kind::Identifier && self.tokens.get(1).is_some_and(|token| token.is("(")) {
            let name = self.name()?.to_owned();
            let parameters = self.next..self.group_end()?;
            self.next = parameters.end;
            self.expect(":=")?;
            let mut references = references(&self.tokens[self.next..]);
            for parameter in &self.tokens[parameters] {
                references.variables.remove(parameter.text);
            }
            return Ok(Item::Function(Function { name, attributes, text, references, line }));
        }
        self.recipe(attributes, text, line).map(Item::Recipe)
    }

    /// An `x"…"` path expands environment variables, so what it names is not
    /// a property of the commit.
    fn inclusion_path(&mut self) -> Result<String, Problem> {
        if self.peek().is_some_and(|token| token.is_word("x")) {
            return Err(self.lexer.problem(self.line(), "a shell-expanded path cannot be resolved from a commit"));
        }
        self.string()
    }

    fn recipe(&mut self, attributes: Vec<Attribute>, header: String, line: usize) -> Result<Recipe, Problem> {
        self.accept("@");
        let name = self.name()?.to_owned();
        let mut parameters = Vec::new();
        while !self.accept(":") {
            let kind = if self.accept("+") {
                ParameterKind::Plus
            } else if self.accept("*") {
                ParameterKind::Star
            } else {
                ParameterKind::Singular
            };
            let export = self.accept("$");
            let name = self.name()?.to_owned();
            let default = if self.accept("=") {
                let start = self.next;
                self.value()?;
                Some(references(&self.tokens[start..self.next]))
            } else {
                None
            };
            parameters.push(Parameter { name, kind, export, default });
        }
        let mut dependencies = Vec::new();
        let mut subsequent = false;
        while let Some(token) = self.peek() {
            if token.is("&&") && !subsequent {
                self.next += 1;
                subsequent = true;
                continue;
            }
            self.accept("*");
            let (path, arguments) = if self.peek().is_some_and(|token| token.is("(")) {
                let end = self.group_end()?;
                self.next += 1;
                let path = self.name_path()?;
                let arguments = references(&self.tokens[self.next..end - 1]);
                self.next = end;
                (path, arguments)
            } else {
                (self.name_path()?, References::default())
            };
            dependencies.push(Dependency { path, arguments, subsequent });
        }
        Ok(Recipe { name, attributes, header, parameters, dependencies, body: Vec::new(), line })
    }
}

/// A string literal's value. `None` for an escape `just` rejects.
fn cook(literal: &str) -> Option<String> {
    let delimiter = delimiter(literal)?;
    let raw = &literal[delimiter.len()..literal.len() - delimiter.len()];
    let raw = if delimiter.len() == 3 { unindent(raw) } else { raw.to_owned() };
    if !delimiter.starts_with('"') {
        return Some(raw);
    }
    let mut cooked = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            cooked.push(c);
            continue;
        }
        match chars.next()? {
            'n' => cooked.push('\n'),
            'r' => cooked.push('\r'),
            't' => cooked.push('\t'),
            '\\' => cooked.push('\\'),
            '"' => cooked.push('"'),
            '\n' => {}
            '\r' if chars.next() == Some('\n') => {}
            'u' => {
                if chars.next() != Some('{') {
                    return None;
                }
                let mut hex = String::new();
                loop {
                    match chars.next()? {
                        '}' => break,
                        digit => hex.push(digit),
                    }
                }
                cooked.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
            }
            _ => return None,
        }
    }
    Some(cooked)
}

/// Remove the indentation every nonblank line shares, and a blank first or
/// last line.
fn unindent(text: &str) -> String {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let blank = |line: &str| line.trim_matches([' ', '\t', '\r', '\n']).is_empty();
    let common = lines
        .iter()
        .filter(|line| !blank(line))
        .map(|line| &line[..line.len() - line.trim_start_matches([' ', '\t']).len()])
        .reduce(|a, b| &a[..a.bytes().zip(b.bytes()).take_while(|(a, b)| a == b).count()])
        .unwrap_or("");
    lines
        .iter()
        .enumerate()
        .map(|(index, line)| match blank(line) {
            false => &line[common.len()..],
            true if index == 0 || index + 1 == lines.len() => "",
            true if line.ends_with("\r\n") => "\r\n",
            true => "\n",
        })
        .collect()
}
