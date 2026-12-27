set unstable
set lists

root := justfile_directory() / "sub" + ".txt"
absolute := / "etc"
os := if os() == "windows" { "w" } else if os_family() != "unix" { "o" } else { "u" }
matches := if root =~ 'sub.*' { uppercase(root) } else { "" }
grouped := (root + (absolute))
multi := if (
    root
) == "" { "a" } else { "b" }
checked := assert(root != "", "root must be set")
many := ["a", root, os]
constant := BOLD + NORMAL

greet(who, how) := how + " " + who + root

use:
    echo {{ greet("you", os) }} {{ env("HOME", absolute) }}
