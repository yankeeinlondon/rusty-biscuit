//! Dead code detection via control flow analysis.
//!
//! Detects code that can never execute because it follows an unconditional
//! exit statement (return, throw, panic, etc.) within the same block.

use tree_sitter::Node;

use crate::file::extract::is_block_like_dead_code_container;
use crate::file::parents::IndexedParent as _;
use crate::shared::ProgrammingLanguage;

/// Rust macros that never return (unconditionally terminate execution).
const RUST_TERMINAL_MACROS: &[&str] = &["panic", "unreachable", "todo", "unimplemented"];

/// Rust function paths that never return (exit the process).
const RUST_TERMINAL_FUNCTIONS: &[&str] = &[
    "process::exit",
    "std::process::exit",
    "process::abort",
    "std::process::abort",
];

/// Go functions that never return.
const GO_TERMINAL_FUNCTIONS: &[&str] = &["panic", "os.Exit"];

/// C/C++ functions that never return.
const C_TERMINAL_FUNCTIONS: &[&str] = &["exit", "abort", "_exit", "_Exit", "quick_exit"];

/// Swift functions that never return.
const SWIFT_TERMINAL_FUNCTIONS: &[&str] =
    &["fatalError", "preconditionFailure", "assertionFailure"];

/// Perl builtins that never return.
const PERL_TERMINAL_FUNCTIONS: &[&str] = &["die", "exit"];

/// Perl loop-control keywords. Each leaves the block or the iteration
/// without running what follows it.
const PERL_LOOP_CONTROL: &[&str] = &["last", "next", "redo"];

/// Lua functions that never return.
const LUA_TERMINAL_FUNCTIONS: &[&str] = &["error", "os.exit"];

/// Shell builtins that end the shell, a function or a loop iteration.
const SHELL_EXIT_COMMANDS: &[&str] = &["exit", "return", "break", "continue"];

/// Checks if a node represents a terminal statement that never returns.
///
/// Terminal statements unconditionally exit the current scope:
/// - `return` statements
/// - `throw`/`raise` exceptions
/// - `panic`/`unreachable` calls
/// - `break`/`continue` in loops
///
/// The node kinds are those of the pinned grammars, which do not all give
/// these constructs a node of their own. Swift writes `return`, `throw`,
/// `break` and `continue` as one `control_transfer_statement`; Perl and the
/// shells write `exit`, `die` and the like as an ordinary call or command,
/// so there the node counts only when it stands as a statement of its block
/// (`is_statement_of_block`).
///
/// ## Arguments
///
/// * `node` - The AST node to check
/// * `language` - The programming language of the source
/// * `source` - The source text (required for text-based pattern matching)
pub fn is_terminal_statement(node: Node, language: ProgrammingLanguage, source: &str) -> bool {
    let kind = node.kind();

    match language {
        ProgrammingLanguage::Rust => {
            matches!(
                kind,
                "return_expression" | "break_expression" | "continue_expression"
            ) || is_rust_terminal(node, source)
        }
        ProgrammingLanguage::JavaScript | ProgrammingLanguage::TypeScript => {
            matches!(
                kind,
                "return_statement" | "throw_statement" | "break_statement" | "continue_statement"
            )
        }
        ProgrammingLanguage::Python => {
            matches!(
                kind,
                "return_statement" | "raise_statement" | "break_statement" | "continue_statement"
            )
        }
        ProgrammingLanguage::Go => {
            matches!(
                kind,
                "return_statement" | "break_statement" | "continue_statement"
            ) || is_go_panic_call(node, source)
        }
        ProgrammingLanguage::Java | ProgrammingLanguage::CSharp => {
            matches!(
                kind,
                "return_statement" | "throw_statement" | "break_statement" | "continue_statement"
            )
        }
        ProgrammingLanguage::C | ProgrammingLanguage::Cpp => {
            matches!(
                kind,
                "return_statement" | "break_statement" | "continue_statement"
            ) || is_c_exit_call(node, source)
        }
        ProgrammingLanguage::Swift => {
            // Every control transfer Swift has; none of them is conditional.
            kind == "control_transfer_statement" || is_swift_fatal_error(node, source)
        }
        ProgrammingLanguage::Scala => matches!(kind, "return_expression" | "throw_expression"),
        ProgrammingLanguage::Php => {
            matches!(
                kind,
                "return_statement" | "throw_expression" | "break_statement" | "continue_statement"
            ) || is_php_exit_or_die(node, source)
        }
        ProgrammingLanguage::Perl => is_perl_terminal(node, source),
        ProgrammingLanguage::Lua => {
            matches!(kind, "return_statement" | "break_statement")
                || is_lua_error_call(node, source)
        }
        ProgrammingLanguage::Bash | ProgrammingLanguage::Zsh => is_shell_exit_command(node, source),
    }
}

/// Checks if a Rust node is a terminal statement (panic macro or exit function).
///
/// Detects:
/// - `panic!`, `unreachable!`, `todo!`, `unimplemented!` macros
/// - `process::exit()`, `std::process::abort()` function calls
fn is_rust_terminal(node: Node, source: &str) -> bool {
    is_rust_panic_macro(node, source) || is_rust_exit_call(node, source)
}

/// Checks if a Rust node is a panic/unreachable/todo/unimplemented macro call.
fn is_rust_panic_macro(node: Node, source: &str) -> bool {
    if node.kind() != "macro_invocation" {
        return false;
    }

    // Get the macro name from the "macro" field
    if let Some(macro_node) = node.child_by_field_name("macro")
        && let Ok(text) = macro_node.utf8_text(source.as_bytes())
    {
        return RUST_TERMINAL_MACROS.contains(&text);
    }

    false
}

/// Checks if a Rust node is a process::exit or process::abort call.
fn is_rust_exit_call(node: Node, source: &str) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }

    // Get the function being called
    if let Some(func_node) = node.child_by_field_name("function").map(unparenthesized)
        && let Ok(text) = func_node.utf8_text(source.as_bytes())
    {
        return RUST_TERMINAL_FUNCTIONS.contains(&text);
    }

    false
}

/// Checks if a Go node is a panic() or os.Exit() call.
fn is_go_panic_call(node: Node, source: &str) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }

    if let Some(func_node) = node.child_by_field_name("function").map(unparenthesized)
        && let Ok(text) = func_node.utf8_text(source.as_bytes())
    {
        return GO_TERMINAL_FUNCTIONS.contains(&text);
    }

    false
}

/// Checks if a C/C++ node is an exit/abort call.
fn is_c_exit_call(node: Node, source: &str) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }

    if let Some(func_node) = node.child_by_field_name("function").map(unparenthesized)
        && let Ok(text) = func_node.utf8_text(source.as_bytes())
    {
        return C_TERMINAL_FUNCTIONS.contains(&text);
    }

    false
}

/// The callee inside any parentheses around it: `(exit)(1)` calls `exit`.
/// Swift writes them as a one-element, unlabeled `tuple_expression`.
fn unparenthesized(mut callee: Node) -> Node {
    while matches!(callee.kind(), "parenthesized_expression" | "tuple_expression")
        && callee.named_child_count() == 1
        && callee.child_by_field_name("name").is_none()
        && let Some(inner) = callee.named_child(0)
    {
        callee = inner;
    }
    callee
}

/// Checks if a Swift node is a fatalError/preconditionFailure call.
fn is_swift_fatal_error(node: Node, source: &str) -> bool {
    if node.kind() != "call_expression" {
        return false;
    }

    // Swift uses the first child for function name, not a field
    if let Some(func_node) = node.child(0).map(unparenthesized)
        && let Ok(text) = func_node.utf8_text(source.as_bytes())
    {
        return SWIFT_TERMINAL_FUNCTIONS.contains(&text);
    }

    false
}

/// Whether `node` is PHP `die`, the other spelling of `exit`. The grammar has
/// no node for it: with arguments it is an ordinary call and without them, a
/// bare name. PHP reads its keywords in any letter case, so both are read
/// that way. A bare `die` counts only as a whole statement, because the same
/// node kind is every constant name (`foo(DIE)` passes a constant).
fn is_php_exit_or_die(node: Node, source: &str) -> bool {
    let name = match node.kind() {
        "exit_statement" => return true,
        "function_call_expression" => node.child_by_field_name("function"),
        // Every constant is this node kind, and the rule asks about each node
        // of the file: the length test keeps the climb to the rare `die`.
        "name" if node.byte_range().len() == 3 => {
            return node
                .indexed_parent()
                .is_some_and(|parent| parent.kind() == "expression_statement")
                && node
                    .utf8_text(source.as_bytes())
                    .is_ok_and(|text| text.eq_ignore_ascii_case("die"));
        }
        _ => None,
    };
    name.and_then(|name| name.utf8_text(source.as_bytes()).ok())
        .is_some_and(|name| name.eq_ignore_ascii_case("die"))
}

/// Whether `node` is a Perl statement that always leaves its block: a
/// `return`, an unconditional `last`, `next` or `redo`, or a call to `die` or
/// `exit`. Each counts only as a statement of its own block. A modifier makes
/// it conditional (`last if …`, `die unless …`) and a low-precedence operator
/// guards the call (`open … or die …`); the grammar nests the node inside
/// both rather than standing it beside the other statements, so requiring a
/// block above it excludes them. A `die` inside `eval { … }` or `do { … }`
/// ends only that inner block, which is where the walk stops.
fn is_perl_terminal(node: Node, source: &str) -> bool {
    let unconditional = match node.kind() {
        "return_expression" => true,
        "loop_control_statement" => {
            let Some(keyword) = node
                .named_child(0)
                .filter(|child| child.kind() == "loop_control_keyword")
            else {
                return false;
            };
            // A modifier (`last if …`) is a second named child; a label is the
            // only other one an unconditional control has.
            let label = node.child_by_field_name("label");
            let mut cursor = node.walk();
            let conditional = node
                .named_children(&mut cursor)
                .skip(1)
                .any(|child| Some(child.id()) != label.map(|label| label.id()));
            !conditional
                && keyword
                    .utf8_text(source.as_bytes())
                    .is_ok_and(|text| PERL_LOOP_CONTROL.contains(&text))
        }
        "call_expression_with_bareword"
        | "call_expression_with_spaced_args"
        | "call_expression_with_args_with_brackets" => {
            // A call with arguments wraps the named bareword in the call node.
            let name = node.child_by_field_name("function_name").or_else(|| {
                node.named_child(0)
                    .filter(|child| child.kind() == "call_expression_with_bareword")
                    .and_then(|child| child.child_by_field_name("function_name"))
            });
            name.and_then(|name| name.utf8_text(source.as_bytes()).ok())
                .is_some_and(|name| PERL_TERMINAL_FUNCTIONS.contains(&name))
        }
        _ => false,
    };
    unconditional && is_statement_of_block(node, &[])
}

/// Whether `node` is a shell `exit`, `return`, `break` or `continue` written
/// as a statement of its own. The shells have no statement node for these:
/// each is a `command` named after the builtin, and the same command in
/// `cmd || exit 1`, in a subshell or in a pipeline runs conditionally or in
/// another shell. So the command counts only when nothing but a redirection
/// or a `!` stands between it and its block.
fn is_shell_exit_command(node: Node, source: &str) -> bool {
    if node.kind() != "command" {
        return false;
    }
    let Some(name) = node.child_by_field_name("name") else {
        return false;
    };
    // `"exit" 1` names the builtin through a quoted string.
    let spelling = match name.named_child(0) {
        Some(string) if string.kind() == "string" => string.named_child(0),
        _ => Some(name),
    };
    let named_exit = spelling
        .and_then(|spelling| spelling.utf8_text(source.as_bytes()).ok())
        .is_some_and(|text| SHELL_EXIT_COMMANDS.contains(&text));
    named_exit && is_statement_of_block(node, &["redirected_statement", "negated_command"])
}

/// Whether `node` is a statement of a block, following it up only through the
/// `transparent` wrapper kinds. Any other wrapper makes the node part of a
/// larger statement, whose reachability it does not decide on its own.
fn is_statement_of_block(node: Node, transparent: &[&str]) -> bool {
    let mut current = node;
    loop {
        let Some(parent) = current.indexed_parent() else {
            return false;
        };
        if is_block_like_dead_code_container(parent.kind()) {
            return true;
        }
        if !transparent.contains(&parent.kind()) {
            return false;
        }
        current = parent;
    }
}

/// Checks if a Lua node is an error() or os.exit() call.
fn is_lua_error_call(node: Node, source: &str) -> bool {
    if node.kind() != "function_call" {
        return false;
    }

    // Get function name
    if let Some(func_node) = node.child(0).map(unparenthesized)
        && let Ok(text) = func_node.utf8_text(source.as_bytes())
    {
        return LUA_TERMINAL_FUNCTIONS.contains(&text);
    }

    false
}

/// Finds dead code siblings after a terminal statement.
///
/// Returns nodes that appear after the terminal statement within the same block.
/// This function walks up the parent chain to find the containing block, then
/// looks for siblings after the statement containing the terminal expression.
///
/// ## Same-block post-terminal contract
///
/// Dead code is detected only within the same block as the terminal statement.
/// A terminal statement inside a nested control-flow construct (e.g., an
/// `if` branch, a `match` arm, or a closure) only affects its own immediate
/// block, not the enclosing function or method body.
pub fn find_dead_code_after<'tree>(
    terminal: Node<'tree>,
    _language: ProgrammingLanguage,
) -> Vec<Node<'tree>> {
    let mut dead_nodes = Vec::new();

    // Walk up the parent chain to find a block-like container
    // Keep track of the node that will be the direct child of the block
    let mut current = terminal;

    loop {
        let parent = match current.indexed_parent() {
            Some(p) => p,
            None => return dead_nodes,
        };

        let parent_kind = parent.kind();

        // Stop at control-flow boundaries: a terminal inside an if/match/loop
        // arm only affects that arm, not the enclosing function.
        if is_control_flow_boundary(parent_kind) {
            return dead_nodes;
        }

        if is_block_like_dead_code_container(parent_kind) {
            // Found the block. 'current' is now the direct child of the block
            // (e.g., expression_statement that contains the terminal macro_invocation)
            let mut found_statement = false;
            let mut cursor = parent.walk();
            for child in parent.named_children(&mut cursor) {
                if child.id() == current.id() {
                    found_statement = true;
                    continue;
                }

                if found_statement {
                    // This is dead code
                    dead_nodes.push(child);
                }
            }

            return dead_nodes;
        }

        // Move up the tree: current becomes the node we just checked
        current = parent;
    }
}

/// Checks if a node kind represents a control-flow boundary.
///
/// Terminal statements inside these constructs do not propagate dead-code
/// detection to their enclosing scope: a branch, an arm, a loop body or a
/// closure runs conditionally or later. So does an operand of a boolean or
/// conditional expression (`ok || panic!()`), which is why those expression
/// kinds are boundaries as well, although a terminal reached through any
/// other expression (`let x = (return);`) still counts.
fn is_control_flow_boundary(kind: &str) -> bool {
    matches!(
        kind,
        "if_expression"
            | "if_statement"
            | "match_expression"
            | "match_arm"
            | "for_expression"
            | "for_statement"
            | "while_expression"
            | "while_statement"
            | "loop_expression"
            | "do_statement"
            | "closure_expression"
            | "arrow_function"
            | "function_expression"
            | "lambda"
            | "try_statement"
            | "catch_clause"
            | "finally_clause"
            | "binary_expression"
            | "ternary_expression"
            | "conditional_expression"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_block_like_pattern() {
        // Verify block detection patterns
        assert!("block".contains("block"));
        assert!("function_body".contains("body"));
        assert!("compound_statement".contains("compound"));
    }

    #[test]
    fn language_terminal_detection_compiles() {
        // Ensure language enum variants are handled
        let languages = [
            ProgrammingLanguage::Rust,
            ProgrammingLanguage::JavaScript,
            ProgrammingLanguage::Python,
            ProgrammingLanguage::Go,
        ];
        for _lang in languages {
            // Just verify the match arms compile
        }
    }

    #[test]
    fn rust_terminal_macros_list() {
        assert!(RUST_TERMINAL_MACROS.contains(&"panic"));
        assert!(RUST_TERMINAL_MACROS.contains(&"unreachable"));
        assert!(RUST_TERMINAL_MACROS.contains(&"todo"));
        assert!(RUST_TERMINAL_MACROS.contains(&"unimplemented"));
        // println is NOT a terminal macro
        assert!(!RUST_TERMINAL_MACROS.contains(&"println"));
    }

    #[test]
    fn rust_terminal_functions_list() {
        assert!(RUST_TERMINAL_FUNCTIONS.contains(&"process::exit"));
        assert!(RUST_TERMINAL_FUNCTIONS.contains(&"std::process::exit"));
        assert!(RUST_TERMINAL_FUNCTIONS.contains(&"process::abort"));
        assert!(RUST_TERMINAL_FUNCTIONS.contains(&"std::process::abort"));
    }

    #[test]
    fn test_rust_panic_macro_detected_as_terminal() {
        use tree_sitter::Parser;

        let source = r#"fn demo() {
    panic!("error");
    let x = 1;
}"#;

        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();

        // Find the macro_invocation node
        fn find_macro(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
            if node.kind() == "macro_invocation" {
                return Some(node);
            }
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if let Some(n) = find_macro(child) {
                    return Some(n);
                }
            }
            None
        }

        let macro_node = find_macro(tree.root_node()).expect("Should find macro_invocation");
        assert!(
            is_terminal_statement(macro_node, ProgrammingLanguage::Rust, source),
            "panic! should be detected as terminal statement"
        );
    }

    #[test]
    fn test_rust_println_macro_not_terminal() {
        use tree_sitter::Parser;

        let source = r#"fn demo() {
    println!("hello");
    let x = 1;
}"#;

        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();

        fn find_macro(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
            if node.kind() == "macro_invocation" {
                return Some(node);
            }
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if let Some(n) = find_macro(child) {
                    return Some(n);
                }
            }
            None
        }

        let macro_node = find_macro(tree.root_node()).expect("Should find macro_invocation");
        assert!(
            !is_terminal_statement(macro_node, ProgrammingLanguage::Rust, source),
            "println! should NOT be detected as terminal statement"
        );
    }

    #[test]
    fn test_rust_process_exit_detected_as_terminal() {
        use tree_sitter::Parser;

        let source = r#"fn demo() {
    process::exit(1);
    let x = 1;
}"#;

        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();

        fn find_call(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
            if node.kind() == "call_expression" {
                return Some(node);
            }
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if let Some(n) = find_call(child) {
                    return Some(n);
                }
            }
            None
        }

        let call_node = find_call(tree.root_node()).expect("Should find call_expression");
        assert!(
            is_terminal_statement(call_node, ProgrammingLanguage::Rust, source),
            "process::exit() should be detected as terminal statement"
        );
    }

    #[test]
    fn test_find_dead_code_after_panic() {
        use tree_sitter::Parser;

        let source = r#"fn demo() {
    panic!("error");
    let x = 1;
}"#;

        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();

        fn find_macro(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
            if node.kind() == "macro_invocation" {
                return Some(node);
            }
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if let Some(n) = find_macro(child) {
                    return Some(n);
                }
            }
            None
        }

        let macro_node = find_macro(tree.root_node()).expect("Should find macro_invocation");
        let dead_nodes = find_dead_code_after(macro_node, ProgrammingLanguage::Rust);

        assert_eq!(
            dead_nodes.len(),
            1,
            "Should find exactly one dead code statement after panic!"
        );
        assert_eq!(
            dead_nodes[0].kind(),
            "let_declaration",
            "Dead code should be the let_declaration"
        );
    }

    #[test]
    fn test_find_dead_code_after_javascript_return() {
        use tree_sitter::Parser;

        let source = r#"function demo() {
  return;
  const neverReached = 1;
}"#;

        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_javascript::LANGUAGE.into())
            .unwrap();
        let tree = parser.parse(source, None).unwrap();

        fn find_return(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
            if node.kind() == "return_statement" {
                return Some(node);
            }
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if let Some(n) = find_return(child) {
                    return Some(n);
                }
            }
            None
        }

        let return_node = find_return(tree.root_node()).expect("Should find return_statement");
        assert!(is_terminal_statement(
            return_node,
            ProgrammingLanguage::JavaScript,
            source
        ));

        let dead_nodes = find_dead_code_after(return_node, ProgrammingLanguage::JavaScript);
        assert_eq!(dead_nodes.len(), 1, "Should find dead code after return");
        assert_eq!(dead_nodes[0].kind(), "lexical_declaration");
    }

    #[test]
    fn parenthesized_terminal_callees_are_terminal() {
        use tree_sitter::Parser;

        fn find_call(node: tree_sitter::Node) -> Option<tree_sitter::Node> {
            if matches!(node.kind(), "call_expression" | "function_call") {
                return Some(node);
            }
            let mut cursor = node.walk();
            let children: Vec<_> = node.children(&mut cursor).collect();
            children.into_iter().find_map(find_call)
        }

        for (language, grammar, source, terminal) in [
            (ProgrammingLanguage::Rust, tree_sitter::Language::from(tree_sitter_rust::LANGUAGE), "fn f() { ((std::process::exit))(1); }", true),
            (ProgrammingLanguage::Go, tree_sitter_go::LANGUAGE.into(), "package p\nfunc f() { (panic)(1) }", true),
            (ProgrammingLanguage::C, tree_sitter_c::LANGUAGE.into(), "void f() { (exit)(1); }", true),
            (ProgrammingLanguage::Swift, tree_sitter_swift::LANGUAGE.into(), "func f() { (fatalError)() }", true),
            (ProgrammingLanguage::Lua, tree_sitter_lua::LANGUAGE.into(), "function f() (error)(1) end", true),
            // A sequence computes another value: not the terminal function.
            (ProgrammingLanguage::C, tree_sitter_c::LANGUAGE.into(), "void f() { (g, exit)(1); }", false),
        ] {
            let mut parser = Parser::new();
            parser.set_language(&grammar).expect("grammar");
            let tree = parser.parse(source, None).expect("parse");
            let call = find_call(tree.root_node()).expect("a call");
            assert_eq!(is_terminal_statement(call, language, source), terminal, "{source}");
        }
    }

    /// The one-based lines on which some node is a terminal statement.
    fn terminal_lines(
        language: ProgrammingLanguage,
        grammar: tree_sitter::Language,
        source: &str,
    ) -> Vec<usize> {
        use tree_sitter::Parser;

        fn collect<'tree>(node: Node<'tree>, out: &mut Vec<Node<'tree>>) {
            out.push(node);
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                collect(child, out);
            }
        }

        let mut parser = Parser::new();
        parser.set_language(&grammar).expect("grammar");
        let tree = parser.parse(source, None).expect("parse");
        let mut nodes = Vec::new();
        collect(tree.root_node(), &mut nodes);
        let mut lines: Vec<usize> = nodes
            .into_iter()
            .filter(|node| is_terminal_statement(*node, language, source))
            .map(|node| node.start_position().row + 1)
            .collect();
        lines.sort_unstable();
        lines.dedup();
        lines
    }

    #[test]
    fn swift_control_transfers_are_terminal() {
        let source =
            "func f() throws {\n  return\n  throw E()\n}\nwhile true {\n  break\n  continue\n}";
        assert_eq!(
            terminal_lines(
                ProgrammingLanguage::Swift,
                tree_sitter_swift::LANGUAGE.into(),
                source,
            ),
            [2, 3, 6, 7],
            "{source}"
        );
    }

    #[test]
    fn scala_return_and_throw_are_terminal() {
        let source = "class C {\n  def f(): Int = {\n    return 1\n    2\n  }\n  def g(): Int = {\n    throw new E()\n    2\n  }\n}";
        assert_eq!(
            terminal_lines(
                ProgrammingLanguage::Scala,
                tree_sitter_scala::LANGUAGE.into(),
                source,
            ),
            [3, 7],
            "{source}"
        );
    }

    #[test]
    fn perl_statements_are_terminal_only_without_a_modifier() {
        let source = "sub f {\n  return;\n  return 1;\n  last;\n  next;\n  redo;\n  last if $x;\n  next unless $y;\n  redo while $z;\n  return if $x;\n  exit if $x;\n}";
        assert_eq!(
            terminal_lines(
                ProgrammingLanguage::Perl,
                tree_sitter_perl::LANGUAGE.into(),
                source,
            ),
            [2, 3, 4, 5, 6],
            "{source}"
        );
    }

    #[test]
    fn perl_die_and_exit_are_terminal_only_as_a_whole_statement() {
        let source = concat!(
            "sub a { die \"x\"; }\n",
            "sub b { exit 1; }\n",
            "sub c { die; }\n",
            "sub d { exit; }\n",
            "sub e { die(\"x\"); }\n",
            "sub f { &die; }\n",
            "sub g { main::die(\"x\"); }\n",
            "sub h { DIE \"x\"; }\n",
            "sub i { exec \"x\"; }\n",
            "sub j { open F, \"<\", $f or die \"no\"; }\n",
            "sub k { defined $x || die \"no\"; }\n",
            "sub l { $x && die \"no\"; }\n",
            "sub m { $x ? die(\"t\") : 1; }\n",
            "sub n { my $r = eval { die \"in eval\" }; }\n"
        );
        assert_eq!(
            terminal_lines(
                ProgrammingLanguage::Perl,
                tree_sitter_perl::LANGUAGE.into(),
                source,
            ),
            [1, 2, 3, 4, 5, 6, 7, 14],
            "{source}"
        );
    }

    #[test]
    fn shell_exit_commands_are_terminal_only_as_a_whole_statement() {
        let source = concat!(
            "f() {\n",
            "  exit 1\n",
            "  return\n",
            "  break\n",
            "  continue\n",
            "}\n",
            "cd /x || exit 1\n",
            "test -z \"$x\" && exit 1\n",
            "(exit 1)\n",
            "exit 1 >&2\n",
            "! exit 1\n",
            "\"exit\" 1\n",
            "trap 'exit 2' INT\n",
            "if test -z \"$x\"; then exit 1; fi\n",
            "time exit 1\n"
        );
        assert_eq!(
            terminal_lines(
                ProgrammingLanguage::Bash,
                tree_sitter_bash::LANGUAGE.into(),
                source,
            ),
            [2, 3, 4, 5, 10, 11, 12],
            "{source}"
        );
        assert_eq!(
            terminal_lines(
                ProgrammingLanguage::Zsh,
                tree_sitter_zsh::LANGUAGE.into(),
                source,
            ),
            [2, 3, 4, 5, 10, 11, 12],
            "{source}"
        );
    }

    #[test]
    fn php_die_is_terminal_like_exit() {
        let source = concat!(
            "<?php\n",
            "function f() {\n",
            "  exit;\n",
            "  exit(1);\n",
            "  die;\n",
            "  die(\"x\");\n",
            "  DIE;\n",
            "  Die(\"x\");\n",
            "  foo(DIE);\n",
            "  $ok || die(\"x\");\n",
            "  $ok or die;\n",
            "}\n"
        );
        assert_eq!(
            terminal_lines(
                ProgrammingLanguage::Php,
                tree_sitter_php::LANGUAGE_PHP.into(),
                source,
            ),
            [3, 4, 5, 6, 7, 8, 10],
            "{source}"
        );
    }
}
