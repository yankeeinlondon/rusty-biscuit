# Writing Caller Skills

An Agent Skill is a folder of Markdown that a coding agent loads when a task
matches its description. This repository has two kinds, for two audiences:

| Kind | Reader | Holds | Source |
| --- | --- | --- | --- |
| Repo skill (`darkmatter`, `claudine`) | an agent changing this repository's source | internals, module layout, invariants, tests | `.claude/skills/<name>/` |
| Caller skill (`use-darkmatter`, `use-dmls`, `use-claudine`, `use-mqtt`) | an agent in *another* repository that uses the tool | commands, flags, document syntax, library APIs; never internals | `{package-area}/docs/use-skills/<skill>/` |

This page covers caller skills. Each kind carries what its audience needs and
does not restate the other's details.

## Change and publish a skill

1. Edit the source under `{package-area}/docs/use-skills/<skill>/`. Never edit
   the installed copy; publishing replaces it.
2. From the package area, run `just publish-skills`.
3. Read the result in `~/.claude/skills/<skill>/`.

```mermaid
flowchart LR
    A["docs/use-skills/&lt;skill&gt;/"] -->|"composed with this repository's md"| B["links rewritten and checked"]
    B --> C["~/.claude/skills/&lt;skill&gt;/"]
```

Composition is Darkmatter's step that evaluates `{{ … }}` expressions and
inserts other files. It runs with `--deny all`, so an undeclared name fails the
publication. It also normalizes tables and line wrapping; do not fight that.

## Include the docs instead of repeating them

A caller skill summarizes its package's `docs/` and never contradicts them. If
the two disagree, the docs are right: fix the skill in the same change.

The safest summary is the original passage. Any Darkmatter composition feature
works (`::file`, `::code`, `::block`, interpolation), and references resolve
beside the skill file:

```markdown
::file ../../topics/lifecycle/index.md
```

An included passage is composed too:

- Its inline `{{ … }}` examples are evaluated, against the skill's own
  frontmatter if a name matches.
- Its fenced examples, and `::code` content, stay as written.

When its prose shows expressions that readers must see, turn evaluation off and
check the published text:

```markdown
::file ../../topics/expressions.md interpolate=false
```

## Show an expression as an example

Write three braces to publish two:

```markdown
Use {{{ ctx.repo }}} to insert the repository name.
```

To show three braces themselves, use a fenced code block in the body.
Frontmatter strings are interpolated even inside a fence, so describe the
syntax in words there.

## Link to other files

Write links as you would in any `docs/` page. Publishing rewrites each local
link:

| The link points to | It becomes |
| --- | --- |
| a file in the same skill | a link relative to the installed skill |
| a page the skill includes whole with one `::file` line | a link to the bundled copy |
| a non-Markdown file beside such a page | a link to a copy placed in the skill |
| any other file in this repository | a link to it on GitHub's `main` |

Publishing fails if a local link still would not resolve in the installed skill.
