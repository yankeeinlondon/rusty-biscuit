#!/usr/bin/env bash
# Prints the resolved-plan generation a hosted job asks `ci-planner` for.
#
#   plan-generation.sh PLANNER [WANTED]
#
# WANTED is the activation decision's `plan_generation` (empty: 14, the
# ordinary generation). A planner pinned before 14 and 15 existed cannot write
# them: when its `compatibility --json` does not list the wanted one in
# `plan_write`, the answer is the generation before it, 12 or 13, whose plans
# select the same work without the refined inputs.
set -euo pipefail

planner="${1:?usage: plan-generation.sh PLANNER [WANTED]}"
wanted="${2:-14}"
case "${wanted}" in
    14 | 15)
        if ! "${planner}" compatibility --json | jq -e --argjson wanted "${wanted}" '.plan_write | index($wanted) != null' > /dev/null; then
            wanted=$((wanted - 2))
        fi
        ;;
    12 | 13) ;;
    *)
        echo "plan-generation.sh: '${wanted}' is not a generation a hosted plan is written in" >&2
        exit 2
        ;;
esac
echo "${wanted}"
