---
title: '{{ err.detail.stream ? "Approval Input Could Not Be Read" : "File Could Not Be Read" }}'
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        hint: string
        notes: string[]
        reason: string
        property: string
        file: string
        event: string
        action: string
        command: string
        actual_type: string
        expected_type: string
        reference: string
        key: string
        target: string
        name: string
        via: string
        consequence: string
        failure: string
        host: string
        permission: string
        operation: string
        path: string
        provider: string
        plan: string
        window: string
        reset_at: string
        signal: string
        pattern: string
        scope: string
        version: string
        prompt: string
        auth_kind: string
        model: string
        session_id: string
        option: string
        source: string
        stage: string
        what: string
        url: string
        executable: string
        authored: string
        expression: string
        selector: string
        next_action: string
        replacement: string
        rule: string
        stderr: string
        stream: string
        raw: string
        source_path: string
        step: string
        class: string
        limit_kind: string
        status: string
        exit_code: number
        timeout_ms: number
        status_code: number
        retry_after_ms: number
        attempts: number
        elapsed_ms: number
        limit_ms: number
        count: number
        cycle_len: number
        repeats: number
        lines: number
        bytes: number
        limit: number
        line: number
        column: number
        delay_ms: number
        incomplete_count: number
        used: number
        requested: number
        minimum: number
        maximum: number
        argument_count: number
        supported: string[]
        suggestions: string[]
        executables: string[]
        properties: string[]
        files: string[]
        commits: string[]
        targets: string[]
        chain: string[]
        signatures: string[]
        certain: boolean
        expired: boolean
        value: any
        position: string | number
        row: number
        id: string
        document: string
        trail: string[]
        schema_path: string
        validation_problems: >-
            { code: string(required), property: string(required), reason: string(required),
            schema_path: string, via: string, origin: enum(author, caller, provider, environment, internal),
            location: { file: string(required), line: number, column: number, section: string },
            hint: string, arm_index: number, offending_properties: string[], suggestions: string[],
            reference: string, failure: string, minimum_items: number, minimum: number, pattern: string,
            missing_key: string, union_type_mismatch: boolean,
            union_rules: { arm: number(required), kind: enum(type, minimum, pattern; required),
            expected_type: string, minimum: number, pattern: string }[],
            schema_default: { path: string(required), schema_location: string(required), schema_file: string } }[]
        directive: string
        site: string
        would_become: number
        data_location:
            $constraints: {closed: true}
            file: string(required)
            pointer: string
            line: number
            column: number
            byte_offset: number
        grants_needed: "{ kind: string(required), target: string(required), scope: string(required) }[]"
        schema_default:
            $constraints: {closed: true}
            path: string(required)
            schema_location: string(required)
            schema_file: string
        reference_details:
            $constraints: {closed: true}
            reason: string
            construct: string
            reference: string
            failure: string
            base: string
            resolved: string
            searched: string[]
            suggestions: string[]
        resolution: >-
            { kind: string, effective_kind: string, base_dir: string, repository_root: string,
            candidates: { path: string(required), provenance: string(required), disposition: string(required) }[], resolved: string }
example:
    code: system/file/not-readable
    origin: environment
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: The operation reported this problem.
---

{{ err.detail.stream ? "The approval prompt could not read an answer from " + err.detail.stream + "." : "A file could not be read for the requested operation." }}

{{ err.detail.reason ? err.detail.reason : "" }}

{{ err.detail.stream ? "Check that the terminal can supply an answer before retrying." : "Check that the file exists and that its permissions allow the operation." }}
