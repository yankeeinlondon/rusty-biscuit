---
title: '{{ err.detail.scheme ? "Unsupported URL Scheme" : "Malformed Command URL" }}'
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
        scheme: string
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
example:
    code: command/malformed-url
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    detail:
        reason: The operation reported this problem.
---

{{ err.detail.scheme ? "The HTTP operation does not support the " + err.detail.scheme + " URL scheme." : "The command supplied a URL that could not be parsed." }}

{{ err.detail.reason ? err.detail.reason : "" }}

{{ err.detail.scheme ? "Use an HTTP or HTTPS URL." : "Correct the URL syntax and run the command again." }}
