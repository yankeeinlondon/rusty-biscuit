message := "sure"

# A plain comment.

# The doc comment.
[group('one'), private]
[no-cd]
plain:
    true

[group: 'two']
[confirm(message + "?")]
[doc("Has a doc")]
documented:
    true

[positional-arguments]
[no-exit-message]
[arg("target", long="target", help="where", pattern="[a-z]+")]
option target="here":
    echo "$1"

[working-directory: 'sub']
[script("bash", "-eu")]
script:
    echo script

[extension(".py")]
extension:
    #!/usr/bin/env python3
    print("x")

[private]
hidden := "h"

[metadata("a", "b"), parallel]
meta: plain documented
