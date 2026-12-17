---
title: Test Listing Invalid
severity: error
$schema:
    detail:
        $constraints: {closed: true}
        launch_directory: string -> the directory the listing was taken in
        reason: string(required) -> what the listing decoder refused, as a snake_case token such as `duplicate_key`, `trailing_content`, `wrong_type`, `missing_field`, or `conflicting_binary`
        location: string -> where in the listing the decoder stopped, as a JSON pointer
example:
    code: blast-radius/listing-invalid
    origin: author
    disposition: correctable
    at: '2026-12-17T09:34:00Z'
    detail:
        launch_directory: darkmatter
        reason: missing_field
        location: /rust-suites/darkmatter::l1/testcases
---

The test listing{{ err.detail.launch_directory ? " taken in `" + err.detail.launch_directory + "`" : "" }} could not be used: {{ err.detail.reason == "duplicate_key" ? "it repeats a key" : err.detail.reason == "trailing_content" ? "content follows the listing" : err.detail.reason == "wrong_type" ? "a value has the wrong type" : err.detail.reason == "missing_field" ? "a required field is missing" : err.detail.reason == "conflicting_binary" ? "two entries describe the same test binary differently" : "the decoder refused it (`" + err.detail.reason + "`)" }}{{ err.detail.location ? " at `" + err.detail.location + "`" : "" }}. Rebuild the tests and list them again; when the listing still fails, the runner's listing format may have changed.
