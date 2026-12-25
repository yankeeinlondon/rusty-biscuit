---
kind: canonical-documentation
blast_radius:
  - claudine/cli/src/commands/registrations.rs
  - claudine/lib/src/composition/registration.rs
  - claudine/justfile
---
# Claudine's `registrations` command (maintainers)

`claudine registrations` shows, and installs, the files Claudine registers
with Darkmatter: the schemas of `claudine/registration/`, the generated
lifecycle artifact, and the `darkmatter-host` manifest that lists them. `md`
and DMLS read that installed set to understand Claudine documents (see
[Schemas → The published host registration](../topics/schemas.md#the-published-host-registration)).

The command is hidden from `claudine --help` because it is a maintenance
tool: `just install` calls it, and you call it to check what a binary would
install or to repair an installation. It needs no Claudine or Darkmatter
configuration and never changes either.

## Usage

```sh
# List every file this binary would install.
claudine registrations

# Print one file with its exact contents (the path exactly as listed).
claudine registrations schemas/seq.yaml

# Install the set under ~/.claudine/registrations/darkmatter/.
claudine registrations publish
```

| You type | It does | Reads or writes |
| --- | --- | --- |
| `claudine registrations` | prints a `file[]` list | nothing on disk |
| `claudine registrations <filepath>` | prints that file's `file_details` | nothing on disk |
| `claudine registrations publish` | installs the set, then prints the list | only `~/.claudine/registrations/` |

Listing and printing describe the copy compiled into the running binary,
not what is installed, so they work before anything was ever published.
`publish` is a reserved word, never a file path: every published path ends
in `.yaml` or `.json`.

## Which format it installs

The command lists, prints, and publishes the **format 4** registration.
Format 4 is the same set of files as format 3, except that the
`kind: sequence` definition (`schemas/formal-sequence-file.yaml`) also
declares `list-rendering`, so `md` and DMLS can read a `kind: sequence` file
as a list (its rows are under `sequence`). Claudine generates that block
from its sequence reserved-key catalog when it builds the format 4 set; the
file in `claudine/registration/` does not contain it.

| What you run | Format it writes |
| --- | --- |
| `claudine registrations publish` (and `just install`) | always format 4 |
| `claudine setup`, `claudine doctor --fix` | the format already installed (3 or 4); format 3 in a fresh home, over a format 2 manifest, or over a manifest whose format Darkmatter does not accept; nothing over a manifest from a newer Claudine (see below) |

A manifest whose `format_version` is newer than this Claudine publishes
(format 5, say) was installed by a newer Claudine. Setup and the repair
never write over it: `claudine setup` stops with an error before it writes
anything, its configuration included:

```text
`/home/you/.claudine/registrations/darkmatter/manifest.yaml` declares host registration format version 5, which is newer than this Claudine publishes, so it was left as it is and nothing was published. Update Claudine, or run `claudine registrations publish` to replace it with this Claudine's registration
```

and `claudine doctor` reports it as an `error` that `--fix` does not
repair. This happens when an older `claudine` is still first on your
`PATH` after an upgrade. Update that `claudine`, or, to go back to this
Claudine's registration on purpose, run `claudine registrations publish`,
which installs format 4 whatever is installed.

Publish format 4 only once every Darkmatter (`md`, DMLS) that reads it is
new enough: a Darkmatter that reads only format 3 refuses the whole
registration with `unsupported host registration format version 4`, and
then knows none of Claudine's schemas. Until you publish, setup keeps a
format 3 installation working. To go back, publish format 3 from a
library caller, or delete `~/.claudine/registrations/darkmatter/` and run
`claudine setup`.

### Upgrading an installation to format 4

The format matters only to `md` and DMLS: a `claudine` run always judges
documents with the copy compiled into the binary, whatever is installed.
Upgrade the readers first, then publish:

```sh
# 1. Upgrade Darkmatter's readers (from a checkout: in darkmatter/).
just install          # md
just install-dmls     # DMLS
# 2. Then publish Claudine's format 4 registration.
claudine registrations publish
# 3. Check what is installed.
grep format_version ~/.claudine/registrations/darkmatter/manifest.yaml   # format_version: 4
```

Claudine's own `just install` ends with step 2, so run it after step 1,
not before: run first, it puts a format 4 registration in front of the old
readers.

Until every reader and the registration are upgraded, one of two mixed
states holds:

| Installed registration | Reader (`md`, DMLS) | What you get |
| --- | --- | --- |
| format 3 | knows format 4 | Everything works as before: Claudine's schemas, triggers, completion, and diagnostics load, and a `kind: sequence` file validates. In `md` and DMLS, `load_data('./steps.yaml')` of a `kind: sequence` file returns the mapping as written, because format 3 declares no list kinds; run `claudine registrations publish` to get rendered rows there. A document Claudine composes always gets rendered rows, from the registration compiled into Claudine. |
| format 4 | knows only format 3 | The whole registration is refused with `unsupported host registration format version 4; update Darkmatter and the host tool, …`. `md` and DMLS then know none of Claudine's schemas and read its documents as plain `md` documents until you upgrade the reader (or reinstall format 3, as above). |

A `kind: list` file is Darkmatter's own format, so `load_data` renders it
under any registration.

Once both sides are on format 4, `md` and DMLS treat `kind: sequence` as a
list kind: `load_data` of a sequence file returns its rendered rows, as it
does for a `kind: list` file (see
[Sequences → Reading a whole file](../topics/flow-control/sequences.md#reading-a-whole-file-list-sequence-document-or-data)).

What makes the difference is one generated block. The `contents` that
`claudine registrations schemas/formal-sequence-file.yaml` prints is the
authored file followed by:

```yaml
# Generated by Claudine for its format 4 registration from the sequence reserved-key catalog.
list-rendering:
    rows-property: "sequence"
    execution-keys: ["compose", "inline-compose", "prompt", "shell", "side_effect", "group", "task", "sequence", "with", "default-values", "timeout", "operation", "flow", "when", "loop", "initialize", "start", "success", "failure", "blocked", "cancelled", "finalize", "$schema", "$state", "template"]
    reserved-keys: ["id", "sequence_id", "is_first", "is_last", "index", "count", "run_id", "previous", "next", "outputs", "seq", "setup", "teardown", "execution", "fail_fast"]
    execution-only-keys: ["sequence_id", "run_id", "previous", "next", "outputs"]
    reserved-template-keys: ["group", "loop", "$state", "template", "default-values", "$schema"]
```

[Schemas → The published host registration](../topics/schemas.md#the-published-host-registration)
explains what each field means for a row.

## Output

Every form prints one pretty-printed JSON document and a newline to stdout,
and nothing else there. Errors and their causes go to stderr with a nonzero
exit status, and stdout stays empty.

A listing is an array sorted by `filepath`. It always includes the manifest
(`kind: manifest`) and the lifecycle artifact (`kind: lifecycle`), followed
by one entry for each file of `claudine/registration/` under `schemas/`
(17 entries in all today). The start of a real listing:

```json
[
  {
    "kind": "lifecycle",
    "filepath": "globals.lifecycle.json",
    "hash": "65b2a01fc37ee498"
  },
  {
    "kind": "manifest",
    "filepath": "manifest.yaml",
    "hash": "c267e7f25cd136dd"
  },
  {
    "kind": "schema",
    "filepath": "schemas/action.yaml",
    "hash": "3aacfe80b81d5c8b"
  },
  {
    "kind": "schema",
    "filepath": "schemas/claudine-config.yaml",
    "hash": "3156d81967419cca"
  },
  {
    "kind": "schema-trigger",
    "filepath": "schemas/composition.yaml",
    "hash": "da76020c2097827c",
    "name": "composition"
  }
]
```

The hashes change whenever a file's bytes change, so compare them between
two binaries, or between a binary and an installation, rather than with
this page.

| Field | Meaning |
| --- | --- |
| `kind` | `manifest`, `schema-trigger`, `schema`, `yaml-schema`, `namespace-schema`, `expression-schema`, `mutation-schema`, `expression-facts`, or `lifecycle` |
| `filepath` | the path inside `~/.claudine/registrations/darkmatter/`, written with `/` on every OS |
| `hash` | XXH64 (seed 0) of the file's exact bytes, as 16 lowercase hexadecimal digits |
| `name` | the file's display name; the key is absent when the file declares none |

Printing one file adds `contents`, its complete text. The files are UTF-8,
so encoding `contents` as UTF-8 gives back exactly the bytes `hash`
describes. A path that is not in the listing, in any other spelling
included (`./schemas/seq.yaml`, a backslash), exits 1 with nothing on stdout:

```text
Error: `./schemas/seq.yaml` is not a published registration path; run `claudine registrations` for the list
```

The manifest's `contents` is the format 4 `darkmatter-host` manifest
Darkmatter reads. `files` lists every YAML schema member (excluding
`globals.lifecycle.json` and any derived `.facts.json` companion),
`lifecycle` names the lifecycle artifact, and `digests` lists every other
file — including derived `expression-facts` companions — with its BLAKE3
digest (a different hash from the listing's XXH64 `hash`):

```yaml
# Written by Claudine from the registration compiled into it, and rewritten when that changes; do not edit.
kind: darkmatter-host
format_version: 4
host: claudine
version: "0.1.0"
files:
    - "./schemas/action.yaml"
    # … every other YAML member under schemas/, in path order
lifecycle: "./globals.lifecycle.json"
digests:
    "./globals.lifecycle.json": "73347213b879e94fe6fc409e460f322fd03825d329e82d43b8163b35d367901a"
    "./schemas/action.yaml": "b89504d935dc16eaa8b837245bbd244c33f59a7ac31e904f346d46bef833651f"
    # … one digest for each YAML member, lifecycle artifact, and derived expression-facts companion
```

## Publishing

`publish` writes only files whose bytes differ, and the manifest last, so a
reader sees either the old set or the new one. When the installation is
already current it writes nothing (every file keeps its modification time)
and still prints the list. It refuses to write through a symbolic link or
junction, or over something that is not a directory where one belongs; the
error names the path. Such a link is almost always found before anything is
written. If a publish stops partway (a link appeared during it, or a file
could not be written or removed), the error lists every file it already
wrote or removed, for example
`the registration was only partly published; already changed: removed ~/.claudine/registrations/darkmatter/.claudine-tmp-…`.
The manifest is written last, so the old one still stands, and publishing
again finishes the job.

Publishing never edits `~/.darkmatter.yaml`. The `register` entry that
points `md` and DMLS at the manifest is added by Claudine's first-run setup.

Apart from `claudine setup` and `claudine doctor --fix`, no other
`claudine` command reads or repairs the installed files. If a file is
missing or edited, run `claudine registrations publish` (or
`just install`) to restore it; until then `md` and DMLS refuse the whole
registration (see
[Schemas → Hand edits, recovery, and overrides](../topics/schemas.md#hand-edits-recovery-and-overrides)).

## How `just install` publishes

`just install` in `claudine/` builds Claudine with `just build --release`,
installs it with `cargo install`, and then runs `just publish-registrations`.
That recipe runs `registrations publish` with the release binary it just
built, found in Cargo's target directory (`cargo metadata`, `.exe` on
Windows), never a `claudine` found on `PATH` or in the install root, which
could be an older build. Install flags such as `--root` or `--force` change
where the binary goes, not what is published. A failed publish fails
`just install`.

```sh
# Publish from the current worktree's release build without reinstalling.
just publish-registrations
```
