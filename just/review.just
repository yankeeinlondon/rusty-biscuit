set allow-duplicate-variables

# Clarify a spec or design interactively with spec= or design=
[group("specifications")]
[positional-arguments]
clarify *args:
    @claudine compose @prompts/clarify.md "$@"

# Plan a reviewed spec if needed, then implement, review and summarize
[group("specifications")]
[positional-arguments]
complete *args:
    @claudine sequence @prompts/complete.yaml "$@"

# Implement a planned spec, review it and write a summary
[group("specifications")]
[positional-arguments]
implement *args:
    @claudine sequence @prompts/implement.yaml "$@"

# Review and repair an implemented spec, resuming from the latest review
[group("specifications")]
[positional-arguments]
fix *args:
    @claudine sequence @prompts/fix.yaml "$@"
