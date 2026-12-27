---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: medium
      description: Shared setup prompts trim literal filters, usernames, and file paths
      result: fixed
    - id: R1-F2
      priority: high
      description: Picker keyboard behavior lacks Level 3 verification
      result: fixed
human-review: true
human-review-items:
    - |-
        After the repair cycle, complete the specification's manual background-service checks in disposable user accounts on Linux with systemd, WSL2 with systemd, macOS, and Windows. Follow observed-mqtt/docs/testing.md, “Try the background service by hand.” Verify install, repeated install, stop, start, and uninstall, including retained configuration/history and login startup. On Windows, also confirm that the task is recognized after Task Scheduler rewrites it. The implementation has automated tests with simulated service managers, but its log explicitly leaves these real-manager checks open. This is required human verification, not a request to reconsider the implementation's design, and no code repair waits on it.
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-27T00:40:26-08:00"
spec: 2026-12-26-broker-setup/spec.md
implemented: true
description: "A **feature** review of `2026-12-26-broker-setup/spec.md`"
feature: 2026-12-26-broker-setup/review-1.md
implemented-by: claude/opus
repaired-on: "2026-12-27T00:48:54-08:00"
next: 2026-12-26-broker-setup/review-2.md
---

# Broker setup review 1

The feature is **not production ready**. There are two findings: one incorrect-input-handling class and one verification gap. Both have a recommended repair within the specification; neither needs an author ruling. This is the first implementation review, so there are no previous findings to reconcile.

Reviewed the specification, plan, implementation log, configuration editor and secret handling, broker trial and helper, reload/session changes, service managers, CLI setup and output, MCP approval, masked text input, associated tests, and current documentation. Two parallel readers independently gathered the implementation decisions before the code comparison.

## Findings

### R1-F2 — high: Picker keyboard behavior lacks Level 3 verification

**Authority: spec §3, “The picker”: “Space toggles, Enter saves all differences together, and Escape cancels.”** The review's required verification rules assign actual key behavior to Level 3, where operating-system key events pass through the terminal's input encoder. The existing test establishes persistence and rendering at Level 2, but it manufactures the input bytes. Acceptance row A8's Level 1 and Level 2 persistence evidence is present; it does not supply this additional keyboard evidence.

**Class:** Keyboard behavior is asserted using injected bytes without exercising the terminal's keyboard encoder.

In the observed-mqtt-cli package, [the picker test](/home/build/wt/rusty-biscuit/feat-mqtt-explorer/observed-mqtt/cli/tests/level2/level2_setup.rs:156) calls `Dialogue::answer`, which sends bytes with `TmuxHarness::send_text`. The area's [Level 3 recipe](/home/build/wt/rusty-biscuit/feat-mqtt-explorer/observed-mqtt/justfile:59) is a “not applicable” stub. There is no observed-mqtt Level 3 test target. The biscuit-tui package has physical modifier-chord tests for its own CLI; those do not run `mqtt connect` or verify this picker's save/cancel behavior.

The bounded sweep covers every explicit picker-key promise in this feature:

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F2.1 | Picker: Space toggles | Existing Level 2 test sends a space byte | Selection changes and persists after the subsequent save; no OS-key test | An OS Space event changes the selected broker in the running `mqtt` picker |
| R1-F2.2 | Picker: Enter saves all differences | Existing Level 2 test sends carriage return after toggling two brokers | Both saved flags survive daemon restart; no OS-key test | An OS Enter event saves both differences, preserving the existing persistence assertion |
| R1-F2.3 | Picker: Escape cancels | Existing Level 2 test sends an escape byte | Configuration remains byte-identical; no OS-key test | An OS Escape event cancels without saving |
| R1-F2.4 | Setup text and password display | Existing first-broker and login-correction Level 2 captures | Prompts render, the password marker is absent, and the stored result is correct | Clean for the display requirement: Level 2 observes the actual terminal rendering |
| R1-F2.5 | MCP approval | In-process MCP host accepts, declines, closes, cancels, or supplies malformed forms | Daemon contact occurs only after an affirmative form | Clean: this protocol behavior needs Level 1, not terminal keyboard encoding |

**Smallest repair:** Add one focused Level 3 picker workflow using OS keyboard injection. Toggle, save, reopen, cancel, and inspect the isolated configuration through the existing fixture. Declare its test target, enable its feature in the tier configuration, and replace the stub with a live recipe. Keep the existing Level 2 test. Use an isolated display/session that cannot take focus from the user's terminal or browser. This is a missing automated test, not a request for another OS's CI evidence or for manual approval.

### R1-F1 — medium: Shared setup prompts trim literal filters, usernames, and file paths

**Authority: spec §4, “Topics”: “Prompt for one filter per entry so commas and spaces remain literal”; spec §3 requires edits to preserve omitted settings.** In the observed-mqtt-cli package, [the shared line prompt](/home/build/wt/rusty-biscuit/feat-mqtt-explorer/observed-mqtt/cli/src/setup/console.rs:70) calls `trim()` before validation and before returning the answer. A valid filter such as ` room/temperature ` becomes `room/temperature`. An interactive edit that accepts an existing username of ` reader ` changes it to `reader`. These are different MQTT strings. The same conversion makes an existing CA filename ending in a space unselectable. These inputs are unusual, which is why the finding is medium.

**Class:** A shared input helper normalizes field content before the field's validator can decide whether whitespace is meaningful.

I reproduced the behavior through the shipped CLI in headless tmux using the existing `Dialogue` and isolated `Site` fixtures. Filter and username cases used a refused loopback connection, a full URL, an explicit protocol, and `--save-anyway`; they inspected the resulting configuration through public `Config::load`. The CA case used the existing scripted TLS broker and a real generated authority file. Temporary diagnostic tests were removed after recording the results; no production or test source edits remain in this review.

The complete sweep of shared-line callers and adjacent input paths is:

| Child ID | Site | Shape tested | Observed result | Expected result |
| --- | --- | --- | --- | --- |
| R1-F1.1 | Interactive add, first filter | Type the valid literal ` room/temperature ` | Saves `room/temperature` | Preserve both spaces |
| R1-F1.2 | Interactive edit, retained filter | Start with ` room/temperature ` in the configuration and accept its suggestion | Saves `room/temperature` | Keep the existing filter exactly |
| R1-F1.3 | Interactive add, subsequent filter | Type `a, b/+` | Saves `a, b/+` | Clean control: internal space and comma remain literal; the same shared prompt explains why boundary spaces are affected here too |
| R1-F1.4 | Interactive login, including accepting a saved login during edit | Saved username ` reader `; press Enter to keep the suggestion | Saves `reader` | Preserve the username; otherwise an unchanged login can also lose its password reference as a changed user |
| R1-F1.5 | CA-file correction, shared by add and edit | Enter the absolute path of an existing `ca.pem ` | Displays “the file does not exist” for the trimmed path | Select the file whose name was entered |
| R1-F1.6 | Broker name | Shared prompt feeds `ProfileId` | Its stated grammar excludes spaces | Clean for valid names; retain name-specific validation/normalization |
| R1-F1.7 | Broker address | Shared prompt feeds the address parser; scripted address input also explicitly trims | Surrounding whitespace is treated as address-entry padding | Clean for this defect: do not change the established address handling as a side effect |
| R1-F1.8 | Password | Separate masked prompt, followed by `Password::from_text` | Does not pass through the shared `trim()`; existing password tests preserve content except the specified final line ending | Clean by the separate input-path invariant |
| R1-F1.9 | Confirmations | Separate confirmation parser trims and matches yes/no | Padding does not change the decision | Clean: these answers are choices, not literal MQTT strings or filenames |
| R1-F1.10 | Scripted filters, username, and file paths | CLI options feed typed filters, the supplied username, and paths directly | No shared-line normalization | Clean by the explicit bypass of `console::line`; existing scripted setup/edit tests exercise that wiring |

The changed filter flows into the trial subscription and then the saved collector subscription. The changed username flows into `DraftLogin`, the trial credentials, and `LoginEdit`; the existing same-user password-preservation check compares against the already-trimmed username. The changed CA path reaches the existence check before the TLS trial. These downstream decisions all consume the altered value rather than recovering the original input.

**Smallest repair:** Make the generic line prompt preserve its answer. Normalize only in callers whose grammar permits it, such as addresses and yes/no choices. Preserve filter, username, and file-path contents. Keep empty-entry behavior based on an actually empty value. Add regression cases to the existing setup tests for a literal filter and an unchanged username, with one real-terminal case proving that the shared prompt preserves the value. A separate escaping layer or new input syntax is unnecessary.

## Verification and acceptance coverage

These are fresh Linux results from this review, on the original implementation sources:

| Area and command | Result | What it establishes |
| --- | --- | --- |
| observed-mqtt: `just test --no-fail-fast` | 640 passed; 12 container tests skipped; no test at or above 5 seconds | Level 1 library, daemon, CLI process, and MCP tests |
| observed-mqtt: `just test-l2` | 19 passed | Headless tmux setup, picker persistence, masked output, and result rendering |
| observed-mqtt: `just lint` | Passed, including dependency separation | All four packages and feature-specific lint checks |
| Root: `just check-tier-coverage observed-mqtt` | Passed; no stranded tests | Existing marked tests have declared running tiers; it does not prove that an absent Level 3 test exists |
| biscuit-tui: `just test` | 1,025 passed; none at or above 5 seconds | Masked input and existing component/CLI behavior |
| biscuit-tui: `just test-l2` | 19 passed | Existing real-terminal component behavior |
| biscuit-tui: `just lint` | Passed | Affected component and CLI lint checks |

Review-only public-API shape probes passed for required and optional probe-request fields, including missing, null, wrong-type, empty, mixed-element, and all-wrong-element inputs. Three temporary real-terminal diagnostic tests confirmed the literal-input class: valid filter add/edit, unchanged username, and existing CA path. Their final run passed in 0.894 seconds total. Early diagnostic runs contained incorrect fixture/assertion assumptions, which were corrected before recording these conclusions; they are not failures of the committed suite.

The acceptance evidence is tied to the boundary each requirement crosses:

| Acceptance rows in spec §10 | Strongest relevant evidence inspected | Assessment |
| --- | --- | --- |
| A1: first setup through stored messages | Level 2 `level2_the_first_broker_is_set_up_and_collected_from`, real helper/daemon with simulated service manager and scripted broker | Present |
| A2: login refusal versus silence | Level 1 scripted-broker probing and setup refusal cases, plus Level 2 login correction and silence workflows | Present |
| A3: password exposure | Level 1 secret/debug/helper argument and environment checks; Level 2 masked setup capture | Present |
| A4: certificate failure never downgrades | Level 1 engine probing and CLI recorded-attempt test; Level 2 authority correction | Present |
| A5: private files and unsafe directories | Level 1 configuration-editing/secret tests with platform-specific permission implementations | Local Linux passed; other-OS evidence remains CI's responsibility |
| A6: atomic edits and interruption | Level 1 injected save failures, stale/concurrent edits, and CLI interruption before/after save | Present |
| A7: leave another broker alone | Level 1 `a_change_to_one_broker_leaves_the_connection_of_another_alone` and CLI online-add test | Present |
| A8: selection survives restart | Level 1 disabled/restart tests and Level 2 `level2_what_is_picked_survives_a_restart` | Persistence covered; physical picker-key verification is R1-F2 |
| A9 and A15: approval and one-call binding | Level 1 actual MCP sessions: unsupported hosts, negative/malformed answers, paused-clock timeout, cancellation, hangup, concurrent forms, and one approved publish | Present |
| A10: service definitions and repeated install | Level 1 generated definitions and simulated-manager action tests | Automated evidence present; specified human real-manager checks remain open |
| A11: scripts, helper errors, cancellation | Level 1 CLI process and helper exchange tests, including saved-state errors; Level 2 terminal-close test | Present |
| A12: empty/disabled/removed/re-added profiles and address identity | Level 1 lifecycle, store/history, and reload tests; Level 2 all-disabled restart | Present |
| A13: invalid/restart-only changes leave sessions intact | Level 1 reload tests for invalid files, binding mismatch, restart settings, read-only edits, and rotated credential contents | Present |
| A14: connection replacement does not replay work | Level 1 `a_replaced_session_finishes_what_it_accepted_and_nothing_crosses_over`, timeout, watch, receipt and duplicate-ID tests | Present |
| A16: removed tokens and mixed versions | Level 1 version rejection, removed CLI options/control configuration, shared operation parity and administrative exclusions | Present |

No real user service was installed, started, stopped, or removed. Terminal tests were headless. No cross-OS rerun was required for readiness under this review's rules. Container skips are reported as skips, not successful container verification.

### Input robustness matrix

Default outcome: invalid configuration is rejected with a sanitized field/location error before an edit or application; invalid trial messages are rejected through the public probe API before broker work. An invalid helper reply is a helper failure and cannot authorize an offline save. Service-definition recognition instead returns “foreign,” so service actions refuse to change it.

The inspected validators and loaders share these outcomes; the exceptions are:

- TOML configuration: omitted `enabled` means true, omitted plaintext consent means false, and an explicitly empty profile list is valid. Omitted `plaintext_url` supports manual consent as planned; supplied consent is parsed and checked against the address. The unchanged optional directory/storage/limit defaults remain. TOML has no null value: a null spelling is a document syntax error, rather than an absent field. Existing public configuration tests cover duplicate keys, invalid/trailing syntax, wrong types, defaults, profile limits, consent binding, and removed control tables.
- Probe JSON request: optional login, password, and TLS paths may be omitted; explicit null is rejected by `present`. Certificate/key absence is subject to the pair requirement. Required collections cannot be empty or silently drop bad elements. Existing request controls and the supplemental public-API shape probe exercised those branches.
- Probe JSON reply/version: the public decoder checks version, stage/reason relationships, per-filter grant count/order, pending grants, null/type errors, duplicate keys, trailing content, and size. No permissive empty result stands in for an invalid reply.
- MCP approval: only an accepted form with exactly one boolean `approved: true` proceeds. Missing/null/wrong-type/extra content, malformed or duplicate-key replies, and disconnected/canceled calls deny the change. Existing public MCP-session tests also prove the daemon remains uncontacted.
- Managed service definitions: JSON metadata uses typed fields; systemd and launchd recognition compare the reconstructed definition with the installed content, while Windows compares the effective action and rights. Existing definition tests include positive controls, edited actions/rights, and malformed or foreign definitions.

Searched the changed readers for `#[serde(default)]`, `Option<T>`, `filter_map(...as_str())`, `unwrap_or_default()`, and `.ok()`. Probe option fields use the explicit-present deserializer. TOML optional fields cannot absorb null because the format rejects it. Configuration-edit projections operate only after the original and complete candidate have passed the typed configuration loader; their filtering does not replace input validation. Service recognition deliberately maps unreadable/malformed content to refusal. No additional realistic parser defect was demonstrated.

### Reported slow tests

Neither fresh Level 1 area run had a test at or above five seconds. The implementation log reports two earlier groups; these are informational under the review's slow-test rules:

- Phase 2 combined CLI/MCP run: some tests took 6–8 seconds while 28 MCP expectations were outdated. Individual names, OS, and isolated timings were not recorded. The delay was not diagnosed and reportedly did not recur; later runs were below one second. This record cannot establish an individual before/after measurement. The fresh complete Linux run had no slow tests.
- Phase 4 absent-broker test on Windows: the log records more than five seconds before splitting the test, and no slow tests afterward. It does not identify the original test or precise before/after and isolated/package timings. An attempt is recorded, so this is not a new readiness finding. No Windows measurement was made during this review.

## Implementation decisions (informational)

The following inventory includes every frontmatter decision, the additional choices in the log body, and the reported deferrals. Some were already decided by the specification or plan. I recommend retaining these choices; none needs a new author decision. “Flagged for review” in the implementation log does not itself make an item a pipeline stop.

| Choice recorded by the implementer | Review judgment |
| --- | --- |
| Accept configuration write access by a same-number user group | Keep the documented private-group convention and its acknowledged administrator-controlled membership assumption; managed secrets still require owner-only access |
| Refuse unsafe configuration ancestors without an override | Already required by the safe-write contract |
| Refuse a preexisting secrets ignore file without a `*` line | Keep: no secret is created under an ineffective ignore rule |
| Masked `TextInput::value()` returns empty; a separate accessor returns the secret | Keep: prevents accidental ordinary-value disclosure |
| Check external password readability using the file's permissions alone | Keep the conservative warning; it does not reject usable credentials |
| Compare resolved paths without the plan's nonexistent `PathIdentity::to_path_buf` method | Keep the available implementation; no new API is needed merely to match a method name in the plan |
| Refuse persistent connect/disconnect writes on read-only configuration | Already required; host edits and reload remain the container workflow |
| Report intentionally disabled brokers as `disabled` | Keep: distinguishes saved intent from shutdown |
| Exit `mqttd reload` with 1 for restart-required results | Keep: a script should learn that the new settings were not applied |
| Stop the daemon when session retirement exceeds 15 seconds | Keep the bounded, fail-closed transition rather than leaving a partial live state |
| End watches when their session is replaced, even for unchanged topic coverage | Consistent with the specification's coverage-ending error |
| Require explicit caller origin on every request | Keep the strict version-2 request shape; origin remains a claim, not authorization |
| Land edit-command advice in a phase before the command existed | No remaining gap: the command exists in the final implementation |
| Give mutations four separate concurrency slots instead of sharing query capacity | Keep: queries cannot consume every administrative slot |
| Use Windows Task Scheduler APIs instead of parsing `schtasks.exe` output | Keep: avoids locale-dependent command output |
| Add the windowless `mqttd-service` companion, with explanatory behavior elsewhere | Keep; the plan already anticipated the companion and the package's all-bin installation |
| Limit macOS/Windows service logging to problems; reset a Windows log above 1 MiB on startup | Keep the bounded operational choice; Linux uses its journal |
| Recognize generated service definitions exactly, comparing effective action/rights on Windows, and permit Linux drop-ins | Keep: protects foreign definitions while allowing manager normalization |
| Reject executable paths systemd cannot represent | Keep the explicit refusal rather than add a shell wrapper |
| Retain an installed definition after startup failure; restore an earlier running definition after failed replacement registration | Keep the documented recovery behavior; the plan also chose it |
| Hide mutation tools entirely without the launch flag, but explain unavailable forms when the flag is present | Keep; both paths deny unauthorized invocation |
| End an MCP session when a malformed answer cannot be correlated; deny approval arriving with hangup | Keep the conservative denial behavior |
| Limit message previews to 256 bytes and never truncate the topic | Keep the bounded preview the specification requests |
| Remove invented-host lookup tests after one network resolved the invented name to a real broker | Keep the safe test change; do not send fabricated logins to an uncontrolled host |
| Let global `--config` choose the daemon for every CLI command | Keep consistent target selection rather than command-dependent routing |
| Show plain stopped-service advice without its machine error code in terminal output | Keep; structured output retains the code |
| Distinguish broker refusal, unreachable broker, saved-but-unapplied state, and required restart with typed errors | Keep the actionable failure distinctions |
| Refuse a script's requested login when only unapproved plaintext works, rather than silently save anonymously | Keep the requested identity and consent contract |
| Return success on picker Escape and declined removal; cancellation elsewhere returns failure | Keep: unchanged selections/removals are successful no-ops |
| Ask questions only with normal terminal output, excluding plain/HTML/data modes | Keep deterministic output for redirected/formatted results |
| Feature-gate CLI process fixtures behind `test-mqttd`, enabled by canonical recipes and CI | Keep; inspected target/features and tier check confirm the tests run |
| Recheck daemon availability after an initially offline save | Keep: a daemon that appeared during saving can receive the reload |
| Prefer no-replace Unix rename, with a hard-link fallback for initial creation | Keep the atomic expected-absence behavior; the mechanism is an internal choice |
| Extract daemon subcommands into `command.rs` | Keep the shared definition for tests and companion executable |
| Pass preserved default directories through hidden daemon arguments | Keep the mechanism implementing the required service-directory overrides |

The implementation log collectively flagged its 32 frontmatter entries for author review, but did not identify a smaller set of unresolved design decisions. The log body adds the rename mechanism and shared-command-module choices above. The only author action still needed is the separately listed real-service verification.

Deferred or omitted verification was also evaluated:

- **Real service managers:** manual checks remain open for Linux/systemd, WSL2/systemd, macOS, and Windows, including recognition after Windows rewrites the task. These belong in the post-cycle human review item; no repair depends on a ruling.
- **WSL2 without systemd:** an actual such installation was unavailable to the implementer. It instead observed the real manager-unavailable response on Linux/WSL2 without access to a user manager and tested simulated manager outcomes. This limitation is reported, not presented as testing an actual manager-free WSL2 installation.
- **Container runtime tests:** not run because the implementation host reported no engine. The tests compiled; the implementation's deployment documentation distinguishes older measurements. This review's canonical Level 1 run skipped all 12 container tests.
- **Invented-host resolution outcome:** deliberately left without a network test after unsafe DNS behavior was discovered. The spec does not require contacting an uncontrolled host; a future DNS-specific test should use an isolated resolver.
- **Terminal runs outside Linux:** omitted in the implementation's remote checks; final terminal evidence is Linux-only. Cross-OS proof is not a readiness finding here.
- **Whole-workspace tier checks:** stopped after extended compilation, with the affected-area check passing. This review repeated the affected-area check successfully.
- **Earlier phase terminal/dependent reruns:** omitted when unchanged, then superseded by the final affected-area verification. There is no remaining phase-only verification obligation.
- **Earlier slow-test investigations:** recorded above without inventing missing names or timings.
- **Unrelated WSL2 clone disk usage:** left untouched. This is outside broker setup and needs no author interruption in this review.

## Implementation record corrections

No verified false statement about final behavior was found in the implementation log requiring an in-place correction. Its final Linux suite counts and open manual/container limitations agree with the evidence inspected. The specification was left unchanged.

## Repair

> **started at:** 2026-12-27T00:48:54-08:00

### Finding Ledger

| ID | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| --- | --- | --- | --- |
| R1-F1 | Shared setup prompts trim literal filters, usernames, and file paths. **Class:** the text a user gave as a literal value is altered (trimmed, changed in case, dropped, or rewritten) on its way to the value's own validator or to the file | fixed | Every row below is closed. The sweep searched `trim*`, `strip_*`, `split_whitespace`, case conversion, `replace`, lossy conversion, `display()`, `visible()`, and `is_empty()` in the four packages and the text input (15, 16, 0, 7, 18, 7, 12, 31, and 97 hits), and read the key handling of `biscuit-tui`, which a search cannot cover |
| R1-F1.1 | First filter of an add: ` room/temperature ` keeps both spaces | fixed | `console::line` hands `check` the exact text. `level2_answers_are_saved_as_they_were_typed` failed before the repair |
| R1-F1.2 | Filter kept in an edit stays exactly as it was, with its quality of service | fixed | `level2_an_edit_that_accepts_every_suggestion_changes_nothing`: the file is byte-identical, including quality of service 0. It failed before the repair |
| R1-F1.3 | Later filters: `a, b/+` stays literal, and so do spaces at its ends | fixed | `level2_answers_are_saved_as_they_were_typed`: `a, b/+` and ` office/+/x ` |
| R1-F1.4 | Username, also when a saved one is accepted: unchanged, and it keeps its password | fixed | `level2_an_edit_that_accepts_every_suggestion_changes_nothing`: CONNECT carries ` reader ` and the saved password, and `password_file` stays. `level2_answers_are_saved_as_they_were_typed` types the name |
| R1-F1.5 | CA file: a name that ends in a space can be selected | fixed | `level2_an_unknown_certificate_asks_for_its_authority` selects `ca.pem `. It failed before the repair |
| R1-F1.6 | Broker name: padding is still accepted and removed, because no valid name contains a space | clean | The check of the name trims now. `level2_answers_are_saved_as_they_were_typed` types ` venice ` |
| R1-F1.7 | Broker address, typed or `--address`: padding is still accepted and removed | clean | `parse_address` trims now, for both ways. Typed in `level2_answers_are_saved_as_they_were_typed`, and as an option in `a_script_adds_a_broker_that_was_tried_and_the_password_stays_private` |
| R1-F1.8 | Password: not trimmed | clean | `level2_answers_are_saved_as_they_were_typed`: ` hunter2 ` reaches the broker with its spaces |
| R1-F1.9 | Confirmations: padding does not change the decision | clean | `level2_answers_are_saved_as_they_were_typed`: ` y ` is a yes |
| R1-F1.10 | Scripted filters, username, and paths: taken as given | clean | `a_script_adds_a_broker_that_was_tried_and_the_password_stays_private`: ` a, b/+/c ` and ` reader `. Paths are a `PathBuf` that nothing trims |
| R1-F1.11 | Filters asked for again after the broker refused some (`review`, in add and edit) are kept exactly | fixed | `level2_answers_are_saved_as_they_were_typed`: a refused filter leads to the review, and accepting the suggestions saves them unchanged |
| R1-F1.12 | Text typed on a terminal with the Kitty keyboard protocol, including a password: Shift+A is `A`, Shift+2 is `@` on a US keyboard, and Caps Lock works | fixed | Reproduced in kitty 0.48 with X key events: Shift+A arrived as `a` with Shift, Shift+2 as `2`, and Caps Lock was lost, so a password was stored wrong. Every prompt asked for all keys as escape codes, which only the hotkey badges need. **Decision:** `HandleEvent::NEEDS_BARE_MODIFIERS` asks for that only in the choose components and the wrappers around them. Asking for alternate keys as well was rejected, because it covers neither Caps Lock nor AltGr. The cost: choice cells of `InputTable` show no badge while Ctrl or Alt is held alone, and the filter of the choose components still gets plain keys; both are documented. Tests: `only_components_with_hotkeys_give_up_the_typed_character`, and `level3_the_questions_of_an_add_take_capitals_and_can_be_left`, which fails when the flag is put back |
| R1-F1.13 | Text typed with AltGr on Windows, such as `@` on a German keyboard, is entered and not ignored | fixed | `a_character_typed_with_alt_gr_is_inserted_on_windows` in `text_input.rs` passes on native Windows. crossterm cannot tell AltGr from a real Ctrl+Alt with a letter there, so that types the letter |
| R1-F1.14 | A line feed inside a scripted username or filter survives saving to a file with CRLF line endings | fixed | Reproduced: `a\nb` came back as `a\r\nb`. Such a value is now written escaped on one line. `a_line_feed_in_a_value_survives_in_a_windows_file` |
| R1-F1.15 | A CA file that an edit leaves as suggested keeps its spelling in the file, such as a relative `ca.pem` | fixed | `level2_an_edit_that_accepts_every_suggestion_changes_nothing` accepts the suggestion, and the file still says `ca.pem` |
| R1-F1.16 | Keys without text (Tab) and Windows Alt codes in a one-line prompt | clean | Not an alteration of an answer: Tab and the numeric keys of an Alt code enter nothing into a one-line prompt, and crossterm reports an Alt code like the release of an ordinary key, so entering it would double other characters. Both can be given with `--username`, `--filter`, or `--password-file` |
| R1-F1.17 | Everything after the prompt: `Draft`, probe request, `LoginEdit`, TOML reader, MCP arguments, password file and stdin | clean | Read site by site: values are cloned and compared exactly, `Password::from_text` removes one final line ending as specified, and lossy conversions only locate errors or print |
| R1-F2 | Picker keyboard behavior lacks Level 3 verification. **Class:** a keyboard promise is tested only with injected bytes, never with a key event that passes the terminal's keyboard encoder | fixed | Every row below is closed. The sweep listed each key that the specification, `setup.md`, and the texts on the screen promise. The Level 2 tests stay |
| R1-F2.1 | Picker: an OS Space event changes the selected broker | fixed | `level3_the_picker_saves_on_enter_and_on_no_other_key`: the mark of the selected broker changes. Without the press of Down the test fails |
| R1-F2.2 | Picker: an OS Enter event saves both differences together | fixed | `level3_the_picker_saves_on_enter_and_on_no_other_key`: both flags are saved as off, and after reopening as on |
| R1-F2.3 | Picker: an OS Escape event cancels without saving, also after a toggle | fixed | `level3_the_picker_saves_on_enter_and_on_no_other_key`: exit 0, "Nothing had to be changed.", and a byte-identical file |
| R1-F2.4 | Setup text and password display | clean | Level 2 observes the display. All 9 tests in `level2_setup.rs` pass |
| R1-F2.5 | MCP approval | clean | A protocol without keys. The MCP suite passes |
| R1-F2.6 | Picker: an OS Ctrl-C event changes nothing (`observed-mqtt/docs/setup.md`: "Esc and Ctrl-C leave at any time") | fixed | No test covered it. `level3_the_picker_saves_on_enter_and_on_no_other_key`: exit 1, "canceled; nothing was saved", and a byte-identical file |
| R1-F2.7 | Prompts of an add: OS Escape and Ctrl-C events leave, and nothing is saved | fixed | `level3_the_questions_of_an_add_take_capitals_and_can_be_left`: Ctrl-C at the name and Escape at the second filter, each with exit 1 and an unchanged file |
| R1-F2.8 | Filter prompt: an OS Enter event alone ends the list | fixed | `level3_the_questions_of_an_add_take_capitals_and_can_be_left`: the list ends, and the broker is saved with its one filter |
| R1-F2.9 | A live `test-l3` recipe and a declared target run these tests without taking focus from the user, and a guard keeps it so | fixed | Target `level3`, and a live `just test-l3` that runs on a private display (`XvfbKitty`). The shared recipe refuses to run unattended because other areas take the focus, so `BISCUIT_L3_PRIVATE_DISPLAY`, which only this area's recipe sets, skips that. `no_test_of_this_area_takes_the_focus` failed for a planted call at both levels. `just check-tier-coverage observed-mqtt`: nothing stranded |
| R1-F1.18 | Found late: AltGr characters on Windows in the text area (`TextAreaInput`), which the setup does not use | fixed | The same check as R1-F1.13, shared in `keybindings.rs`. `a_character_typed_with_alt_gr_is_inserted_on_windows` in `text_area_input.rs` passes on native Windows |

> **inventory complete:** 28 rows

### Outcome

**Complete** after about 4 hours and 10 minutes, of which 3 were spent on the tests of
other operating systems.

Findings: 2 total = 2 fixed + 0 already fixed + 0 blocked + 0 unresolved + 0 disputed.
No finding or child row is open. The manual checks of the background service in
`human-review-items` remain for the author.

Final verification on Linux:

| Area | Command | Result |
| --- | --- | --- |
| observed-mqtt | `just test --no-fail-fast` | 642 passed, 12 container tests skipped |
| observed-mqtt | `just test-l2` | 21 passed |
| observed-mqtt | `just test-l3` | 2 passed. This host has no Xvfb or kitty, so they ran in a sandbox with both unpacked from Ubuntu packages; without them the tests skip |
| biscuit-tui | `just test`, `just test-l2` | 1,028 and 19 passed |
| biscuit-test-harness, biscuit-icon | `just test` | 122 and 230 passed |
| claudine | `just test-slice` of the PTY tests, whose helper changed, and of the file chooser | 46, 7, and 13 passed; not the whole suite |
| observed-mqtt, biscuit-tui, biscuit-test-harness, claudine | `just lint` | Passed |
| Root | `just check-tier-coverage` for observed-mqtt and biscuit-tui | Nothing stranded |

Level 1 on other systems with `just cross-check`, needed because the repair has code for
Windows only, changes what a terminal is asked for, and reaches more than three packages:

| Package | Windows | WSL2 | macOS |
| --- | --- | --- | --- |
| biscuit-tui | 619 passed | 615 passed | 615 passed |
| biscuit-tui-cli | 394 passed | 413 passed | 413 passed |
| observed-mqtt | 319 passed | 331 passed | 331 passed |
| observed-mqtt-cli | 164 passed | 171 passed | 170 passed |
| observed-mqtt-daemon | 66 passed | 77 passed | 76 passed |
| observed-mqtt-mcp | 63 passed | 63 passed | 63 passed |
| biscuit-icon-cli | 99 passed | 99 passed | 99 passed |
| claudine-cli | 8,167 passed, in three runs | 9,610 passed | 9,609 passed |

- The first Windows run of claudine-cli reached its time limit after 5,353 of 8,167 tests, and
  two `dry_run_task_turn_writes` tests timed out at 90 seconds while other suites used the
  same machine. A second run of the rest and of these two passed all 3,782, and a third
  passed `wrap_ctrl_c_windows`, which the second had left out.
- `biscuit-test-harness` has no planned build for Windows or WSL2, so it ran on Linux only.
  Its change is in a module for Linux.
- Level 2 and Level 3 ran on Linux only.

Slow tests:

- Linux: `level1_approval_order_pty::level1_pty_a_sequence_front_loads_every_approval_in_order`
  in claudine-cli, which was slow before this repair. One attempt, a shorter read window in
  the test, took it from 5.3 to 5.0 seconds alone, and from 5.9 to 5.4 with the other PTY
  tests. The rest is the time that unoptimized claudine needs to build schemas before the
  first prompt, so no second attempt was made.
- claudine-cli elsewhere, on machines that other suites were using: 714 tests on macOS,
  2,340 on WSL2, and 3,641 in the first Windows run, against 538 in the second. In
  biscuit-icon-cli, 12 on one machine. No attempt was made, because the load explains most
  of them. The slow-test log of each machine has their names.
