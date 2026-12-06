## Overview

The `hash` command computes deterministic, Markdown-aware xxHash64 values for a
document's frontmatter and body content.

A hash is split into structural *kinds* of increasing resolution. Beyond the
default report, the command can write the hash back into the document
(`--save`) or report how the document has drifted from a previously stored hash
(`--diff`). Single-file/stdin and aggregate directory hashing are both
supported.

## Reporting

### Usage

```bash
# Hash frontmatter + body (default `simple` kind)
md hash doc.md
md hash -

# Hash only body or only frontmatter
md hash doc.md --body          # shorthand for `--kind body`
md hash doc.md --frontmatter   # shorthand for `--kind fm` (alias: --fm)

# Force a specific kind
md hash doc.md --kind structured
md hash doc.md --kind detailed

# Strict mode (no whitespace normalization / key reordering)
md hash doc.md --strict

# Write the computed hash back into the document frontmatter
md hash doc.md --save

# Report how the document differs from its stored hash (exits 1 on difference)
md hash doc.md --diff

# The result as data, for a script
md hash doc.md --output json

# Directory aggregate hashing (bare-hash only)
md hash docs/
md hash docs/ --body
```

### Arguments

- `[INPUT]`: file path, directory path, or `-` for stdin. If omitted, reads
  stdin when piped; otherwise errors.

### Options

- `--kind <fm|body|simple|structured|detailed>`: structural kind to compute.
  Conflicts with `--body` and `--frontmatter`.
- `--body`: shorthand for `--kind body` (body/prose hash only). Conflicts with
  `--frontmatter`.
- `--frontmatter` (alias `--fm`): shorthand for `--kind fm` (frontmatter hash
  only). Conflicts with `--body`.
- `--save`: write the computed hash back into the document frontmatter.
  Conflicts with `--diff`.
- `--diff`: report how the document differs from its stored hash. Conflicts
  with `--save`.
- `--strict`: disable normalization and hash raw serialized content.
- `--output <terminal|plain|markdown|markdown-plus|html|browser|json|json5|yaml|toml>`: what to print (default: `terminal`). See [Data Output](#data-output).
- `--width <N|N%|auto|source|unlimited>`: accepted like on every command. It has no effect, because `md hash` prints no prose.

### Hash Kinds

| Kind | Shape |
|------|-------|
| `fm` | single frontmatter hash |
| `body` | single body/prose hash |
| `simple` | `{fm}-{body}` (default) |
| `structured` | `{fm}-{fm_keys}-{body}-{body_structure}` |
| `detailed` | nested YAML object: `frontmatter`, nullable `preamble`, per-section tuples |

All flat hashes are 16-char lowercase hex values. `detailed` prints a nested
YAML object, indented four spaces per level, whose `sections` are
`[level, "heading", content_hash]` tuples.

### Kind Selection

When no kind is forced (`--kind`/`--body`/`--frontmatter` omitted), the kind is
selected as:

1. forced kind, if a kind flag was passed;
2. otherwise the kind of the document's stored hash;
3. otherwise `simple`.

`simple < structured < detailed` form a resolution ordering; `fm` and `body`
are lower than `simple` and incomparable to each other. This ordering drives
`--save` upgrade/downgrade behavior.

### Environment Variables

- `HASH_PROPERTY`: name of the frontmatter property that stores the hash.
  Defaults to `hash`. Whitespace is trimmed; an empty value falls back to the
  default.
- `HASH_IGNORE_PROPERTIES`: CSV list of *extra* frontmatter properties to
  ignore when hashing. Entries are trimmed and empties dropped. The list is
  additive — it can never un-ignore the active hash property or `last_updated`,
  which are always ignored.

The active hash property and `last_updated` are always excluded from hash
computation, with exact key matching. Only the extra ignored properties are
recorded in the stored hash's `ignored` list (sorted; omitted entirely when
empty).

### Stored Hash Shapes

The stored `hash` property uses a shorthand string when — and only when — the
kind is `simple` with no extra ignored properties:

```yaml
hash: 2f1c9a0b4d3e5f60-8a7b6c5d4e3f2a10
```

Otherwise it is an object:

```yaml
hash:
  kind: structured
  value: "<fm>-<fm_keys>-<body>-<body_structure>"
  ignored: [draft, reviewer]   # extras only, sorted; omitted when empty
```

`detailed` stores `value` as a nested object with `frontmatter`, nullable
`preamble`, and section tuples.

### `--save` Behavior

`--save` decides what to write and, when a write is needed, edits the file in
place. Only the stored hash property and, when the date is bumped,
`last_updated` change. Every other byte is kept: property order, quoting,
comments, indentation, the body, a leading byte-order mark, and each line's own
terminator (LF, CRLF, or a lone CR), even in a file that mixes them.

- A rewritten line keeps its own terminator. When the new hash takes more lines
  than the old one, each extra line uses the terminator of the line above it.
- A newly added property uses the terminator of the line it follows.
- A document without frontmatter gains a new block after its byte-order mark,
  terminated like the document's first line (LF when it has none).
- An empty `last_updated:` gets one space and the date. A trailing comment is
  kept:

  ```yaml
  # before
  last_updated: # set on save
  # after
  last_updated: 2026-09-29 # set on save
  ```

- An existing date changes only its value. Its quoting, a trailing comment,
  and any comment or blank lines under it are kept. The value may also sit
  alone on the line below the key:

  ```yaml
  # before
  last_updated:
    # set on save
  # after
  last_updated: 2026-09-29
    # set on save
  ```

  ```yaml
  # before
  last_updated:
    '2026-01-01'   # quoted, on its own line
  # after
  last_updated:
    '2026-09-29'   # quoted, on its own line
  ```

When the date needs bumping, `--save` refuses, exits `1`, and leaves the file
byte-for-byte unchanged if `last_updated`:

- carries a YAML anchor (`&name`), alias (`*name`), or tag (`!tag`), because
  replacing it would change other values that share it;
- is a collection (a list or mapping, in block or `[...]` / `{...}` flow form)
  rather than a single value;
- is a single value that cannot be rewritten on one line: a block scalar
  (`|`, `|-`, `>`) or a plain or quoted value continued across several lines.
  Write the date on one line, after the key or on the line below it, then
  save again.

`--save` also refuses, with the same exit code and no write, when replacing
the hash would change any other property's value. Replacing the hash node
removes any anchor declared inside it, so an alias that pointed into it either
stops resolving (the frontmatter no longer parses) or, worse, still resolves
but to something else. YAML allows the same anchor name to be declared more
than once, and an alias uses the nearest declaration above it:

```yaml
earlier: &h before
hash: &h aaaa111111111111-bbbb222222222222
mirror: *h   # means aaaa…; after the hash is replaced it would mean "before"
```

`--save` compares every property except the hash (and `last_updated`, when it
bumps the date) before and after the edit, and refuses if any value differs,
naming the property. Point the alias at an anchor outside the hash, then save
again.

- No stored hash → writes the first baseline and exits `0`.
- No content change → leaves the file untouched and exits `0`.
- Content change → updates the stored hash and sets `last_updated` to the
  current UTC date (`YYYY-MM-DD`), so the stamp does not depend on the host's
  time zone.
- Ignore-policy-only change → rewrites `hash.ignored` and recomputes `value`
  under the new ignore-set **without** bumping `last_updated`.
- Higher- or lower-resolution `--kind` → compares at the shared resolution
  before upgrading/downgrading the stored value; an incomparable kind switch
  rewrites at the forced kind without treating the switch as a content change.

`--save` with stdin fails with exit status 1, and `--save` with a directory is a
usage error (exit status 2). It prints an explanation of what changed rather than
the raw hash.

### Indented Frontmatter

`--save` edits frontmatter text in place, and that editor needs top-level keys
at column 0. When every top-level key is indented, `--save` refuses, exits
`1`, and leaves the file byte-for-byte unchanged, even when the hash is
already current and nothing would be written:

```markdown
---
  title: Weekly report
  prompt: Summarize the week.
---
```

```text
frontmatter root mapping is indented by 2 spaces; text-preserving edits
require top-level keys at column 0 (run `md clean --save <file>` to fix)
```

Indented frontmatter is still valid YAML: reading the document, printing its
hash, and `--diff` all accept it. Only the in-place edit is refused. Run
[`md clean --save`](./clean.md#indented-root-mappings-yamlroot-indentation)
to move the keys to column 0 without changing their values, then save again:

```bash
md clean doc.md --save
md hash doc.md --save
```

The same refusal applies to the other text-preserving frontmatter editors in
the library, such as property restore, which Claudine's `inline-compose`
relies on.

As a user event, every such refusal is `frontmatter/malformed` with
`detail.reason: unsafe_text_edit`. An indented root adds `detail.indent` (the
number of spaces); a refusal that names a key adds `detail.key` and a
`detail.cause` token saying why that key blocked the edit:

| `cause` | What blocked the edit |
| --- | --- |
| `unmanaged_value_changed` | the edit would also change `key`, a property it does not manage, usually because an alias there resolves to an anchor the edit replaced |
| `unsupported_value_form` | the managed `key` (such as `last_updated`) is written with an anchor or tag, as a list or mapping, or across several lines |
| `repeated_key` | the top-level `key` occurs more than once |

A library caller reads the same facts from
`MarkdownError::FrontmatterTextEdit { refusal, .. }`, whose `refusal` is a
`TextEditRefusal` (`UnmanagedValueChanged`, `UnsupportedValueForm`,
`RepeatedKey`, or `IndentedRoot`) when the refusal names one, and
`MarkdownError::frontmatter_root_indent()` returns the indent alone.

### `--diff` Behavior

`--diff` reports how the document differs from its stored hash, at the
resolution the stored kind affords, and never writes. It exits `1` when any
difference is found (or when there is no stored hash, printing
`No stored hash to compare against`), and `0` when the document is unchanged. The
report is the deliverable, so it goes to stdout either way.

The report shape follows the stored kind:

- `simple` / `fm` / `body`: a single summary line.
- `structured`: two bullet lines distinguishing frontmatter key vs value
  changes and body structural vs semantic-content changes.
- `detailed`: the frontmatter line plus a nested per-section body list
  (content changed, renamed, renamed-and-edited, promoted, demoted, reordered,
  moved, added, removed), in document order.

When the current ignore policy differs from the stored one, an advisory line is
appended; it is never counted as a content change.

### Output Format

**Single file/stdin (bare hash)**

- `simple`: `<frontmatter_hash>-<body_hash>`
- `fm` / `body`: `<hash>`
- `structured`: `<fm>-<fm_keys>-<body>-<body_structure>`
- `detailed`: nested YAML object

**Directory input**

- The directory is named with the same reference forms as a file
  (`md hash '&docs'` is the repository's `docs/`); a relative directory may not
  leave the repository (`failure: invalid-reference`).
- The first place the reference looks that holds a file or a directory decides
  the mode, in the same order a file argument is searched. Run from `docs/`,
  `md hash notes.md` hashes `docs/notes.md` as one document even when the
  repository root has a `notes.md/` directory, and `--diff` and `--save` act on
  that document; with no `docs/notes.md`, it hashes the directory. A place that
  cannot be checked (permission denied, a symlink loop) stops the command with
  `failure: io` instead of moving on to the next place.
- Recursively collects `.md` and `.dm` files.
- Skips hidden (dot-prefixed) directories. All other directories — including
  `node_modules`, `target`, and `vendor` — are traversed, so their Markdown
  contributes to the aggregate fingerprint.
- Ignores non-markdown files.
- Sorts paths before aggregation for deterministic output.

Directory mode is **bare-hash only**: `--save`, `--diff`, and the `structured`
and `detailed` kinds are usage errors (exit status 2). Directory output forms:

- Default: aggregate `<frontmatter_hash>-<body_hash>`
- `--body` or `--frontmatter`: single aggregate hash

### Data Output

`md hash` accepts both output families (see
[Output and Width](./output-and-width.md)). Its formatted outputs print the same text:
the bare hash, the `--diff` report, or the `--save` explanation. A data output prints
one value to stdout and nothing to stderr, so a script can read the hashes and the
comparison without parsing that text:

```json
{
  "mode": "diff",
  "file": "doc.md",
  "kind": "simple",
  "computed": { "kind": "simple", "value": "815b0ef5d2011b2d-6c9e5f541a136ed1" },
  "stored": { "kind": "simple", "value": "815b0ef5d2011b2d-030854cf7785a0ca", "ignored": [] },
  "comparison": {
    "kind": "simple",
    "frontmatter_changed": false,
    "body_changed": true,
    "detail": { "level": "coarse" },
    "ignore_policy": null
  },
  "saved": false,
  "outcome": "failure",
  "diagnostics": [
    {
      "code": "dm.hash.changed",
      "severity": "error",
      "message": "The document differs from its stored hash",
      "source": null, "expected_type": null, "actual_type": null,
      "span": null, "iteration_path": []
    }
  ]
}
```

`mode` is `compute`, `diff`, `save`, or `directory`. `--diff` with nothing stored
reports `dm.hash.no_stored_hash` instead of `dm.hash.changed`. See
[Data Contracts](./data-contracts.md#other-commands).

### Exit Status

- `0`: bare hash printed, `--save` completed (whether or not it wrote), or `--diff`
  found no difference.
- `1`: the command failed: `--diff` found differences or no stored hash, a file
  could not be read, a stored hash is malformed, `--save` refused, or `--save` was
  given stdin.
- `2`: a usage error, such as `--save` with `--diff`, or `--save`, `--diff`, or a
  `structured` or `detailed` kind with a directory.

### Normalization Behavior

**Non-strict mode**

- Frontmatter: canonicalized by sorted keys and canonical-JSON values, so
  object key order is ignored at every depth (including objects inside
  arrays). Array element order still changes the hash.
- Frontmatter keys (`structured`/`detailed` `fm_keys`): sorted before hashing.
- Body: leading/trailing whitespace and blank-line variants are ignored, so
  whitespace-only edits do not change the semantic hash.

**Strict mode**

- Frontmatter: hashes YAML serialization in the author's key order, so
  reordering keys at any depth, nested ones included, changes the hash.
- Frontmatter keys (`structured`/`detailed` `fm_keys`): preserved in document
  order — strict performs no key reordering.
- Body: hashes raw body bytes.
- Body structure (`structured` `body_structure`): a verbatim fingerprint of the
  heading skeleton (level + literal heading text, in document order). The heading
  text is the literal source with only ATX/setext markers and surrounding
  whitespace removed, so inline Markdown is preserved — `# Install *Now*` and
  `# Install Now` are distinct structural headings. It applies no whitespace
  normalization in either mode, so strict does not change it; whitespace-only
  differences in heading *source* surface through the verbatim `body` component
  instead.

### Key Order and Stored Baselines

Reordering frontmatter keys is not a content change in non-strict mode, at any
depth. Both documents below have the same non-strict hash:

```yaml
# a.md                        # b.md
title: Notes                  owner:
owner:                          email: kim@example.com
  name: Kim                     name: Kim
  email: kim@example.com      title: Notes
tags: [b, a]                  tags: [b, a]
```

Changing `tags` to `[a, b]` changes the hash, because a list's element order
is part of its value.

So a non-strict baseline survives a reorder: `md hash --diff` exits `0`, and
`md hash --save` leaves the file untouched and does not bump `last_updated`.

Strict mode hashes the keys in the order the author wrote them, nested
mappings included. Older releases serialized nested mappings with their keys
sorted, so a strict hash stored by one of them can differ from today's strict
hash of the same, unedited document whenever a nested mapping was not already
written in sorted order. Stored hashes are not migrated. To refresh such a
baseline, check it and save it again:

```bash
md hash doc.md --strict --diff   # exits 1: reports a frontmatter change
md hash doc.md --strict --save   # writes the new hash, bumps last_updated
md hash doc.md --strict --diff   # exits 0
```

A stored hash does not record whether it was computed in strict mode, so use
the same mode for `--save` and `--diff`. Saving with `--strict` over a
baseline saved without it (or the reverse) counts as a change and bumps
`last_updated`.

## Lessons Learned

- Non-strict mode is best for change detection where formatting-only edits
  should collapse.
- Strict mode is best when exact serialized content differences matter.
- The library reads no environment; the CLI owns all flag and env parsing and
  passes an explicit options bundle to deterministic library APIs.
- Directory mode is deterministic and optimized for larger doc trees.
