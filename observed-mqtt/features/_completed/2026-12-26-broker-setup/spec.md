---
kind: feature
name: broker-setup
area: observed-mqtt
created: 2026-12-26
status: finalized-spec
depends-on: 2026-12-24-mqtt-package-area
reviewed: true
reviewed-by: codex/gpt-6.3-astra
reviewed-on: 2026-12-26
review-iterations: 2
clarified: false
implemented: true
implemented-by: claude/opus
ready: true
needs-rulings: false
$schema:
    status: |-
        enum(
            draft-spec,
            finalized-spec,
            planned,
            implemented,
            review-findings,
            human-in-the-loop,
            completed,
            on-hold,
            abandoned
        ) -> an indicator of progress for this specification
    reviewed: boolean -> indicates whether the specification file has been reviewed by another agent from the one which created the spec
    reviewed-by: string -> the agent and model used in the spec review
    reviewed-on: date -> the date the spec was reviewed
    review-iterations: number -> the number of implementation reviews have taken place in the review/fix cycle
    clarified: boolean -> indicates whether the specification was built -- _in part_ -- with the 'clarify.md' prompt
    implemented: boolean -> indicates whether this spec's plan has been implemented
    implemented-by: string -> the agent who implemented the plan
human-review: false
---

# Set up brokers once

Today a new user writes a TOML file, supplies any required password in a
separate file and runs `mqttd` to collect messages. Collection starts automatically.
The existing `mqtt connect` retries a configured session and requires a control
token. It cannot set up a broker.

After this feature, the user answers a few questions for each broker once:

```text
❯ mqtt connect --add
Name:           venice
Broker address: mqtts://venice.example.com:8883
Topic filter:   zigbee2mqtt/#
Another filter: homeassistant/#
  Connecting to mqtts://venice.example.com:8883 … it asks for a login.
Username:       historian
Password:       ••••••••
  Connected. Both subscriptions were accepted.
  Any program running as you can publish if this broker login allows it.
  Saved venice.
Collect in the background, and start again at login? [Y/n]
  Service started. Collecting from venice.
```

## 1. Decisions by the author

| # | Decision | Reason |
| --- | --- | --- |
| D1 | A broker is a name, an address, and subscriptions. A login is asked for only when the broker requires one | It is all most users need to know |
| D2 | Passwords are stored in private files, one per broker, not in an OS keychain | `mqttd` reads them unattended, also over SSH and in containers |
| D3 | No `mqtt` command needs a control token | `mqttd` already refuses other users, and the token is an obstacle nobody understands |
| D4 | AI agents are meant to use the MCP server, which requests explicit approval through its host for every dangerous call | The decision belongs to the user at the time of the call |
| D5 | `mqtt` offers to install `mqttd` as a user service | Collection survives a closed terminal and a restart |
| D6 | Configured brokers are chosen with the [ChooseMany](biscuit-tui/lib/src/components/choose_many.rs) component of `biscuit-tui` | One consistent picker across the monorepo |
| D7 | Control grants are removed completely, including their topic limits | The broker can enforce topic limits for all clients |
| D8 | `#`, all topics whose names do not start with `$`, is the suggested subscription | A newcomer does not know the topics yet, and `mqtt topics` then shows them |
| D9 | The address of a broker can be edited, and its history continues | Addresses change on home networks. The name is the identity |

## 2. Current behavior that constrains the design

- `mqttd` needs 1 to 16 configured profiles, but no working connection. It starts
  while brokers are offline and keeps trying.
- It reads its configuration, passwords, and grants only when it starts.
- `connect` and `disconnect` change a session of the running service. A restart
  forgets them.
- The front ends must not link the engine (`just deps-check`), so `mqtt` has no
  MQTT client of its own.
- The [text input](biscuit-tui/lib/src/components/text_input.rs) in `biscuit-tui`
  needs a masked mode for passwords. Its [multiple-choice picker](biscuit-tui/lib/src/components/choose_many.rs)
  already supports selecting zero brokers.
- Use the [standard locations](observed-mqtt/lib/src/locations.rs) in `observed-mqtt`.
  Linux, WSL2 and macOS honor the XDG configuration and data directories.
  Windows uses roaming application data for configuration and local application
  data for history and the service endpoint. See [configuration](observed-mqtt/docs/configuration.md).
- This feature supersedes the token policy and startup-only configuration in
  `2026-12-24-mqtt-package-area`, and its rule that a profile name keeps one
  address for good. Keep its private local connection, single
  archive writer, bounded queues and record of missing messages.

## 3. Commands

| Command | Effect |
| --- | --- |
| `mqtt connect` | In a terminal, a picker of all configured brokers. With none configured, the same as `--add` |
| `mqtt connect --add` | Add a broker, with questions for whatever the options leave open |
| `mqtt connect --profile venice` | Turn one broker on, or retry it now |
| `mqtt disconnect --profile venice` | Turn one broker off |
| `mqtt connect --edit venice` | Edit address, subscriptions and login in place. A blank password keeps it for the same username |
| `mqtt connect --remove venice` | Ask, then remove the broker and its setup-managed password if unshared. Its history stays |

**The picker** shows each name, address and live state. Check profiles according
to their saved `enabled` flag, including those waiting to reconnect. Space toggles,
Enter saves all differences together, and Escape cancels. An unchanged selection
does nothing. When the service is stopped, label the state as stopped.

**Persistence.** Keep TOML version 1. Accept 0–16 profiles, with `profiles = []`
and `version = 1` at the top level when the last broker is removed. Replace
the empty array with profile tables on the next add. Only setup creates a
missing file. Never overwrite an unreadable or invalid file.
New profiles default to `enabled = true`. Disabled profiles remain visible with
their filters and a `disabled` gap. Removal drops them from the picker and
`mqtt connections`. Their history and gaps remain queryable by name until
normal retention removes the records.

**Service health.** With no enabled profiles the service answers queries and
reports `idle = true`, zero ready profiles and `ready = false`. Otherwise
readiness requires writable storage and every enabled profile ready. Disabled
profiles do not block the others. Keep `mqttd health` consistent with readiness,
and `mqttd health --live` successful while the service answers.

**Scripts** can supply the same answers explicitly.

```sh
mqtt connect --add --name venice --address mqtts://venice.example.com:8883 \
    --filter 'zigbee2mqtt/#' --username historian --password-file ./pw
mqtt connect --edit venice --filter 'home/#' --filter 'office/#'
mqtt connect --remove venice --yes
```

- Choose exactly one of `--add`, `--edit NAME`, `--remove NAME` and `--profile NAME`
  when bypassing the picker. Only add accepts `--name`. Add and edit accept `--address`. Repeated
  filters replace the list. Edits preserve omitted settings, existing quality of
  service for retained filters, client ID and enabled state. Require an explicit
  change for scripted edits.
- Choose at most one password source, `--password-file FILE` or `--password-stdin`,
  with a new or existing username. A new username alone means username-only
  authentication. Never reuse the previous user's password. `--no-login` clears
  both credentials and plaintext consent and conflicts with login options.
  No password argument or environment variable is accepted.
- Without interactive input and output, with redirected password input, or in
  data output modes, never prompt or install a service. Require name, address
  and at least one filter on add. Require `--yes` for scripted removal and
  reject it for other actions. Missing answers
  or conflicting options are usage errors (exit 2, empty stdout). A broker
  refusal that prevents saving is an operational failure (exit 1).
- Preserve the [CLI output rules](observed-mqtt/docs/cli.md). Setup reports
  affected names, whether the file changed and application state
  (`applied`, `stopped`, `restart_required` or `failed`). Include these facts
  in error detail after a successful save. A stopped service is a successful
  save, with instructions to start it. A failed application or required restart
  exits 1. Emit one result on stdout and no stderr in data modes. Single-profile
  session commands retain their receipt format and require a running service.

### `mqtt status` when the service is not running

`not running` is reported as a state, with the next step for the situation:

```text
mqttd is not running, so no messages are being collected.

No brokers are configured. Add one to start collecting:

    mqtt connect --add
```

With brokers configured, it lists them and gives the command that starts the
service. Data formats keep the error `mqtt.daemon.unavailable` with the detail
`not_running`. The exit code stays 1. Give this advice only for that detail.
Preserve separate guidance for invalid files and mismatched runtime directories.
Show the selected configuration in start commands and suggest enabling a broker
when all are disabled.

## 4. Adding a broker

```mermaid
flowchart TD
    A[Validate settings and select transport] --> B{Login supplied or kept?}
    B -->|No| C[Try anonymously]
    B -->|Yes| D{Encrypted or plaintext approved?}
    C -->|Access refused| E[Offer login]
    E -->|Login supplied| D
    E -->|Skip after subscription refusal| P
    D -->|Yes| F[Try supplied login]
    D -->|No| X[Correct settings or cancel]
    C -->|Subscriptions accepted| S[Save]
    F -->|Subscriptions accepted| S
    F -->|Login rejected| E
    F -->|Some filters rejected| P[Review rejected filters]
    P -->|Explicit approval| S
    S --> R[Apply to running service or offer startup]
```

- **Identity.** Use the [profile and URL rules](observed-mqtt/lib/src/profile.rs)
  in `observed-mqtt`. Names start with a lowercase letter and contain up to
  32 lowercase letters, digits, underscores or hyphens. Reject duplicates and
  a seventeenth profile before probing. Generate a unique, stable client ID
  `observed-mqtt-<name>-<8 random characters>`. Each trial uses a fresh,
  different ID and a clean session that expires on disconnect.
- **Address.** Full URLs follow the existing rules, including an explicit port,
  no embedded credentials, and preservation of WebSocket paths. For a host or
  IP address try TLS on 8883 first. For `host:port` (including `[::1]:8883`)
  try TLS on that port. Only a refused TCP connection or a definite non-TLS
  response permits an anonymous plain TCP trial on 1883 or the specified port.
  Save the successful explicit URL. A supplied `--ca-file` or client certificate
  requires TLS. A timeout, ambiguous handshake failure, certificate failure or
  MQTT rejection never triggers a downgrade. Offer to correct the address or
  trust bundle. Never skip verification.
- **Topics.** Prompt for one filter per entry so commas and spaces remain
  literal. Validate 1–128 distinct filters with the [topic parser](observed-mqtt/lib/src/topic.rs)
  in `observed-mqtt`. Default new filters to QoS 1 (the receiver acknowledges
  delivery). Suggest `#`, which excludes **all** names beginning with `$`.
  Explain that broad subscriptions use the shared retention budget, by default
  30 days and 10 GiB of payloads across brokers.
- **Protocol.** Try MQTT 5, then 3.1.1 only on version refusal or a close
  before the connection acknowledgment on an established transport. Keep
  the transport fixed. Use an explicit `--protocol 5|3.1.1` or an existing
  profile's version alone when given. Persist the version that worked.
- **Login.** Offer credentials on connection codes 4 or 5 (3.1.1), 0x86 or
  0x87 (5), or an anonymous subscription refusal. Explain that permission
  may be missing even with a login. Show the affected filters locally by
  matching the broker's replies to the input positions. Successful subscription
  replies cannot prove delivery. Never prompt based on silence. Retry a
  rejected login only after correction.
- **Consent.** Before sending even a username over `mqtt` or `ws`, require a
  separate default-no confirmation or `--allow-plaintext`. Store consent only
  for that profile and address. Apply the same check on offline saves.
- **Save anyway.** On an unreachable broker or rejected subscriptions, allow
  an explicit confirmation or `--save-anyway`. Without a successful connection,
  require a full URL and explicit protocol before saving. Never override
  invalid settings, failed certificate verification or rejected credentials.
  If authentication later fails, `mqtt status` and `mqtt connections` suggest
  `mqtt connect --edit NAME`. Do not claim collection until ready.

**The name identifies the broker, not its address.** An address changes when a
router assigns a new IP or a broker moves to another machine. The history then
continues under the same name, with a gap for the time in between.

- `mqtt connect --edit venice --address NEW` tries the new address like a new
  broker, with the saved login if there is one. Plaintext consent does not carry
  over to another address and is asked for again.
- History also continues when the address is changed by hand in `config.toml`,
  and when a name is removed and later added again.
- The questions advise a new name for a *different* broker, because its messages
  would otherwise mix with the old ones. Nothing enforces this.
- Remove the check that refuses a changed address today, its error
  `mqtt.profile.origin_changed`, and the `origin` column of the
  [archive](observed-mqtt/lib/src/store/runs.rs) in `observed-mqtt`. Only that
  check uses them.

### Who makes the trial connection

The hidden `mqttd probe` lets the CLI test a broker before installation without
linking the engine. Prefer the sibling executable, then search explicit PATH
directories, excluding the launch directory and empty entries. Check compatibility
before passing credentials. A missing or incompatible helper stops setup.

Use private pipes for one bounded, versioned JSON request and reply per attempt
(1 MiB maximum each, strict fields). Send one validated candidate, including
the transport, protocol, trial ID, filters, TLS settings and optional login.
Return a typed outcome with connection stage, reason and per-filter grants or
rejections in input order. Return no credentials, topics or received messages.
Use the collector's connection settings, discard trial deliveries and never
publish, reconnect automatically, write files or open the archive. Enforce
10 seconds per attempt including name lookup and subscription replies. On
timeout or cancellation terminate and reap the helper. A malformed reply or
helper failure cannot be treated as an offline broker.

## 5. Storing the configuration and passwords

```text
~/.config/observed-mqtt/
├── config.toml          names, addresses, subscriptions; no password
└── secrets/             mode 0700
    ├── .gitignore       contains *
    └── mqtt-<unique-id> mode 0600, one password
```

### Threat model

| Threat | Protection |
| --- | --- |
| Another user of the machine reads a password | Owner-only directory and files, checked before every write; an owner-only access list on Windows |
| The configuration is shared or committed | It holds only `password_file = "./secrets/mqtt-<unique-id>"`; `.gitignore` covers the directory |
| A password appears in a process list, shell history, log, error, or crash message | No option takes it as text. It is passed through standard input, held in a redacting type, and cleared from setup-owned buffers after use |
| A password crosses the network unencrypted | TLS is tried first. Sending it in the clear needs a "yes" that defaults to "no", saved as `allow_plaintext = true` |
| An impostor imitates the broker | TLS certificates are always verified. Plain TCP cannot authenticate the broker |
| **Not covered:** another program of the same user, `root`, or a backup of the home directory | The files are not encrypted. The setup says where the password is stored, and `docs/security.md` recommends a broker login that can only read |

### Writing

**Why use a fresh filename?** Overwriting a password in place would change the
old configuration even if saving the edit failed. The atomic replacement of
the configuration is the point at which the new password takes effect.

1. Resolve `--config FILE` or the shared default. Keep relative values in TOML
   relative to the selected file's directory, including when the file is a
   symlink. Resolve command-line files from the launch directory. Follow an
   existing configuration symlink to its verified regular target for replacement,
   leaving the link intact. Refuse dangling or changed targets, unsafe ownership,
   read-only mounts and read-only files. For a container, advise editing on the host.
2. Ask questions and probe before locking. All writers lock beside the resolved
   target. Recheck the link, file identity and original bytes under the lock,
   including expected absence on creation. Refuse stale edits and ask the user
   to reopen. Keep the lock through replacement. It coordinates cooperating
   writers only.
3. Copy supplied passwords into new, exclusively created private files.
   Preserve the [password rules](observed-mqtt/lib/src/config.rs) in `observed-mqtt`
   (16 KiB, UTF-8, nonempty after stripping one final line ending). Copy file
   or stdin bytes without stripping twice. Keep an unchanged external password
   reference. Never overwrite or delete user-supplied files. Create the ignore
   file before any secret. Refuse links and unsafe parents inside managed storage,
   including Windows redirections. Apply owner-only access at creation.
4. Use `toml_edit` to preserve comments, ordering and unrelated settings. Validate
   the complete candidate and its referenced files using the same checks as
   `mqttd check`. Flush the new password before replacing the configuration
   with a private temporary file in the target directory. Use atomic replacement
   on each platform. Never delete the original first.
5. Before replacement, cancellation or failure discards staged files and leaves
   the old pair usable. After replacement report the saved state even if reload
   fails. Delete an obsolete secret only after successful application or when
   stopped, and only if setup generated it and the committed file no longer
   refers to it. An interruption can leave a generated file that nothing uses.
   It is as private as the others, so there is no cleanup journal and no
   automatic sweep. `mqttd check` reports how many there are.

`mqttd check` warns about readable external passwords without exposing paths or
contents. Keep read-only mounted credentials usable. Password fields must also
suppress input history, clipboard export, debug output and accessibility values.
Do not promise erasure of copies in third-party libraries or operating system
buffers.

## 6. Applying changes without a restart

### Who saves and who applies

- **Setup and picker.** The CLI writes the file once. When a service is running,
  request `reload` after saving. Expose the same operation as `mqttd reload` for
  hand edits and recovery. It asks the running service to reread its own startup
  file. The request carries no path, file content or credentials. Return the
  added, changed, removed and unchanged names, plus any settings requiring
  restart. Repeating a successful reload makes no further changes.
- **Target selection.** For setup, use the selected file's effective runtime
  directory. Refuse conflicting `--runtime-dir` or `MQTT_RUNTIME_DIR` before
  writing. Verify that the service uses the same configuration and relative
  path base through a local-only identity check, excluded from MCP results.
  Refuse mismatches or incompatible versions. The reload repeats the check, and
  a mismatch then reports the edit as saved but unapplied. A service that
  restarted in between needs no special case, because it read the saved file and
  a repeated reload changes nothing. Only the specific `not_running` result
  permits proceeding offline. For hand edits changing `runtime_dir`,
  address `mqttd reload --runtime-dir DIR` to the old directory.
- **Single-profile connect and disconnect.** Keep one operation per request
  across CLI, library and MCP. The running daemon records the request before
  editing its own `enabled` flag under the shared lock. Refuse if the file
  has unapplied edits, so approval for one broker cannot apply unrelated
  changes. Apply through the same reload logic. No write is needed if already
  in the requested state. Connecting retries a waiting broker immediately
  without disturbing a ready connection. Return `session_requested` for
  connect and `disconnected` only after stopping. A required write to a
  read-only configuration fails without a temporary session override.

**Why two paths?** The first broker must be configurable before the daemon
exists. A running service must still record a session request before changing
anything. File edits are local configuration actions, like manual edits.
The resulting reload is an administrative operation and does not publish or
issue individual session requests. Record reload intent and outcome with its
request ID, independent of any one profile. A failed recording leaves the live
configuration unchanged. Report a previously saved edit as pending.

### Applying a snapshot

1. Serialize reloads and session changes. Read one coherent snapshot under
   the edit lock. Validate all profiles and referenced
   files before stopping anything. For changed `data_dir`, `runtime_dir`,
   `storage` or `limits`, report `restart_required` and apply **none** of
   the snapshot. On invalid input return the typed failure and keep collecting
   with the previous settings.
2. Compare by name and effective settings, including credential and certificate
   contents even when paths are unchanged. Ignore comments and profile order.
   Prepare replacements before retiring old sessions. Keep unaffected queues,
   connections and watches. Stop accepting work on a retiring session, finish
   accepted writes and record any losses. Never transfer pending publishes or
   acknowledgments to a replacement. End affected watches promptly with
   `mqtt.watch.uncovered` when coverage ends.
3. Have the sole archive writer register new profiles and close coverage with
   corresponding gaps in one transaction. Use `disabled` for removal or
   disabling and the existing startup gap while attempting a replacement.
   Resume coverage only on subscription acknowledgment. On a storage failure
   during transition fail closed through the daemon's existing failure path.
   Never report partial success as a completed reload.
4. Report application separately from broker readiness. A valid offline broker
   enters normal retry. If the reply is lost after saving, show the request ID
   and advise checking status before acting. Never undo a committed edit over
   another writer's changes. A restart reads the committed file.

## 7. The background service

`mqttd service install | uninstall | start | stop | status` manages a service of
the current user. `mqtt connect` offers it after the first broker is saved and
calls the same code through `mqttd`. It never asks for administrator rights.

| System | Mechanism | Starts |
| --- | --- | --- |
| Linux, WSL2 with systemd | systemd user unit, `Restart=on-failure` | At login. At boot where lingering is already enabled. Explain `loginctl enable-linger` without changing it |
| macOS | launchd user agent | At login |
| Windows | Scheduled task of the user, without a window | At login |
| No service manager, such as WSL2 without systemd | None | The message gives `mqttd run` |

- Install one managed definition per user. `install [--config FILE]` registers
  it for login and starts it now. Store absolute executable and configuration
  paths, preserve required directory overrides, escape arguments for the
  service manager and include no credentials. Refuse foreign definitions and
  attempts to redirect an existing installation to another file.
- Repeating an action already satisfied succeeds. `stop` leaves login startup
  enabled. `uninstall` stops and removes only the managed definition, preserving
  configuration, passwords and history. `status` distinguishes unavailable
  manager, absent definition, installed but stopped, and running.
- On the first successful interactive add to an empty configuration, offer
  installation only if no service is installed or running. For an installed
  but stopped service offer `start`. Declining or lacking a manager leaves
  the file saved and prints the applicable foreground and service commands.
  Never start a second copy alongside a foreground daemon.
- Wait up to 10 seconds for the intended daemon to answer a liveness check.
  An offline broker does not mean startup failed. On failure give a sanitized
  reason and instructions for inspecting the manager's logs locally. Never
  copy arbitrary log lines into command output.

## 8. Permission to change things

### Local access and receipts

Remove `[control]` (including disabled examples), grants, tokens, principals,
`--control-token-file`, token-based capability reporting and grant-only errors.
Reject any remaining `[control]` as unknown. **A formerly read-only deployment
can now publish if its broker login can write.** Explain this before the first
setup save and in deployment instructions. Recommend a subscriber-only login.
Keep owner-only directories, local sockets or named pipes and peer verification.

Use version 2 for the [local request and response protocol](observed-mqtt/lib/src/wire.rs)
in `observed-mqtt` because removing token fields and changing receipts breaks
compatibility. Reject mixed versions with `mqtt.daemon.incompatible` before
side effects. Update the library client and embedded collector together.
All local callers can look up a retained receipt with `mqtt status --request-id`
or `mqtt_status`. Missing and expired IDs return no receipt. The reported
origin (`cli`, `mcp` or `library`) is a caller claim, never authorization.

Preserve payload limits, exact topic confirmation for retained changes, and
the [control guarantees](observed-mqtt/docs/control.md) for recording and
delivery. Reject duplicate request IDs during retention. Finish accepted work
even after caller loss and wait for it at shutdown. An unresolved request
becomes `unknown` on restart. Never replay it. Keep receipt metadata free of
payloads and credentials. Change the [initial archive schema](observed-mqtt/lib/migrations/0001_history.sql)
in `observed-mqtt` directly for profile-independent reloads and origin. It has not
been released, so there is no archive to migrate. If a release comes first, add
a migration instead.

### Approval through MCP

**The MCP server** still offers only reading unless its host starts it with
`--allow-control`. Then:

- Every `publish`, `clear_retained`, `connect`, and `disconnect` call asks the user
  through an MCP form inside `mqtt-mcp` before sending the change to `mqttd`.
  Validate first, bind approval to the exact validated arguments and call ID,
  and require an accepted form with an affirmative boolean. Check the launch
  flag and negotiated form support on invocation as well as discovery.
- Show action and profile. For session changes explain that the selection
  survives restart. For publishes and deletions show the exact topic, QoS and
  retained effect. Escape control characters and delimit untrusted text.
  Show a bounded payload preview (base64 for binary), decoded byte count and
  a clear truncation notice. Never truncate the target or log the form.
- Only an explicit approval proceeds. Declining, closing, an error, or 2 minutes
  without an answer denies the call. Before approval, treat cancellation, malformed
  answers and lost clients the same way. Return a typed tool error when possible,
  with no daemon request or receipt. Never reuse an answer.
- If the host does not support form elicitation, these tools are not offered. A tool
  annotation alone is not permission, because a host may ignore it.
- Keep setup, reload, probe and service management out of MCP.

**What this does not guarantee.** `mqttd` cannot tell `mqtt-mcp` from `mqtt`, since
both run as the same user. An agent that may run shell commands can run
`mqtt publish`, and a host could answer the question by itself. Removing local tokens accepts this risk.
The dependable limit is a broker login that may only read, or may write only to
chosen topics. The documentation must say so plainly.

## 9. Work by package

| Package | Change |
| --- | --- |
| `biscuit-tui` | A masked mode for [TextInput](biscuit-tui/lib/src/components/text_input.rs) with no value in the display, `Debug`, or accessibility text |
| `observed-mqtt` | Configuration editing, private secret files, `enabled`, `reload`, dynamic profiles in the engine, probe; removal of control tokens |
| `observed-mqtt-daemon` | `probe`, `service`, `reload` |
| `observed-mqtt-cli` | The `connect` flow, picker, and status text; `biscuit-tui` as a dependency |
| `observed-mqtt-mcp` | Elicitation, with rmcp's `elicitation` feature |

Update the shared operation registry with explicit exposure per interface.
Keep parity tests for shared operations and test the administrative exclusions.
Update output schemas, recorded replies, error catalog and its frozen tests,
help, completions and container examples. Register distinct typed errors for
stale edits, service target mismatch, probe failure and MCP approval failure.
Keep secrets, topics and payloads out of diagnostics. Display rejected filters
only in the interactive review, never in error text.

Update package READMEs, configuration, collection, history, control, security,
daemon, CLI, MCP, deployment, testing and dependency documentation, including
the workspace dependency list for crate changes. Update the `observed-mqtt` and
`biscuit-tui` repository skills and publish the `use-mqtt` caller skill from
`observed-mqtt` with `just publish-skills`.

## 10. Acceptance

| # | Outcome | Evidence |
| --- | --- | --- |
| A1 | From no configuration to stored messages with `mqtt connect --add` alone | L2 test with a scripted broker and simulated service manager |
| A2 | Access refusals prompt for a login, silence does not, in both protocol versions | L1 against scripted brokers, including one that refuses only subscriptions |
| A3 | No password in arguments, environment, output, logs, `Debug`, or `config.toml` | L1 that searches all of them for a marker password |
| A4 | A failed certificate check never leads to an unencrypted attempt | L1 that records every connection |
| A5 | Password files are private when created on Linux, macOS, and Windows, and unsafe directories are refused | L1 on each system |
| A6 | Adding a broker keeps the comments of `config.toml`; failure before replacement preserves the old password and file, interruption after replacement preserves the new pair | L1 with injected failures, recovery and concurrent edits |
| A7 | Changing one broker does not interrupt another | L1 that counts connections across a reload |
| A8 | The picker's choice survives a restart | L1 and L2 |
| A9 | Without approval, no MCP call changes anything: declined, closed, timed out, or unsupported | L1 for each case |
| A10 | The service definition is correct and `install` is repeatable | L1 on the generated definition per system; a manual run on each, since tests must not alter the user's services |
| A11 | No prompts or password leaks from incomplete scripts, helper failure or cancellation | CLI process tests for exit codes, stdin, output schemas and helper timeout |
| A12 | Empty, disabled, removed and re-added profiles preserve the readiness rules. A changed address keeps the history under the name | Restart and reload tests, including old history after an edited address and after adding a name again |
| A13 | Invalid changes and restart-only settings leave every live session intact | Test stale files, mismatched services, read-only settings and password rotation at an unchanged path |
| A14 | No publish or acknowledgment crosses a replaced connection | Interrupt reload during ingestion, watch and publish. Verify gaps, receipt lookup and duplicate rejection |
| A15 | Approval covers one call only | Test concurrent forms, binary previews, malformed responses, direct hidden calls and one approved request |
| A16 | Old tokens and mismatched programs cannot silently change behavior | Test version rejection, removed options, container configuration and shared replies |

Use `just test`, `just test-l2` and `just lint` in the affected areas. Keep
terminal tests headless and isolated from real user directories and services.
Use the existing scripted brokers and test toolkit. Check service fallback on
WSL2 without a user manager as well as the managed path.

## 11. Out of scope

OS keychains, client certificates in the questions (they remain available in the
file), brokers found automatically on the network, system-wide services, and
managing a containerized `mqttd` from the host.