# Local stand-in for the CI package gates.
#
# For every package CI would schedule for this branch's changes, run the same
# gates CI runs, with the same arguments:
#
#   just _lint <pkg>                      clippy, --all-targets, NO features
#   just _test <pkg> --no-fail-fast <test_args>   L1 with the declared CI features
#   just _test_l2 <pkg> <test_args>        declared L2 on a hostable backend
#   cargo check <check_args>               example and bench targets, then the
#                                          package's unchanged dependents
#
# A fed plan decides which of these run: only this environment's cells. A check
# is recorded like a lint, unless the authority is `notes`: a Git note carries
# lints alone.
#
# The lint gate deliberately builds without features: that is CI's invocation,
# and it is where incomplete `terminal-tests`/`daemon-tests`-style gating
# surfaces (an ungated test module cannot resolve its optional crate). Run
# `--lint-only` first — it is minutes, not tens of minutes, and it caught four
# of the seven CI rounds of 2026-08-27.
#
# Scope comes from the `ci-planner` CLI, the same planner CI uses, run through
# `scripts/ci/ci-planner.sh` (which builds it from this checkout first) and fed
# the files that differ from the base ref (committed, staged, unstaged, and
# untracked). Global inputs are scoped per GATE there, as in CI: `Cargo.toml`,
# the toolchain, `.cargo/`, and the CI workflows widen every gate; `clippy.toml`
# widens only lint; `.config/nextest.toml` only test; a just file widens a gate
# only when the recipe that changed is one CI's gate recipes can reach (so a
# `pre-push` or `plan.just` edit gates nothing). `--lint-only` keeps a genuine
# full scope tractable.
#
# The repository's CI suites (`scripts/ci/test_*.py`) run only where a planned
# cell names them as companions, so a change no cell attaches them to runs none
# of them. The two local-only suites no registry carries, `test_consolidation.py`
# and `test_evidence_index.py`, run through `just test-ci-local-only`.
#
# Not replicated: L3/browser tiers, WSL archives, and other operating systems.
# A planned browser cell is named as not run locally.
# `--l2` adds the source packages' hostable L2 tier. Under the hook's proof
# staging the planned companion suites of each executed lint, L1, and L2 cell
# run too (`companion_suites.py`, missing tools fail rather than skip), and
# their results are recorded beside the gates' reports; a companion failure
# is reported, leaves the cell unproved, and never fails the gate here.
#
# A maintenance attachment (a registered Bash check, such as `sweep`) is the
# exception. It runs in every plan-driven run, for an executing cell of this
# host's environment only, staged under `companions/<gate>/<package>/` of the
# run's report directory, and a failed or missing result FAILS the gate: it
# needs nothing beyond Bash, so no local tool gap can excuse it. A
# companion-only cell runs no Clippy, Cargo, or nextest at all, and its
# `completion.py` verdict is the gate's result. A narrowed reader sharing a
# cell with an attachment stages both into that one directory, and under proof
# staging gets one completion verdict covering both. Attachments planned for
# another environment are listed as OUTSTANDING; no local result stands in for
# them. Only a proof-staging run's stage reaches the hook's recorder; every
# other run's results are local feedback.
#
# A cell the plan narrowed runs only its selected tests, in L1 and L2 alike,
# and first checks that each selected test exists here. One that does not (a
# test renamed since the plan was made) fails the gate without running it.
#
# `just test-evidence` (this recipe's `--plan`) is the developer's
# WORKING-TREE preview of the pre-trigger review
# (spec section 4). It resolves the canonical plan — every `{package,
# environment, gate}` cell with its execution, origin, and state — for the
# files that differ from the base ref in the checkout, prints it as one row per
# package and one column per gate (`--verbose` adds every cell and its reason),
# and exits non-zero when a recorded execution constraint would still be violated. It
# runs no gate and builds nothing, so it is safe to run before every push.
# The constraint store is `<home>/.rusty-biscuit/ci-constraints/<repository>/`
# (resolved by `scripts/ci/constraints.py directory`) unless
# `BISCUIT_CI_CONSTRAINTS_DIR` or `--constraints` overrides it; `--plan-out`
# keeps the canonical JSON as the machine interface alongside the rendered table.
# The pre-push hook does NOT call `--plan`: it reviews each PUSHED REVISION's
# committed tree with the planner, manifests, and policy committed there,
# against the base of each run the push triggers (an open pull request's
# target tip on the remote — and its incoming revision too, when the same
# push updates the target — or the remote's main when none is open), where
# this preview diffs the checkout against `origin/main`. The two differ when
# the checkout is dirty (a committed change masked by an unstaged revert is
# absent here and present in the hook's review) and when the pull request
# targets another branch or its target has advanced.
#
# `--plan-in <path>` (or `BISCUIT_CI_PLAN_IN`, the form the hook uses) runs the
# gates FROM a resolved plan instead of computing one: the planner's selection
# never runs, the package list is the scope projection of that plan
# (`ci-planner project`, which validates the plan and reads nothing from the
# checkout, run by the first already-built planner that can read the plan's
# generation, so a carried run needs no Cargo build when one exists), the
# gates and test arguments are its package records, and for this host's environment an L1/L2 cell runs only
# when the plan says it EXECUTES — or when it was reused from prior evidence
# whose outcome is a FAILURE, since a local rerun is cheap and the fresh result
# supersedes the old one (spec ruling D2). Lint stages no report and is never
# reusable, so it runs as always. The plan was reviewed against the execution
# constraint store when it was resolved, but a record may have landed since,
# so the work this run is about to execute on this host is checked against the
# store again, and a ban stops the run before any gate. This is how a clean-checkout push runs only
# the cells prior passing evidence does not already cover: the hook feeds the
# reviewed, evidence-overlaid plan of the outgoing head, then records a receipt
# for the cells that actually ran against that same plan and base. The hook
# starts that run in a private detached worktree of the outgoing head, never in
# the developer checkout, and binds it with a capture before launch
# (`evidence-client/docs/recording.md#capturing-a-run`). A dirty checkout or an
# RUSTY_BISCUIT_PRE_PUSH_AREAS override keeps the working-tree replan below,
# which is wider feedback (smoke) and never published as evidence.
#
# Evidence is recorded only through the hook. A bare `just ci-local` on a
# clean, committed branch with an `origin` remote hands itself to the hook
# (`.githooks/pre-push`, strict, with the update line a push of this branch
# would send), so it validates the outgoing head in the hook's private
# worktree and `target/ci-push` cache and records exactly what that push
# would; the activation decides whether anything is written. Every other
# hand-started run is smoke and prints why: `--smoke`, `--dry-run`/`--plan`,
# `--plan-in` (a hand-fed plan is not the reviewed one), selectors or `--all`,
# a narrowing flag, `--base`, a dirty checkout, a detached HEAD, no hook, or
# no `origin`. It reads this checkout and records nothing.
#
# Under the hook's proof staging (`BISCUIT_CI_STAGE_PUBLIC_PROOF` with a
# reports directory and a fed plan), lint runs with CI's `-D warnings`
# RUSTFLAGS, and each lint and check records `commands/{pkg}-{gate}/`:
# `status.json`, the `argv.json` it ran, and, for a pass, `completion.py`'s
# record bound to the capture session (`BISCUIT_CI_RUN_ID`, attempt 1). The
# record of a lint lists only the companion suites that passed here; CI runs
# the others without Clippy. The hook
# turns those into local command observations
# (`evidence-client/docs/recording.md#local-commands`). `1` stages everything
# a bucket proof cites; `commands` stages lints alone, which is all a Git note
# carries.
# When the hook names a reports directory
# (`BISCUIT_CI_REPORTS_OUT`), the recipe also writes `build-facts.json` there:
# the rustc release and host target, the nextest version, the Cargo profile
# its test tiers build (`test`), and the Cargo, rustc, and home variables of
# the environment the gates run with, read in the checkout the gates run in.
# The capture derives the effective flags, linker, and Cargo configuration
# from those (`evidence-client/docs/recording.md#observing-the-execution`).
#
# Gate execution uses a report-producing local Nextest profile and runs rustc
# unwrapped. Where a rustc wrapper is in effect (`kache-host.sh wrapper`), it
# builds in a target directory reserved for local CI: kache restores immutable
# hardlinks into the normal target directory, and a later feature-set change can
# make rustc try to overwrite one and fail before any test runs. Where none is,
# it builds in the normal target directory, so a warm local build is reused.
# `BISCUIT_CI_TARGET_DIR` overrides both, and must stay exclusive to unwrapped
# local-CI runs.
#
# That one target directory is also this recipe's answer to CI's producer:
# every tier it runs is a child of this process and shares that target tree, so
# the compile CI performs once in `ci-build produce` happens here once too,
# without serializing an archive. Nothing would consume one — there is no second
# machine and no second path. What the run still owes a reader is the planned
# BUILD KEY of the cells it is about to run, printed below, because that key is
# the only thing by which a local result and a CI result can be said to have
# compiled the same program. The separated case — another host, another
# checkout — is `just cross-check`, which uses the same `ci-build` producer,
# manifest, verifier, and archive-mode tier recipes CI uses.
#
# Every Python helper runs under one interpreter: the one `ci-push` selected,
# when it hands one over as `BISCUIT_CI_PYTHON` (a native executable path) and
# `BISCUIT_CI_PYTHON_ARGS_FILE` (its argv prefix, each argument NUL-terminated;
# empty or unset for none), else `python3`. A helper must never re-launch
# `python3` itself: on native Windows that can be a broken shim, and ci-push
# may have selected `py -3` precisely to avoid it.
#
# Usage:
#   just ci-local                       validate this branch's head as its push would
#   just ci-local --smoke               run the gates in this checkout, record nothing
#   just ci-local --lint-only           clippy gates only
#   just ci-local --test-only           L1 gates only
#   just ci-local --l2                  add hostable L2 tests
#   just ci-local --base <ref>          diff against another ref (or CI_LOCAL_BASE)
#   just ci-local --all                 every workspace package
#   just ci-local --dry-run             print the scope and gates, run nothing
#   just test-evidence                  table of the checks each package needs, run nothing
#   just test-evidence --verbose        also every changed path, cell, reason, and rejection
#   just ci-local --plan-out <path>     also write the canonical plan JSON
#   just ci-local --plan-in <path>      run the gates a resolved plan leaves executing
#   just ci-local --constraints <dir>   read execution constraints from another store
#   just ci-local claudine-cli darkmatter   named packages or areas, no scope calc
ci-local *args="":
    #!/usr/bin/env bash
    set -euo pipefail
    # A native Windows `jq.exe` ends lines with CRLF, and every name read back
    # from it would keep a trailing `\r`; `--binary` keeps LF.
    if [[ "${OS:-}" == "Windows_NT" ]]; then
        jq() { command jq --binary "$@"; }
    fi

    base="${CI_LOCAL_BASE:-origin/main}"
    run_lint=1
    run_test=1
    run_check=1
    run_l2=0
    select_all=0
    dry_run=0
    show_plan=0
    verbose_plan=0
    scope_out="${BISCUIT_CI_SCOPE_OUT:-}"
    plan_out="${BISCUIT_CI_PLAN_OUT:-}"
    plan_in="${BISCUIT_CI_PLAN_IN:-}"
    constraints_dir="${BISCUIT_CI_CONSTRAINTS_DIR:-}"
    selectors=()
    smoke_flag=0
    base_given=0
    if [[ -n "${CI_LOCAL_BASE:-}" ]]; then
        base_given=1
    fi
    narrowing_flags=()
    set -- {{ args }}
    while (( $# > 0 )); do
        case "$1" in
            --lint-only) run_test=0; run_check=0; run_l2=0; narrowing_flags+=("$1") ;;
            --test-only) run_lint=0; run_check=0; run_l2=0; narrowing_flags+=("$1") ;;
            --l2) run_l2=1 ;;
            --smoke) smoke_flag=1 ;;
            --scope-out) shift; scope_out="${1:?--scope-out needs a path}"; narrowing_flags+=(--scope-out) ;;
            --scope-out=*) scope_out="${1#--scope-out=}"; narrowing_flags+=(--scope-out) ;;
            --plan-out) shift; plan_out="${1:?--plan-out needs a path}"; narrowing_flags+=(--plan-out) ;;
            --plan-out=*) plan_out="${1#--plan-out=}"; narrowing_flags+=(--plan-out) ;;
            --plan-in) shift; plan_in="${1:?--plan-in needs a path}" ;;
            --plan-in=*) plan_in="${1#--plan-in=}" ;;
            --constraints) shift; constraints_dir="${1:?--constraints needs a path}"; narrowing_flags+=(--constraints) ;;
            --constraints=*) constraints_dir="${1#--constraints=}"; narrowing_flags+=(--constraints) ;;
            --all) select_all=1 ;;
            --dry-run) dry_run=1 ;;
            --plan) show_plan=1 ;;
            -v|--verbose) verbose_plan=1 ;;
            --base) shift; base="${1:?--base needs a ref}"; base_given=1 ;;
            --base=*) base="${1#--base=}"; base_given=1 ;;
            -h|--help) just --list | grep -A1 '^\s*ci-local'; exit 0 ;;
            -*) echo "ci-local: unknown flag $1" >&2; exit 2 ;;
            *) selectors+=("$1") ;;
        esac
        shift
    done
    if (( verbose_plan == 1 && show_plan == 0 )); then
        echo "ci-local: --verbose applies to just test-evidence only." >&2
        exit 2
    fi
    if (( show_plan == 1 )); then
        echo "Working out which checks this change needs; nothing will be run." >&2
    fi
    # Every helper below runs as "${python[@]}" (see the header). An args file
    # without an interpreter is refused rather than applied to `python3`: its
    # prefix (`-3` for `py -3`) belongs to the launcher it was selected with.
    if [[ -n "${BISCUIT_CI_PYTHON:-}" ]]; then
        if [[ ! -f "${BISCUIT_CI_PYTHON}" || ! -x "${BISCUIT_CI_PYTHON}" ]]; then
            echo "ci-local: BISCUIT_CI_PYTHON '${BISCUIT_CI_PYTHON}' is not an executable file." >&2
            exit 2
        fi
        python=("${BISCUIT_CI_PYTHON}")
        python_args_file="${BISCUIT_CI_PYTHON_ARGS_FILE:-}"
        if [[ -n "${python_args_file}" ]]; then
            if [[ ! -f "${python_args_file}" || ! -r "${python_args_file}" ]]; then
                echo "ci-local: BISCUIT_CI_PYTHON_ARGS_FILE '${python_args_file}' is not a readable file." >&2
                exit 2
            fi
            # `read` fails at end of input; a nonempty `arg` left behind is a
            # final record with no terminating NUL, which is a truncated file.
            arg=""
            while IFS= read -r -d '' arg; do
                python+=("${arg}")
            done < "${python_args_file}"
            if [[ -n "${arg}" ]]; then
                echo "ci-local: BISCUIT_CI_PYTHON_ARGS_FILE '${python_args_file}' ends in a record with no terminating NUL byte; refusing a truncated interpreter prefix." >&2
                exit 2
            fi
        fi
    elif [[ -n "${BISCUIT_CI_PYTHON_ARGS_FILE:-}" ]]; then
        echo "ci-local: BISCUIT_CI_PYTHON_ARGS_FILE is set without BISCUIT_CI_PYTHON; set both or neither." >&2
        exit 2
    else
        if ! command -v python3 > /dev/null 2>&1; then
            echo "ci-local: python3 is required (the scripts/ci helpers); run 'just init'." >&2
            exit 2
        fi
        python=(python3)
    fi
    ci_repo_root="$(git rev-parse --show-toplevel 2>/dev/null || pwd -P)"
    # The planner runs with the caller's own Cargo target and wrapper, not the
    # gates' (set below): it is tooling, and the developer's warm build of it
    # is the one to reuse.
    # `env` takes its `-u` options before any assignment.
    planner_unset=()
    planner_set=()
    for variable in CARGO_TARGET_DIR RUSTC_WRAPPER; do
        if [[ -n "${!variable+set}" ]]; then
            planner_set+=("${variable}=${!variable}")
        else
            planner_unset+=(-u "${variable}")
        fi
    done
    planner() {
        env ${planner_unset[@]+"${planner_unset[@]}"} ${planner_set[@]+"${planner_set[@]}"} \
            bash "${ci_repo_root}/scripts/ci/ci-planner.sh" "$@"
    }
    # The reserved directory exists because of a rustc wrapper (see above).
    # With none in effect, the gates build in the normal target directory and
    # reuse the developer's warm build. A wrapper of any kind, or a decision
    # `kache-host.sh` cannot make, keeps the reserved one: wrapped and
    # unwrapped builds never share a target directory.
    if [[ -n "${BISCUIT_CI_TARGET_DIR:-}" ]]; then
        export CARGO_TARGET_DIR="${BISCUIT_CI_TARGET_DIR}"
    elif [[ "$(bash "${ci_repo_root}/scripts/kache-host.sh" wrapper 2>/dev/null)" == "kache-host: wrapper=none "* ]]; then
        export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${ci_repo_root}/target}"
    else
        export CARGO_TARGET_DIR="${ci_repo_root}/target/ci-local"
    fi
    export RUSTC_WRAPPER=""
    export NEXTEST_PROFILE="local-evidence"
    # Nextest resolves relative JUnit paths below the workspace target even
    # when Cargo builds into CARGO_TARGET_DIR. Tell the staging helper where
    # that report actually lives so passing cells cannot become partial.
    export BISCUIT_JUNIT_WORKSPACE_ROOT="${ci_repo_root}"
    export BISCUIT_JUNIT_TARGET_DIR="${ci_repo_root}/target"
    # The store is resolved here, at the trigger boundary, and handed to the
    # planner explicitly: the planner has no default of its own, so CI, which
    # never passes `--constraints`, cannot read it. The hook derives the
    # repository from the remote being pushed to; this preview has no push, so
    # it uses origin's URL — empty without one, which is the store root, where
    # every repository's records bind.
    constraints_dir="$("${python[@]}" scripts/ci/constraints.py directory \
        --repository "$(git remote get-url origin 2>/dev/null || true)" \
        --directory "${constraints_dir}")"

    # A standalone run (see the header) earns reuse only as the pre-push hook's
    # own validation of HEAD: that path isolates the run, binds it with a
    # capture, and records it through the shared recorder. Everything else a
    # standalone run is asked to do is smoke, and says why.
    smoke_reason=""
    if [[ -z "${BISCUIT_CI_REPORTS_OUT:-}" ]]; then
        launcher="${ci_repo_root}/.githooks/pre-push"
        if (( smoke_flag == 1 )); then
            smoke_reason="--smoke was given"
        elif (( dry_run == 1 || show_plan == 1 )); then
            smoke_reason="--dry-run and --plan run no gate"
        elif [[ -n "${plan_in}" ]]; then
            smoke_reason="a supplied plan is not the plan the push's review resolves; run without --plan-in for a reusable run"
        elif (( select_all == 1 )) || (( ${#selectors[@]} > 0 )); then
            smoke_reason="package selectors and --all replace the push's selection"
        elif (( ${#narrowing_flags[@]} > 0 )); then
            smoke_reason="${narrowing_flags[0]} changes what the push's validation would run or read"
        elif (( base_given == 1 )); then
            smoke_reason="--base (or CI_LOCAL_BASE) compares against another base than the push's review"
        elif [[ -n "$(git status --porcelain --untracked-files=normal 2>/dev/null || echo unreadable)" ]]; then
            smoke_reason="the checkout has uncommitted or untracked changes, so no commit is the tree under test"
        elif ! ci_branch="$(git symbolic-ref -q --short HEAD)"; then
            smoke_reason="HEAD is detached, so no branch scope can hold the evidence"
        elif [[ ! -f "${launcher}" ]]; then
            smoke_reason="this checkout has no pre-push launcher (.githooks/pre-push)"
        elif ! ci_remote_url="$(git remote get-url origin 2>/dev/null)"; then
            smoke_reason="the checkout has no origin remote to record the branch's evidence for"
        else
            ci_head="$(git rev-parse HEAD)"
            ci_remote_tip="$(git rev-parse -q --verify "refs/remotes/origin/${ci_branch}^{commit}" 2>/dev/null || true)"
            if [[ -z "${ci_remote_tip}" ]]; then
                ci_remote_tip="${ci_head//?/0}"
            fi
            echo "Evidence: reusable: validating ${ci_head:0:9} on ${ci_branch} exactly as its push would"
            echo "  (the pre-push hook's review, a private worktree, the reviewed plan's gates with L2, and its"
            echo "  recording and publication; pass --smoke to run the gates in this checkout instead)"
            # The update line Git hands the hook for `git push origin <branch>`.
            printf 'refs/heads/%s %s refs/heads/%s %s\n' "${ci_branch}" "${ci_head}" "${ci_branch}" "${ci_remote_tip}" \
                | env -u RUSTY_BISCUIT_PRE_PUSH_AREAS RUSTY_BISCUIT_PRE_PUSH=strict sh "${launcher}" origin "${ci_remote_url}"
            exit 0
        fi
    fi

    scope_file="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-scope.XXXXXX")"
    plan_file="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-plan.XXXXXX")"
    accepted_file="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-accepted.XXXXXX")"
    rejected_file="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-rejected.XXXXXX")"
    trap 'rm -f "${scope_file}" "${plan_file}" "${accepted_file}" "${rejected_file}"' EXIT

    # One calculation serves both documents: `--plan-out` writes the canonical
    # resolved plan the gate loop reads each package's facts and cells from,
    # while stdout is the scope projection `ci.yml` also reads. They cannot
    # disagree about what CI will run.
    scope_args=(--plan-out "${plan_file}" --constraints "${constraints_dir}")
    # `--plan` needs no legacy projection: it runs no gate, so the canonical
    # plan is both what it renders and what `--plan-out` writes.
    if (( show_plan == 1 )); then
        scope_args+=(--resolved-plan)
        plan_view="${scope_file}"
    else
        plan_view="${plan_file}"
    fi

    # `--plan` previews the plan the push's review would resolve, so it takes
    # its generation and credit from the decision the hook reads. Off `r2`
    # that decision is `legacy` without a client; on `r2` it is
    # `evidence_client.py activation` reading canonical main's authority and
    # pin, whose unreadable answer withholds credit. Generation 15 is asked of
    # the planner and the overlay only when the decision is `active`. A
    # smoke run records nothing and reuses nothing, so it needs no decision.
    preview_authority=""
    preview_credit="false"
    preview_refusal=""
    generation_args=()
    if (( show_plan == 1 )) && [[ -z "${plan_in}" ]] && [[ -f scripts/ci/evidence_client.py ]]; then
        preview_authority="$("${python[@]}" scripts/ci/evidence_client.py authority)" || preview_authority="paused"
        case "${preview_authority}" in
            notes) preview_credit="true" ;;
            r2)
                decision="$("${python[@]}" scripts/ci/evidence_client.py activation 2> /dev/null \
                    | "${python[@]}" -c 'import json, sys; d = json.load(sys.stdin); print(d["authority"], d["state"], d["reason"], d["plan_generation"], "true" if d["credit"] else "false")' \
                    2> /dev/null)" || decision=""
                read -r decided_authority decided_state decided_reason decided_generation decided_credit <<< "${decision:-}" || true
                if [[ "${decided_authority:-}" != "r2" ]]; then
                    preview_refusal="the activation decision could not be read for the r2 authority"
                elif [[ "${decided_credit}" != "true" ]]; then
                    preview_refusal="the activation decision is ${decided_state} (${decided_reason})"
                else
                    preview_credit="true"
                fi
                if [[ "${decided_authority:-}" == "r2" && "${decided_generation:-}" =~ ^1[235]$ ]]; then
                    generation_args=(--plan-generation "${decided_generation}")
                fi
                ;;
        esac
        scope_args+=(${generation_args[@]+"${generation_args[@]}"})
    fi

    merge_base=""
    if [[ -n "${plan_in}" ]]; then
        # A fed plan IS the selection. Its cells already carry the evidence the
        # caller verified, so the planner's selection never runs here: the
        # legacy shape the gate loop reads is `project`ed from the plan, which
        # validates it and reads nothing from the checkout.
        if (( select_all == 1 )) || (( ${#selectors[@]} > 0 )); then
            echo "ci-local: --plan-in runs the given plan; it cannot be combined with --all or package selectors." >&2
            exit 2
        fi
        if [[ ! -s "${plan_in}" ]]; then
            echo "ci-local: the plan at '${plan_in}' (--plan-in / BISCUIT_CI_PLAN_IN) is missing or empty." >&2
            exit 2
        fi
        cp "${plan_in}" "${plan_file}"
        if ! planner carried project --plan "${plan_file}" > "${scope_file}"; then
            echo "ci-local: the plan at '${plan_in}' (--plan-in / BISCUIT_CI_PLAN_IN) is not a valid resolved plan." >&2
            exit 2
        fi
        plan_view="${plan_file}"
        echo
        echo "Plan supplied by the caller: ${plan_in}"
    elif (( select_all == 1 )) || (( ${#selectors[@]} > 0 )); then
        planner calc select "${scope_args[@]}" --all > "${scope_file}"
    else
        # On `r2` a pushed commit has one stored list of tests, so a preview
        # of exactly that commit shows it. Anything else has no list yet: one
        # is computed here, and the preview says so.
        stored_list=0
        if (( show_plan == 1 && base_given == 0 )) && [[ "${preview_authority}" == "r2" ]]; then
            head_sha="$(git rev-parse HEAD)"
            echo
            if [[ -n "$(git status --porcelain --untracked-files=normal 2>/dev/null || echo unreadable)" ]]; then
                echo "This checkout has uncommitted work, so its list of tests is computed here."
            else
                list_errors="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-list.XXXXXX")"
                list_status=0
                "${python[@]}" scripts/ci/evidence_client.py exec -- plan fetch --commit "${head_sha}" --out "${plan_file}" \
                    > /dev/null 2> "${list_errors}" || list_status=$?
                if (( list_status == 0 )) && planner carried project --plan "${plan_file}" > "${scope_file}" 2> "${list_errors}"; then
                    merge_base="$(jq -r '.base' "${plan_file}")"
                fi
                if [[ -n "${merge_base}" && -n "${merge_base//0/}" ]] && git cat-file -e "${merge_base}^{commit}" 2> /dev/null; then
                    stored_list=1
                    echo "This is the stored list of tests of ${head_sha:0:9}, compared with ${merge_base:0:9}."
                elif (( list_status == 7 )); then
                    echo "No list of tests is stored for ${head_sha:0:9} yet, so one is computed here. Pushing the commit stores it."
                else
                    echo "ci-local: warning: the stored list of tests of ${head_sha:0:9} could not be read or used, so one is computed here." >&2
                    sed 's/^/  /' "${list_errors}" >&2
                fi
                rm -f "${list_errors}"
            fi
        fi
        if (( stored_list == 0 )) && ! merge_base="$(git merge-base "${base}" HEAD 2>/dev/null)"; then
            echo "ci-local: cannot resolve base ref '${base}' (set --base or CI_LOCAL_BASE)." >&2
            exit 2
        fi
        # One diff, two lists. `--name-status` is what separates a deletion
        # from a path that is merely absent, and `diff_scope.py` renders the
        # stream as `--deleted <path>... -- <changed path>...` so the change
        # inventory carries that identity. Untracked files are changed paths
        # no diff reports and are never deletions, so they ride along as the
        # parser's positional arguments — NUL-delimited the whole way, which
        # the old word-split list was not.
        untracked=()
        while IFS= read -r -d '' path; do
            untracked+=("${path}")
        done < <(git ls-files --others --exclude-standard -z)
        diff_arguments="$(mktemp)"
        git diff --name-status -z "${merge_base}" \
            | "${python[@]}" scripts/ci/diff_scope.py ${untracked[@]+"${untracked[@]}"} > "${diff_arguments}"
        path_args=()
        while IFS= read -r -d '' argument; do
            path_args+=("${argument}")
        done < "${diff_arguments}"
        rm -f "${diff_arguments}"
        # The tail is `--deleted <path>` and `--renamed-from <path>` pairs,
        # then `--`, then the changed paths; stepping the pairs finds the
        # separator without assuming any path's spelling.
        separator=0
        while (( separator < ${#path_args[@]} )) && [[ "${path_args[separator]}" == "--deleted" || "${path_args[separator]}" == "--renamed-from" ]]; do
            separator=$(( separator + 2 ))
        done
        changed_count=$(( ${#path_args[@]} - separator - 1 ))
        if (( changed_count == 0 )); then
            if (( show_plan == 1 )); then
                echo "Nothing differs from ${base} (${merge_base:0:9}), so there is nothing to test."
                echo "To list every package in the repository instead, changed or not: just test-evidence --all"
            else
                echo "ci-local: no changes relative to ${base} (${merge_base:0:9}); nothing to gate."
            fi
            exit 0
        fi
        # The revision pair is part of the plan: a receipt records the head it
        # tested, and a reviewer reconciles the plan against the outgoing work.
        scope_args+=(--base "${merge_base}" --head "$(git rev-parse HEAD)")
        # Every environment is listed, as in the list a push stores.
        # The push's review plans a branch as a pull request (an open one, or
        # the provisional one against main), and the bound overlay below
        # refuses a plan whose event is not its context's.
        if (( show_plan == 1 )); then
            scope_args+=(--event pull_request --all-environments)
        fi
        if (( stored_list == 0 )); then
            planner calc select "${scope_args[@]}" "${path_args[@]}" > "${scope_file}"
        fi
        echo
        if (( stored_list == 0 )); then
            echo "Changed vs ${base} (${merge_base:0:9}): ${changed_count} file(s)"
        fi
    fi

    # `--plan` resolves published evidence first, so a reviewer sees the cells
    # that are already satisfied rather than the cells that would run without
    # them. The verified evidence is overlaid on the plan just resolved — the
    # same operation CI performs on a carried receipt — rather than
    # re-selecting: `apply` reads the stored selection and no checkout.
    # An ordinary working-tree run does not consume evidence: its tree is not
    # necessarily any committed head's, so nothing can be verified against it.
    # The run that does consume evidence is the one fed a plan (`--plan-in`),
    # whose caller — the hook — verified and overlaid the evidence already, so
    # `merge_base` is empty and this block is skipped for it. The verifier
    # follows the evidence authority read above: `notes` is
    # `local_evidence.py` and the historical accepted-cell overlay; `paused`
    # or a withheld credit reuses nothing. On `r2` the overlay is BOUND, as
    # the scope job's is: `evidence-client verify --output json`'s whole
    # decision, read at this branch's results and `main`'s, goes to `apply --verification` with this
    # preview's own planning context, and the planner reuses a cell only when
    # that decision is for this selection's bytes, this context's head and
    # tree, that scope, and every cell in order. A verifier or binding
    # that fails leaves the pristine plan in place, reuses nothing, and says
    # why.
    # `--all` and named packages have no diff, so their results are looked up
    # over the branch's own commits, or on `main` over the last merge's: that
    # range holds the pull request's local evidence. The bound `r2` overlay
    # needs a planning context only a diff has.
    evidence_base="${merge_base}"
    if (( show_plan == 1 )) && [[ -z "${merge_base}" && -z "${plan_in}" && "${preview_authority}" == "notes" ]]; then
        evidence_base="$(git merge-base "${base}" HEAD 2>/dev/null || true)"
        if [[ "${evidence_base}" == "$(git rev-parse HEAD)" ]]; then
            evidence_base="$(git rev-parse -q --verify HEAD^1 || true)"
        fi
    fi
    if (( show_plan == 1 )) && [[ -n "${evidence_base}" ]] && [[ -n "${preview_authority}" ]]; then
        head_sha="$(git rev-parse HEAD)"
        verifier=()
        bound=0
        case "${preview_authority}" in
            notes)
                if [[ -f scripts/ci/local_evidence.py ]]; then
                    verifier=("${python[@]}" scripts/ci/local_evidence.py verify --cells)
                fi
                ;;
            r2)
                if [[ "${preview_credit}" == "true" ]]; then
                    bound=1
                else
                    echo "ci-local: evidence credit is withheld (${preview_refusal}); the preview reuses no evidence." >&2
                fi
                ;;
            *) echo "ci-local: evidence authority is ${preview_authority}; the preview reuses no evidence." >&2 ;;
        esac
        if (( bound == 1 )); then
            verify_errors="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-verify.XXXXXX")"
            context_file="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-context.XXXXXX")"
            decision_file="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-decision.XXXXXX")"
            applied_plan="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-applied.XXXXXX")"
            applied_view="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-view.XXXXXX")"
            # The context is the receiver's own: the request this preview
            # planned, the repository's GitHub ID (the planner refuses any
            # other), and main as its integration branch, as the hook's
            # provisional review keys it. Nothing in it comes from the
            # decision it will be checked against.
            failure=""
            step_status=0
            verify_scope=()
            branch_ref="$(git symbolic-ref -q HEAD || true)"
            if [[ -n "${branch_ref}" && "${branch_ref}" != "refs/heads/main" ]]; then
                verify_scope=(--branch "${branch_ref}")
            fi
            planner calc context --context-out "${context_file}" \
                --repository-id 1131837348 --integration-ref refs/heads/main \
                ${generation_args[@]+"${generation_args[@]}"} --event pull_request --all-environments \
                --base "${merge_base}" --head "${head_sha}" "${path_args[@]}" \
                > /dev/null 2> "${verify_errors}" || step_status=$?
            if (( step_status != 0 )); then
                failure="the planning context could not be written (exit ${step_status})"
            else
                "${python[@]}" scripts/ci/evidence_client.py exec -- verify --plan "${plan_file}" \
                    --base "${merge_base}" --head "${head_sha}" --repo "${ci_repo_root}" ${verify_scope[@]+"${verify_scope[@]}"} --output json \
                    > "${decision_file}" 2> "${verify_errors}" || step_status=$?
                if (( step_status != 0 )); then
                    failure="evidence verification failed (exit ${step_status})"
                else
                    # A branch's scope is spelled as a digest only the client makes.
                    applied_scope="main"
                    if (( ${#verify_scope[@]} > 0 )); then
                        applied_scope="$(jq -r '.scope' "${decision_file}")"
                    fi
                    planner calc apply --selection "${plan_file}" --context "${context_file}" \
                        --verification "${decision_file}" --scope "${applied_scope}" \
                        ${generation_args[@]+"${generation_args[@]}"} \
                        --resolved-plan --plan-out "${applied_plan}" > "${applied_view}" 2> "${verify_errors}" \
                        || step_status=$?
                    if (( step_status != 0 )); then
                        failure="the planner refused the verification (exit ${step_status})"
                    fi
                fi
            fi
            if [[ -z "${failure}" ]]; then
                mv "${applied_plan}" "${plan_file}"
                mv "${applied_view}" "${scope_file}"
            else
                echo "ci-local: warning: ${failure}; the preview reuses no evidence." >&2
                sed 's/^/  /' "${verify_errors}" >&2
            fi
            rm -f "${verify_errors}" "${context_file}" "${decision_file}" "${applied_plan}" "${applied_view}"
        elif (( ${#verifier[@]} > 0 )); then
            verify_errors="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-verify.XXXXXX")"
            verify_status=0
            "${verifier[@]}" --plan "${plan_view}" --base "${evidence_base}" --head "${head_sha}" \
                --rejections "${rejected_file}" > "${accepted_file}" 2> "${verify_errors}" || verify_status=$?
            if (( verify_status == 0 )); then
                planner calc apply --selection "${plan_file}" \
                    --accepted-cells "${accepted_file}" \
                    --evidence-rejections "${rejected_file}" \
                    ${generation_args[@]+"${generation_args[@]}"} \
                    --resolved-plan --plan-out "${plan_file}" > "${scope_file}"
            else
                echo "ci-local: warning: evidence verification failed (exit ${verify_status}); the preview reuses no evidence." >&2
                sed 's/^/  /' "${verify_errors}" >&2
            fi
            rm -f "${verify_errors}"
        fi
    fi

    # Resolve explicit selectors (package names or area directories) against
    # the workspace the same way `just test <selector>` does.
    if (( ${#selectors[@]} > 0 )); then
        workspace_root="$(git rev-parse --show-toplevel)"
        selected=""
        while IFS=$'\t' read -r package manifest_path; do
            relative_manifest="${manifest_path#"${workspace_root}/"}"
            package_area="${relative_manifest%/Cargo.toml}"
            for selector in "${selectors[@]}"; do
                selector="${selector%,}"
                if [[ "${package}" == "${selector}" || "${package_area}" == "${selector}" || "${package_area}" == "${selector}/"* ]]; then
                    selected+="${package}"$'\n'
                    break
                fi
            done
        done < <(cargo metadata --no-deps --format-version 1 \
            | jq -r '.workspace_members as $m | .packages[] | select(.id as $id | $m | index($id)) | [.name, .manifest_path] | @tsv')
        if [[ -z "${selected}" ]]; then
            echo "ci-local: no workspace packages matched: ${selectors[*]}" >&2
            exit 1
        fi
        packages="$(sort -u <<< "${selected}" | sed '/^$/d')"
    else
        packages="$(jq -r '.packages[]' "${scope_file}")"
    fi

    # Counted and read without a process per fact: each one is a fork and a
    # program start, which costs tens of milliseconds under Git Bash on
    # native Windows.
    count=0
    while IFS= read -r listed; do
        if [[ -n "${listed}" ]]; then
            count=$(( count + 1 ))
        fi
    done <<< "${packages}"
    scope_facts="$(jq -r '.full_scope, .change_class, (.full_scope_gates | join(","))' "${scope_file}")"
    scope_fact=()
    while IFS= read -r line; do
        scope_fact+=("${line}")
    done <<< "${scope_facts}"
    full_scope="${scope_fact[0]:-}"
    change_class="${scope_fact[1]:-}"
    full_gates="${scope_fact[2]:-}"
    if [[ -n "${scope_out}" ]]; then
        cp "${scope_file}" "${scope_out}"
    fi
    if [[ -n "${plan_out}" ]]; then
        cp "${plan_view}" "${plan_out}"
    fi

    if (( show_plan == 1 )); then
        # The report is `scripts/ci/evidence_report.py` rather than `ci-plan`,
        # because this view may not depend on a binary that `--plan` is not
        # allowed to build.
        echo
        report_args=()
        if (( ${#selectors[@]} > 0 )); then
            while IFS= read -r listed; do
                report_args+=(--package "${listed}")
            done <<< "${packages}"
        fi
        "${python[@]}" scripts/ci/evidence_report.py show --plan "${plan_view}" ${report_args[@]+"${report_args[@]}"}
        if [[ -z "${merge_base}" && -z "${plan_in}" ]]; then
            echo "Results saved before the last merge are not looked up here, so an older pass can show as not tested."
        fi

        # The detailed surface is `ci-plan`, a TerminalRenderable Table/Prose
        # renderer. It is a `local-tools` bin rather than something `--plan`
        # compiles on demand: a pre-trigger review must not start a build.
        # Without the prebuilt binary the same cells render as plain lines.
        echo
        plan_bin="${BISCUIT_CI_PLAN_BIN:-target/release/ci-plan}"
        if (( verbose_plan == 0 )); then
            echo "Use --verbose (-v) for more detail."
        elif [[ -x "${plan_bin}" ]] && "${plan_bin}" "${plan_view}"; then
            :
        else
            # The same change inventory the renderer and `ci-reporting` show,
            # read from the same plan field so the three cannot disagree about
            # what changed (spec section 7).
            echo
            jq -r '.change_inventory as $i
                | if ($i.diff_available // false) | not then
                    "Change inventory: no diff was consulted — \($i.reason // "the plan recorded no reason")"
                  else
                    "Change inventory: \($i.counts.total // 0) changed path(s)",
                    ($i.paths // {} | to_entries[] | select(.value | length > 0)
                      | "  \(.key) (\(.value | length)) — \(.value | join(", "))")
                  end' "${plan_view}"
            # Parity with `ci-plan`'s `guard_intent`: the guard's intent comes
            # from the ubuntu-latest lint cells that carry it, the same cells
            # CI dispatches. It describes the plan, never a scan result. Only
            # an omitted `companions` array defaults; the planner admitted the
            # rest.
            echo
            jq -r '[.cells[] | select(.gate == "lint" and .environment == "ubuntu-latest")
                    | select(any((.companions // [])[]; .name == "archive-path-guard"))] as $guarded
                | if any($guarded[]; .execution == "execute") then
                    "Archive-path guard — full-tree scan of the eligible corpus planned."
                  elif any($guarded[]; .state == "prohibited") then
                    "Archive-path guard — full-tree scan prohibited."
                  else
                    "Archive-path guard — no guard execution planned."
                  end' "${plan_view}"
            echo
            echo "Resolved plan (cell / execution / origin / state)"
            echo "------------------------------------------------"
            jq -r '.cells[] | [(.companions // [])[] | select(.maintenance != null) | .name] as $checks
                | "  \(.package)/\(.environment)/\(.gate)  \(.execution)  \(.origin)  \(.state)  — \(.selection_reason)"
                  + (if ($checks | length) > 0 then "  [checks: \($checks | join(", "))\(if .companions_only == true then "; no Cargo work" else "" end)]" else "" end)' "${plan_view}"
            if [[ "$(jq -r '(.evidence_rejections // []) | length' "${plan_view}")" != "0" ]]; then
                echo
                echo "Rejected evidence"
                jq -r '(.evidence_rejections // [])[] | "  ✗ \(.)"' "${plan_view}"
            fi
        fi
        # A ban on an environment the push would not start is shown, not enforced,
        # and nothing is narrowed there: the merge that starts it runs whole suites.
        jq --arg pushed "${merge_base}" 'if $pushed == "" then . else
              ([.environments[] | select((.events // ["pull_request"]) | index("pull_request")) | .name]) as $started
              | .cells |= map(select(.environment as $name | $started | index($name)))
              | .prohibited_cells |= map(select(split("/")[1] as $name | $started | index($name)))
              | if .reductions then .reductions |= map(select(.environment as $name | $started | index($name))) else . end
            end' "${plan_view}" > "${accepted_file}"
        plan_view="${accepted_file}"
        # A lint whose Clippy a recorded run satisfied, and what is left of it.
        # After either renderer, as below.
        lint_credits="$(jq -r '.cells[] | select(.gate == "lint" and .clippy_evidence)
            | "  \(.package)/\(.environment): Clippy already passed (\(.clippy_evidence.origin // .origin)); still to run: \([.companions[].name] | join(", "))"' "${plan_view}")"
        if [[ -n "${lint_credits}" ]]; then
            echo
            echo "Lint partly satisfied by a recorded run"
            printf '%s\n' "${lint_credits}"
        fi
        # What a test-only change leaves out, after either renderer: neither
        # has a row for a tier with no cell.
        if [[ "$(jq -r '(.reductions // []) | length' "${plan_view}")" != "0" ]]; then
            echo
            echo "Work narrowed for this change"
            jq -r '(.reductions // []) as $reductions
                | .packages[] | .package as $package
                | [$reductions[] | select(.package == $package)] | select(length > 0)
                | "  \($package)",
                  (group_by([.gate, .state, .reasons])[]
                    | "    \(.[0].gate) \(.[0].state) on \(map(.environment) | join(", ")): \(.[0].reasons | join("; "))")' "${plan_view}"
        fi
        prohibited="$(jq -r '.prohibited_cells | length' "${plan_view}")"
        if [[ "${prohibited}" != "0" ]]; then
            echo
            echo "Constraint store: ${constraints_dir}"
            echo -e "{{ red }}${prohibited} cell(s) are prohibited by a recorded execution constraint and have no qualifying evidence:{{ reset }}"
            jq -r '.prohibited_cells[] | "  ⛔ \(.)"' "${plan_view}"
            jq -r '[.cells[] | select(.state == "prohibited") | .prohibition] | unique[] | "     \(.reason) (set by \(.owner), expires \(.expiry))"' "${plan_view}"
            echo
            echo "Triggering CI now would violate that constraint. Reuse qualifying evidence for those cells, or withdraw the constraint." >&2
            exit 1
        fi
        exit 0
    fi

    echo "CI scope: ${count} package(s) (class=${change_class}, full_scope=${full_scope}${full_gates:+ for ${full_gates}})"
    # An affirmative scheduling decision, never a warning: the change reached no
    # gating package, so the run names what it did change and says the gates it
    # is not running are the ones nothing required (spec section 7).
    if (( count == 0 )) && [[ -s "${plan_view}" ]]; then
        jq -r '(.change_inventory.paths // {}) | to_entries[] | select(.value | length > 0)
            | "Changed  : \(.key) (\(.value | length)) — \(.value | join(", "))"' "${plan_view}"
        echo "No package test is required: the resolved plan schedules no package cell."
    fi
    echo "Gates   : $([[ ${run_lint} == 1 ]] && printf 'lint ')$([[ ${run_check} == 1 ]] && printf 'check ')$([[ ${run_test} == 1 ]] && printf 'L1 ')$([[ ${run_l2} == 1 ]] && printf 'L2')"
    if [[ -n "${smoke_reason}" ]]; then
        echo "Evidence: none (smoke): ${smoke_reason}; this run reads this checkout and records nothing"
    fi
    echo "------------------------------------------------"
    if (( dry_run == 1 )); then
        while IFS= read -r package; do
            [[ -n "${package}" ]] || continue
            test_args="$(jq -r --arg p "${package}" '.packages[] | select(.package == $p) | .test_args // ""' "${plan_file}")"
            echo "  ${package}${test_args:+  (test: ${test_args})}"
        done <<< "${packages}"
        exit 0
    fi

    passed=()
    failed=()
    SECONDS=0

    # Per-gate reports for the validation receipt (spec section 3). The canonical
    # tier recipes already stage a JUnit report and a manifest record per
    # invocation; pointing them at a directory this run owns is what makes the
    # manifest describe THIS run. The default staging path accumulates across
    # runs locally — publishing from it would credit a passing cell to a tree
    # that never ran it.
    reports_dir="${BISCUIT_CI_REPORTS_OUT:-}"
    if [[ -z "${reports_dir}" ]]; then
        reports_dir="$(mktemp -d "${TMPDIR:-/tmp}/biscuit-ci-local-reports.XXXXXX")"
        trap 'rm -f "${scope_file}" "${plan_file}" "${accepted_file}" "${rejected_file}"; rm -rf "${reports_dir}"' EXIT
    fi
    mkdir -p "${reports_dir}"
    rm -f \
        "${reports_dir}/manifest.jsonl" \
        "${reports_dir}/gate-backends.jsonl" \
        "${reports_dir}/backend-executions.jsonl" \
        "${reports_dir}/isolation-burn-down.jsonl" \
        "${reports_dir}/spawn-site-burn-down.jsonl"
    export BISCUIT_JUNIT_STAGE_DIR="${reports_dir}"
    rm -f "${reports_dir}/interrupted"
    # Just may normalize a recipe's exit status; the marker preserves the
    # incomplete-run decision across the outer recipe and hook processes.
    stage_public_listing() {
        local tier="$1" package="$2" out
        shift 2
        if [[ "${BISCUIT_CI_STAGE_PUBLIC_PROOF:-}" != "1" || ! "${package}" =~ ^[a-zA-Z0-9_-]+$ ]]; then
            return 0
        fi
        out="${reports_dir}/public-listings/${tier}/${package}.json"
        mkdir -p "$(dirname "${out}")" || return 0
        if ! BISCUIT_CI_ENVIRONMENT="${local_environment}" BISCUIT_CI_EXPECTED_OUTPUT="${out}" \
            just _expected_manifest "${tier}" "${package}" "$@"; then
            rm -f "${out}"
            echo "ci-local: no public listing for ${package}/${tier}; private test reports are retained." >&2
        fi
    }

    # Whether this host has a test for each of a narrowed cell's `selectors`,
    # asked before the run. nextest is content when any one part of the filter
    # matches, so a renamed test would go unrun beside a passing one, and the
    # hook records a pass from its report alone. A refused cell is not run, so
    # it leaves no report to record. The caller sets the environment its gate
    # runs under, `BISCUIT_TEST_SELECTORS` included.
    selectors_match() {
        local tier="$1" package="$2" listing status=0
        shift 2
        [[ -n "${BISCUIT_TEST_SELECTORS:-}" && "${BISCUIT_TEST_SELECTORS}" != "[]" ]] || return 0
        listing="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-listing.XXXXXX")"
        # The listing this cell's proof already staged is the same one.
        { cp "${reports_dir}/public-listings/${tier}/${package}.json" "${listing}" 2> /dev/null \
            || BISCUIT_CI_ENVIRONMENT="${local_environment}" BISCUIT_CI_EXPECTED_OUTPUT="${listing}" \
                just _expected_manifest "${tier}" "${package}" "$@"; } \
            && "${python[@]}" scripts/ci/completion.py selectors --package "${package}" --expected-manifest "${listing}" \
                --selectors "${BISCUIT_TEST_SELECTORS}" || status=$?
        rm -f "${listing}"
        return "${status}"
    }

    abort_if_interrupted() {
        local status="$1"
        # Tier recipes may fold TERM's status into 1 after recording the raw
        # child status. Preserve that interruption decision from the manifest.
        if (( status < 128 )) && [[ -s "${reports_dir}/manifest.jsonl" ]]; then
            if ! status="$(jq -r -s '[.[] | .exit_code // 0 | select(. >= 128)] | max // 0' "${reports_dir}/manifest.jsonl")"; then
                printf '%s\n' "unreadable manifest" > "${reports_dir}/interrupted"
                echo "ci-local: cannot establish run completion from the staged manifest; validation publication is withheld." >&2
                exit 1
            fi
        fi
        if (( status >= 128 )); then
            printf '%s\n' "${status}" > "${reports_dir}/interrupted"
            echo "ci-local: interrupted; later gates and validation publication are skipped." >&2
            exit "${status}"
        fi
    }
    trap 'abort_if_interrupted 130' INT
    trap 'abort_if_interrupted 143' TERM
    trap 'abort_if_interrupted 129' HUP


    # The host's environment names which of a plan's cells are this run's; a
    # fed plan needs it for every tier, `--l2` for the backend proof, and the
    # build-key report below reads it whenever the host can answer. Detection is
    # best-effort for that report and required for the other two, so a host
    # without sniff keeps working and only loses the report.
    local_environment=""
    if command -v sniff > /dev/null 2>&1 && command -v jq > /dev/null 2>&1 \
        && os_json="$(sniff os --json 2>/dev/null)"; then
        case "$(jq -r '.os_type // ""' <<<"${os_json}" 2>/dev/null)" in
            MacOS) local_environment="macos-latest" ;;
            Windows) local_environment="windows-latest" ;;
            Linux)
                if [[ "$(jq -r '.kernel' <<<"${os_json}" | tr '[:upper:]' '[:lower:]')" == *microsoft* ]]; then
                    local_environment="wsl2-ubuntu"
                else
                    local_environment="ubuntu-latest"
                fi
                ;;
        esac
    fi
    if (( run_l2 == 1 )) || [[ -n "${plan_in}" ]]; then
        if ! command -v sniff > /dev/null 2>&1 || ! command -v jq > /dev/null 2>&1; then
            echo "ci-local: --l2 and --plan-in require sniff and jq; run 'just init'." >&2
            exit 2
        fi
        if [[ -z "${local_environment}" ]]; then
            echo "ci-local: unsupported host reported by sniff." >&2
            exit 2
        fi
    fi
    # Which of a plan's cells this host runs, for every `jq` below. `runs` is
    # an executing cell, or one reused from a failure. `stands_in` is the one
    # cell of another environment a host runs, and only under a plan that gives
    # it to one environment (before version 14): a `test-input` L1 cell, whose
    # question does not depend on the OS, where this host has no L1 tests of
    # its own for the package. `scripts/ci-push/capture.rs` binds the same
    # cells.
    input_tests_run_once="$(jq -r '(.schema_version // 0) < 14' "${plan_file}" 2>/dev/null || true)"
    plan_defs='
        def narrowed: (.test_filter // "") != "";
        def kind: .filter_kind // "test-input";
        def runs: .execution == "execute" or (.execution == "reuse" and .evidence.outcome == "fail");
        def own_l1($all; $e): . as $c | first($all[] | select(.package == $c.package and .gate == "L1" and .environment == $e)) // null;
        def stands_in($all; $e): '"${input_tests_run_once:-false}"' and narrowed and .gate == "L1" and .environment != $e and kind == "test-input"
            and .execution == "execute" and (own_l1($all; $e) | . == null or .companions_only == true);'
    # A fed plan's local bans, rechecked (see the header) on exactly the work
    # the loop below will run on this host: the cells it runs or reruns here and the
    # narrowed L1 cells this host stands in for. Each becomes an executing cell of this host's environment, so a
    # constraint on this environment (and gate) binds it. A detached worktree
    # names no branch, and a record bound to a branch then applies.
    if [[ -n "${plan_in}" ]]; then
        local_work="$(mktemp "${TMPDIR:-/tmp}/biscuit-ci-local-work.XXXXXX")"
        jq --arg e "${local_environment}" --argjson lint "${run_lint}" --argjson check "${run_check}" --argjson test "${run_test}" --argjson l2 "${run_l2}" "${plan_defs}"'
            .cells as $all | {cells: (
              [.cells[]
                 | select(((.gate == "lint" and $lint == 1) or (.gate == "check" and $check == 1)
                           or (.gate == "L1" and $test == 1) or (.gate == "L2" and $l2 == 1))
                     and ((.environment == $e and runs) or stands_in($all; $e)))
                 | {environment: $e, gate, execution: "execute"}]
              | unique)}' "${plan_file}" > "${local_work}"
        ban_branch=()
        if current_branch="$(git symbolic-ref -q --short HEAD 2>/dev/null)"; then
            ban_branch=(--branch "${current_branch}")
        fi
        ban_status=0
        "${python[@]}" scripts/ci/constraints.py check --directory "${constraints_dir}" \
            --repository "$(git remote get-url origin 2>/dev/null || true)" \
            ${ban_branch[@]+"${ban_branch[@]}"} --plan "${local_work}" || ban_status=$?
        rm -f "${local_work}"
        if (( ban_status != 0 )); then
            echo "ci-local: the supplied plan would run work on ${local_environment} that a recorded execution constraint forbids; nothing was run." >&2
            exit 1
        fi
    fi

    # The capture's command and companion records (see the header), written
    # only for a hook run that stages public proof of a fed plan. Its lint
    # builds as CI's lint job does, with `-D warnings` in RUSTFLAGS (the
    # evidence client's `LINT_FLAGS`), so the recorded build is the planned one.
    proof_staging=0
    lint_staging=0
    lint_rustflags="${RUSTFLAGS:-}"
    if [[ "${BISCUIT_CI_STAGE_PUBLIC_PROOF:-}" =~ ^(1|commands)$ && -n "${BISCUIT_CI_REPORTS_OUT:-}" && -n "${plan_in}" ]]; then
        [[ "${BISCUIT_CI_STAGE_PUBLIC_PROOF}" == "1" ]] && proof_staging=1
        lint_staging=1
        lint_rustflags="${RUSTFLAGS:+${RUSTFLAGS} }-D warnings"
    fi
    # The planned companion suites of this host's `<package>/<gate>` cell,
    # run by the runner CI's jobs use from the records the plan carries on the
    # cell, with CI's hard-fail declarations so a
    # suite that cannot find a tool fails rather than skipping green. A suite
    # that does not pass here is reported and leaves the cell unproved (its
    # proof records the failed activity); it is not a gate failure, because a
    # missing local tool is not a failure CI would see. The archive-path guard
    # and maintenance attachments run on their own below. `--install-node`
    # installs the pnpm workspace in
    # this checkout first when a selected suite needs Node: the hook's private
    # worktree starts with no `node_modules`, and the author's installation in
    # their own checkout cannot reach it. Only a bound capture
    # (`BISCUIT_CI_RUN_ID`) is known to run in that worktree; a run whose
    # worktree could not be materialized runs in the author's checkout, which
    # is never installed into.
    run_companions() {
        local gate="$1" package="$2" suites out
        local -a install=()
        (( proof_staging == 1 )) || { (( lint_staging == 1 )) && [[ "${gate}" == "lint" ]]; } || return 0
        [[ -n "${BISCUIT_CI_RUN_ID:-}" ]] && install=(--install-node)
        suites="$(jq -c --arg p "${package}" --arg e "${local_environment}" --arg g "${gate}" '[.cells[]
            | select(.package == $p and .environment == $e and .gate == $g)
            | (.companions // [])[] | select(.maintenance == null) | .name | select(. != "archive-path-guard")] | unique' "${plan_file}")"
        [[ "${suites}" != "[]" ]] || return 0
        out="${reports_dir}/companions/${package}-${gate}.json"
        mkdir -p "$(dirname "${out}")"
        if BISCUIT_FRONTEND_REQUIRED=1 BISCUIT_REQUIRE_CARGO=1 BISCUIT_REQUIRE_JUST=1 BISCUIT_REQUIRE_JQ=1 BISCUIT_REQUIRE_BASH=1 \
            "${python[@]}" scripts/ci/companion_suites.py --suites "${suites}" --environment "${local_environment}" \
            --gate "${gate}" --plan "${plan_file}" --package "${package}" ${install[@]+"${install[@]}"} --out "${out}"; then
            passed+=("companions ${package}/${gate} (recorded with the cell's proof)")
        else
            abort_if_interrupted "$?"
            echo "ci-local: companion suite(s) of ${package}/${local_environment}/${gate} did not all pass here; the cell stays unproved and runs in CI." >&2
        fi
    }
    # The status, completion record, and argv of a lint or check this host
    # ran, for the hook to record as a command observation of its capture
    # session (`BISCUIT_CI_RUN_ID`). A companion suite that
    # did not pass here is left out of a lint's completion record, so CI runs
    # it; a check whose suites did not all pass is not recorded at all, since
    # a local tool gap must not publish a failure.
    record_command() {
        local gate="$1" package="$2" result="$3" argv="$4" dir companions cell="$2/${local_environment}/$1"
        local -a command_only=()
        [[ -n "${BISCUIT_CI_RUN_ID:-}" ]] || return 0
        if [[ "${gate}" == "lint" ]]; then
            (( lint_staging == 1 )) || return 0
            [[ "$(jq -r --arg p "${package}" --arg e "${local_environment}" 'any(.cells[];
                .package == $p and .gate == "lint" and .environment == $e and .execution == "execute"
                and .companions_only != true)' "${plan_file}")" == "true" ]] || return 0
            command_only=(--command-only)
        else
            (( proof_staging == 1 )) || return 0
        fi
        dir="${reports_dir}/commands/${package}-${gate}"
        companions="${reports_dir}/companions/${package}-${gate}.json"
        mkdir -p "${dir}"
        jq -n --arg package "${package}" --arg job "${gate}" --arg environment "${local_environment}" --arg result "${result}" \
            --argjson dependents "$(jq -c --arg p "${package}" --arg e "${local_environment}" --arg g "${gate}" \
                'first(.cells[] | select(.package == $p and .environment == $e and .gate == $g) | .dependents // []) // []' "${plan_file}")" \
            '{package: $package, job: $job, environment: $environment, result: $result}
             + (if $job == "check" then {dependents: ($dependents | sort)} else {} end)' > "${dir}/status.json"
        printf '%s\n' "${argv}" > "${dir}/argv.json"
        [[ "${result}" == "success" ]] || return 0
        if ! "${python[@]}" scripts/ci/completion.py --plan "${plan_file}" --cell "${cell}" \
            ${command_only[@]+"${command_only[@]}"} --artifacts "${reports_dir}" --companions "${companions}" --run "${BISCUIT_CI_RUN_ID}" --attempt 1 \
            --out "${dir}/completion.json"; then
            echo "ci-local: ${package}/${local_environment}/${gate} is not recorded: its completion was not certified." >&2
            rm -rf "${dir}"
        fi
    }

    # The maintenance attachments of this host's executing `<package>/<gate>`
    # cell (see the header), staged where the gates stage their reports. Call
    # it after the cell's Cargo component, if any: a cell that has one is then
    # complete, and a proof-staging run gives it its one combined verdict.
    # Only a cell whose whole work is its attachments is judged by
    # `completion.py` outside proof staging; elsewhere the attachments' own
    # result decides, because the other components' inputs (a public listing,
    # ordinary companions) exist only under proof staging.
    run_maintenance() {
        local gate="$1" package="$2" facts checks component ordinary label status=0 results verdict
        [[ -n "${local_environment}" ]] || return 0
        facts="$(jq -r --arg p "${package}" --arg e "${local_environment}" --arg g "${gate}" '
            first(.cells[] | select(.package == $p and .environment == $e and .gate == $g
                and (.execution == "execute" or (.execution == "reuse" and .evidence.outcome == "fail")))) // null
            | if . == null then empty else
                ([(.companions // [])[] | select(.maintenance != null) | .name] | tojson),
                (if .companions_only == true then "none" elif (.test_filter // "") != "" then "narrowed" else "Cargo" end),
                ([(.companions // [])[] | select(.maintenance == null)] | length)
              end' "${plan_file}")"
        [[ -n "${facts}" ]] || return 0
        { read -r checks; read -r component; read -r ordinary; } <<< "${facts}"
        [[ "${checks}" != "[]" ]] || return 0
        label="${package}/${local_environment}/${gate}"
        verdict="${reports_dir}/completions/${package}-${gate}.json"
        results="${reports_dir}/companions/${gate}/${package}/companions.json"
        rm -f "${results}" "${verdict}"
        "${python[@]}" scripts/ci/companion_suites.py --suites "${checks}" --environment "${local_environment}" \
            --gate "${gate}" --plan "${plan_file}" --package "${package}" --stage "${reports_dir}" || status=$?
        if (( status != 0 )); then
            abort_if_interrupted "${status}"
        fi
        checks="$(jq -r 'join(", ")' <<< "${checks}")"
        if [[ "${component}" == "none" && "${ordinary}" == "0" ]]; then
            complete_cell "${label}" "${verdict}" "checks ${label} (${checks})" required
        else
            if (( status == 0 )) && [[ -s "${results}" ]]; then
                passed+=("checks ${label} (${checks})")
            elif [[ ! -s "${results}" ]]; then
                failed+=("checks ${label} (${checks}): no result was staged")
            else
                failed+=("checks ${label} (${checks})")
            fi
            # The shared cell's one verdict. It decides the gate only for a
            # narrowed reader whose other work is all attachments: a full tier
            # already gated on its own result, and ordinary companions keep
            # their leniency (see `run_companions`), so there a refusal leaves
            # the cell unproved.
            if (( proof_staging == 1 )) && [[ "${gate}" == "L1" ]]; then
                complete_cell "${label}" "${verdict}" "cell ${label} (${component} tests and ${checks})" \
                    "$([[ "${component}" == "narrowed" && "${ordinary}" == "0" ]] && echo required || echo advisory)" \
                    --expected-manifest "${reports_dir}/public-listings/L1/${package}.json" \
                    --target "$(rustc -vV 2>/dev/null | tr -d '\r' | sed -n 's/^host: //p' || true)"
            fi
        fi
    }
    # `completion.py`'s verdict on `label`, written to `verdict`. A `required`
    # verdict that refuses fails the gate; an `advisory` one is reported.
    complete_cell() {
        local label="$1" verdict="$2" name="$3" weight="$4" status=0 package gate
        shift 4
        package="${label%%/*}"
        gate="${label##*/}"
        local -a companions=()
        if [[ -s "${reports_dir}/companions/${package}-${gate}.json" ]]; then
            companions=(--companions "${reports_dir}/companions/${package}-${gate}.json")
        fi
        mkdir -p "$(dirname "${verdict}")"
        "${python[@]}" scripts/ci/completion.py --plan "${plan_file}" --cell "${label}" \
            --artifacts "${reports_dir}" "$@" ${companions[@]+"${companions[@]}"} \
            --run "${BISCUIT_CI_RUN_ID:-local}" --attempt 1 --out "${verdict}" || status=$?
        if (( status == 0 )); then
            passed+=("${name}: complete")
            return 0
        fi
        abort_if_interrupted "${status}"
        if [[ "${weight}" == "required" ]]; then
            failed+=("${name}: not complete")
        else
            echo "ci-local: ${label} stays unproved: its completion was refused." >&2
        fi
    }

    # The capture's build facts (see the header). Best-effort: a fact that
    # cannot be read is left empty. The hook then records nothing, except
    # that a missing nextest version costs only the nextest results.
    if [[ -n "${BISCUIT_CI_REPORTS_OUT:-}" ]] && command -v jq > /dev/null 2>&1; then
        rustc_facts="$(rustc -vV 2>/dev/null | tr -d '\r' || true)"
        nextest_version="$(cargo nextest --version 2>/dev/null | tr -d '\r' | sed -n '1p' || true)"
        jq -n \
            --arg rust "$(sed -n 's/^release: //p' <<< "${rustc_facts}")" \
            --arg target "$(sed -n 's/^host: //p' <<< "${rustc_facts}")" \
            --arg nextest "${nextest_version}" \
            --arg lint_rustflags "${lint_rustflags}" \
            '{rust: $rust, target: $target, nextest: $nextest, profile: "test", lint_rustflags: $lint_rustflags,
              env: ($ENV | with_entries(select(.key | test("^(CARGO_|RUSTC|RUSTFLAGS$|HOME$|USERPROFILE$)"))))}' \
            > "${reports_dir}/build-facts.json" || rm -f "${reports_dir}/build-facts.json"
    fi

    # Every tier below runs in this process tree against one target directory,
    # so the cells sharing a planned build key are exactly the cells sharing
    # that tree. Nothing is archived — there is no second machine to hand one
    # to — but the key is reported, so a local result and a CI result can be
    # compared by what actually decides whether they compiled the same program.
    # Grouped by key rather than by package, so a package that somehow resolved
    # two keys for this environment shows as the two lines it is.
    if [[ -n "${local_environment}" ]] \
        && [[ -s "${plan_file}" ]] \
        && [[ "$(jq -r '(.builds // []) | length' "${plan_file}")" != "0" ]]; then
        echo
        echo "Build keys for ${local_environment} (one local target tree, no archive serialized)"
        echo "  target: ${CARGO_TARGET_DIR}"
        jq -r --arg e "${local_environment}" '
            [.cells[] | select(.environment == $e and (.build // "") != "")]
            | group_by([.package, .build])[]
            | "  \(.[0].package)  \(.[0].build)  \([.[] | .gate] | unique | join(", "))"
        ' "${plan_file}"
        echo "------------------------------------------------"
    fi

    # Maintenance attachments planned for another environment: this host runs
    # none of them, and says so before any gate starts (see the header).
    outstanding=()
    outstanding_lines="$(jq -r --arg e "${local_environment}" '.cells[]
        | select(.environment != $e and (.execution == "execute" or (.execution == "reuse" and .evidence.outcome == "fail")))
        | [(.companions // [])[] | select(.maintenance != null) | .name] as $checks
        | select($checks | length > 0)
        | "\(.package)/\(.environment)/\(.gate)  (\($checks | join(", ")))"' "${plan_file}" 2>/dev/null || true)"
    if [[ -n "${outstanding_lines}" ]]; then
        echo "Checks planned for other environments (OUTSTANDING; no result from ${local_environment:-this unidentified host} stands in for them):"
        while IFS= read -r line; do
            [[ -n "${line}" ]] || continue
            outstanding+=("${line}")
            printf '  outstanding  %s\n' "${line}"
        done <<< "${outstanding_lines}"
        echo "------------------------------------------------"
    fi

    # With a fed plan, the cells this host runs: the ones the plan left
    # executing in this environment, plus the ones reused from a FAILURE, which
    # are rerun (D2). A cell reused from a pass, omitted, or resolved elsewhere
    # is skipped and named. Without a plan every gate of every package runs.
    running_cells=""
    if [[ -n "${plan_in}" ]]; then
        # A narrowed cell runs through its own step below, never as the
        # package's whole tier. The browser tier is not run locally, so its
        # cell is named and left to CI.
        # One `jq` reads both: each cell's listing line (`P `), preceded by
        # `R ` and the cell's name when it runs here.
        cell_lines="$(jq -r --arg e "${local_environment}" "${plan_defs}"'.cells as $all | $all[]
            | [(.companions // [])[] | select(.maintenance != null) | .name] as $checks
            | (if narrowed | not then "" elif kind == "test-code" then "  (only the tests that use changed test code)"
               else "  (only the tests that read a changed file)" end) as $only
            | if stands_in($all; $e) then "P   run    \(.package)/\(.gate)  (for \(.environment))\($only)"
              elif .environment == $e and .gate == "browser" and runs then "P   skip   \(.package)/\(.gate)  (not run locally; CI runs it)\($only)"
              else
              select(.environment == $e and .gate != "browser")
            | (if .companions_only == true then "  (checks only: \($checks | join(", ")); no Cargo work)"
               elif ($checks | length > 0) then "  (with checks: \($checks | join(", ")))" else "" end + $only) as $note
            | (select(narrowed | not) | select(runs) | "R \(.package)/\(.gate)"),
              "P " + (if .execution == "execute" then "  run    \(.package)/\(.gate)\($note)"
                      elif .execution == "reuse" and .evidence.outcome == "fail" then "  rerun  \(.package)/\(.gate)  (prior evidence is a failure; a fresh result supersedes it)\($note)"
                      elif .execution == "reuse" then "  skip   \(.package)/\(.gate)  (reused: \(.origin) \(.evidence.outcome // "") on \((.evidence.evidence.commit // .evidence.commit // "this tree")[0:9]))"
                      else "  skip   \(.package)/\(.gate)  (\(.state))" end) end' "${plan_file}")"
        echo "Cells for ${local_environment} from the supplied plan:"
        while IFS= read -r line; do
            case "${line}" in
                "R "*) running_cells+="${line#R }"$'\n' ;;
                "P "*) printf '%s\n' "${line#P }" ;;
            esac
        done <<< "${cell_lines}"
        echo "------------------------------------------------"
    fi
    # `<name> — <which tests ran>`, for a narrowed gate's summary line.
    narrowed_label() {
        case "$2" in
            test-code) printf '%s — only the tests that use changed test code' "$1" ;;
            *) printf '%s — narrowed to the tests that read the changed file(s)' "${1:+$1-input}" ;;
        esac
    }
    # `just test-evidence` estimates a check from how long its passes took here.
    record_time() {
        if [[ -f scripts/ci/evidence_report.py ]]; then
            "${python[@]}" scripts/ci/evidence_report.py record --gate "$1" --package "$2" --seconds "$3" || true
        fi
    }

    # An exact line of `running_cells`, matched without starting a `grep`.
    cell_runs_here() {
        [[ -z "${plan_in}" ]] && return 0
        [[ $'\n'"${running_cells}" == *$'\n'"$1/$2"$'\n'* ]]
    }

    while IFS= read -r package; do
        [[ -n "${package}" ]] || continue
        # Every fact the gates below read from the plan, one per line, in one
        # `jq` (each is explained where it is used). Nothing in this loop
        # rewrites the plan, so reading them before the first gate runs reads
        # what each gate would have read. An empty plan prints nothing, and
        # every fact is then empty.
        #
        # The plan's package record (compact JSON) is empty for a package the
        # plan does not carry, which then runs no gate. The plan spells each
        # test tier as its own gate; this loop runs them under one `test`
        # gate, with L2 selected separately below.
        package_facts="$(jq -r --arg p "${package}" --arg e "${local_environment}" "${plan_defs}"'
            def selection: if . == null then "", "", "", "" else .test_filter, (.selectors // [] | tojson), kind, .credited end;
            [.cells[]? | select(.package == $p)] as $cells
            | (first($cells[] | select(.gate == "check" and .environment == $e)) // null) as $check
            | (first(.packages[] | select(.package == $p)) // null) as $record
            | ($record | if . == null then "" else tojson end),
              ($record | if . == null then "" else .test_args // "" end),
              ($record | if . == null then "" else [.gates[] | if . == "lint" or . == "check" then . else "test" end] | unique | join(" ") end),
              ([$cells[] | select(.gate == "lint")] as $lints
               | [$lints[] | select(.environment == $e)] as $here
               | any((if $here == [] then $lints else $here end)[]; .companions_only == true)),
              ([.cells[]? | select(.package == $p and .gate == "lint" and .environment == "ubuntu-latest" and .execution == "execute") | (.companions // [])[] | select(.name == "archive-path-guard")] | length > 0),
              ([$cells[] | select(.gate == "L1")] as $l1
               | ($l1 | map(select(.environment == $e))) as $here
               | ($l1 | map(select(narrowed | not))) as $whole
               | if ($here | length) > 0 then any($here[]; .companions_only != true and (narrowed | not))
                 elif ($whole | length) > 0 then any($whole[]; .companions_only != true)
                 else true end),
              (any($cells[]; .gate == "L2" and .environment == $e and narrowed) | not),
              (first(($cells[] | select(.gate == "L1" and .environment == $e and narrowed and runs) | .credited = "own"),
                     ($cells[] | select(stands_in($cells; $e))
                      | .credited = (own_l1($cells; $e) == null and all((.companions // [])[]; .maintenance == null)))) // null | selection),
              (first($cells[] | select(.gate == "L2" and .environment == $e and narrowed and runs)) // null | selection),
              ($check != null),
              (if (($check // {}).dependents // []) != [] then $record.dependent_seam.check_args // "" else "" end)
        ' "${plan_file}")"
        package_fact=()
        while IFS= read -r line; do
            package_fact+=("${line}")
        done <<< "${package_facts}"
        record="${package_fact[0]:-}"
        test_args="${package_fact[1]:-}"
        gates="${package_fact[2]:-}"
        companions_only="${package_fact[3]:-}"
        guard_planned="${package_fact[4]:-false}"
        # Whether this host's L1 has a Cargo component: false when its cell
        # here (or, with no cell here, every L1 cell of the package) is
        # companion-only, which then runs its attachments and nothing else, or
        # narrowed.
        l1_cargo="${package_fact[5]:-true}"
        l2_whole="${package_fact[6]:-true}"
        # The narrowed cell this host runs in each tier, if any: its filter,
        # the selectors its listing is checked against, and its kind.
        # `credited` is `own` for this host's cell, `true` for another
        # environment's that this result can satisfy, and `false` for one it
        # cannot, whose run is feedback only.
        l1_filter="${package_fact[7]:-}"
        l1_selectors="${package_fact[8]:-}"
        l1_kind="${package_fact[9]:-}"
        l1_credited="${package_fact[10]:-}"
        l2_filter="${package_fact[11]:-}"
        l2_selectors="${package_fact[12]:-}"
        l2_kind="${package_fact[13]:-}"
        # `l2_selection` prints four lines, so the check's facts follow at 15.
        check_planned="${package_fact[15]:-false}"
        dependents_args="${package_fact[16]:-}"
        # The target kinds no test builds, then the unchanged dependents
        # compiled against this package, as CI's check job runs them.
        if (( run_check == 1 )) && [[ "${check_planned}" == "true" ]] && cell_runs_here "${package}" check; then
            check_args="$(jq -r '.check_args' <<< "${record}")"
            check_argv="$(jq -cn --arg args "${check_args}" '["cargo", "check"] + ($args | split(" ") | map(select(. != "")))')"
            check_started=${SECONDS}
            # shellcheck disable=SC2086
            if cargo check ${check_args} && { [[ -z "${dependents_args}" ]] || cargo check ${dependents_args}; }; then
                record_time check "${package}" "$((SECONDS - check_started))"
                passed+=("check ${package}")
                record_command check "${package}" success "${check_argv}"
            else
                abort_if_interrupted "$?"
                failed+=("check ${package}")
                record_command check "${package}" failure "${check_argv}"
            fi
        fi
        # A companions-only lint cell exists for a companion suite the change
        # selected, not for the package, so its producer skips clippy — see
        # `_package-ci.yml`'s lint job. Linting here anyway would run work CI
        # will not run and report a gate that does not exist. Its maintenance
        # attachment still runs, and so does an ordinary lint cell's, before
        # the lint's completion is recorded.
        if (( run_lint == 1 )) && [[ " ${gates} " == *" lint "* ]] && [[ "${companions_only}" != "true" ]] && cell_runs_here "${package}" lint; then
            lint_argv="$(jq -cn --arg p "${package}" '["just", "_lint", $p]')"
            lint_env=()
            if (( lint_staging == 1 )); then
                lint_env=(env "RUSTFLAGS=${lint_rustflags}")
            fi
            lint_started=${SECONDS}
            if ${lint_env[@]+"${lint_env[@]}"} just _lint "${package}"; then
                record_time lint "${package}" "$((SECONDS - lint_started))"
                passed+=("lint ${package}")
                run_companions lint "${package}"
                run_maintenance lint "${package}"
                record_command lint "${package}" success "${lint_argv}"
            else
                abort_if_interrupted "$?"
                failed+=("lint ${package}")
                run_maintenance lint "${package}"
                record_command lint "${package}" failure "${lint_argv}"
            fi
        elif (( run_lint == 1 )) && [[ " ${gates} " == *" lint "* ]]; then
            run_maintenance lint "${package}"
        fi
        # The archive-path guard, whenever the plan attached it to this
        # package's executing ubuntu-latest lint cell; a prohibited cell never
        # launches it. `companion_suites.py` is the same runner CI's lint job
        # uses, so the recipe it runs is the registry's one canonical string
        # rather than a second spelling that could drift from it.
        #
        # A recorded lint never claims the guard, so CI runs it whatever
        # happened here, which is what the message below states outright on a
        # non-Linux host.
        if (( run_lint == 1 )) && [[ "${guard_planned}" == "true" ]]; then
            guard_note=""
            if [[ "${local_environment}" != "ubuntu-latest" ]]; then
                guard_note=" — the planned ubuntu-latest execution remains OUTSTANDING"
                echo "archive-path guard: this host is ${local_environment:-unidentified}, not ubuntu-latest."
                echo "  A pass here is a local check only; the planned ubuntu-latest execution of"
                echo "  ${package}/ubuntu-latest/lint remains OUTSTANDING and no local result stands in for it."
            fi
            if "${python[@]}" scripts/ci/companion_suites.py \
                --suites '["archive-path-guard"]' \
                --environment ubuntu-latest \
                --gate lint \
                --plan "${plan_file}" --package "${package}" \
                --out "${reports_dir}/archive-path-guard.json"; then
                passed+=("archive-path-guard ${package}${guard_note}")
            else
                abort_if_interrupted "$?"
                failed+=("archive-path-guard ${package}")
            fi
        fi
        if (( run_test == 1 )) && [[ " ${gates} " == *" test "* ]] && [[ "${l1_cargo}" == "true" ]] && cell_runs_here "${package}" L1; then
            # shellcheck disable=SC2086
            stage_public_listing L1 "${package}" ${test_args}
            if just _test "${package}" --no-fail-fast ${test_args}; then
                passed+=("test ${package}")
            else
                abort_if_interrupted "$?"
                failed+=("test ${package}")
            fi
            run_companions L1 "${package}"
        fi
        # A narrowed L1 cell (docs/cicd/test-inputs.md): this host's own, or a
        # changed test input's, which is planned on ubuntu-latest and asks a
        # question that does not depend on the OS, so this host answers it
        # before the push. The report stages with the others and is recorded
        # WITH its filter. It never stands in for this host's whole tier.
        if (( run_test == 1 )) && [[ -n "${l1_filter}" ]]; then
            narrow_label="$(narrowed_label "test" "${l1_kind}")"
            # The filter can name a `slow_` test only where the package keeps
            # them in L1, and then only this tells `_tier_filter` so.
            narrow_slow=""
            if [[ "$(jq -r '.l1_include_slow // false' <<< "${record}")" == "true" ]]; then
                narrow_slow=1
            fi
            narrow_stage="${reports_dir}"
            if [[ "${l1_credited}" == "false" ]]; then
                # A record with no cell to belong to refuses the whole run's
                # evidence, so it is staged apart.
                narrow_stage="${reports_dir}/feedback"
            else
                # shellcheck disable=SC2086
                BISCUIT_TEST_NARROW="${l1_filter}" BISCUIT_TEST_SELECTORS="${l1_selectors}" BISCUIT_L1_INCLUDE_SLOW="${narrow_slow}" \
                    stage_public_listing L1 "${package}" ${test_args}
            fi
            # shellcheck disable=SC2086
            if BISCUIT_TEST_NARROW="${l1_filter}" BISCUIT_TEST_SELECTORS="${l1_selectors}" BISCUIT_L1_INCLUDE_SLOW="${narrow_slow}" \
                selectors_match L1 "${package}" ${test_args} \
                && BISCUIT_TEST_NARROW="${l1_filter}" BISCUIT_L1_INCLUDE_SLOW="${narrow_slow}" BISCUIT_JUNIT_STAGE_DIR="${narrow_stage}" \
                just _test "${package}" --no-fail-fast ${test_args}; then
                passed+=("${narrow_label/ — / ${package} — }")
            else
                abort_if_interrupted "$?"
                failed+=("${narrow_label%% — *} ${package}")
            fi
            if [[ "${l1_credited}" == "own" ]]; then
                run_companions L1 "${package}"
            fi
        fi
        # This host's L1 attachments, after whichever Cargo component its cell
        # has (the full tier above, the narrowed reader, or none).
        if (( run_test == 1 )); then
            run_maintenance L1 "${package}"
        fi
        if (( run_l2 == 1 )) && { [[ -n "${l2_filter}" ]] \
            || { [[ " ${gates} " == *" test "* && "${l2_whole}" == "true" ]] && cell_runs_here "${package}" L2; }; }; then
            l2_note=""
            narrow_env=()
            if [[ -n "${l2_filter}" ]]; then
                l2_note="$(narrowed_label "" "${l2_kind}")"
                narrow_env=("BISCUIT_TEST_NARROW=${l2_filter}")
            fi
            has_l2="$(jq -r '.tiers | index("L2") != null' <<< "${record}")"
            # Whether a missing backend is a failure is the plan's call: only
            # an EXECUTING L2 cell here requires one; an unhostable one is a
            # governed gap.
            l2_here="$(jq -r --arg p "${package}" --arg e "${local_environment}" 'any(.cells[]; .package == $p and .environment == $e and .gate == "L2" and .execution == "execute")' "${plan_file}")"
            if [[ "${has_l2}" == "true" ]]; then
                backends="$(jq -r '.l2_backends | join(" ")' <<< "${record}")"
                required=()
                if [[ " ${backends} " == *" tmux "* ]] && command -v tmux > /dev/null 2>&1; then
                    required+=(tmux)
                fi
                if [[ " ${backends} " == *" wezterm "* ]] && command -v wezterm > /dev/null 2>&1 && [[ -n "${WEZTERM_UNIX_SOCKET:-}" ]]; then
                    required+=(wezterm)
                fi
                if [[ " ${backends} " == *" kitty "* ]] && command -v kitty > /dev/null 2>&1 && [[ -n "${KITTY_LISTEN_ON:-}" ]]; then
                    required+=(kitty)
                fi
                l2_threads="${BISCUIT_L2_THREADS:-$(just _test_l2_threads)}"
                serial_l2="$(jq -r '(.runner_tools // []) | index("l2-serial") != null' <<< "${record}")"
                if [[ "${serial_l2}" == "true" ]]; then
                    l2_threads="${BISCUIT_L2_THREADS:-1}"
                fi
                required_csv="$(IFS=,; echo "${required[*]}")"
                if (( ${#required[@]} == 0 )); then
                    if [[ "${l2_here}" == "true" ]]; then
                        failed+=("L2 ${package} (no non-focusing backend available)")
                    fi
                else
                    # Which backends THIS invocation required. `test-toolkit`
                    # records which of them actually drove a test, but its
                    # records name a test, not a package; the receipt needs
                    # both halves to say a cell was backend-proven.
                    jq -c -n --arg p "${package}" --args '{package: $p, gate: "L2", backends: $ARGS.positional}' \
                        "${required[@]}" >> "${reports_dir}/gate-backends.jsonl"
                    BISCUIT_TEST_NARROW="${l2_filter}" BISCUIT_TEST_SELECTORS="${l2_selectors}" \
                        BISCUIT_TEST_REQUIRED_BACKENDS="${required_csv}" stage_public_listing L2 "${package}" ${test_args}
                    if BISCUIT_TEST_NARROW="${l2_filter}" BISCUIT_TEST_SELECTORS="${l2_selectors}" \
                        BISCUIT_TEST_REQUIRED_BACKENDS="${required_csv}" selectors_match L2 "${package}" ${test_args} \
                        && env ${narrow_env[@]+"${narrow_env[@]}"} BISCUIT_L2_THREADS="${l2_threads}" \
                        BISCUIT_TEST_REQUIRED_BACKENDS="${required_csv}" just _test_l2 "${package}" ${test_args}; then
                        passed+=("L2 ${package} (${required_csv})${l2_note}")
                    else
                        abort_if_interrupted "$?"
                        failed+=("L2 ${package} (${required_csv})")
                    fi
                    run_companions L2 "${package}"
                fi
            fi
        fi
    done <<< "${packages}"

    echo
    echo "ci-local summary ($((SECONDS / 60))m $((SECONDS % 60))s)"
    echo "------------------------------------------------"
    for gate in "${passed[@]:-}"; do [[ -n "${gate}" ]] && echo -e "  ✅ ${gate}"; done
    for gate in "${failed[@]:-}"; do [[ -n "${gate}" ]] && echo -e "  ❌ {{ red }}${gate}{{ reset }}"; done
    for cell in "${outstanding[@]:-}"; do [[ -n "${cell}" ]] && echo "  ○ outstanding ${cell} — planned for another environment"; done
    if (( ${#failed[@]} > 0 )); then
        echo
        echo -e "{{ red }}${#failed[@]} gate(s) would fail in CI.{{ reset }}"
        exit 1
    fi
    echo
    echo -e "{{ green }}All ${#passed[@]} gate(s) passed for this host and scope.{{ reset }}"

# List the local evidence store readably: one row per run, newest first, with
# its branch, environments, cell count, result, total cell time and subject,
# including runs that were never published and commits Git no longer has.
# `evidence-client inspect` reads only this host's store, so it needs no
# storage configuration and runs under every evidence authority.
#
# Usage:
#   just ci-evidence                 every run
#   just ci-evidence --limit 10      the ten most recent runs
#   just ci-evidence --json          machine-readable, with full paths
ci-evidence *args="":
    @python3 scripts/ci/evidence_client.py exec -- inspect {{ args }}

# Run the two CI-infrastructure suites no registry carries, so no planned cell
# runs them: `test_consolidation.py` (its toolkit is local-only by ruling,
# `2026-09-21-consolidated-test-binaries` R1) and `test_evidence_index.py`
# (`evidence_index.py`, the store reader `just ci-evidence` used before
# `evidence-client inspect`, kept until that module is retired).
test-ci-local-only:
    #!/usr/bin/env bash
    set -uo pipefail
    failed=0
    for suite in test_consolidation.py test_evidence_index.py; do
        echo "== scripts/ci/${suite}"
        python3 "scripts/ci/${suite}" || failed=1
    done
    exit "${failed}"

# show, as a table, which checks each package needs and which already have a saved passing result
#
# Runs no check. By default it lists the packages this branch changed. Package
# names list those instead, and `--all` lists every package in the repository,
# changed or not. `--verbose` (`-v`) adds every reason and the changed files.
# Usage: just test-evidence [--all | <package>...] [--verbose] [--base <ref>]
test-evidence *args:
    @just ci-local --plan {{ args }}

# Store the one list of tests of a commit that has none yet
#
# A push stores it; this is for a commit pushed without the hook, or while
# evidence was still in Git notes. The commit is the HEAD of `--repo`
# (default: this checkout), which must be clean, compared with its merge base
# with `--base` (default: origin/main).
# Usage: just store-list [--base <ref>] [--repo <dir>]
store-list *args:
    @bash scripts/ci/store-list.sh {{ args }}
