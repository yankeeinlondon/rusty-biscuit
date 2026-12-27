alias t := test
alias export := test
alias set := test

[private]
alias hidden := import

test:
    echo test

# Keywords are ordinary names outside their own statements.
import: mod
    echo import

mod:
    echo mod

if := "keyword-like"
