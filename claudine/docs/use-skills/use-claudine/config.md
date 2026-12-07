# Configuration: hooks, actions, TTS, Protect, MCP, shared resources

## Config files

- **Locations.** `~/.claudine/config.yaml` (user) and `<repo>/.claudine/config.yaml`
  (repo). Both are YAML, validated against the shipped schema
  `claudine/registration/claudine-config.yaml`. A legacy JSON5 `config.json` beside
  either is converted on the next load and renamed `config.json.bak` (its
  comments are not carried over). The conversion writes actions and routes
  in the keyed form below; if the schema refuses the converted value, nothing
  is written and `config.json` is left as it was.
- **Creating it.** The first run creates the user file. Edit it with
  `claudine config`, a TUI.
- **Shape.** The format is flat:

  ```yaml
  tts: true                       # or false (default), or { provider, voice, gender, prewarm }
  messenger: { … }                # chat routes for `message` actions
  logging: true
  protect: true                   # or { enabled, rules: { <group>: false | {enabled, allow_paths} }, custom_patterns: [...] }
  actions:
    "<event>": [ … ]              # hook actions; a written list needs at least one
  matchers:
    "<event>": "expr or regex"
  preferred_agent: claude         # initial provider highlighted in review
  canonical_provider: claude      # the provider whose skills/commands/agents are the source of truth
  prompt_for_missing: false       # ask on a TTY for missing required document values
  steering:
    automatic:
      enabled: true
  ```

- **Old format.** A legacy `config.json` with `version` and `providers` keys is
  treated as the old format: it's renamed to `config.json.bak` and setup runs
  again.
- **`null` is the same as leaving a key out**, in both files. In the user
  file, a missing or `null` setting takes its default, and every default is
  filled in, optional ones too: `tts: { provider: say }` reads as
  `{ provider: say, gender: female, prewarm: true }`, and a missing
  `steering` reads as `{ automatic: { enabled: true } }`.
- **Empty values are errors**: an event list `[]`, a blank matcher `""`, or
  a blank TTS `provider`. Leave the key out instead.
- **How a bad file is reported.** A configuration problem is `config/*`
  (`config/invalid-value`, `config/malformed`, `config/malformed-path`,
  `config/missing-file`), located at the problem. Match its
  `detail.reason` token, never the message: `unknown_setting`,
  `invalid_setting`, `syntax`, `yaml_parse`, `json5_parse`,
  `config_not_found`, `mcp_server_not_found`, and so on, with typed facts such as `property`
  (the JSON pointer) and a quoted `parser_message` or `validator_message`.
  An `invalid_setting` record also names the broken rule in `detail.rule`
  (`type_mismatch`, `constraint_violation`, `missing_required`,
  `no_form_matches`, `exclusive_settings`, `requires_one_of`, `flat_entry`,
  and so on) with its operands as facts: `actual_type`, the masked `value`,
  and the limit that applies (`minimum`, `minimum_items`, `pattern`,
  `missing_key`, `replacement`), or `name` and `other` for a pair of
  settings.
  A YAML file that does not parse is `config/malformed` with
  `reason: yaml_syntax` and the YAML parser's own words in
  `parser_message`.
  A check made after the schema passes (an unknown active messenger
  configuration, a command that is not on `PATH`, an exit-expression scope
  naming an unknown agent, …) sends its own `detail.rule` token, such as
  `messenger_active_unknown`, with `detail.name` and `detail.value`. In a
  `--dry-run` report, `detail.real_run` says what
  a real run would do (`refuses_permission` or `refuses_file`).

`preferred_agent` (also spelled `favorite_agent`) seeds provider
review. For headless selection, supply `agent` through frontmatter,
a setter or an applicable default.

### Repository overrides

The repository file holds overrides only. A missing or `null` override
inherits the user's value; a written one replaces it.

```yaml
# <repo>/.claudine/config.yaml
canonical_provider: codex
active_messenger: team          # one of the user's routes; null inherits
actions:
  session_start:
    - bash: { command: ./repo-notify.sh }   # replaces the user's session_start actions
steering:
  automatic: { enabled: false }
```

- **An empty override is an error**: `actions: {}`, `matchers: {}`,
  `steering: {}`, `steering: { automatic: {} }`, and `session_start: []`.
- **A repository can't turn messaging off.** `active_messenger: null`
  inherits the user's route, and `claudine config` has no "(disabled)"
  choice. It also can't clear an event's actions, only replace them.

## Hook events and actions

Claudine registers a hook for every event of every installed agent. It maps
those native events onto one **unified** event set.

- `claudine hooks` shows the providers and which events each supports.
- `claudine hooks --support`, `--mapping`, `--describe`, and `--variables`
  show the support levels, the mappings, the payload schemas, and the
  variables you can use.
- `claudine actions` shows what you've configured.

Each entry under `actions.<event>` is a one-key mapping: the key is one of six
types and holds that type's fields. Every type also accepts `when`, and
unknown fields are rejected. The older flat form (`- type: bash` beside
`command:`) no longer loads; the error spells the keyed form.

```yaml
actions:
  "<event>":
    - sound_effect: { effect: crowd-applause, volume: 0.5 }
    - speak: { message: "{{ hook.tool_name }} finished" }
    - bash: { command: notify-send done }                        # fixed 3 s timeout
    - call: { command: ./gate.sh, mapper: { type: exit_code } }  # the ONLY blocking action: 0 = allow, 2 = deny
    - report: {}
    - message: { message: Agent needs you }
```

Messenger routes are keyed the same way:
`messenger.configurations.<name>: { slack: { channel_id: C012345ABC } }`.
The route kinds are `discord`, `slack`, `signal`, `whatsapp`,
`discord_webhook`, and `slack_webhook` (snake_case only). An action or route
with no fields to set is written `{}` (`report: {}`, `slack_webhook: {}`);
`null` in place of the fields is an error.

- `call` mappers: `exit_code`, `json_field`, `json_object`, and `regex`.
- `hook.*` holds the event payload.
- Event names come from `claudine hooks --describe`.

Event logging isn't an action type: the top-level `logging` setting (on by
default) writes every event to `~/.claudine/logs/`.

These hook actions are for **agent hook events**. They're a different thing
from **document lifecycle events** in a prompt's frontmatter
([lifecycle.md](lifecycle.md)).

### TTS

| `tts` value | Hook `speak` | Lifecycle `say` |
|---|---|---|
| absent or `false` | off | auto-detect the best local TTS |
| `true` | on, auto-detect | auto-detect |
| `{ provider, voice, gender, prewarm }` (all optional) | on, with these settings | these settings |

`voice` may be `{ male, female }`. `null` means the same as leaving a key
out; unknown keys are rejected. `prewarm` (default on) prepares early phrases
ahead of time.

### Protect

Protect is **on by default**. It checks shell commands, write paths, and MCP
responses against built-in rule groups:

- `rm -rf`
- `git push --force`
- `curl | bash`
- credential exfiltration
- prompt injection
- sensitive paths
- and others

The result is **Allow** or **Block**. A block becomes the provider's deny
response, and there's no per-run bypass. To allow something, disable that
group or add `allow_paths` under
`protect.rules.<group>`. `custom_patterns: [{ name, pattern, surface? }]`
adds your own rules.

## Shared resources

```bash
claudine skills            # report: canonical provider, resources by scope, problems (Missing, Invalid, BrokenLink, NoLinks)
claudine skills --fix      # create directories and symlinks so every installed agent sees every skill
claudine commands [--fix]  # slash commands
claudine agents [--fix]    # agent / subagent definitions
claudine skills rust-testing   # one skill's structure
```

- **Scope.** Resources are always read from **user** scope, and also from
  **repo** scope inside a git repository.
- **Filters.** `x` selects, `-x` or `!x` excludes, and `x!` matches
  exactly.
- **The canonical provider.** `--fix` needs one set for the repo. Set it in
  `claudine config` → Preferences.
- **Formats vary by provider.** Goose and Kimi agents are YAML and can't be
  the canonical provider. Kimi commands are built-in only.
- **`claudine sync` touches hooks only**, not these resources.
- **`--repo` on a wrapper** (`claudine claude --repo`) shows the agent only
  repo-scoped resources.

## MCP

- **Files.** The catalog is `~/.claudine/mcp/catalog.json`, with
  `defaults.json` and `provider-state.json` beside it. A repo
  `.claudine/mcp.json` replaces the user defaults.
- **Commands:**

  ```bash
  claudine mcp                       # list (same as `mcp list [filter] [--alias]`)
  claudine mcp init | check | sync   # sync PULLS from provider configs into the catalog
  claudine mcp add local|remote …
  claudine mcp config <q> | default [--repo] [ids] | alias <name> <alias> | remove <q>
  claudine mcp export <provider> [--scope user|repo] [--apply]   # PUSH into a provider's own config
  ```

  Add `--json` to any of them.

- **At launch.** `--mcp` turns on the effective defaults. `--use id,alias`
  adds specific servers and implies `--mcp`. A non-interactive prompt can
  name servers with `#tag`, and `--strict` makes an unknown tag an error.

| Provider | Import/export | Injected at launch |
|---|---|---|
| Claude | ✅ | ❌: use `mcp export claude --apply` |
| Codex, Gemini | ✅ | ✅ (per-launch overlay) |
| OpenCode | ✅ | ✅ (`OPENCODE_CONFIG_CONTENT`) |
| Kilo | — | ✅ (`KILO_CONFIG_CONTENT`) |
| Goose, Kimi, Qwen | ❌ | ❌ |

Remember the direction: `sync` pulls from provider configs into the
catalog, and `export` pushes the catalog into a provider's config.

## Making Claudine's schemas visible to `md` and DMLS

The `claudine` binary has its schemas built in: the files of
`claudine/registration/` (the trigger files, the libraries they import, the
`kind: sequence` YAML definition, and the namespace files of the globals
`seq`, `loop`, and `group`). `md` and DMLS read them from Claudine's host
registration, which Claudine's setup publishes and registers in
`~/.darkmatter.yaml`, so a Claudine document is typed in any folder. The
editor's lifecycle checks come from the generated lifecycle artifact the
registration carries.

```text
~/.claudine/registrations/darkmatter/
├── manifest.yaml           lists every file below with its digest
├── globals.lifecycle.json
└── schemas/…               the files of claudine/registration/
~/.darkmatter.yaml:
  register:
    - ~/.claudine/registrations/darkmatter/manifest.yaml
```

- **Setup order and upgrades.** Setup publishes the bundle first, in the
  installed format (a format 4 bundle stays format 4; a fresh home gets
  format 3), upgrading an older format 1 or format 2 installation in place
  to format 3 (writing
  `manifest.yaml` last; a failed publish stops setup before anything else is
  written), then writes Claudine's config and the `permissions` handshake,
  then adds the `register` entry (replacing the old
  `~/.claudine/darkmatter-host.yaml` entry if there is one, while keeping
  unrelated entries and comments), then deletes the old
  `~/.claudine/darkmatter-host*` files. It never edits a repository's
  `.darkmatter.yaml`.
- **Don't edit the published files.** `md` and DMLS check each member (and
  any derived `.facts.json` companion) against the manifest's digest; one edited, missing, or half-written file makes them refuse the
  whole registration with a `integration/conflict`, `integration/malformed`, `integration/missing-file`, `expression/unknown` warning. `claudine doctor`
  reports a missing file or companion (or an unsupported manifest format
  version) as an `error` and a modified file or companion as a `warn`;
  `claudine doctor --fix` restores them in place. `claudine` runs are
  unaffected, since they use the built-in copy.
- **Inspect or republish** with `claudine registrations` (hidden from
  `--help`). With no argument it lists every inventory entry as JSON
  (`kind`, `filepath`, 16-digit XXH64 `hash`, and optional `name`), covering
  `manifest`, `lifecycle`, `schema-trigger`, `schema`, `yaml-schema`,
  `namespace-schema`, `expression-schema`, `mutation-schema`, and
  `expression-facts`. `claudine registrations publish` installs format 4
  (the `kind: sequence` definition also declares `list-rendering`, so `md`
  and DMLS can read a sequence file as a list; a Darkmatter that reads only
  format 3 refuses it whole), rewrites only the files that differ, writes
  `manifest.yaml` last, prints the file list as JSON, and never edits
  `~/.darkmatter.yaml`. `just install` runs it for
  you. If the `register` entry itself is gone, run `claudine doctor --fix`
  or add it back by hand.
- **Change a Claudine key's type** with a `kind: schema-trigger` file in a
  schema location (`SCHEMAS_DIR`, a `schemas/` folder, or `~/schemas`) or
  with the document's own `$schema`. Both apply above Claudine's schemas. A
  same-named copy of a Claudine file there is just another trigger: it
  doesn't replace Claudine's.

::file ../../topics/default-models.md interpolate=false
