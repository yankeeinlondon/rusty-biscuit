//! What a Just file says, with each part's text kept so a comparison can
//! include it verbatim.

use std::collections::BTreeSet;
use std::fmt;

/// Why a Just file, or a graph of them, could not be interpreted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Repository-relative.
    pub path: String,
    /// 1-based.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.path, self.line, self.message)
    }
}

/// The names an expression reads. A name may be a parameter, a variable, a
/// built-in constant, or (in an attribute) an argument keyword; only a graph
/// can tell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct References {
    pub variables: BTreeSet<String>,
    pub functions: BTreeSet<String>,
}

/// One attribute of a bracketed list, `name`, `name: value`, or `name(…)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub text: String,
    pub references: References,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParameterKind {
    Singular,
    Plus,
    Star,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parameter {
    pub name: String,
    pub kind: ParameterKind,
    /// `$name`: exported to the recipe's environment.
    pub export: bool,
    pub default: Option<References>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// `a::b::recipe`, split.
    pub path: Vec<String>,
    pub arguments: References,
    /// Listed after `&&`.
    pub subsequent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fragment {
    /// As written, so an escaped `{{{{` is still four braces.
    Text(String),
    Interpolation { text: String, references: References },
}

/// One logical body line: an interpolation may span several physical ones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Line {
    pub fragments: Vec<Fragment>,
}

impl Line {
    pub(super) fn starts_with(&self, prefix: &str) -> bool {
        matches!(self.fragments.first(), Some(Fragment::Text(text)) if text.starts_with(prefix))
    }

    pub(super) fn continues(&self) -> bool {
        matches!(self.fragments.last(), Some(Fragment::Text(text)) if text.ends_with('\\'))
    }

    /// The line as written, without its indentation.
    pub fn text(&self) -> String {
        self.fragments
            .iter()
            .map(|fragment| match fragment {
                Fragment::Text(text) | Fragment::Interpolation { text, .. } => text.as_str(),
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipe {
    pub name: String,
    pub attributes: Vec<Attribute>,
    /// Name, parameters, and dependencies, without a trailing comment.
    pub header: String,
    pub parameters: Vec<Parameter>,
    pub dependencies: Vec<Dependency>,
    pub body: Vec<Line>,
    pub line: usize,
}

impl Recipe {
    pub fn is_shebang(&self) -> bool {
        self.body.first().is_some_and(|line| line.starts_with("#!"))
    }
}

/// An assignment, `name := expression`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub name: String,
    pub export: bool,
    /// Evaluated even when nothing reads it, whatever `set lazy` says.
    pub eager: bool,
    pub attributes: Vec<Attribute>,
    pub text: String,
    pub references: References,
    pub line: usize,
}

/// A user-defined function, `name(a, b) := expression`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub attributes: Vec<Attribute>,
    pub text: String,
    /// The body's names other than the function's own parameters.
    pub references: References,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Setting {
    pub name: String,
    pub attributes: Vec<Attribute>,
    pub text: String,
    /// Bare, or `:= true`.
    pub enabled: bool,
    pub references: References,
    pub line: usize,
}

/// `import` or `mod`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inclusion {
    /// A module's name; `None` for an import.
    pub module: Option<String>,
    /// As written, unescaped; always present for an import.
    pub path: Option<String>,
    pub optional: bool,
    pub attributes: Vec<Attribute>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alias {
    pub name: String,
    /// `a::b::recipe`, split.
    pub target: Vec<String>,
    pub attributes: Vec<Attribute>,
    pub line: usize,
}

/// `unexport NAME`: the variable is removed from recipes' environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unexport {
    pub name: String,
    pub attributes: Vec<Attribute>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Inclusion(Inclusion),
    Alias(Alias),
    Setting(Setting),
    Assignment(Assignment),
    Function(Function),
    Unexport(Unexport),
    Recipe(Recipe),
}

impl Item {
    pub(super) fn attributes(&self) -> &[Attribute] {
        match self {
            Self::Inclusion(Inclusion { attributes, .. })
            | Self::Alias(Alias { attributes, .. })
            | Self::Setting(Setting { attributes, .. })
            | Self::Assignment(Assignment { attributes, .. })
            | Self::Function(Function { attributes, .. })
            | Self::Unexport(Unexport { attributes, .. })
            | Self::Recipe(Recipe { attributes, .. }) => attributes,
        }
    }

    pub(super) fn line(&self) -> usize {
        match self {
            Self::Alias(Alias { line, .. })
            | Self::Unexport(Unexport { line, .. })
            | Self::Inclusion(Inclusion { line, .. })
            | Self::Setting(Setting { line, .. })
            | Self::Assignment(Assignment { line, .. })
            | Self::Function(Function { line, .. })
            | Self::Recipe(Recipe { line, .. }) => *line,
        }
    }
}
