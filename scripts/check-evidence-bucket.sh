#!/usr/bin/env bash
# Validate the R2 evidence bucket's configuration, and with `--apply` add the
# one piece of structure it needs. The bucket itself is created by hand.
#
#   CLOUDFLARE_API_TOKEN=… CLOUDFLARE_ACCOUNT_ID=… scripts/check-evidence-bucket.sh [--apply] [--bucket NAME]
#
# Checks: the bucket exists with storage class Standard; its r2.dev public
# URL is disabled and it has no custom domain; its lifecycle rules are only
# the grace rule (objects under rb/superseded/ expire after 14 days) and
# Cloudflare's default multipart-abort rule. Any other lifecycle rule is
# drift, because it could delete evidence.
#
# `--apply` adds the grace rule when it is the only thing missing. It never
# modifies or removes an existing rule or setting. Mirrors the bucket half of
# `evidence-client operator provision` (lib/src/operator/provision.rs); keep
# GRACE_PREFIX and GRACE_DAYS in step with it.
#
# Reading bucket settings needs an account-level R2 Storage permission (Read
# to check, Write to apply); bucket-scoped object permissions do not cover
# them. A refused read is reported as missing permission, never as passing.
# Exit: 0 conforms, 1 missing or drift, 3 cannot read (permission or outage).
set -euo pipefail

bucket="rusty-biscuit-evidence"
apply=false
while [ $# -gt 0 ]; do
  case "$1" in
    --apply) apply=true ;;
    --bucket) bucket="${2:?--bucket needs a name}"; shift ;;
    -h|--help) sed -n '2,22p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

GRACE_PREFIX="rb/superseded/"
GRACE_RULE_ID="rb-superseded-grace"
GRACE_SECONDS=$((14 * 86400))
DEFAULT_ABORT_SECONDS=$((7 * 86400))

fail() { echo "refused: $*" >&2; exit "${2:-3}"; }

for tool in curl jq; do
  command -v "$tool" >/dev/null || fail "$tool is not installed" 2
done
[ -n "${CLOUDFLARE_API_TOKEN:-}" ] || fail "CLOUDFLARE_API_TOKEN is unset or empty (under Claudine, pass --include CLOUDFLARE_API_TOKEN)" 2
[ -n "${CLOUDFLARE_ACCOUNT_ID:-}" ] || fail "CLOUDFLARE_ACCOUNT_ID is unset or empty" 2

base="${CLOUDFLARE_API_BASE_URL:-https://api.cloudflare.com/client/v4}"
account="$CLOUDFLARE_ACCOUNT_ID"
path_base="/accounts/$account/r2/buckets/$bucket"
response="$(mktemp)"
trap 'rm -f "$response"' EXIT

# api METHOD PATH [JSON-BODY]: the body lands in $response, the HTTP code in
# $status. Called directly, never in $(…), so $status reaches the caller.
# The token goes to curl on stdin, never in argv.
api() {
  local method="$1" path="$2" body="${3:-}"
  local args=(--silent --show-error --request "$method" --output "$response" --write-out '%{http_code}'
    --header @- --header 'Content-Type: application/json')
  [ -n "$body" ] && args+=(--data "$body")
  status="$(printf 'Authorization: Bearer %s\n' "$CLOUDFLARE_API_TOKEN" | curl "${args[@]}" "$base$path")" || status=000
}

# read_or_fail WHAT PATH: GET PATH, refusing on anything but 200.
read_or_fail() {
  api GET "$2"
  case "$status" in
    200) ;;
    401|403) fail "this token may not read the $1 (HTTP $status); it needs Workers R2 Storage Read on account $account" ;;
    *) fail "cannot read the $1 (HTTP $status)" ;;
  esac
}

problems=0
report() { echo "$1: $2"; [ "$1" = ok ] || problems=$((problems + 1)); }

# 1. The token is active (account- or user-owned).
api GET "/accounts/$account/tokens/verify"
if [ "$status" != 200 ]; then
  api GET "/user/tokens/verify"
fi
[ "$status" = 200 ] && [ "$(jq -r '.result.status // empty' "$response")" = active ] \
  || fail "the token is not active (HTTP $status)"

# 2. The bucket and its storage class.
api GET "$path_base"
case "$status" in
  200) ;;
  404) report missing "bucket $bucket does not exist; create it by hand (private, Standard)"; exit 1 ;;
  401|403) fail "this token may not read bucket $bucket (HTTP $status); it needs Workers R2 Storage Read on account $account" ;;
  *) fail "cannot read bucket $bucket (HTTP $status)" ;;
esac
class="$(jq -r '.result.storage_class // "unknown"' "$response")"
if [ "$class" = Standard ]; then report ok "bucket $bucket, storage class Standard"
else report drift "bucket $bucket has storage class $class, not Standard"; fi

# 3. No public access.
read_or_fail "r2.dev public URL setting" "$path_base/domains/managed"
if [ "$(jq -r '.result.enabled' "$response")" = false ]; then report ok "r2.dev public URL disabled"
else report drift "r2.dev public URL is enabled; disable it in the bucket's settings"; fi
read_or_fail "custom domains" "$path_base/domains/custom"
domains="$(jq -r '[.result.domains[]?.domain] | join(", ")' "$response")"
if [ -z "$domains" ]; then report ok "no custom domain"
else report drift "custom domains attached: $domains; remove them"; fi

# 4. Lifecycle: only the grace rule and the default multipart abort.
read_or_fail "lifecycle rules" "$path_base/lifecycle"
rules="$(jq -c '.result.rules // []' "$response")"
classified="$(jq -c --arg prefix "$GRACE_PREFIX" --argjson grace "$GRACE_SECONDS" --argjson abort "$DEFAULT_ABORT_SECONDS" '
  map(. as $r
    | ($r.conditions.prefix // "") as $p
    | ($r.deleteObjectsTransition.condition) as $d
    | ($r.abortMultipartUploadsTransition.condition) as $a
    | (($r.storageClassTransitions // []) | length) as $tiers
    | if $r.enabled == true and $p == $prefix and $d.type == "Age" and $d.maxAge == $grace and $a == null and $tiers == 0
        then {class: "grace", id: $r.id}
      elif $p == "" and $d == null and $a.type == "Age" and $a.maxAge == $abort and $tiers == 0
        then {class: "default-abort", id: $r.id}
      else {class: "other", id: $r.id} end)' <<<"$rules")"
grace_count="$(jq '[.[] | select(.class == "grace")] | length' <<<"$classified")"
others="$(jq -r '[.[] | select(.class == "other") | .id] | join(", ")' <<<"$classified")"
if [ -z "$others" ]; then report ok "no unexpected lifecycle rule"
else report drift "unexpected lifecycle rules (could delete evidence): $others"; fi
if [ "$grace_count" -gt 0 ]; then
  report ok "grace rule expires $GRACE_PREFIX after 14 days"
  grace_missing=false
else
  grace_missing=true
fi

if $grace_missing; then
  if ! $apply; then
    report missing "grace rule ($GRACE_PREFIX expires after 14 days); run with --apply to add it"
  elif [ "$problems" -gt 0 ]; then
    report missing "grace rule not added: fix the drift above first"
  else
    body="$(jq -c --arg id "$GRACE_RULE_ID" --arg prefix "$GRACE_PREFIX" --argjson grace "$GRACE_SECONDS" \
      '{rules: (. + [{id: $id, enabled: true, conditions: {prefix: $prefix},
        deleteObjectsTransition: {condition: {type: "Age", maxAge: $grace}}}])}' <<<"$rules")"
    api PUT "$path_base/lifecycle" "$body"
    case "$status" in
      200) report ok "grace rule added ($GRACE_PREFIX expires after 14 days)" ;;
      401|403) fail "this token may not change lifecycle rules (HTTP $status); --apply needs Workers R2 Storage Write on account $account" ;;
      *) fail "Cloudflare refused the lifecycle change (HTTP $status): $(jq -c '.errors // empty' "$response" 2>/dev/null)" ;;
    esac
  fi
fi

[ "$problems" -eq 0 ] || exit 1
echo "bucket $bucket conforms"
