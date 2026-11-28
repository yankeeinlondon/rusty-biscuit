//! The namespace-qualified declaration table the managed-namespace resolvers
//! (Java, C#, PHP) share: every type of the package by fully qualified name
//! with its members as written, and the lexical facts of one file (enclosing
//! types, locals with their written types) a lookup reads.
//!
//! Each resolver parses its own files and fills these structures; the rules
//! that bind a name stay in the resolver. Fully qualified names are the
//! records' in-file qualified names, which these languages root at the
//! namespace (`geo.shapes.Point.norm`, `App\Util\Helper::twice`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tree_sitter::Node;

use crate::file::source_file::SourceFile;
use crate::package::references::resolver::{Lookup, ResolutionLimit, ResolverInput, RouteStep, Target};
use crate::shared::SymbolScope;

pub(crate) type Res<T> = Result<T, ResolutionLimit>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Vis {
    Public,
    Protected,
    /// Java package-private, C# `internal`.
    Package,
    Private,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberKind {
    Method,
    Constructor,
    Field,
    Constant,
    Property,
    Event,
    Variant,
}

impl MemberKind {
    fn callable(self) -> bool {
        matches!(self, Self::Method)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Member {
    pub name: String,
    pub kind: MemberKind,
    pub is_static: bool,
    /// The declaration cannot be overridden or hidden by dispatch: a Java
    /// `final`, `private` or `static` method, a C# nonvirtual or `sealed`
    /// member, a PHP `final` or `private` method. Always `true` for a field.
    pub fixed: bool,
    pub vis: Vis,
    /// The declared type as written (fields, properties).
    pub written_type: Option<String>,
    /// Declares its own type parameters.
    pub generic: bool,
    /// A C# extension method (`this` first parameter).
    pub extension: bool,
    /// Declared inside a conditional statement (PHP).
    pub conditional: bool,
    /// Where `written_type` is evaluated.
    pub pos: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct TypeDecl {
    pub path: PathBuf,
    pub fqn: String,
    /// The namespace or package the type is declared in (empty for the
    /// global one).
    pub namespace: String,
    /// The outermost type around it (itself when top level).
    pub top: String,
    pub is_final: bool,
    pub is_partial: bool,
    /// Members may exist that the declaration does not list (annotation
    /// processors, records' implicit members, PHP traits or magic methods).
    pub opaque: bool,
    /// Declares a supertype (a base class or interface).
    pub has_supers: bool,
    pub conditional: bool,
    pub vis: Vis,
    pub members: Vec<Member>,
    /// The namespace declaration it was found through, for a route step.
    pub namespace_span: Option<crate::shared::TextSpan>,
}

/// Which member category a written name is looked up in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Want {
    Call,
    Value,
}

/// The package's types and namespaces.
pub(crate) struct Table {
    pub types: Vec<TypeDecl>,
    by_fqn: HashMap<String, Vec<usize>>,
    namespaces: HashSet<String>,
    /// Non-local record qualified names by file: a target must have one.
    records: HashSet<(PathBuf, String)>,
    /// Case-insensitive type and namespace names (PHP).
    fold: bool,
}

impl Table {
    pub fn new(inputs: &[ResolverInput<'_>], types: Vec<TypeDecl>, fold: bool, separator: char) -> Self {
        let mut records = HashSet::new();
        for input in inputs {
            for record in input.index.symbols.iter().filter(|record| record.scope != SymbolScope::Local) {
                records.insert((input.path.to_path_buf(), record.identity.qualified_name.clone()));
            }
        }
        let mut table = Self { types: Vec::new(), by_fqn: HashMap::new(), namespaces: HashSet::new(), records, fold };
        for decl in types {
            let mut prefix = String::new();
            for segment in decl.namespace.split(separator).filter(|segment| !segment.is_empty()) {
                if !prefix.is_empty() {
                    prefix.push(separator);
                }
                prefix.push_str(segment);
                table.namespaces.insert(table.key(&prefix));
            }
            let key = table.key(&decl.fqn);
            table.by_fqn.entry(key).or_default().push(table.types.len());
            table.types.push(decl);
        }
        table
    }

    pub fn key(&self, name: &str) -> String {
        if self.fold { name.to_lowercase() } else { name.to_string() }
    }

    pub fn is_namespace(&self, name: &str) -> bool {
        self.namespaces.contains(&self.key(name))
    }

    /// The one type declared as `fqn`, `None` when the package has none.
    pub fn type_named(&self, fqn: &str) -> Res<Option<usize>> {
        match self.by_fqn.get(&self.key(fqn)).map(Vec::as_slice) {
            None | Some([]) => Ok(None),
            Some([one]) => {
                if self.types[*one].is_partial {
                    return Err(ResolutionLimit::UnsupportedForm);
                }
                if self.types[*one].conditional {
                    return Err(ResolutionLimit::ConditionalDeclaration);
                }
                Ok(Some(*one))
            }
            Some(many) if many.iter().all(|index| self.types[*index].is_partial) => Err(ResolutionLimit::UnsupportedForm),
            Some(many) if many.iter().any(|index| self.types[*index].conditional) => Err(ResolutionLimit::ConditionalDeclaration),
            Some(_) => Err(ResolutionLimit::AmbiguousBinding),
        }
    }

    /// The target of a declaration, which must have a record.
    pub fn target(&self, path: &Path, qualified: &str) -> Res<Target> {
        if !self.records.contains(&(path.to_path_buf(), qualified.to_string())) {
            return Err(ResolutionLimit::UnsupportedForm);
        }
        Ok(Target { path: path.to_path_buf(), qualified_name: qualified.to_string() })
    }

    pub fn type_target(&self, index: usize) -> Res<Target> {
        let decl = &self.types[index];
        self.target(&decl.path, &decl.fqn)
    }

    pub fn member_target(&self, index: usize, member: usize, separator: &str) -> Res<Target> {
        let decl = &self.types[index];
        self.target(&decl.path, &format!("{}{separator}{}", decl.fqn, decl.members[member].name))
    }

    /// The member `name` of type `index` in the category `want`, declared
    /// in the type itself. `Ok(None)` only when nothing else (a supertype,
    /// generated members) can supply one.
    pub fn member(&self, index: usize, name: &str, want: Want, fold_members: bool) -> Res<Option<usize>> {
        let decl = &self.types[index];
        let same = |member: &Member| if fold_members { member.name.eq_ignore_ascii_case(name) } else { member.name == name };
        let found: Vec<usize> = decl
            .members
            .iter()
            .enumerate()
            .filter(|(_, member)| same(member) && member.kind != MemberKind::Constructor)
            .filter(|(_, member)| match want {
                Want::Call => member.kind.callable(),
                Want::Value => !member.kind.callable(),
            })
            .map(|(position, _)| position)
            .collect();
        match found.as_slice() {
            [one] => {
                let member = &decl.members[*one];
                if member.conditional {
                    return Err(ResolutionLimit::ConditionalDeclaration);
                }
                // A method may have inherited overloads of the same name.
                if member.kind == MemberKind::Method && decl.has_supers {
                    return Err(ResolutionLimit::MultipleMemberCandidates);
                }
                if member.generic {
                    return Err(ResolutionLimit::UnsupportedForm);
                }
                Ok(Some(*one))
            }
            [_, _, ..] => Err(ResolutionLimit::MultipleMemberCandidates),
            [] => {
                if decl.is_partial || decl.opaque {
                    return Err(ResolutionLimit::UnsupportedForm);
                }
                if decl.has_supers {
                    return Err(ResolutionLimit::UnmodeledScopeRule);
                }
                // A value written where only a method of that name exists
                // (a method reference) is not modeled.
                let other = decl.members.iter().any(|member| same(member) && member.kind != MemberKind::Constructor);
                if other { Err(ResolutionLimit::UnsupportedForm) } else { Ok(None) }
            }
        }
    }
}

/// A type body of one file: where its members are in scope.
#[derive(Debug, Clone)]
pub(crate) struct TypeScope {
    /// `None` for an anonymous class body.
    pub fqn: Option<String>,
    pub start: usize,
    pub end: usize,
}

/// A local binding (parameter, local variable, pattern or loop variable).
#[derive(Debug, Clone)]
pub(crate) struct Local {
    pub name: String,
    pub scope_start: usize,
    pub scope_end: usize,
    /// Visible from here on.
    pub pos: usize,
    /// The declared type as written; `None` when inferred (`var`, lambdas).
    pub written_type: Option<String>,
}

/// The lexical facts of one file a lookup reads.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scopes {
    pub types: Vec<TypeScope>,
    pub locals: Vec<Local>,
    /// Type parameters with the range they are visible in.
    pub type_params: Vec<(String, usize, usize)>,
}

impl Scopes {
    /// The type bodies around `pos`, innermost first.
    pub fn enclosing(&self, pos: usize) -> Vec<&TypeScope> {
        let mut found: Vec<&TypeScope> = self.types.iter().filter(|scope| scope.start <= pos && pos < scope.end).collect();
        found.sort_by_key(|scope| scope.end - scope.start);
        found
    }

    /// The innermost visible local named `name` at `pos`.
    pub fn local(&self, name: &str, pos: usize, fold: bool) -> Option<&Local> {
        self.locals
            .iter()
            .filter(|local| {
                let same = if fold { local.name.eq_ignore_ascii_case(name) } else { local.name == name };
                same && local.scope_start <= pos && pos < local.scope_end && local.pos <= pos
            })
            .max_by_key(|local| (local.scope_start, local.pos))
    }

    /// The start of the innermost type-parameter scope binding `name`.
    pub fn type_param_start(&self, name: &str, pos: usize) -> Option<usize> {
        self.type_params
            .iter()
            .filter_map(|(param, start, end)| (param == name && *start <= pos && pos < *end).then_some(*start))
            .max()
    }
}

/// What a written name or path evaluates to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Value {
    Namespace(String),
    Type(usize),
    /// A value of a package type, typed by a written declaration.
    Instance(usize),
    /// A member of a package type.
    Member(usize, usize),
    /// Another declaration (a PHP function or constant).
    Decl(Target),
    /// Outside the package, or no declaration (a local without a package
    /// type).
    External,
    /// A local whose type is not written: a member of it is limited.
    Local(ResolutionLimit),
}

/// The lookup a final value settles to.
pub(crate) fn finish(table: &Table, value: Res<Value>, route: Vec<RouteStep>, separator: &str) -> Lookup {
    let target = match value {
        Ok(Value::Type(index)) => table.type_target(index),
        Ok(Value::Member(index, member)) => table.member_target(index, member, separator),
        Ok(Value::Decl(target)) => Ok(target),
        // Namespaces are declared in many files; none is the one binding.
        Ok(Value::Namespace(_)) => Err(ResolutionLimit::UnsupportedForm),
        Ok(Value::External | Value::Instance(_) | Value::Local(_)) => return Lookup::Missing,
        Err(limit) => Err(limit),
    };
    match target {
        Ok(target) => Lookup::Unique { target, route },
        Err(limit) => Lookup::Limited(limit),
    }
}

/// Parsed per-file facts memoized by content hash; a base-side use site is
/// not one of the resolver's inputs.
pub(crate) struct FactsMemo<F> {
    memo: Mutex<HashMap<String, Arc<F>>>,
}

impl<F> Default for FactsMemo<F> {
    fn default() -> Self {
        Self { memo: Mutex::new(HashMap::new()) }
    }
}

impl<F> FactsMemo<F> {
    pub fn get(&self, source: &SourceFile, parse: impl FnOnce(&str) -> F) -> Arc<F> {
        let mut memo = self.memo.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        memo.entry(source.hash().to_string()).or_insert_with(|| Arc::new(parse(source.source()))).clone()
    }
}

/// The source text of `node`.
pub(crate) fn text<'s>(node: Node<'_>, source: &'s str) -> &'s str {
    &source[node.byte_range()]
}

/// The named children of `node`.
pub(crate) fn named_children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

/// Every child of `node`, anonymous tokens included.
pub(crate) fn all_children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).collect()
}

/// `text` without whitespace, generic arguments, nullable markers and a
/// leading `global::`; `None` for arrays, pointers, tuples and other
/// non-path type forms.
pub(crate) fn type_path(text: &str) -> Option<String> {
    let mut compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    if let Some(rest) = compact.strip_prefix("global::") {
        compact = rest.to_string();
    }
    let mut out = String::new();
    let mut depth = 0usize;
    for c in compact.chars() {
        match c {
            '<' => depth += 1,
            '>' => depth = depth.checked_sub(1)?,
            _ if depth > 0 => {}
            _ => out.push(c),
        }
    }
    let out = out.trim_end_matches('?').to_string();
    let valid = !out.is_empty()
        && depth == 0
        && out.split('.').all(|segment| {
            segment.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$')
                && segment.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')
        });
    valid.then_some(out)
}
