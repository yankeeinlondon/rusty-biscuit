set allow-duplicate-variables
# set allow-duplicate-recipes

import "./util.just"

bold := '\033[1m'
dim := '\033[2m'
italic := '\033[3m'
reset := '\033[0m'
red := '\033[31m'
green := '\033[32m'
yellow := '\033[33m'
blue := '\033[34m'
magenta := '\033[35m'
cyan := '\033[36m'

# Stand-in for the coming sequence support: alternate implement → review on an
# implemented spec until a review marks it production ready (at most 5 cycles).
# A review is ready only when it has no findings, so nothing follows it.
# A review that sets `human-in-the-loop` pauses the cycle for an interactive
# rulings session, then the cycle continues; a review that marks every finding
# blocked without asking for a ruling ends it, because another cycle would
# change nothing.
# Choose the review and implementation agents and models interactively, pass
# `--use-defaults` to skip the prompts, or `--just-codex` to skip them and use
# Codex for both roles.
[positional-arguments]
fix +args:
    #!/usr/bin/env bash
    set -euo pipefail

    max_cycles=5
    use_defaults=false
    just_codex=false
    spec=""
    for arg in "$@"; do
        case "${arg}" in
            --use-defaults) use_defaults=true ;;
            --just-codex) use_defaults=true; just_codex=true ;;
            -*)
                echo -e "{{ red }}ERROR:{{ reset }} unknown option '${arg}' (supported: --use-defaults, --just-codex)" >&2
                exit 1
                ;;
            *)
                if [[ -n "${spec}" ]]; then
                    echo -e "{{ red }}ERROR:{{ reset }} expected one spec, got '${spec}' and '${arg}'" >&2
                    exit 1
                fi
                spec="${arg}"
                ;;
        esac
    done
    if [[ -z "${spec}" ]]; then
        echo -e "{{ red }}ERROR:{{ reset }} no spec given; usage: just fix <spec> [--use-defaults | --just-codex]" >&2
        exit 1
    fi

    open_prompt_input() {
        if [[ -t 0 ]]; then
            exec 3<&0
        elif ! { exec 3</dev/tty; } 2>/dev/null; then
            printf '%b Run just fix in a terminal to make selections, or pass --use-defaults or --just-codex.\n' '{{ red }}ERROR:{{ reset }}' >&2
            exit 1
        fi
    }

    pick_one() {
        # fzf defaults can switch a picker to non-interactive filtering.
        FZF_DEFAULT_OPTS= FZF_DEFAULT_OPTS_FILE= fzf --no-multi "$@"
    }

    if [[ ! -f "${spec}" ]]; then
        dirs=()
        if [[ -e .git ]]; then
            dirs=(.)
        else
            for d in features fixes; do [[ -d "${d}" ]] && dirs+=("${d}"); done
        fi
        if [[ ${#dirs[@]} -eq 0 ]]; then
            echo -e "{{ red }}ERROR:{{ reset }} no features/ or fixes/ directory in $(pwd)" >&2
            exit 1
        fi
        matches="$(fd -g '*spec*.md' "${dirs[@]}" --exclude '_completed' --exclude '_unscheduled' \
            | rg '(^|/)(features|fixes)/' | rg -F -- "${spec}" || true)"
        if [[ -z "${matches}" ]]; then
            echo -e "{{ red }}ERROR:{{ reset }} no active spec matches '${spec}'" >&2
            exit 1
        fi
        if [[ "${matches}" != *$'\n'* ]]; then
            spec="${matches}"
        elif [[ "${use_defaults}" == "true" ]]; then
            printf '%b multiple active specs match %s. Pass an exact spec path with --use-defaults.\n' '{{ red }}ERROR:{{ reset }}' "'${spec}'" >&2
            printf '%s\n' "${matches}" >&2
            exit 1
        else
            open_prompt_input
            spec="$(printf '%s\n' "${matches}" | pick_one --height=15 --border --border-label 'Choose the spec to fix')"
            exec 3<&-
        fi
    fi

    if ! implemented="$(md get --output plain "${spec}" implemented)"; then
        echo -e "{{ red }}ERROR:{{ reset }} could not read the frontmatter of $(just _link "${spec}"); fix the error above before running the review/fix cycle." >&2
        exit 1
    fi
    if [[ "${implemented}" != "true" ]]; then
        echo -e "{{ yellow }}$(just _link "${spec}"){{ reset }} is not marked {{ italic }}implemented{{ reset }} (implemented: '${implemented}'); implement it before running the review/fix cycle." >&2
        exit 1
    fi

    dir="$(dirname "${spec}")"

    # Readiness is the latest review's `ready`, which the review prompt copies
    # to the spec's own `ready`.
    latest_review() {
        local iterations
        iterations="$(md get --output plain "${spec}" review-iterations)" || return 1
        [[ "${iterations}" =~ ^[0-9]+$ ]] && (( iterations > 0 )) && echo "${dir}/review-${iterations}.md"
        return 0
    }

    review="$(latest_review)"
    review_ready=""
    if [[ -n "${review}" && -f "${review}" ]]; then
        review_ready="$(md get --output plain "${review}" ready)"
    fi
    spec_ready="$(md get --output plain "${spec}" ready)"
    if [[ "${review_ready}" == "true" || "${spec_ready}" == "true" ]]; then
        echo -e "$(just _link "${spec}") is already {{ green }}production ready{{ reset }}; nothing to do."
        exit 0
    fi

    choose_agent() {
        local label="$1" default="$2"
        # The shared agent list still contains Roo, which Claudine no longer accepts.
        {
            printf '%s\n' "${default}"
            printf '%s\n' "{{ agents }}" antigravity pi | grep -Fvx -e "${default}" -e roo -e ''
        } | pick_one --sync --height=12 --border --border-label "${label} agent (default: ${default})"
    }

    configured_models() {
        local file
        for file in "$@"; do
            [[ -f "${file}" ]] || continue
            {
                if [[ "${file}" == *.jsonc ]] && command -v bf >/dev/null; then
                    bf --json --input-format json5 "${file}"
                else
                    cat -- "${file}"
                fi
            } 2>/dev/null | jq -r '
                (.provider // .providers // {}) | to_entries[] | .key as $provider
                | .value.models
                | if type == "object" then keys[] elif type == "array" then .[].id else empty end
                | strings | select(length > 0) | "\($provider)/\(.)" | select(test("[[:cntrl:]]") | not)
            ' 2>/dev/null || true
        done
    }

    model_choices() {
        local config_dir repo
        case "$1" in
            claude) printf '%s\n' fable opus sonnet haiku ;;
            codex) printf '%s\n' gpt-6.2-sol gpt-6.1-sol gpt-6.2-astra gpt-6.1-terra gpt-6-luna ;;
            antigravity) printf '%s\n' gemini-4-argon gemini-4-carbon gemini-4-hydrogen gemini-4-neon ;;
            opencode)
                printf '%s\n' zai-coding-plan/glm-5.4 kimi-for-coding/k3 minimax/MiniMax-M3
                config_dir="${XDG_CONFIG_HOME:-${HOME}/.config}/opencode"
                repo="$(git rev-parse --show-toplevel)"
                configured_models "${config_dir}/opencode.json" "${config_dir}/opencode.jsonc" \
                    "${OPENCODE_CONFIG:-}" "${repo}/opencode.json" "${repo}/opencode.jsonc" \
                    "${repo}/.opencode/opencode.json" "${repo}/.opencode/opencode.jsonc"
                ;;
            pi)
                printf '%s\n' minimax/MiniMax-M3 kimi-for-coding/k3 zai-coding-plan/glm-5.4
                configured_models "${PI_CODING_AGENT_DIR:-${HOME}/.pi/agent}/models.json"
                ;;
            *)
                claudine providers --describe --format json 2>/dev/null \
                    | jq -r --arg agent "$1" '.[] | select(.binary == $agent) | .expected_offerings[].id' \
                    || true
                ;;
        esac
    }

    choose_model() {
        local label="$1" agent="$2" codex_default="$3" default="" choice answer
        case "${agent}" in
            codex) default="${codex_default}" ;;
            claude) default="${claude_model}" ;;
        esac
        choice="$(
            {
                printf '%s\n' "${default:-Provider default}" 'Other'
                model_choices "${agent}"
            } | awk '{ sub(/\r$/, "") } NF && !seen[$0]++' \
                | pick_one --sync --height=12 --border --border-label "${label} model for ${agent}"
        )" || return
        case "${choice}" in
            'Provider default') printf '\n' ;;
            Other)
                printf '%s' "Enter a model for ${agent}: " >&2
                read -r answer <&3 || return
                printf '%s\n' "${answer:-${default}}"
                ;;
            *) printf '%s\n' "${choice}" ;;
        esac
    }

    compose_prompt() {
        local prompt="$1" agent="$2" model="$3"
        shift 3
        if [[ -n "${model}" ]]; then
            set -- --model "${model}" "$@"
        fi
        claudine compose "${prompt}" -y --provider "${agent}" "$@"
    }

    # A review waits on a human while it has `human-in-the-loop` items and the
    # author has not set `human-resolved: true`.
    waiting_on_human() {
        local items
        items="$(md get --output plain "$1" human-in-the-loop)"
        [[ -n "${items}" && "${items}" != "null" && "${items}" != "[]" ]] \
            && [[ "$(md get --output plain "$1" human-resolved)" != "true" ]]
    }
    collect_rulings() {
        local review="$1"
        if [[ "${use_defaults}" == "true" || ! -t 0 || ! -t 1 ]]; then
            printf '%s needs your rulings. Run just fix %q in a terminal to record them.\n' "$(just _link "${review}")" "${spec}" >&2
            exit 1
        fi
        echo -e "🧑‍⚖️  $(just _link "${review}") needs your rulings before the cycle can continue"
        compose_prompt "@prompts/_reviews/human-rulings.md" "${implement_agent}" "${implement_model}" -i review="${review}" spec="${spec}"
        if waiting_on_human "${review}"; then
            echo -e "{{ yellow }}$(just _link "${review}"){{ reset }} still has items without a ruling; run {{ bold }}just fix ${spec}{{ reset }} again to finish them." >&2
            exit 1
        fi
    }

    codex_review_model="gpt-6.1-sol"
    codex_implement_model="gpt-6.2-sol"
    claude_model="opus"
    review_agent="codex"
    review_model="${codex_review_model}"
    implement_agent="claude"
    implement_model="${claude_model}"
    if [[ "${just_codex}" == "true" ]]; then
        implement_agent="codex"
        implement_model="${codex_implement_model}"
    fi
    if [[ "${use_defaults}" == "false" ]]; then
        open_prompt_input
        review_agent="$(choose_agent "Review" "${review_agent}")"
        review_model="$(choose_model "Review" "${review_agent}" "${codex_review_model}")"
        implement_agent="$(choose_agent "Implementation" "${implement_agent}")"
        implement_model="$(choose_model "Implementation" "${implement_agent}" "${codex_implement_model}")"
        exec 3<&-
    fi

    echo
    echo -e "Review/fix cycle for $(just _link "${spec}") (at most ${max_cycles} cycles)"
    echo -e "    - review:         {{ yellow }}${review_agent}{{ reset }}/{{ green }}${review_model:-provider default}{{ reset }}"
    echo -e "    - implementation: {{ yellow }}${implement_agent}{{ reset }}/{{ green }}${implement_model:-provider default}{{ reset }}"
    echo

    cycle=0
    while (( cycle < max_cycles )); do
        (( ++cycle ))
        review="$(latest_review)"
        if [[ -n "${review}" && -f "${review}" ]] && waiting_on_human "${review}"; then
            collect_rulings "${review}"
        fi

        # Without an unimplemented review there are no findings to implement,
        # so the cycle starts with its review.
        review_implemented="true"
        if [[ -n "${review}" && -f "${review}" ]]; then
            review_implemented="$(md get --output plain "${review}" implemented)"
        fi
        if [[ "${review_implemented}" != "true" ]]; then
            echo -e "🛠  cycle ${cycle}/${max_cycles}: implementing the findings of $(just _link "${review}")"
            compose_prompt "@prompts/_implement/implement-suggestions.md" "${implement_agent}" "${implement_model}" --no-interactive spec="${spec}"
        fi

        echo -e "🔎 cycle ${cycle}/${max_cycles}: reviewing $(just _link "${spec}")"
        compose_prompt "@prompts/_reviews/feature-review.md" "${review_agent}" "${review_model}" --no-interactive spec="${spec}"

        review="$(latest_review)"
        ready="$(md get --output plain "${review}" ready)"
        if [[ "${ready}" == "true" ]]; then
            echo -e "👍 $(just _link "${review}") marked the spec {{ green }}production ready{{ reset }} after ${cycle} cycle(s)"
            exit 0
        fi
        if [[ "${ready}" != "false" ]]; then
            echo -e "{{ red }}ERROR:{{ reset }} ${review} did not set a boolean 'ready' frontmatter property" >&2
            exit 1
        fi
        if waiting_on_human "${review}"; then
            collect_rulings "${review}"
            continue
        fi
        if [[ "$(md get --output plain "${review}" blocked)" == "true" ]]; then
            echo -e "{{ red }}ERROR:{{ reset }} $(just _link "${review}") marks every finding blocked but asks for no ruling ({{ italic }}human-in-the-loop{{ reset }} is empty), so another cycle would change nothing." >&2
            exit 1
        fi
    done

    echo -e "{{ red }}ERROR:{{ reset }} ${max_cycles} cycles ran without a production-ready review; latest is $(just _link "$(latest_review)")" >&2
    exit 1

# No-op recipe: reference color vars so linters won't report them as unused.
# Run `just _colors` if you want to exercise this (it does nothing).
_colors:
    @: {{ bold }} {{ italic }} {{ reset }} {{ red }} {{ green }} {{ yellow }} {{ blue }} {{ magenta }} {{ cyan }} {{ dim }}  >/dev/null || true

