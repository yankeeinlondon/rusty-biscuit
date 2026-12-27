---
$schema: feature-review.yaml
ready: true
findings: []
human-review: true
human-review-items:
    - |-
        Complete the specification's manual background-service checks in disposable user accounts on Linux with systemd, WSL2 with systemd, macOS, and Windows. Follow observed-mqtt/docs/testing.md, “Try the background service by hand.” Check installation, repeated installation, stopping, starting, and removal, including startup at login and preservation of configuration, passwords, and history. On Windows, check recognition after Task Scheduler rewrites the task. Automated tests exercise generated definitions and simulated managers; they do not establish these real-manager results. This is the previously identified human-only acceptance work, and no code repair waits on it.
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: "2026-12-27T04:57:20-08:00"
spec: 2026-12-26-broker-setup/spec.md
implemented: false
description: "A **feature** review of `2026-12-26-broker-setup/spec.md`"
feature: 2026-12-26-broker-setup/review-2.md
previous: 2026-12-26-broker-setup/review-1.md
---

# Broker setup review 2

The feature is **production ready under this review's readiness rules**. Both previous findings are verified fixed, including every child instance in the repair ledger. There are no new findings and no decisions waiting on the author. The specification's manual service-manager checks remain a separate human acceptance activity.

Read the specification, plan, implementation log, and previous review before comparing the repairs with the implementation. Reviewed setup planning, prompts, trial decisions, saving/application, configuration editing and passwords, probe decoding, reload/session handling, service management, MCP approval, masked input, keyboard negotiation, and their tests and documentation. Reviewed the additional repair changes in the shared terminal harness and the chooser wrappers. No product code or specification was changed by this review.

## Previous Finding Verification

The parent rows give the outcome of each original finding. The child rows enumerate all required instances from review-1.md's repair ledger, including its clean controls and the siblings discovered during repair. Those siblings are part of the completed repair, not newly discovered findings in this review. No earlier review or human ruling exists in this feature directory.

Evidence names in this table refer to these inspected sources:

- Literal-input and unchanged-edit workflows: [CLI Level 2 setup tests](observed-mqtt/cli/tests/level2/level2_setup.rs).
- Scripted setup and secret handling: [CLI Level 1 setup tests](observed-mqtt/cli/tests/l1/setup.rs).
- Actual keyboard workflows: [CLI Level 3 setup tests](observed-mqtt/cli/tests/level3/level3_setup_keys.rs).
- CRLF preservation: [public configuration-edit tests](observed-mqtt/lib/tests/l1/config_editing.rs).
- Keyboard policy and AltGr: [standalone tests](biscuit-tui/lib/src/core/standalone/tests.rs), [text input](biscuit-tui/lib/src/components/text_input.rs), [text area](biscuit-tui/lib/src/components/text_area_input.rs), and [shared key handling](biscuit-tui/lib/src/core/keybindings.rs).

Every named Linux test below executed in the fresh runs reported later, except Windows-specific branches, which were checked by source inspection. Cross-OS execution is left to CI as the review instructions require.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Shared setup prompts trim literal filters, usernames, and file paths | R1-F1.1–R1-F1.18 | verified fixed | Checked all 18 child instances below; generic line input preserves text, and normalization is confined to field-specific choices | None |
| R1-F1.1 — First filter | Preserve boundary spaces on add | verified fixed | `level2_answers_are_saved_as_they_were_typed` saves ` room/temperature ` through public configuration loading | None |
| R1-F1.2 — Existing filter | Preserve an edit's suggested filter and QoS | verified fixed | `level2_an_edit_that_accepts_every_suggestion_changes_nothing` asserts the entire file is unchanged, including the spaced filter and QoS 0 | None |
| R1-F1.3 — Later filters | Preserve commas, internal spaces, and boundary spaces | verified fixed | Literal-input workflow saves `a, b/+` and ` office/+/x ` exactly | None |
| R1-F1.4 — Username | Preserve typed and suggested names and the same user's password | verified fixed | Literal-input and unchanged-edit workflows inspect broker CONNECT credentials and saved configuration; ` reader ` and its password reference survive | None |
| R1-F1.5 — CA filename | Select an existing filename ending in a space | verified fixed | `level2_an_unknown_certificate_asks_for_its_authority` selects `ca.pem `, completes TLS, and asserts the saved path | None |
| R1-F1.6 — Broker name control | Continue accepting name padding | verified fixed | Literal-input workflow enters ` venice `; the name-specific validator trims before parsing `ProfileId` | None |
| R1-F1.7 — Address control | Continue accepting typed and scripted address padding | verified fixed | Literal-input workflow and scripted-add test exercise the shared address parser, which alone removes surrounding padding | None |
| R1-F1.8 — Password control | Preserve password spaces | verified fixed | Literal-input workflow checks that CONNECT receives ` hunter2 `; password input bypasses generic line normalization | None |
| R1-F1.9 — Confirmation control | Accept padded yes/no choices | verified fixed | Literal-input workflow answers ` y `; `console::confirm` retains its own choice normalization | None |
| R1-F1.10 — Scripted values | Preserve filters, usernames, and paths supplied as options | verified fixed | Scripted-add test checks ` a, b/+/c ` and ` reader ` at the saved/probe boundaries; path options remain `PathBuf` inputs without trimming | None |
| R1-F1.11 — Refused-filter review | Preserve suggestions when the user corrects a refused subscription | verified fixed | Literal-input workflow refuses the first filter, declines saving, accepts the original suggestions, retries, and verifies the saved list | None |
| R1-F1.12 — Typed capitals and symbols | Avoid requesting keyboard encoding that loses typed characters in text/password prompts | verified fixed | Actual Shift+H produces and saves `Home/#` in the Level 3 add test. Inspected `keyboard_flags` and its passing policy test: text and masked text use the same `TextInput` policy without `REPORT_ALL_KEYS_AS_ESCAPE_CODES`. Shift+2 and Caps Lock are protected by that shared negotiation invariant; they are not separately injected by the current test | None |
| R1-F1.13 — Windows AltGr in text input | Accept a character reported with Ctrl+Alt, including masked input | verified fixed | Inspected the Windows branch in `is_alt_gr_character` and the event guard in `TextInput`; its test checks ordinary and masked values. Linux executes the complementary rejection branch | None; native Windows execution is CI evidence |
| R1-F1.14 — Line feeds in CRLF files | Preserve embedded line feeds in added and edited usernames/filters | verified fixed | `a_line_feed_in_a_value_survives_in_a_windows_file` passes through public editing/loading for both profiles. `set` escapes embedded newlines before document-wide CRLF restoration | None |
| R1-F1.15 — Suggested CA reference | Keep an unchanged relative reference's spelling | verified fixed | Unchanged-edit workflow corrects the contents of `ca.pem`, accepts the displayed suggestion, completes TLS, and asserts byte-identical configuration | None |
| R1-F1.16 — Nontext keys | Do not invent text for Tab or ambiguous Windows Alt-code release events | verified fixed | Inspected `TextInput` key matching and the standalone press/repeat filter; those events do not enter text. Explicit option/file inputs remain available. This is a clean control, not an added keyboard-entry promise | None |
| R1-F1.17 — Downstream consumers | Preserve values through draft, probe, login edit, TOML, MCP, file/stdin password input | verified fixed | Traced exact clones/comparisons through `Draft::probe_login`, `Draft::change`, probe encode/decode, configuration `set_login`/`subscribe`, and MCP request validation. Public round-trip, setup, editing, password and MCP tests pass | None |
| R1-F1.18 — Windows AltGr in text area | Apply the shared rule to the sibling text component | verified fixed | `TextAreaInput` removes Ctrl+Alt only for the shared Windows character predicate before forwarding to its editor; inspected its focused test and the text-input sibling | None; native Windows execution is CI evidence |
| R1-F2 — Picker keyboard behavior lacks Level 3 verification | R1-F2.1–R1-F2.9 | verified fixed | Both declared Level 3 workflows executed with XTEST events and kitty on a private X display; all nine child instances checked below | None |
| R1-F2.1 — Space | Toggle the selected broker through an OS key event | verified fixed | Picker Level 3 test observes the checkbox change after `press_key(Key::Space)` | None |
| R1-F2.2 — Enter | Save both changed selections together | verified fixed | Picker Level 3 test toggles both brokers, presses Enter, loads both saved flags, and repeats in the opposite direction | None |
| R1-F2.3 — Escape | Cancel after a toggle without a write | verified fixed | Picker Level 3 test observes the cancellation result and byte-identical file after an OS Escape event | None |
| R1-F2.4 — Prompt/password display control | Observe actual terminal rendering | verified fixed | All nine Level 2 setup workflows pass, including first collection, masked password display, and input correction | None |
| R1-F2.5 — MCP approval control | Verify approval at the protocol boundary | verified fixed | Fresh MCP Level 1 tests exercise actual protocol sessions; no terminal encoding is involved | None |
| R1-F2.6 — Picker Ctrl-C | Cancel without saving | verified fixed | Picker Level 3 test sends `press_ctrl('c')`, checks exit 1 and the cancellation message, and compares original bytes | None |
| R1-F2.7 — Leaving add prompts | Escape and Ctrl-C save nothing | verified fixed | Add Level 3 workflow sends Ctrl-C at the name and Escape at the second filter; each checks exit and unchanged bytes | None |
| R1-F2.8 — Empty Enter | End the filter list | verified fixed | Add Level 3 workflow presses Enter at an empty second filter, completes saving, and loads exactly `Home/#` | None |
| R1-F2.9 — Target, recipe, isolation | Compile and select the tests through a live tier without taking user focus | verified fixed | Cargo declares `level3` with `terminal-tests`; the area's recipe enables it and uses the private-display path. Tier coverage reports no stranded tests. Inspected Xvfb/XTEST isolation and the passing `no_test_of_this_area_takes_the_focus` guard | None |

## Unblocked Findings

None.

## Blocked Findings

None. The outstanding manual service checks do not wait on a design decision and do not block a code repair.

## Recurrence

No new finding repeats an earlier defect class. The additional input and keyboard siblings listed by the repair are closed above; neither original finding is partially repaired or regressed.

## Verification and acceptance coverage

Fresh Linux evidence from this review:

| Area and command | Result | Boundary verified |
| --- | --- | --- |
| observed-mqtt: `just test --no-fail-fast` | 642 passed; 12 excluded container tests; no L1 test at or above 5 seconds | Public library/engine, daemon, CLI process, and MCP behavior |
| observed-mqtt: `just test-l2` | 21 passed | Headless tmux rendering, questions, masked display, first collection, and restart persistence |
| observed-mqtt: `just test-l3` with private unpacked runtime | 2 executed and passed: picker 1.845 s, add prompts 1.357 s | OS keyboard events through kitty 0.48.2 and private Xvfb |
| observed-mqtt: `just lint` | Passed, including dependency separation | All four packages and relevant feature builds |
| Root: `just check-tier-coverage observed-mqtt` | Passed; zero stranded tests | Declared targets, enabled features, and live tier recipes |
| biscuit-tui: `just test` | 1,028 passed; no L1 test at or above 5 seconds | Shared text, masked input, chooser, and keyboard policy behavior |
| biscuit-tui: `just test-l2` | 19 passed | Shared component rendering and chord handling in a real terminal |
| biscuit-tui: `just lint` | Passed | Shared input and keyboard changes |
| biscuit-test-harness: `just test` | 122 passed; one excluded test; no L1 test at or above 5 seconds | Shared harness behavior |

The first ordinary Level 3 invocation returned two passing test statuses because the resource gate skipped both bodies: Xvfb and kitty were absent. That result is **not** keyboard evidence. For the executed run above, downloaded Ubuntu packages were unpacked under `target/review-2-runtime`, with private Python libraries and keyboard utilities. The unpacked X server's compiler lookup was redirected to that private runtime; no system package or application source was changed. An initial attempt failed before launching kitty because the unpacked server could not find `xkbcomp`. After correcting the runtime, both test bodies ran successfully. The actual command was the area's `just test-l3` with the private runtime prepended to `PATH` and its library/Python paths supplied. No user terminal received focus or keyboard events.

Acceptance was checked at the level required by the behavior, rather than inferred from the number of passing tests:

| Spec acceptance | Inspected evidence and appropriate level | Assessment |
| --- | --- | --- |
| A1 — First setup through stored messages | L2 `level2_the_first_broker_is_set_up_and_collected_from` uses the real daemon/helper, a scripted broker, and simulated service manager | Present |
| A2 — Access refusal asks for login; silence does not | L1 MQTT 5/3.1.1 scripted-broker cases, including subscription-only refusal; L2 login correction and silence workflows | Present |
| A3 — No password exposure | L1 argument/environment/output/debug/config and private helper-pipe assertions; L2 masked display capture | Present |
| A4 — Certificate failure never downgrades | L1 recorded connection attempts and trial policy tests | Present |
| A5 — Private creation and unsafe-directory refusal | L1 public editing and permission tests; platform-specific access-list code inspected | Linux verified; other OS execution belongs to CI |
| A6 — Comments, atomic replacement, interruption, stale edits | L1 editing failure injection/concurrent-edit checks and CLI interruption before/after save; new CRLF value regression | Present |
| A7 — Other brokers remain connected | L1 reload connection-count test and online-add CLI test | Present |
| A8 — Picker choice persists | L1 restart tests; L2 picker/daemon restart; L3 actual Space, Down, Enter, Escape, and Ctrl-C workflows | Present at all required boundaries |
| A9 — Denied/closed/expired/unsupported approval changes nothing | L1 actual MCP sessions, including paused-clock expiry and daemon-contact assertions | Present |
| A10 — Correct service definition and repeatable install | L1 generated definitions and simulated service actions for each system | Automated evidence present; manual real-manager checks remain for the author |
| A11 — Scripts, helper failure, cancellation | L1 usage/exit/output schema/helper timeout tests; L2 terminal closure; L3 prompt cancellation | Present |
| A12 — Empty, disabled, removed/re-added profiles and address history | L1 engine/store/reload/daemon lifecycle tests; L2 all-disabled restart | Present |
| A13 — Invalid and restart-only changes leave sessions intact | L1 invalid snapshot, stale configuration, binding mismatch, read-only configuration, credential-content rotation, and restart-required tests | Present |
| A14 — No work crosses a replaced connection | L1 reload during accepted ingestion/publish/watch work, gap and receipt checks, duplicate rejection | Present |
| A15 — Approval applies to one call | L1 concurrent forms, malformed replies, binary preview, hidden invocation, and one approved broker publish | Present |
| A16 — Removed tokens and incompatible programs | L1 removed options/control table, version preflight, shared results, and administrative-exclusion tests | Present |

No service was installed or changed with a real system manager. Container tests and new cross-OS runs were not performed. These limitations are not represented as passing evidence.

### Input robustness matrix

Default outcome remains rejection through the public result with sanitized field/location detail before saving, applying, or broker work. A malformed helper reply is a helper failure, never permission to save an untried broker. Unrecognized service definitions are refused as foreign.

Read the loader and validator implementations and the passing public tests in `config_loading.rs`, `probe_messages.rs`, `probe_exchange.rs`, configuration editing, service definition/command tests, and MCP protocol/control tests. The repair changes a writer's preservation of embedded newlines, not the accepted configuration grammar. No new configuration loader was introduced.

| Shared boundary | Shape coverage and defined exceptions |
| --- | --- |
| TOML configuration loader | Required version/profiles and typed profile/subscription fields reject absent, wrong-type, invalid-element and invalid-empty values as applicable. Duplicate keys and invalid/trailing syntax fail. TOML has no null value. Omitted `enabled` means true; omitted plaintext consent means false; an explicitly empty profile array is valid. Optional directories, limits, and storage retain their existing defaults. Public tests cover removed control tables and consent/address binding |
| Probe request JSON loader/validators | Positive round trip includes both filters, TLS paths, and credentials. Required fields and subscription collections reject missing/null/wrong-type/invalid members; empty subscriptions fail. Optional login, password and TLS paths permit absence and reject explicit null through `present`. Empty username/password and invalid paths fail; certificate/key presence must agree. Duplicate keys at root and nested login, trailing JSON, invalid/comment syntax, truncation, and size limits are tested through `ProbeRequest::decode` |
| Probe reply/version shared strict JSON loader | Round-trip controls cover success and ended stages. Grant count/order and state relationships are checked against the request. Missing/null/wrong-type/empty/invalid-member grants cannot stand in for acceptance. Optional reason absence is valid only for successful subscription; explicit null fails. Duplicate keys, trailing documents and invalid syntax fail. Version controls reject malformed or incompatible messages |
| MCP approval input and decision | Only accepted content with exactly `approved: true` proceeds. Missing/null/wrong-type/extra fields, malformed/duplicate JSON, decline, cancellation, expiry and disconnection deny the request. Protocol tests observe that the daemon receives no change before approval |
| Service-definition recognition | Typed metadata plus system-specific recognition checks action and rights; malformed or changed definitions are foreign. Recognition refusal is the intentional alternative to a configuration-loader error |

Repeated the smell search for `#[serde(default)]`, `Option<T>`, permissive `filter_map`, `unwrap_or_default`, and `.ok()` in the configuration/probe readers and approval boundary. Explicit-present deserialization separates absent optional probe fields from null. TOML rejects null at parsing. The configuration editor's projections operate only after typed validation, and the final candidate is validated again. The new one-line string writer preserves data through public add/edit/loading tests. No realistic wrong result was found in this sweep.

### Reported slow tests

Fresh observed-mqtt and biscuit-tui L1 runs had no test at or above five seconds. Existing reports outside these measurements remain informational:

- The original implementation log records an early combined CLI/MCP run taking 6–8 seconds per test while 28 expectations were outdated, without individual names or isolated/package timings; later runs did not reproduce it. It also records a Windows absent-broker test over five seconds, split into smaller tests, without precise timings or a name. Those records establish historical observations, not current measurements.
- The previous repair reports Linux `claudine-cli::level1_approval_order_pty::level1_pty_a_sequence_front_loads_every_approval_in_order`: one shorter-read-window attempt changed 5.3 to 5.0 seconds alone and 5.9 to 5.4 seconds with the other PTY tests. It attributes the remainder to schema preparation. This unrelated suite was not rerun here.
- The repair also reports loaded cross-OS claudine-cli runs with 714 slow tests on macOS, 2,340 on WSL2, and 3,641 on an initial Windows run versus 538 in a later run, plus 12 biscuit-icon-cli tests on an unspecified host. Individual names/timings are not in that record; it refers to each host's slow-test log. No new measurements or speed claims are made for them here.

## Record maintenance and remaining human work

Corrected the implementation log's stale statement that unknown-broker behavior lacked a test, adding a dated note with the engine-control and CLI setup tests that now verify it. Both executed in the current L1 run. This is a factual record correction, not a finding or request for approval.

The previously documented choices about field-specific normalization, keyboard flags, AltGr handling, and private-display verification remain consistent with the implementation. No new public format, trust default, scope decision, or author ruling is needed. Manual background-service acceptance remains in `human-review-items`; it does not keep this code review open.
