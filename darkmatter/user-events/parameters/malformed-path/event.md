---
title: 'Malformed Path for Parameter{{ err.detail.name ? ": " + err.detail.name : err.detail.property ? ": " + err.detail.property : err.detail.reference ? ": " + err.detail.reference : err.detail.option ? ": " + err.detail.option : "" }}'
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        hint: string
        notes: string[]
        reason: string(required)
        operation: string
        name: string
        property: string
        expected_type: string
        actual_type: string
        file: string
        via: string
        expression: string
        option: string
        reference: string
        failure: string
        position: string | number
        certain: boolean
        consequence: string
        suggestions: string[]
        limit: number
        what: string
        key: string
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
        value: any
        host: string
        permission: string
        site: string
        used: number
        requested: number
        chain: string[]
        targets: string[]
        signatures: string[]
        argument_count: number
        minimum: number
        maximum: number
        target: number
        count: number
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
        event: string
example:
    code: parameters/malformed-path
    origin: author
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    location:
        file: doc.md
        line: 3
    detail:
        reason: Parameter failed its malformed-path check.
---

{{ err.detail.reason }}

Correct the indicated input or its declaration; check which source supplied the value.
