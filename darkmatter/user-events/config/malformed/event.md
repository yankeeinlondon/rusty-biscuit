---
title: '{{ err.detail.reason == "target_not_utf8" || err.detail.reason == "target_yaml_syntax" ? "Permissions Reference Names an Unreadable File" : err.detail.reason == "policy_native_parse" || err.detail.reason == "policy_cli_parse" ? "Provider Settings Cannot Be Parsed" : err.detail.reason == "regex_invalid" || err.detail.reason == "protect_rule_invalid" || err.detail.reason == "template_invalid" ? "Invalid Pattern in Configuration" : "Configuration Cannot Be Parsed" }}'
severity: error
detail-usage:
    certain: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(not_utf8, yaml_syntax, empty_document, not_a_mapping, target_not_utf8, target_yaml_syntax, json_parse, json5_parse, toml_parse, yaml_parse, policy_native_parse, policy_cli_parse, regex_invalid, protect_rule_invalid, template_invalid, syntax; required) -> the check that could not read the configuration
        revision: enum(user, repository_head, repository_worktree) -> which observation of the configuration declares the reference
        property: string -> the JSON pointer of the offending value
        reference: string -> the `permissions` reference as written
        target: string -> the file the reference resolved to
        parser_message: string -> the parser's own message, quoted
        rule: enum(number_inexact, number_not_finite, number_underflow, non_string_key) -> which rule the YAML broke, when the reader refused it and the YAML parser reported nothing
        number: string -> the number as written
        provider: string -> the provider whose settings were parsed
        policy_source: string -> the provider settings source that was parsed
        value: string -> the pattern as written
        real_run: enum(refuses_permission, refuses_file) -> what a real run does about this refusal, reported by a dry run
        certain: boolean -> whether the verdict is proven rather than inferred
example:
    code: config/malformed
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: yaml_syntax
        revision: user
        parser_message: 'did not find expected node content at line 1 column 14'
        certain: true
---

::block when="err.detail.reason == 'not_utf8' || err.detail.reason == 'target_not_utf8' || err.detail.reason == 'yaml_syntax' || err.detail.reason == 'target_yaml_syntax'"
{{ err.detail.reason == "target_not_utf8" || err.detail.reason == "target_yaml_syntax" ? "The `permissions` reference `" + err.detail.reference + "` names `" + err.detail.target + "`, which" : "The configuration file" }} {{ err.detail.reason == "not_utf8" || err.detail.reason == "target_not_utf8" ? "is not UTF-8 text" : "is not valid YAML" }}{{ err.detail.parser_message ? ". The YAML parser reported: `" + err.detail.parser_message + "`" : "" }}{{ err.detail.rule == "number_inexact" ? ": the number `" + err.detail.number + "` cannot be held exactly; quote it to keep it as text, or write a number that can be" : err.detail.rule == "number_not_finite" ? ": the number `" + err.detail.number + "` is not finite; quote it to keep it as text, or write a finite number" : err.detail.rule == "number_underflow" ? ": the number `" + err.detail.number + "` is too small to hold and would become 0; quote it to keep it as text, or write `0`" : err.detail.rule == "non_string_key" ? ": a mapping key is not a string; quote the key to keep it as text" : "" }}. Fix the file so it is one YAML mapping{{ err.detail.revision == "repository_head" ? ", and commit the correction: this file is read from the commit at `HEAD`" : "" }}.
::end-block

::block when="err.detail.reason == 'empty_document' || err.detail.reason == 'not_a_mapping'"
The configuration {{ err.detail.reason == "empty_document" ? "is empty" : "is not a mapping" }}. Write its settings as a YAML mapping, or write `{}` to keep every default.
::end-block

::block when="err.detail.reason == 'json_parse' || err.detail.reason == 'json5_parse' || err.detail.reason == 'toml_parse' || err.detail.reason == 'yaml_parse'"
The configuration is not valid {{ err.detail.reason == "json_parse" ? "JSON" : err.detail.reason == "json5_parse" ? "JSON5" : err.detail.reason == "toml_parse" ? "TOML" : "YAML" }}{{ err.detail.parser_message ? ". The parser reported: `" + err.detail.parser_message + "`" : "" }}. Fix the syntax before retrying.
::end-block

::block when="err.detail.reason == 'policy_native_parse' || err.detail.reason == 'policy_cli_parse'"
The settings {{ err.detail.provider ? "for " + err.detail.provider + " " : "" }}{{ err.detail.policy_source ? "from `" + err.detail.policy_source + "` " : "" }}cannot be parsed{{ err.detail.parser_message ? ". The parser reported: `" + err.detail.parser_message + "`" : "" }}. Fix the provider's settings file, or the override passed on the command line.
::end-block

::block when="err.detail.reason == 'regex_invalid' || err.detail.reason == 'protect_rule_invalid' || err.detail.reason == 'template_invalid'"
{{ err.detail.value ? "The pattern `" + err.detail.value + "`" : "A pattern in the configuration" }} is not a valid regular expression. The regular-expression parser reported: `{{ err.detail.parser_message }}`. Correct the pattern.
::end-block

::block when="err.detail.reason == 'syntax'"
The configuration file cannot be read as one YAML mapping{{ err.detail.property ? " (at `" + err.detail.property + "`)" : "" }}, so none of its settings were checked. Fix the text at the location below.
::end-block

::block when="err.detail.real_run"
This is a dry run: {{ err.detail.real_run == "refuses_permission" ? "a real run refuses every read and command that needs the permission" : "a real run refuses this configuration before it starts" }}.
::end-block

::code {{ err.location }}
