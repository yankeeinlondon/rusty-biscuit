//! Package-only facts of one Bash or Zsh script: its `source`/`.`
//! statements with their operands, its function definitions, its literal
//! command names, and the forms that withhold every proof in the file.

use std::collections::HashMap;

use tree_sitter::{Node, Parser};

use super::{AnchorProof, literal_suffix};
use crate::file::extract::text_span_for_node;
use crate::package::references::resolver::ResolutionLimit;
use crate::package::references::{bash, zsh};
use crate::shared::{ProgrammingLanguage, TextSpan};

/// What a `source` operand names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Operand {
    /// A literal absolute path.
    Absolute(String),
    /// A literal path relative to the script's own directory.
    Anchored { suffix: String, proof: AnchorProof },
    /// Anything else: a working-directory or `PATH` lookup, an expansion.
    Unresolvable(ResolutionLimit),
}

#[derive(Debug, Clone)]
pub(super) struct Source {
    pub operand: Operand,
    /// Not a statement of the script's top level: under a condition, in a
    /// list, loop, subshell or function body.
    pub conditional: bool,
    pub start: usize,
    pub span: TextSpan,
}

#[derive(Debug, Clone)]
pub(super) struct Function {
    pub name: String,
    pub top_level: bool,
    pub start: usize,
}

#[derive(Debug, Default)]
pub(super) struct Facts {
    /// In source order.
    pub sources: Vec<Source>,
    pub functions: Vec<Function>,
    /// Literal bare command names by the start byte of their word.
    pub commands: HashMap<usize, String>,
    /// The first form that can define or replace any function: `eval` or
    /// `alias` (unsupported), Zsh `autoload` or `fpath` (dynamic).
    pub opaque: Option<ResolutionLimit>,
    /// `unset -f` or `unfunction` removes functions.
    pub unsets_functions: bool,
}

impl Facts {
    pub fn parse(source: &str, language: ProgrammingLanguage) -> Self {
        let mut facts = Self::default();
        let mut parser = Parser::new();
        if language.tree_sitter_language().ok().and_then(|grammar| parser.set_language(&grammar).ok()).is_none() {
            facts.opaque = Some(ResolutionLimit::UnsupportedForm);
            return facts;
        }
        let Some(tree) = parser.parse(source, None) else {
            facts.opaque = Some(ResolutionLimit::UnsupportedForm);
            return facts;
        };
        let mut walk = Walk { source, language, facts: &mut facts };
        walk.visit(tree.root_node(), true);
        facts
    }
}

struct Walk<'a> {
    source: &'a str,
    language: ProgrammingLanguage,
    facts: &'a mut Facts,
}

impl Walk<'_> {
    fn text(&self, node: Node<'_>) -> &str {
        node.utf8_text(self.source.as_bytes()).unwrap_or_default()
    }

    fn opaque(&mut self, limit: ResolutionLimit) {
        self.facts.opaque.get_or_insert(limit);
    }

    /// `top_level`: `node` is a direct statement of the script.
    fn visit(&mut self, node: Node<'_>, top_level: bool) {
        match node.kind() {
            "command" => self.command(node, top_level),
            "function_definition" => {
                let name = node
                    .child_by_field_name("name")
                    .or_else(|| node.named_children(&mut node.walk()).find(|child| child.kind() == "word"));
                if let Some(name) = name {
                    let name = self.text(name).to_string();
                    self.facts.functions.push(Function { name, top_level, start: node.start_byte() });
                }
            }
            "unset_command" => {
                if node.children(&mut node.walk()).any(|child| self.text(child) == "-f") {
                    self.facts.unsets_functions = true;
                }
            }
            "variable_name" | "simple_variable_name"
                if self.language == ProgrammingLanguage::Zsh && zsh::is_function_path(self.text(node)) =>
            {
                self.opaque(ResolutionLimit::DynamicImport);
            }
            _ => {}
        }
        let nested_top = node.kind() == "program";
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            self.visit(child, nested_top);
        }
    }

    fn command(&mut self, node: Node<'_>, top_level: bool) {
        let Some(name_node) = node.child_by_field_name("name") else { return };
        let name = self.text(name_node).to_string();
        if !is_literal_word(&name) {
            return;
        }
        self.facts.commands.insert(name_node.start_byte(), name.clone());
        match name.as_str() {
            "eval" | "alias" => self.opaque(ResolutionLimit::UnsupportedForm),
            "unfunction" => self.facts.unsets_functions = true,
            "unset" if node.children(&mut node.walk()).any(|child| self.text(child) == "-f") => {
                self.facts.unsets_functions = true;
            }
            "source" | "." => {
                let operand = node
                    .children_by_field_name("argument", &mut node.walk())
                    .next()
                    .map(|argument| self.operand(self.text(argument)))
                    .unwrap_or(Operand::Unresolvable(ResolutionLimit::UnsupportedForm));
                self.facts.sources.push(Source {
                    operand,
                    conditional: !top_level,
                    start: node.start_byte(),
                    span: text_span_for_node(node),
                });
            }
            other if self.language == ProgrammingLanguage::Zsh && zsh::is_function_loader(other) => {
                self.opaque(ResolutionLimit::DynamicImport);
            }
            _ => {}
        }
    }

    fn operand(&self, written: &str) -> Operand {
        let anchored = match self.language {
            ProgrammingLanguage::Zsh => zsh::anchored_suffix(written),
            _ => bash::anchored_suffix(written),
        };
        if let Some((suffix, proof)) = anchored {
            return Operand::Anchored { suffix: suffix.to_string(), proof };
        }
        let literal = if let Some(inner) = written.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')) {
            (!inner.contains('\'')).then_some(inner)
        } else if let Some(inner) = written.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')) {
            literal_suffix(inner, true).then_some(inner)
        } else {
            literal_suffix(written, false).then_some(written)
        };
        match literal {
            Some(path) if is_absolute(path) => Operand::Absolute(path.to_string()),
            // A relative operand is looked up in the working directory, and
            // a bare name first on `PATH`.
            Some(_) => Operand::Unresolvable(ResolutionLimit::DynamicImport),
            None => Operand::Unresolvable(ResolutionLimit::DynamicImport),
        }
    }
}

/// A command word with no quoting, expansion or assignment.
fn is_literal_word(word: &str) -> bool {
    !word.is_empty() && !word.contains(['$', '`', '\\', '"', '\'', '=', '(', ')', '{', '}', '*', '?', '[', ']', '~'])
}

/// An absolute path as the host spells one: `/a/b` on Unix, `C:/a/b` or
/// `C:\a\b` on Windows.
fn is_absolute(path: &str) -> bool {
    std::path::Path::new(path).is_absolute()
}
