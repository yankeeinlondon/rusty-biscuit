---
title: Agent Authorization Required
severity: error
detail-usage:
    model: lifecycle
    session_id: lifecycle
    exit_code: lifecycle
    expired: lifecycle
$schema:
    detail:
        $constraints: {closed: true}
        reason: enum(auth_invalid, unauthorized, authentication_error, authentication_failed, auth_error, account_suspended, forbidden, permission_denied, permission_error, forbidden_error, access_denied, invalid_api_key, missing_api_key, logged_out, auth_permission; required) -> the provider's refusal, as a token a lifecycle handler can match
        provider: string -> the provider that ran
        model: string -> the model that ran
        session_id: string -> the provider session
        exit_code: number(integer) -> the provider's exit code
        provider_message: string -> the provider's own message, quoted
        line_shown: boolean -> the provider's own message was already shown in its output
        auth_kind: string -> the kind of credential in use
        expired: boolean -> whether the provider says the credential has expired
example:
    code: agent/not-authorized/logged-out
    origin: provider
    disposition: correctable
    at: '2026-11-30T09:34:00Z'
    app: claudine
    detail:
        reason: auth_invalid
        provider: claude
        auth_kind: oauth
        expired: true
---

::block when="err.code == 'agent/not-authorized'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} refused to authorize this request. Sign in to the provider, or correct its credentials, then run again.
::end-block

::block when="err.code == 'agent/not-authorized/forbidden'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} recognized the account but does not permit this request. Check the account's plan and permissions, or use an account that allows it.
::end-block

::block when="err.code == 'agent/not-authorized/invalid-key'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} rejected the API key. Replace it with a current key for this account, then run again.
::end-block

::block when="err.code == 'agent/not-authorized/missing-key'"
{{ err.detail.provider ? err.detail.provider : "The provider" }} has no API key to authenticate with. Set the provider's API key, then run again.
::end-block

::block when="err.code == 'agent/not-authorized/logged-out'"
The sign-in for {{ err.detail.provider ? err.detail.provider : "the provider" }} has expired or was signed out. Sign in to the provider again, then run again.
::end-block

::block when="err.detail.reason == 'account_suspended'"
The provider reports that the account is suspended.
::end-block

::block when="err.detail.auth_kind"
The credential in use is `{{ err.detail.auth_kind }}`.
::end-block

::block when="err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported the problem in its output above.
::end-block

::block when="err.detail.provider_message && !err.detail.line_shown"
{{ err.detail.provider ? err.detail.provider : "The provider" }} reported: `{{ err.detail.provider_message }}`.
::end-block
