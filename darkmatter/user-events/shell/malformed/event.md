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
        syntax: enum(unparsed, empty_command, unterminated_quote, unterminated_escape, trailing_backslash, unterminated_continuation, pipe, semicolon, input_redirect, append_redirect, redirect_descriptor, arbitrary_redirect, command_substitution, missing_command_after_operator, missing_command_before_operator, single_command_only, no_command_after_options, option_arity, timeout_not_integer, timeout_zero, timeout_not_last, exit_code_not_integer, interpolation_changed_shape, interpolated_text_unparsed, executable_from_interpolation, template_without_placeholder, ternary_condition_empty, ternary_missing_colon, ternary_branch_shape, ternary_nested, ternary_condition_unparsed, ternary_branch_unparsed, no_command, survived_expansion, missing_closing_paren, not_whole_value, block_flag_syntax, block_identifier_expected, block_colon_for_equals, block_missing_equals, block_option_value, block_unknown_option, block_pair_expected, block_pairs, no_cache_not_boolean, invalid_suffix) -> for `parse_directive` and `shell_block_parse`, the rule of the shell grammar the text breaks
        quote: enum(single, double) -> the kind of quote left open
        accepted: string -> the one spelling the grammar accepts in this place
        target: string -> the redirection target as written
        stream: enum(stderr) -> the stream redirected, when it is not standard output
        operator: string -> the chain operator or redirection as written
        option: string -> the option the rule is about, as written
        count: number(integer) -> how many arguments the option takes
        value: string -> the value the rule refuses, as written
        change: enum(quoting, action_count, executable, operator, commands) -> what an inserted value changed about the command
        count_before: number(integer) -> how many chained commands the authored text has
        count_after: number(integer) -> how many chained commands the text has once values are inserted
        action: number(integer) -> the 0-based chained command the change is in
        before: string -> the program the authored text runs
        after: string -> the program the text runs once values are inserted
        branch: enum(then-branch, else-branch) -> the ternary branch the rule is about
        resolved: boolean -> whether the rule was broken only after values were inserted
        suggestion: string -> the option name that was probably meant
        pair: enum(exit_code, find) -> the two-part value the option takes
        pairing: enum(unopened, crossed_close, unclosed, trailing_text, misplaced) -> how a block's opener and closer fail to pair
        closer: string -> the closing line as written
        opening: string -> the opening line as written
        found: string -> the text found where none belongs
        suffix_failure: enum(duplicate, second_result, trailing_text, empty, timeout_zero, timeout_not_integer, unknown) -> for `invalid_suffix`, the rule the text after the `$( … )` value breaks
        suffix: string -> the rejected text as written, which is a suffix, a timeout's value, or the trailing text
        other_suffix: string -> the earlier suffix a repeated or second result suffix conflicts with
        grammar: enum(program_word_hole, redirect_hole, pipe, semicolon, background, input_redirect, arbitrary_redirect, command_substitution, unterminated, control_character, interpolation_literal, empty, conditional) -> the shell construct a command with placeholders may not use
        target_failure: enum(not_found, interpreter, not_native, unreadable) -> why the command's program cannot be run without a shell
        program: string -> the program word as authored
        path: string -> the file the program resolved to
        extension: string -> the extension of a program file that needs an interpreter
        os_error: string -> the operating system's own message when the program file could not be read, quoted
        name: string -> the frontmatter key the command depends on
        dependency: string -> the call the command depends on that is not evaluated before the run
        property: string -> the frontmatter key or lifecycle action that holds the command
        via: enum(body, frontmatter, condition) -> where the command was written, such as `frontmatter`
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

::block when="(err.detail.reason == 'parse_directive' || err.detail.reason == 'shell_block_parse') && err.detail.syntax != 'invalid_suffix'"
{{ err.detail.reason == "shell_block_parse" ? "A `::shell-block`" : "A shell command" }} cannot be read.{{ err.detail.syntax && err.detail.syntax != "unparsed" ? "" : " Correct the command's syntax and quoting." }}
::end-block

::block when="err.detail.syntax == 'empty_command' || err.detail.syntax == 'no_command_after_options'"
{{ err.detail.syntax == "empty_command" ? "No command is written" : "Only options are written, and no command follows them" }}. Write the command to run.
::end-block

::block when="err.detail.syntax == 'unterminated_quote'"
A {{ err.detail.quote }} quote is opened and never closed. Close it.
::end-block

::block when="err.detail.syntax == 'unterminated_escape' || err.detail.syntax == 'trailing_backslash' || err.detail.syntax == 'unterminated_continuation'"
{{ err.detail.syntax == "unterminated_escape" ? "A backslash inside double quotes has nothing after it" : err.detail.syntax == "trailing_backslash" ? "The command ends with a backslash" : "The last line ends with a line continuation and nothing follows" }}. Remove the backslash, or write what it escapes.
::end-block

::block when="err.detail.syntax == 'pipe' || err.detail.syntax == 'semicolon'"
{{ err.detail.syntax == "pipe" ? "Pipes (`|`) are" : "Chaining commands with `;` is" }} not allowed. Run one command, or chain commands with `&&` or `||`.
::end-block

::block when="err.detail.syntax == 'input_redirect' || err.detail.syntax == 'append_redirect'"
{{ err.detail.syntax == "input_redirect" ? "Input redirection (`<`)" : "Append redirection (`>>`)" }} is not allowed. Remove it.
::end-block

::block when="err.detail.syntax == 'redirect_descriptor'"
Only `{{ err.detail.accepted }}` may be written in this redirection. Write `{{ err.detail.accepted }}`, or remove the redirection.
::end-block

::block when="err.detail.syntax == 'arbitrary_redirect'"
Redirecting {{ err.detail.stream == "stderr" ? "standard error" : "output" }} to `{{ err.detail.target }}` is not allowed. Remove the redirection, or send it to `/dev/null`.
::end-block

::block when="err.detail.syntax == 'command_substitution'"
Command substitution (`$( … )` inside the command) is not allowed. Run the inner command as its own value.
::end-block

::block when="err.detail.syntax == 'missing_command_after_operator' || err.detail.syntax == 'missing_command_before_operator'"
{{ err.detail.syntax == "missing_command_after_operator" ? "Nothing follows the chain operator `" + err.detail.operator + "`" : "The command starts with a chain operator" }}. Write a command on both sides of the operator, or remove it.
::end-block

::block when="err.detail.syntax == 'single_command_only'"
`{{ err.detail.operator }}` is not allowed here: one command is read, without chain operators or redirections. Write one command with its arguments.
::end-block

::block when="err.detail.syntax == 'option_arity'"
`{{ err.detail.option }}` takes {{ err.detail.count }} argument{{ err.detail.count == 1 ? "" : "s" }}. Write {{ err.detail.count == 1 ? "it" : "them" }} after the option.
::end-block

::block when="err.detail.syntax == 'timeout_not_integer' || err.detail.syntax == 'timeout_zero'"
{{ err.detail.syntax == "timeout_zero" ? "The timeout is zero" : "`" + err.detail.value + "` is not a whole number of seconds" }}. Write the timeout as a whole number of seconds greater than zero.
::end-block

::block when="err.detail.syntax == 'timeout_not_last'"
`::timeout:N` must be the last token on the `::shell` line. Move it to the end.
::end-block

::block when="err.detail.syntax == 'exit_code_not_integer'"
`{{ err.detail.option }}` takes an exit code, and `{{ err.detail.value }}` is not a whole number. Write the exit code as a number.
::end-block

::block when="err.detail.syntax == 'interpolation_changed_shape'"
A value inserted into the command changed {{ err.detail.change == "quoting" ? "how the command is quoted or parsed" : err.detail.change == "action_count" ? "the number of chained commands from " + err.detail.count_before + " to " + err.detail.count_after : err.detail.change == "executable" ? "the program it runs" + (err.detail.before ? " from `" + err.detail.before + "`" : "") + (err.detail.after ? " to `" + err.detail.after + "`" : "") : err.detail.change == "operator" ? "a chain operator or redirection" : "how the block's commands are split" }}. A value may supply a command's arguments, never its program or structure; correct the value.

::block when="err.detail.action || err.detail.action == 0"
The change is in chained command number {{ err.detail.action + 1 }}.
::end-block
::end-block

::block when="err.detail.syntax == 'interpolated_text_unparsed'"
Once its values are inserted, the text no longer parses as a command. Correct the values.
::end-block

::block when="err.detail.syntax == 'executable_from_interpolation'"
The executable to run comes from an inserted value{{ err.detail.branch ? ", in the " + err.detail.branch + " of the ternary" : "" }}. Write the executable's name in the document.
::end-block

::block when="err.detail.syntax == 'template_without_placeholder'"
The value runs as a template, and its command has no placeholder. Add a placeholder, or write a plain command.
::end-block

::block when="err.detail.syntax == 'ternary_condition_empty' || err.detail.syntax == 'ternary_condition_unparsed'"
The ternary's condition is {{ err.detail.syntax == "ternary_condition_unparsed" ? "not a valid expression" : err.detail.resolved ? "empty once its values are inserted" : "empty" }}. Write a condition before the `?`.
::end-block

::block when="err.detail.syntax == 'ternary_missing_colon'"
The ternary has a `?` and no `:` after it. Write both branches, as `$(condition ? command : command)`.
::end-block

::block when="err.detail.syntax == 'ternary_branch_shape' || err.detail.syntax == 'ternary_nested' || err.detail.syntax == 'ternary_branch_unparsed'"
The {{ err.detail.branch }} of the ternary {{ err.detail.syntax == "ternary_nested" ? "contains another `?`, and nested ternaries are not supported" : err.detail.syntax == "ternary_branch_unparsed" ? "is not a valid expression" : "must be a command, an expression value, or an empty string" }}. Correct that branch.
::end-block

::block when="err.detail.syntax == 'no_command'"
The `$( … )` value holds only expression content and no shell command. Write it as an interpolation instead of a shell value.
::end-block

::block when="err.detail.syntax == 'survived_expansion'"
The value is still a whole `$( … )` expression after shell expansion. A command's output may not itself be a shell value; change the command.
::end-block

::block when="err.detail.syntax == 'missing_closing_paren' || err.detail.syntax == 'not_whole_value'"
{{ err.detail.syntax == "missing_closing_paren" ? "The `$(` is never closed" : "The value is not a whole `$( … )` shell expression" }}. Write the whole value as `$(command)`.
::end-block

::block when="err.detail.syntax == 'block_flag_syntax' || err.detail.syntax == 'block_colon_for_equals' || err.detail.syntax == 'block_missing_equals' || err.detail.syntax == 'block_option_value'"
`{{ err.detail.option }}` {{ err.detail.syntax == "block_flag_syntax" ? "is written as a flag" : err.detail.syntax == "block_colon_for_equals" ? "is followed by `:`" : err.detail.syntax == "block_missing_equals" ? "has no `=` after it" : "has a value that cannot be read" }}. Shell block options are written `name="value"`.
::end-block

::block when="err.detail.syntax == 'block_identifier_expected'"
An option name is expected on the `::shell-block` line. Shell block options are written `name="value"`.
::end-block

::block when="err.detail.syntax == 'block_unknown_option'"
`{{ err.detail.option }}` is not a shell block option.{{ err.detail.suggestion ? " `" + err.detail.suggestion + "` is one." : "" }} Correct the option's name.
::end-block

::block when="err.detail.syntax == 'block_pair_expected'"
`{{ err.detail.option }}` takes {{ err.detail.pair == "exit_code" ? "an exit code and text, written `N,text`" : "text to find and text to show, written `find,text`" }}. Write both parts.
::end-block

::block when="err.detail.syntax == 'no_cache_not_boolean'"
`no_cache` is `{{ err.detail.value }}`, and it takes `true` or `false`. Write one of the two.
::end-block

::block when="err.detail.syntax == 'block_pairs'"
{{ err.detail.pairing == "unopened" ? "`" + err.detail.closer + "` closes nothing" : err.detail.pairing == "crossed_close" ? "`" + err.detail.closer + "` does not close the open `" + err.detail.opening + "`" : err.detail.pairing == "unclosed" ? "`" + err.detail.opening + "` is never closed" : err.detail.pairing == "trailing_text" ? "`" + err.detail.found + "` follows `" + err.detail.closer + "` on its line" : "`" + err.detail.found + "` is not allowed inside a shell block" }}. Correct the block's opening and closing lines.
::end-block

::block when="err.detail.reason == 'invalid_suffix' || err.detail.syntax == 'invalid_suffix'"
The text after a `$( … )` shell value is not a valid suffix.

::block when="err.detail.suffix_failure == 'duplicate'"
`{{ err.detail.suffix }}` appears twice. Write each suffix once.
::end-block

::block when="err.detail.suffix_failure == 'second_result'"
`{{ err.detail.other_suffix }}` and `{{ err.detail.suffix }}` both choose what the value becomes. Keep one of `::ok`, `::exit-code`, and `::result`.
::end-block

::block when="err.detail.suffix_failure == 'trailing_text'"
`{{ err.detail.suffix }}` follows the closing parenthesis and is not a suffix. Remove it, or write a suffix, which starts with `::`.
::end-block

::block when="err.detail.suffix_failure == 'empty'"
A `::` has no suffix name after it. Remove it, or name the suffix.
::end-block

::block when="err.detail.suffix_failure == 'timeout_zero'"
`::timeout:0` allows the command no time. Write a number of seconds greater than zero.
::end-block

::block when="err.detail.suffix_failure == 'timeout_not_integer'"
The `::timeout` suffix needs a whole number of seconds{{ err.detail.suffix ? ", and `" + err.detail.suffix + "` is not one" : "" }}. Write it as `::timeout:N`, for example `::timeout:30`.
::end-block

::block when="err.detail.suffix_failure == 'unknown'"
`{{ err.detail.suffix }}` is not a suffix Darkmatter knows.
::end-block

::block when="!err.detail.suffix_failure || err.detail.suffix_failure == 'unknown' || err.detail.suffix_failure == 'empty' || err.detail.suffix_failure == 'trailing_text'"
The suffixes are `::ok`, `::exit-code`, `::result`, `::no-cache`, and `::timeout:<seconds>`, each at most once.
::end-block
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
