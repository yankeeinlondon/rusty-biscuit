//! Field uses: the one reading of which tokens name a field (Rust, Go, C
//! and C++), shared by the occurrence pass (which records each as a
//! field-use occurrence) and the package resolvers (which prove the field
//! from the written type).
//!
//! User contract: `tree-hugger/docs/references.md`.

use tree_sitter::Node;

use crate::file::parents::IndexedParent as _;
use crate::shared::{FieldAccess, ProgrammingLanguage};

/// One field use, read from its name token.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FieldSite<'tree> {
    pub(crate) access: FieldAccess,
    /// The receiver value (a read or write) or the struct path (an
    /// initializer or pattern field).
    pub(crate) receiver: Node<'tree>,
    /// The `field_expression`, `selector_expression`, `struct_expression`,
    /// `composite_literal` or `struct_pattern`.
    pub(crate) holder: Node<'tree>,
    /// The token is also a value reference of its own (a Rust shorthand,
    /// `Point { x }`); otherwise it is the field use alone.
    pub(crate) value: bool,
}

/// The field use whose name token is `name` in `language`, `None` for a
/// language that records none.
pub(crate) fn field_site(name: Node<'_>, language: ProgrammingLanguage) -> Option<FieldSite<'_>> {
    match (language, name.kind()) {
        (ProgrammingLanguage::Rust, "field_identifier" | "shorthand_field_identifier" | "identifier") => rust_field_site(name),
        (ProgrammingLanguage::Go, "field_identifier" | "identifier") => go_field_site(name),
        (ProgrammingLanguage::C | ProgrammingLanguage::Cpp, "field_identifier") => c_field_site(name),
        _ => None,
    }
}

/// The field use whose name token is `name`, or `None` when it names no
/// field: a method call's name (`p.x()`), a tuple index (`p.0`), a field
/// declaration, or a token inside an attribute or a macro's token tree.
pub(crate) fn rust_field_site(name: Node<'_>) -> Option<FieldSite<'_>> {
    let parent = name.indexed_parent()?;
    let is = |field: &str| parent.child_by_field_name(field).is_some_and(|child| child.id() == name.id());
    let site = match (name.kind(), parent.kind()) {
        ("field_identifier", "field_expression") if is("field") => {
            if invoked(parent) {
                return None;
            }
            let written = parent
                .indexed_parent()
                .filter(|assignment| matches!(assignment.kind(), "assignment_expression" | "compound_assignment_expr"))
                .is_some_and(|assignment| assignment.child_by_field_name("left").is_some_and(|left| left.id() == parent.id()));
            FieldSite {
                access: if written { FieldAccess::Write } else { FieldAccess::Read },
                receiver: parent.child_by_field_name("value")?,
                holder: parent,
                value: false,
            }
        }
        ("field_identifier", "field_initializer") if is("field") => initializer(parent, false)?,
        ("identifier", "shorthand_field_initializer") => initializer(parent, true)?,
        ("field_identifier" | "shorthand_field_identifier", "field_pattern") if is("name") => {
            let holder = parent.indexed_parent().filter(|holder| holder.kind() == "struct_pattern")?;
            FieldSite {
                access: FieldAccess::Pattern,
                receiver: holder.child_by_field_name("type")?,
                holder,
                value: name.kind() == "shorthand_field_identifier",
            }
        }
        _ => return None,
    };
    let mut current = site.holder.indexed_parent();
    while let Some(ancestor) = current {
        if matches!(ancestor.kind(), "token_tree" | "attribute_item" | "inner_attribute_item" | "macro_definition") {
            return None;
        }
        current = ancestor.indexed_parent();
    }
    Some(site)
}

/// Whether the field expression `access` is what a call invokes
/// (`p.x()`, `p.x::<T>()`): a method name, not a field.
fn invoked(access: Node<'_>) -> bool {
    let mut callee = access;
    if let Some(generic) = access.indexed_parent().filter(|parent| parent.kind() == "generic_function") {
        callee = generic;
    }
    callee.indexed_parent().is_some_and(|call| {
        call.kind() == "call_expression" && call.child_by_field_name("function").is_some_and(|function| function.id() == callee.id())
    })
}

/// The field use of a struct literal's field `field`.
fn initializer(field: Node<'_>, value: bool) -> Option<FieldSite<'_>> {
    let holder = field
        .indexed_parent()
        .filter(|list| list.kind() == "field_initializer_list")
        .and_then(|list| list.indexed_parent())
        .filter(|holder| holder.kind() == "struct_expression")?;
    Some(FieldSite { access: FieldAccess::Initializer, receiver: holder.child_by_field_name("name")?, holder, value })
}

/// The Go field use whose name token is `name`: the field of a selector
/// that is not called (`p.X`, `p.X = 1`, `p.X++`), or the key of a keyed
/// element of a composite literal whose type is written as a named,
/// generic or struct type (`geo.Point{X: 1}`). Syntax cannot tell a field
/// from a method value (`f := p.Norm`), so that is a read too; a selector
/// whose operand names an import (`geo.Max`) is decided by the caller. A
/// named type's key is also a value ([`FieldSite::value`]): only the type
/// tells a struct from a map. A key in a literal of a map, slice or array
/// type, or of an elided type (`[]Point{{X: 1}}`), is none.
fn go_field_site(name: Node<'_>) -> Option<FieldSite<'_>> {
    let parent = name.indexed_parent()?;
    match (name.kind(), parent.kind()) {
        ("field_identifier", "selector_expression")
            if parent.child_by_field_name("field").is_some_and(|field| field.id() == name.id()) =>
        {
            if is_callee(parent) {
                return None;
            }
            let holder = parent.indexed_parent();
            let written = holder.is_some_and(|holder| match holder.kind() {
                "inc_statement" | "dec_statement" => true,
                "expression_list" => holder.indexed_parent().is_some_and(|assignment| {
                    assignment.kind() == "assignment_statement"
                        && assignment.child_by_field_name("left").is_some_and(|left| left.id() == holder.id())
                }),
                _ => false,
            });
            Some(FieldSite {
                access: if written { FieldAccess::Write } else { FieldAccess::Read },
                receiver: parent.child_by_field_name("operand")?,
                holder: parent,
                value: false,
            })
        }
        ("identifier", "literal_element") => {
            let keyed = parent.indexed_parent().filter(|keyed| {
                keyed.kind() == "keyed_element" && keyed.child_by_field_name("key").is_some_and(|key| key.id() == parent.id())
            })?;
            let holder = keyed
                .indexed_parent()
                .filter(|body| body.kind() == "literal_value")
                .and_then(|body| body.indexed_parent())
                .filter(|literal| literal.kind() == "composite_literal")?;
            let receiver = holder
                .child_by_field_name("type")
                .filter(|ty| matches!(ty.kind(), "type_identifier" | "qualified_type" | "generic_type" | "struct_type"))?;
            // Under a named type the key may as well be a map key or an
            // index expression, which reads a value: it stays one too.
            let value = receiver.kind() != "struct_type";
            Some(FieldSite { access: FieldAccess::Initializer, receiver, holder, value })
        }
        _ => None,
    }
}

/// The C or C++ field use whose name token is `name`: the field of a field
/// access that is not called (`p.x`, `p->x = 1`, `(*p).x`, `p->x++`). A
/// called one (`o->cb()`) is a call occurrence instead.
fn c_field_site(name: Node<'_>) -> Option<FieldSite<'_>> {
    let parent = name.indexed_parent().filter(|parent| parent.kind() == "field_expression")?;
    if name.kind() != "field_identifier"
        || !parent.child_by_field_name("field").is_some_and(|field| field.id() == name.id())
        || is_callee(parent)
    {
        return None;
    }
    let written = parent.indexed_parent().is_some_and(|holder| match holder.kind() {
        "assignment_expression" => holder.child_by_field_name("left").is_some_and(|left| left.id() == parent.id()),
        "update_expression" => holder.child_by_field_name("argument").is_some_and(|argument| argument.id() == parent.id()),
        _ => false,
    });
    Some(FieldSite {
        access: if written { FieldAccess::Write } else { FieldAccess::Read },
        receiver: parent.child_by_field_name("argument")?,
        holder: parent,
        value: false,
    })
}

/// Whether `access` is the function a `call_expression` invokes.
fn is_callee(access: Node<'_>) -> bool {
    access.indexed_parent().is_some_and(|call| {
        call.kind() == "call_expression" && call.child_by_field_name("function").is_some_and(|function| function.id() == access.id())
    })
}
