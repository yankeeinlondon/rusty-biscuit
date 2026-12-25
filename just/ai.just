

# Send a prompt through Claudine with the selected agent
[group("agentic")]
ask prompt agent="claude":
    #!/usr/bin/env bash
    set -euo pipefail
    claudine {{ agent }} "{{ prompt }}" --silent 2>/dev/null

# Start OpenCode with provider API keys available
[group("agentic")]
oc *args="":
    @claudine opencode --include GEMINI_API_KEY --include X_AI_API_KEY --include ZAI_API_KEY --include ZENMUX_API_KEY --include OPEN_ROUTER_API_KEY {{ args }}

# Start Claude Code in YOLO mode
[group("agentic")]
cc *args="":
    @claudine claude --yolo {{ args }}

# Start Codex in YOLO mode
[group("agentic")]
codex *args="":
    @claudine codex --yolo {{ args }}

# Start Gemini in YOLO mode
[group("agentic")]
gem *args="":
    @claudine gemini --yolo --include GEMINI_API_KEY {{ args }}

# Start Kimi in YOLO mode
[group("agentic")]
kimi *args="":
    @claudine kimi --yolo {{ args }}

# Check implementation and review prompts. Pass 'all' or a CLI test filter.
[group("testing")]
[positional-arguments]
test-prompts *args:
    #!/usr/bin/env bash
    set -uo pipefail
    cd '{{ source_directory() }}/..' || exit 1
    run_cli_prompts() {
        just --justfile claudine/justfile _ensure-md || return
        cargo nextest run -p claudine-cli -F prompt-tests,test-fixtures --test prompts "$@"
    }
    if (( $# )) && [[ "$1" != all ]]; then
        run_cli_prompts "$@"
        exit $?
    fi
    if (( $# > 1 )); then
        echo 'Usage: just test-prompts [all | <Claudine test filters>]' >&2
        exit 2
    fi
    eval "$(just _test_run_scope)"
    failed=()
    step() {
        local name="$1"
        shift
        echo
        echo "── ${name}"
        "$@" || {
            if (( $? == 130 )); then exit 130; fi
            failed+=("${name}")
        }
    }
    validate() {
        cargo build --quiet -p darkmatter-cli --bin md || return
        local md
        md="$(cargo metadata --format-version 1 --no-deps | jq -r .target_directory)/debug/md"
        local prompts=() path
        while IFS= read -r -d '' path; do
            if [[ -f "$path" && "$path" == *.md ]]; then prompts+=("$path"); fi
        done < <(git ls-files -z prompts darkmatter/prompts claudine/prompts \
            'claudine/docs/research/*/_fleet.md' 'claudine/docs/research/*/_research.md' \
            'claudine/docs/research/summary/*.md' claudine/docs/research/_TEMPLATE.md)
        "${md}" schema validate --quiet "${prompts[@]}"
    }
    if (( $# == 0 )); then
        step "implementation and review" run_cli_prompts \
            shipped_implementation:: shipped_prompts::shipped_implement_plan_ shipped_prompt_route_drift::
    else
        step "schema validation" validate
        step "claudine" cargo nextest run -p claudine -F prompt-tests -E 'test(/shipped_implement_plan_|claudine_schema_shipped_corpus::research::|agent_errors_fleet::/)'
        step "claudine-cli" run_cli_prompts
        step "claudine-cli L2" just _test_l2 claudine-cli \
            --features terminal-tests,test-fixtures,prompt-tests --test level2 shipped_implement
        step "darkmatter" cargo nextest run -p darkmatter -F prompt-tests --test prompts
    fi
    echo
    if (( ${#failed[@]} )); then
        echo "Prompt tests failed (informational; prompts may be drafts): ${failed[*]}"
    else
        echo "Prompt tests passed."
    fi
