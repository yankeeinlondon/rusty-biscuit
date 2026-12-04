//! Source evidence for whether a written instantiation can use an impl.
//! Bounds, inferred arguments, and unmodeled expressions stay uncertain.

use std::{borrow::Cow, collections::HashSet};

use tree_sitter::Node;

use super::facts::{is_identifier, name_key, text};
use super::lookup::Cx;
use super::{DeclKey, Res, RustResolver};
use crate::file::extract::rust_impl::generic_parameter_default;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Argument {
    Primitive(String),
    Type(DeclKey, usize),
    Integer(u128),
    Boolean(bool),
    Slice,
    Unknown,
}

#[derive(Debug, Clone)]
pub(super) struct WrittenImpl {
    arguments: Vec<WrittenArgument>,
    constrained: bool,
}

#[derive(Debug, Clone)]
enum WrittenArgument {
    Parameter { sized: bool },
    Exact(String),
}

#[derive(Debug)]
pub(super) struct ImplArguments {
    arguments: Vec<ImplArgument>,
    constrained: bool,
}

#[derive(Debug)]
enum ImplArgument {
    Any,
    Sized,
    Exact(Argument),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Applicability {
    Matches,
    Disjoint,
    Unknown,
}

/// The argument slots of a declared type, excluding lifetimes.
#[derive(Debug, Clone, Default)]
pub(super) struct DeclaredParameters(Vec<DeclaredParameter>);

#[derive(Debug, Clone)]
struct DeclaredParameter {
    admits_unsized: bool,
    default: Option<String>,
    is_type: bool,
}

impl DeclaredParameters {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn read(node: Node<'_>, source: &str) -> Self {
        Self(parameters(node, source).0.into_iter().filter(|param| !param.lifetime).map(|param| {
            DeclaredParameter {
                admits_unsized: param.is_type && !param.sized,
                default: param.default.map(str::to_owned),
                is_type: param.is_type,
            }
        }).collect())
    }
}

/// Resolve an omitted argument in the declaring type's module and scope.
/// An identifier in a const expression can name a value, so only the
/// literal const forms represented by `Argument` can prove a match.
fn omitted_arguments<'a>(
    resolver: &'a RustResolver, owner: &Res, from: usize,
) -> impl Iterator<Item = Argument> + 'a {
    let declared = match *owner {
        Res::Item { file, local, index, module } => Some((file, index, local, module)),
        _ => None,
    };
    declared.into_iter().flat_map(move |(file, index, local, module)| {
        let item = resolver.item(file, local, index);
        let mut cx = Cx::new(None, Some(&resolver.memo));
        cx.site = Some(&resolver.facts[file]);
        item.parameters.0.iter().skip(from).map(move |param| match param.default.as_deref() {
            Some(written) if param.is_type => resolver.generic_argument(&cx, module, written, Some(item.name_start)),
            Some(written) => literal_argument(written).unwrap_or(Argument::Unknown),
            None => Argument::Unknown,
        })
    })
}

impl WrittenImpl {
    pub(super) fn read(node: Node<'_>, source: &str) -> Self {
        let (params, mut constrained) = parameters(node, source);
        let mut used = HashSet::new();
        let mut arguments = Vec::new();
        if let Some(args) = node.child_by_field_name("type").and_then(arguments_node) {
            let mut cursor = args.walk();
            for arg in args.named_children(&mut cursor).filter(|part| !part.is_extra()) {
                let written = text(arg, source);
                let key = name_key(written);
                if arg.kind() == "lifetime" {
                    constrained |= written == "'static" || (written != "'_" &&
                        (!params.iter().any(|param| param.name == key) || !used.insert(key)));
                    continue;
                }
                if let Some(param) = params.iter().find(|param| param.name == key) {
                    constrained |= !used.insert(key);
                    arguments.push(WrittenArgument::Parameter { sized: param.sized });
                } else {
                    arguments.push(WrittenArgument::Exact(written.to_owned()));
                }
            }
        }
        Self { arguments, constrained }
    }

    pub(super) fn resolve(
        &self, resolver: &RustResolver, cx: &Cx<'_>, module: usize, at: u32, owner: &Res,
    ) -> ImplArguments {
        let parameters = match *owner {
            Res::Item { file, local, index, .. } => resolver.item(file, local, index).parameters.0.as_slice(),
            _ => &[],
        };
        let mut arguments: Vec<_> = self.arguments.iter().enumerate().map(|(position, argument)| match argument {
            WrittenArgument::Parameter { sized: true } if parameters.get(position).is_some_and(|param| param.admits_unsized) => ImplArgument::Sized,
            WrittenArgument::Parameter { .. } => ImplArgument::Any,
            WrittenArgument::Exact(written) => ImplArgument::Exact(resolver.generic_argument(cx, module, written, Some(at))),
        }).collect();
        arguments.extend(omitted_arguments(resolver, owner, arguments.len()).map(ImplArgument::Exact));
        ImplArguments { arguments, constrained: self.constrained }
    }
}

impl ImplArguments {
    pub(super) fn applicability(&self, supplied: &[Argument]) -> Applicability {
        if self.arguments.iter().all(|arg| matches!(arg, ImplArgument::Any)) {
            return if self.constrained { Applicability::Unknown } else { Applicability::Matches };
        }
        if self.arguments.len() != supplied.len() {
            return Applicability::Unknown;
        }
        let mut uncertain = self.constrained;
        for (required, actual) in self.arguments.iter().zip(supplied) {
            match required {
                ImplArgument::Any => {}
                ImplArgument::Sized => match actual {
                    Argument::Slice => return Applicability::Disjoint,
                    Argument::Primitive(name) if name == "str" => return Applicability::Disjoint,
                    Argument::Primitive(_) => {}
                    _ => uncertain = true,
                },
                ImplArgument::Exact(Argument::Unknown | Argument::Slice) => uncertain = true,
                ImplArgument::Exact(_) if matches!(actual, Argument::Unknown | Argument::Slice) => uncertain = true,
                ImplArgument::Exact(required) if required != actual => return Applicability::Disjoint,
                ImplArgument::Exact(_) => {}
            }
        }
        if uncertain { Applicability::Unknown } else { Applicability::Matches }
    }
}

struct Parameter<'s> {
    name: Cow<'s, str>,
    sized: bool,
    is_type: bool,
    lifetime: bool,
    default: Option<&'s str>,
}

fn parameters<'s>(node: Node<'_>, source: &'s str) -> (Vec<Parameter<'s>>, bool) {
    let mut params = Vec::new();
    let mut constrained = false;
    if let Some(parameters) = node.child_by_field_name("type_parameters") {
        let mut cursor = parameters.walk();
        for parameter in parameters.named_children(&mut cursor).filter(|part| !part.is_extra()) {
            if let Some(name) = parameter.child_by_field_name("name") {
                let (relaxed, other) = parameter.child_by_field_name("bounds")
                    .map_or((false, false), |bounds| read_bounds(bounds, source));
                let is_type = parameter.kind() == "type_parameter";
                params.push(Parameter {
                    name: name_key(text(name, source)), sized: is_type && !relaxed, is_type,
                    lifetime: parameter.kind() == "lifetime_parameter",
                    default: generic_parameter_default(parameter).map(|arg| text(arg, source)),
                });
                constrained |= other;
            }
        }
    }
    let mut cursor = node.walk();
    if let Some(clause) = node.named_children(&mut cursor).find(|child| child.kind() == "where_clause") {
        let mut cursor = clause.walk();
        for predicate in clause.named_children(&mut cursor).filter(|part| !part.is_extra()) {
            let (relaxed, other) = predicate.child_by_field_name("bounds")
                .map_or((false, true), |bounds| read_bounds(bounds, source));
            let parameter = predicate.child_by_field_name("left").and_then(|left| {
                let name = name_key(text(left, source));
                params.iter_mut().find(|param| param.name == name)
            });
            if let Some(parameter) = parameter.filter(|parameter| relaxed && parameter.is_type) {
                parameter.sized = false;
                constrained |= other;
            } else {
                constrained = true;
            }
        }
    }
    (params, constrained)
}

fn read_bounds(node: Node<'_>, source: &str) -> (bool, bool) {
    let mut cursor = node.walk();
    let mut relaxed = false;
    let mut other = false;
    for bound in node.named_children(&mut cursor).filter(|part| !part.is_extra()) {
        let relaxed_sized = bound.kind() == "removed_trait_bound" && bound.named_child(0).is_some_and(|ty| {
            matches!(text(ty, source), "Sized" | "core::marker::Sized" | "std::marker::Sized"
                | "::core::marker::Sized" | "::std::marker::Sized")
        });
        relaxed |= relaxed_sized;
        other |= !relaxed_sized;
    }
    (relaxed, other)
}

pub(super) fn arguments_node(node: Node<'_>) -> Option<Node<'_>> {
    if matches!(node.kind(), "generic_type" | "generic_type_with_turbofish") {
        node.child_by_field_name("type_arguments")
    } else {
        None
    }
}

/// The same separator rule serves wrapped receivers and their arguments.
pub(super) fn split_arguments(arguments: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0usize;
    arguments.split(move |ch| match ch {
        '<' | '(' | '[' | '{' => {
            depth += 1;
            false
        }
        '>' | ')' | ']' | '}' => {
            depth = depth.saturating_sub(1);
            false
        }
        ',' => depth == 0,
        _ => false,
    }).map(str::trim).filter(|argument| !argument.is_empty())
}

impl RustResolver {
    fn generic_argument(&self, cx: &Cx<'_>, module: usize, argument: &str, at: Option<u32>) -> Argument {
        if let Some(literal) = literal_argument(argument) {
            return literal;
        }
        if argument.starts_with('[') && argument.ends_with(']') && !argument.contains(';') {
            return Argument::Slice;
        }
        let segments: Vec<_> = argument.split("::").map(|segment| segment.trim().to_owned()).collect();
        if !segments.iter().enumerate().all(|(at, segment)| is_identifier(segment) || (at == 0 && segment.is_empty()))
            || argument == "_"
        {
            return Argument::Unknown;
        }
        match self.type_of_path(cx, module, &segments, at) {
            Ok(res @ Res::Item { file, local, index, module: declared }) if matches!(
                self.item(file, local, index).kind,
                super::facts::ItemKind::Struct | super::facts::ItemKind::Enum | super::facts::ItemKind::Union
            ) => self.key(&res).map_or(Argument::Unknown, |key| Argument::Type(key, declared)),
            Ok(Res::Unbound) if primitive(argument) => Argument::Primitive(argument.to_owned()),
            _ => Argument::Unknown,
        }
    }

    pub(super) fn generic_arguments(
        &self, cx: &Cx<'_>, module: usize, written: &str, at: Option<u32>,
    ) -> Vec<Argument> {
        split_arguments(written)
            .filter(|argument| !argument.strip_prefix('\'').is_some_and(is_identifier))
            .map(|argument| self.generic_argument(cx, module, argument, at)).collect()
    }

    /// Fill slots Rust defaults in a written type or explicit argument list.
    /// Callers leave bare expression paths open for inference.
    pub(super) fn complete_arguments(&self, owner: &Res, arguments: &mut Vec<Argument>) {
        arguments.extend(omitted_arguments(self, owner, arguments.len()));
    }
}

fn literal_argument(argument: &str) -> Option<Argument> {
    match argument {
        "true" => Some(Argument::Boolean(true)),
        "false" => Some(Argument::Boolean(false)),
        _ => integer(argument).map(Argument::Integer),
    }
}

fn primitive(argument: &str) -> bool {
    matches!(argument, "bool" | "char" | "str"
        | "i8" | "i16" | "i32" | "i64" | "i128" | "isize"
        | "u8" | "u16" | "u32" | "u64" | "u128" | "usize"
        | "f16" | "f32" | "f64" | "f128")
}

fn integer(argument: &str) -> Option<u128> {
    if !argument.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return None;
    }
    let (radix, digits) = argument.strip_prefix("0x").map(|digits| (16, digits))
        .or_else(|| argument.strip_prefix("0o").map(|digits| (8, digits)))
        .or_else(|| argument.strip_prefix("0b").map(|digits| (2, digits)))
        .unwrap_or((10, argument));
    let digits = digits.replace('_', "");
    u128::from_str_radix(&digits, radix).ok()
}
