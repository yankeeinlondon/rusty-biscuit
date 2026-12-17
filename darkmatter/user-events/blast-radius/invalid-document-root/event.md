---
title: 'Invalid Document Root: {{ err.detail.root }}'
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        root: string(required) -> the document root as written
        reason: enum(not_found, not_a_directory, outside_checkout, read_denied; required) -> why the root cannot be scanned, as a token a lifecycle handler can match
example:
    code: blast-radius/invalid-document-root
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        root: ./handbook
        reason: not_found
---

The document root `{{ err.detail.root }}` cannot be scanned: {{ err.detail.reason == "not_found" ? "it does not exist" : err.detail.reason == "not_a_directory" ? "it is not a directory" : err.detail.reason == "outside_checkout" ? "it is outside the checkout" : "the read policy refused it" }}. Name a directory inside the checkout, or omit `document_roots` to scan the default roots.
