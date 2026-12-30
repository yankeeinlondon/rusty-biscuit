# Review Samples

Output of the built `md`, captured from the two files in `fixtures/`. View a
`.ansi` file with `less -R <file>` or `cat <file>` in a color terminal.

| Files | Command | What to look for |
| --- | --- | --- |
| `failing.{dark,light}-80.ansi` | `md schema validate failing.md` in an 80-column terminal | the bad entry is highlighted inside a panel that follows the terminal's color mode; the file name is a link |
| `failing.plain-{54,140}.txt` | the same with `--output plain --width 54` or `140` | long text breaks at spaces, and `^^^` marks each broken row |
| `failing.md`, `failing.html` | the same with `--output markdown` or `html` | a fenced block with a file link; `<mark class="excerpt-highlight">` |
| `compose-failure.{dark,light}-80.ansi` | `md compose failing.md` in an 80-column terminal | a log entry: title and code, message, file name, excerpt |
| `compose-failure.no-color-{54,140}.txt` | the same with `NO_COLOR=1` | the header wraps before the code, and the excerpt uses `^^^` |
| `adjacent-fences.{dark,light}-80.ansi` | `md render adjacent-fences.md` in an 80-column terminal | two-column side margins, a `same`-mode panel, one blank line between fences inside a list and at the top level |
| `adjacent-fences.plain-{54,140}.txt`, `.md`, `.html` | the same with `--output plain`, `markdown`, or `html` | no default margins |

The checkout's path is shortened to `/checkout`, and terminal capability
queries are removed from the `.ansi` files. Nothing else is edited.
