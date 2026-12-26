//! The `just` commands a line of shell starts.
//!
//! This is not a shell parser. It tracks quoting, command substitution, and
//! command position well enough to tell a command from prose, one logical
//! line at a time. A call it cannot follow is reported as dynamic, never
//! dropped.

/// Stands for a `{{ … }}` whose value is known only when the recipe runs.
pub(super) const INTERPOLATION: char = '\u{1}';
/// Stands for a `{{ … }}` that names the `just` executable.
pub(super) const JUST_EXECUTABLE: char = '\u{2}';

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Word {
    pub text: String,
    /// Holds an expansion, an interpolation, or a glob.
    pub dynamic: bool,
    /// May become several words.
    pub splits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Call {
    /// `just` at command position, and the words after it.
    Command(Vec<Word>),
    /// An unquoted `just` among another command's arguments: a call when that
    /// command runs its arguments, prose otherwise.
    Argument(Vec<Word>),
    Dynamic(&'static str),
}

/// Words that leave the next one at command position.
const PREFIXES: &[&str] = &[
    "if", "then", "elif", "else", "while", "until", "do", "!", "{", "--", "exec", "eval", "command", "builtin", "time",
    "timeout", "env", "nohup", "nice", "sudo", "xargs",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Closer {
    None,
    Paren,
    Backtick,
    /// Inside `"…"`, where only substitutions hold commands.
    Quote,
    /// Inside a `"…"` that is itself a command, such as after `bash -c`.
    CommandQuote,
}

struct Context {
    closer: Closer,
    /// The next word is a command.
    command: bool,
    /// A prefix word was seen, so options and numbers belong to it.
    prefixed: bool,
    /// Inside `NAME=value`, which leaves command position as it was.
    assignment: bool,
    /// The next word is a command string (`-c`, `eval`).
    command_string: bool,
    /// The next word is a redirection's target.
    redirect: bool,
    /// A `cd` ran here. A subshell starts with this and keeps its own.
    changed_directory: bool,
}

impl Context {
    fn new(closer: Closer, changed_directory: bool) -> Self {
        Self {
            changed_directory,
            closer,
            command: closer != Closer::Quote,
            prefixed: false,
            assignment: false,
            command_string: false,
            redirect: false,
        }
    }

    fn operator(&mut self) {
        *self = Self::new(self.closer, self.changed_directory);
    }

    /// An argument, or a command that is not a literal word.
    fn word(&mut self) {
        if !self.assignment {
            self.command = false;
        }
        self.command_string = false;
        self.redirect = false;
    }
}

fn breaks_word(c: char) -> bool {
    c.is_whitespace() || matches!(c, ';' | '&' | '|' | '(' | ')' | '<' | '>')
}

fn composite(c: char) -> bool {
    matches!(c, '"' | '\'' | '`' | '$' | '\\' | INTERPOLATION | JUST_EXECUTABLE)
}

/// Every call in `line`. `changed_directory` is set by a `cd` and makes every
/// later call dynamic, because it may find another Just file; the caller
/// keeps it for as long as one shell runs.
pub(super) fn calls(line: &str, changed_directory: &mut bool) -> Vec<Call> {
    let text: Vec<char> = line.chars().collect();
    let mut found = Vec::new();
    scan(&text, changed_directory, &mut found);
    found
}

fn scan(text: &[char], changed_directory: &mut bool, found: &mut Vec<Call>) {
    *changed_directory = scan_contexts(text, *changed_directory, found).first().is_some_and(|outer| outer.changed_directory);
}

fn scan_contexts(text: &[char], changed_directory: bool, found: &mut Vec<Call>) -> Vec<Context> {
    let mut stack = vec![Context::new(Closer::None, changed_directory)];
    let mut at = 0;
    let mut starts_word = true;
    while at < text.len() {
        let c = text[at];
        let here = stack.len() - 1;
        let context = &mut stack[here];
        let next = text.get(at + 1).copied();
        let changed = context.changed_directory;

        if c == JUST_EXECUTABLE {
            found.push(Call::Dynamic("`just_executable()`"));
        }
        if c == '$' && next == Some('(') {
            context.word();
            stack.push(Context::new(Closer::Paren, changed));
            at += 2;
            starts_word = true;
            continue;
        }
        if c == '`' {
            if context.closer == Closer::Backtick {
                stack.pop();
                starts_word = false;
            } else {
                context.word();
                stack.push(Context::new(Closer::Backtick, changed));
                starts_word = true;
            }
            at += 1;
            continue;
        }
        if c == '\\' {
            context.word();
            at += 2;
            starts_word = false;
            continue;
        }
        if c == '"' && matches!(context.closer, Closer::Quote | Closer::CommandQuote) {
            // `eval "cd …"` changes this shell's directory.
            stack.pop();
            if let Some(outer) = stack.last_mut() {
                outer.changed_directory |= changed;
            }
            at += 1;
            starts_word = false;
            continue;
        }
        if context.closer == Closer::Quote {
            at += 1;
            continue;
        }

        if c.is_whitespace() {
            context.assignment = false;
            at += 1;
            starts_word = true;
            continue;
        }
        if c == '#' && starts_word {
            break;
        }
        if c == '"' {
            let closer = if context.command_string { Closer::CommandQuote } else { Closer::Quote };
            let quoted: String = text[at + 1..].iter().take_while(|c| **c != '"').collect();
            if context.command && !context.assignment && quoted.starts_with('$') && names_just(&quoted) {
                found.push(Call::Dynamic(VARIABLE_COMMAND));
            }
            context.word();
            stack.push(Context::new(closer, changed));
            at += 1;
            starts_word = true;
            continue;
        }
        if c == '\'' {
            let end = text[at + 1..].iter().position(|&c| c == '\'').map_or(text.len(), |length| at + 1 + length);
            if context.command_string {
                scan(&text[at + 1..end], &mut context.changed_directory, found);
            }
            context.word();
            at = end + 1;
            starts_word = false;
            continue;
        }
        match c {
            ';' | '&' | '|' => {
                context.operator();
                at += 1;
                starts_word = true;
                continue;
            }
            '(' => {
                context.word();
                stack.push(Context::new(Closer::Paren, changed));
                at += 1;
                starts_word = true;
                continue;
            }
            ')' => {
                if context.closer == Closer::Paren {
                    stack.pop();
                } else {
                    // The end of a `case` pattern.
                    context.operator();
                }
                at += 1;
                starts_word = true;
                continue;
            }
            '<' | '>' => {
                // `>&2` and `2>&1` duplicate a descriptor; `&` is no operator.
                while text.get(at).is_some_and(|c| matches!(c, '<' | '>' | '&')) {
                    at += 1;
                }
                context.redirect = text.get(at) != Some(&'(');
                starts_word = true;
                continue;
            }
            _ => {}
        }

        let length = text[at..].iter().position(|&c| breaks_word(c) || composite(c)).unwrap_or(text.len() - at);
        if length == 0 {
            // `$name`, `${…}`, or an interpolation.
            let end = expansion_end(text, at);
            let name: String = text[at..end].iter().collect();
            if context.command && !context.assignment && names_just(&name) {
                found.push(Call::Dynamic(VARIABLE_COMMAND));
            }
            context.word();
            at = end;
            starts_word = false;
            continue;
        }
        let end = at + length;
        let word: String = text[at..end].iter().collect();
        let literal = starts_word && text.get(end).is_none_or(|&c| breaks_word(c) || ends(context.closer, c));
        starts_word = false;
        at = end;
        if context.redirect {
            context.redirect = false;
            continue;
        }
        if word == "just" && literal {
            let words = arguments(&text[end..], context.closer);
            found.push(if changed {
                Call::Dynamic("a call after `cd`")
            } else if context.command {
                Call::Command(words)
            } else {
                Call::Argument(words)
            });
            context.word();
            continue;
        }
        if context.assignment {
            continue;
        }
        if word == "--" {
            context.command = true;
            continue;
        }
        if !context.command {
            context.command_string = literal && is_command_flag(&word);
            continue;
        }
        if is_assignment(&word) {
            context.assignment = !literal;
        } else if !literal {
            context.word();
        } else if PREFIXES.contains(&word.as_str()) {
            context.prefixed = true;
            context.command_string = word == "eval";
        } else if context.prefixed && (word.starts_with('-') || word.starts_with(|c: char| c.is_ascii_digit())) {
            context.command_string = is_command_flag(&word);
        } else {
            context.changed_directory |= matches!(word.as_str(), "cd" | "pushd");
            context.word();
        }
    }
    stack
}

const VARIABLE_COMMAND: &str = "a variable that names the `just` executable";

/// Whether a command that is one expansion looks like `$JUST` or
/// `${JUST_BIN:-just}`.
fn names_just(expansion: &str) -> bool {
    !expansion.contains(['(', ' ']) && expansion.to_ascii_lowercase().contains("just")
}

fn ends(closer: Closer, c: char) -> bool {
    match closer {
        Closer::Backtick => c == '`',
        Closer::Quote | Closer::CommandQuote => c == '"',
        Closer::None | Closer::Paren => false,
    }
}

/// `-c`, `-ec`, `-lc`, …
fn is_command_flag(word: &str) -> bool {
    word.strip_prefix('-').is_some_and(|flags| {
        flags.ends_with('c') && flags.chars().all(|flag| flag.is_ascii_lowercase())
    })
}

fn is_assignment(word: &str) -> bool {
    let Some((name, _)) = word.split_once('=') else { return false };
    let name = name.strip_suffix('+').unwrap_or(name);
    !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The end of the expansion, substitution, or interpolation at `at`.
fn expansion_end(text: &[char], at: usize) -> usize {
    if text[at] != '$' {
        return at + 1;
    }
    let (open, close) = match text.get(at + 1) {
        Some('{') => ('{', '}'),
        Some('(') => ('(', ')'),
        Some(c) if c.is_ascii_alphabetic() || *c == '_' => {
            return text[at + 1..]
                .iter()
                .position(|c| !(c.is_ascii_alphanumeric() || *c == '_'))
                .map_or(text.len(), |length| at + 1 + length);
        }
        Some(_) => return at + 2,
        None => return at + 1,
    };
    let mut depth = 0_usize;
    for (index, &c) in text.iter().enumerate().skip(at + 1) {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return index + 1;
            }
        }
    }
    text.len()
}

/// The words after `just`, up to the end of its command.
fn arguments(text: &[char], closer: Closer) -> Vec<Word> {
    let mut words = Vec::new();
    let mut at = 0;
    loop {
        while text.get(at).is_some_and(|c| c.is_whitespace()) {
            at += 1;
        }
        let Some(&c) = text.get(at) else { return words };
        if matches!(c, ';' | '&' | '|' | '(' | ')' | '#') || ends(closer, c) {
            return words;
        }
        let digits = text[at..].iter().take_while(|c| c.is_ascii_digit()).count();
        if matches!(text.get(at + digits), Some('<' | '>')) {
            at += digits;
            while matches!(text.get(at), Some('<' | '>' | '&')) {
                at += 1;
            }
            while text.get(at).is_some_and(|c| c.is_whitespace()) {
                at += 1;
            }
            at = word(text, at, closer).1;
            continue;
        }
        let (next, end) = word(text, at, closer);
        words.push(next);
        at = end;
    }
}

fn word(text: &[char], mut at: usize, closer: Closer) -> (Word, usize) {
    let mut word = Word { text: String::new(), dynamic: false, splits: false };
    let mut quoted = false;
    while let Some(&c) = text.get(at) {
        if !quoted && (breaks_word(c) || ends(closer, c)) {
            break;
        }
        match c {
            '"' => quoted = !quoted,
            '\'' if !quoted => {
                let end = text[at + 1..].iter().position(|&c| c == '\'').map_or(text.len(), |length| at + 1 + length);
                word.text.extend(&text[at + 1..end]);
                at = end;
            }
            '\\' => {
                word.text.extend(text.get(at + 1));
                at += 1;
            }
            '`' => {
                word.dynamic = true;
                word.splits |= !quoted;
                at = text[at + 1..].iter().position(|&c| c == '`').map_or(text.len(), |length| at + 1 + length);
            }
            '$' | INTERPOLATION | JUST_EXECUTABLE => {
                let end = expansion_end(text, at);
                word.dynamic = true;
                // `"$@"` and `"${list[@]}"` are several words even quoted.
                word.splits |= !quoted || text[at..end].contains(&'@');
                at = end;
                continue;
            }
            '*' | '?' | '[' if !quoted => {
                word.dynamic = true;
                word.splits = true;
            }
            _ => word.text.push(c),
        }
        at += 1;
    }
    (word, at.min(text.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each call as its kind and words; a dynamic word is shown as `?`, one
    /// that may split as `?*`.
    fn show(line: &str) -> Vec<String> {
        calls(line, &mut false).iter().map(render).collect()
    }

    fn render(call: &Call) -> String {
        let (kind, words) = match call {
            Call::Dynamic(reason) => return format!("dynamic: {reason}"),
            Call::Command(words) => ("just", words),
            Call::Argument(words) => ("argument", words),
        };
        words.iter().fold(kind.to_owned(), |text, word| {
            let word = match (word.dynamic, word.splits) {
                (true, true) => "?*",
                (true, false) => "?",
                _ => &word.text,
            };
            format!("{text} {word}")
        })
    }

    #[test]
    fn finds_a_call_at_every_command_position() {
        for line in [
            "just a b",
            "exec just a b",
            r#"eval "$(just a b)""#,
            "x=$(just a b)",
            "true && just a b",
            "false || just a b",
            "true; just a b",
            "yes | just a b",
            "`just a b`",
            "if ! just a b; then",
            "done < <(just a b)",
            "FOO=1 BAR=\"x y\" just a b",
            "env FOO=1 just a b",
            "timeout 5 just a b",
            "leak-sweep --warn -- just a b",
            "bash -c 'just a b'",
            "bash -euc \"just a b\"",
            "x) just a b ;;",
            "( just a b )",
            "just a b >/dev/null 2>&1",
            "just a b # why",
            "just a \\b",
            "just 'a' \"b\"",
        ] {
            assert_eq!(show(line), ["just a b"], "{line}");
        }
    }

    #[test]
    fn prose_is_not_a_call() {
        for line in [
            r#"echo "run just init again""#,
            "echo 'just init'",
            "# just init",
            "echo done # just init",
            "adjust a",
            "cat just.md",
            r#"x="just init""#,
            "cat < just",
        ] {
            assert_eq!(show(line), Vec::<String>::new(), "{line}");
        }
        // Unquoted, another command may run it.
        assert_eq!(show("step name just a b"), ["argument a b"]);
    }

    #[test]
    fn words_report_what_only_the_shell_knows() {
        assert_eq!(show(r#"just a "$x" $y "${z[@]}" *.rs"#), ["just a ? ?* ?* ?*"]);
        assert_eq!(show("just \u{1} b"), ["just ?* b"]);
        assert_eq!(show(r#"just a "$(just b)""#), ["just a ?", "just b"]);
    }

    #[test]
    fn a_call_that_may_reach_another_justfile_is_dynamic() {
        assert_eq!(show("cd x && just a"), ["dynamic: a call after `cd`"]);
        assert_eq!(show("\u{2} a"), ["dynamic: `just_executable()`"]);
        for line in ["$JUST a", "\"${JUST_BIN}\" a", "FOO=1 ${JUST:-just} a"] {
            assert_eq!(show(line), [format!("dynamic: {VARIABLE_COMMAND}")], "{line}");
        }

        // A subshell's `cd` ends with it.
        assert_eq!(show("x=$(cd y && pwd); just a"), ["just a"]);
        assert_eq!(show("eval 'cd y'; just a"), ["dynamic: a call after `cd`"]);

        let mut changed = false;
        assert!(calls("pushd sub", &mut changed).is_empty());
        assert!(changed, "the caller carries a directory change to the next line");
        assert_eq!(calls("just a", &mut changed), [Call::Dynamic("a call after `cd`")]);
    }
}
