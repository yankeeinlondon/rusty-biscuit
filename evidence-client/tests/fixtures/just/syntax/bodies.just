name := "n"

linewise:
    # a comment the shell receives
    @echo quiet
    -false
    echo one \
        # continued, so not a comment
    echo {{{{ literal }} {{ name }}

    echo after a blank line

spanning:
    echo {{
        name
    }} done {{ uppercase(
        name
    ) }}

shebang:
    #!/usr/bin/env bash
    set -euo pipefail

    # data {{ name }}
    if true; then
        cat <<EOF
    # not a comment
    EOF
    fi


tabs:
	echo tab
	echo {{ name }}

