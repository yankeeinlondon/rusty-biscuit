shared := "util"

export UTIL := shared

run: helper
    echo {{ shared }}

helper:
    echo helper
