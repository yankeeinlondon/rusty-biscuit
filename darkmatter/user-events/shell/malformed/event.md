---
title: '{{ err.detail.reason == "template_target" ? "Shell Command Cannot Run Directly" : err.detail.reason == "dynamic_command_shape" || err.detail.reason == "unevaluated_dependency_shape" ? "Shell Command Shape Is Not Known Before the Run" : err.detail.reason == "invalid_suffix" ? "Invalid Shell Suffix" : "Malformed Shell Command" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(parse_directive, shell_block_parse, template_grammar, template_target, dynamic_command_shape, unevaluated_dependency_shape, invalid_suffix; required) -> which check refused the command, as a token a lifecycle handler can match
        command: string -> the command as authored, never with filled values
        parser_message: string -> the shell directive parser's own message, quoted
        grammar: enum(program_word_hole, redirect_hole, pipe, semicolon, background, input_redirect, arbitrary_redirect, command_substitution, unterminated, control_character, interpolation_literal, empty, conditional) -> the shell construct a command with placeholders may not use
        target_failure: enum(not_found, interpreter, not_native, unreadable) -> why the command's program cannot be run without a shell
        program: string -> the program word as authored
        path: string -> the file the program resolved to
        extension: string -> the extension of a program file that needs an interpreter
        os_error: string -> the operating system's own message when the program file could not be read, quoted
        name: string -> the frontmatter key the command depends on
        dependency: string -> the call the command depends on that is not evaluated before the run
        property: string -> the frontmatter key or lifecycle action that holds the command
        via: string -> where the command was written, such as `frontmatter`
        provider: string -> the provider whose tool refused the command
        provider_message: string -> the provider's own account of the refusal, quoted
        certain: boolean -> whether the problem is proven rather than inferred
example:
    code: shell/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: template_grammar
        command: cat notes.md | wc -l
        grammar: pipe
        certain: true
---

::block when="err.detail.reason == 'parse_directive' || err.detail.reason == 'shell_block_parse'"
{{ err.detail.reason == "shell_block_parse" ? "A `::shell-block`" : "A shell command" }} cannot be read{{ err.detail.parser_message ? ". The shell directive parser reported: `" + err.detail.parser_message + "`" : "" }}. Correct the command's syntax and quoting.
::end-block

::block when="err.detail.reason == 'invalid_suffix'"
The text after a `$( … )` shell value is not a valid suffix{{ err.detail.parser_message ? ". The suffix parser reported: `" + err.detail.parser_message + "`" : "" }}. Keep only suffixes such as `::ok`, `::exit-code`, or `::result`, each at most once.
::end-block

::block when="err.detail.reason == 'template_grammar'"
The shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} holds a placeholder, so it runs directly rather than through a shell, and {{ err.detail.grammar == "program_word_hole" ? "a placeholder cannot be the program word of a command" : err.detail.grammar == "redirect_hole" ? "a placeholder cannot be a redirection target" : err.detail.grammar == "pipe" ? "pipes (`|`) are not supported there" : err.detail.grammar == "semicolon" ? "chaining with `;` is not supported there" : err.detail.grammar == "background" ? "background execution (`&`) is not supported there" : err.detail.grammar == "input_redirect" ? "input redirection (`<`) is not supported there" : err.detail.grammar == "arbitrary_redirect" ? "only the redirections `> /dev/null`, `2> /dev/null`, `2>&1`, and `>&2` are supported there" : err.detail.grammar == "command_substitution" ? "command substitution is not supported there" : err.detail.grammar == "unterminated" ? "it has an unterminated quote or escape" : err.detail.grammar == "control_character" ? "a literal argument holds a control character other than a newline, carriage return, or tab" : err.detail.grammar == "interpolation_literal" ? "interpolation literals and literal tokens are not supported there" : err.detail.grammar == "empty" ? "it is empty, or a chain operator has no command on one side" : err.detail.grammar == "conditional" ? "a conditional command is not supported there" : "its shape is not supported there" }}. Rewrite the command without that construct, or remove the placeholder.
::end-block

::block when="err.detail.reason == 'template_target' && err.detail.target_failure == 'not_found'"
`{{ err.detail.program }}` is not an executable on the search path, and a command with a placeholder never runs through a shell. Install the program, or name an executable rather than a shell builtin or alias.
::end-block

::block when="err.detail.reason == 'template_target' && err.detail.target_failure == 'interpreter'"
`{{ err.detail.path }}` needs an interpreter{{ err.detail.extension ? " (it is a `." + err.detail.extension + "` file)" : "" }}, and a command with a placeholder runs only native executables. Name a native executable instead.
::end-block

::block when="err.detail.reason == 'template_target' && err.detail.target_failure == 'not_native'"
`{{ err.detail.path }}` is neither a native executable nor a `#!` script, and a command with a placeholder never falls back to a shell. Name a native executable, or give the script a `#!` line.
::end-block

::block when="err.detail.reason == 'template_target' && err.detail.target_failure == 'unreadable'"
`{{ err.detail.path }}` could not be read to check that it can run directly{{ err.detail.os_error ? ". The operating system reported: `" + err.detail.os_error + "`" : "" }}. Check the file's permissions.
::end-block

::block when="err.detail.reason == 'template_target' && !err.detail.target_failure"
The program of the shell command{{ err.detail.command ? " `" + err.detail.command + "`" : "" }} cannot be run without a shell. Name a native executable on the search path.
::end-block

::block when="err.detail.reason == 'dynamic_command_shape'"
{{ err.detail.command ? "`" + err.detail.command + "`" : "A command or directive" }} depends on the frontmatter key `{{ err.detail.name }}`, whose value comes from a shell command. Shell commands are approved before any of them runs, so a command or directive target whose shape is not yet known cannot be approved. Write it so that it does not depend on that key.
::end-block

::block when="err.detail.reason == 'unevaluated_dependency_shape'"
{{ err.detail.command ? "`" + err.detail.command + "`" : "A command or directive" }} depends on {{ err.detail.dependency ? "`" + err.detail.dependency + "`" : "a value" }}, which is not evaluated when shell commands are approved before the run. A command or nested content whose shape is not yet known cannot be approved. Write it so that it does not depend on that value.
::end-block

::block when="err.detail.provider_message"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: {{ err.detail.provider_message }}
::end-block

::block when="err.detail.property"
The command is {{ err.detail.via == "frontmatter" ? "written in the frontmatter key" : "the value of" }} `{{ err.detail.property }}`.
::end-block

::code {{ err.location }}
