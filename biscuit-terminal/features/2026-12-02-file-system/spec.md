---
kind: feature
area: biscuit-terminal
created: 2026-12-02
status: draft-spec
reviewed: false
clarified: false
implemented: false
---

# FileSystem icons and terminal spacing

`FileSystem` renders directory trees for Rust callers and `bt dir`. Add
Nerd Font glyphs for common web and Docker files, and use one glyph for
the named configuration files below. Keep icon selection in the
`biscuit-terminal` library so the CLI inherits it. The
[FileSystem documentation](biscuit-terminal/docs/components/file_system.md)
describes current behavior.

## Nerd Font file icons

Apply these matches at any depth when `Terminal::is_nerd_font` is
`Some(true)`.

| Match | Example | Nerd Font code point |
|-------|---------|----------------------|
| HTML extensions `.html` and `.htm` | `index.html`, `help.HTM` | U+E736 |
| CSS extension `.css` | `site.css` | U+E6B8 |
| Dockerfile extension or basename | `build.dockerfile`, `.dockerfile`, `Dockerfile` | U+E7B0 |
| Basename matching `*-compose.yaml` or `*-compose.yml` | `dev-compose.yaml`, `test-compose.yml` | U+E7B0 |
| Exact basenames `.env`, `.editorconfig`, and `.prettier` | `.env` | U+E615 |

- Apply the existing case-insensitive extension matching to HTML, CSS, and
  Dockerfile. The matcher also checks the whole name when it has no dot,
  which covers `Dockerfile`.
- Match the Compose basename patterns as written, before the general YAML
  rule. `docker-compose.yml` uses the Docker glyph and `compose.yml` uses
  the YAML glyph.
- Match configuration basenames case-sensitively. `.env` changes from
  U+EAFA to U+E615, and `.editorconfig` already uses U+E615.
  `.env.local` and `.env.example` retain U+EAFA.
- Symlink icons take precedence over these rules. With Nerd Font disabled or
  undetected, matched files use the generic Unicode document icon `📄`.

## Terminal spacing fix

The Unicode fallback previously joined icons to names, producing rows such
as `📂src` and `📄index.md`. The library renderer adds one space after
Unicode icons for the root header and for directory and file entries.

Nerd Font directory icons use one space. Nerd Font file icons use two spaces
so glyphs that extend into the adjacent cell leave room before the filename.
Both spaces count toward the width of the entry when truncating its name.

## Portable Markdown fix

`bt dir --md` emits one tight Markdown list. The root directory is a list
item, with its immediate entries nested beneath it and deeper descendants
indented one level at a time. There are no blank rows between entries or
levels. With `--skip-root`, the immediate entries are top-level list items.
An empty tree with its root hidden emits no output.
`FileSystem::render_markdown()` owns the formatting for both the library and
the CLI.

```markdown
- research
  - graphics
    - index.md
  - terminals
    - wezterm.md
```

## Verification

- Assert the code points for the table's examples at the root and in nested
  directories. Cover ordinary YAML, the existing `.env` variants, symlinks,
  and Unicode fallback as well.
- Check that the terminal renderer and `bt dir` emit a space between the
  Unicode icon and the label on the root, directory, and file rows. Under
  Nerd Font support, check for one space on directory rows and two on file
  rows.
- Assert the complete Markdown output for a tree with siblings and nested
  entries, with and without the root.
- Update the canonical icon tables when the planned glyphs land.
