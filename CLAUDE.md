# claude-external-display

One program (`claude-external-display`) that shows Claude Code and opencode session activity on a Turing/TURZX "UsbMonitor" 3.5" USB
screen (`run turzx`) and on a Waveshare 8.8" 1920x480 HDMI monitor (`run ultrawide`).
See README.md for install and usage, `openspec/specs/` for the current behaviour.

- Merged on 2026-12-25 from `claude-turzx` (this repository's earlier name) and `../claude-ultrawide`; reasons and what is left
  to check on the PC are in `openspec/changes/one-cli-for-two-displays/`. Archived changes keep the old names: their
  capability `activity-display` is now `turzx-display` (changes of claude-turzx) or `ultrawide-display`
  (`claude-ultrawide-dashboard`, `interactive-sessions`), and `claude-activity-tracking` is `activity-tracking`.
- Design decisions and the hardware verification of the USB screen:
  `openspec/changes/archive/2026-12-10-claude-activity-screen/`. Those of the monitor:
  `openspec/changes/archive/2026-12-25-claude-ultrawide-dashboard/` ("`design.md`" below) and
  `2026-12-25-interactive-sessions/`, whose `design.md` replaces decision 6 on colours and the finished and dormant tiles of
  decision 5. Its CPU measurement (task 7.2) was skipped at the user's wish.
- Not checked yet on the monitor: the start at login with a real logout; text sizes, brightness and colours seen from
  across the room (change the defaults if needed).
- Visual references: USB screen, Figma file `2qQldwLmhxtjOeRBpfvB2X`. Monitor,
  [mockup](https://claude.ai/artifact/7Z5YweKth83oo4Ae31EGcL) (private); its
  [Figma file](https://www.figma.com/design/Op7sQVSaK3lBS5k3XGSnqi) shows an earlier, replaced design, and its MCP call limit
  (Starter plan) was used up on 2026-12-25.

## Facts not obvious from the code

### Workspace

- `scripts/check-crate-graph.sh` (a pre-commit hook) enforces who may depend on whom. README.md lists the crates. Limits that
  matter when adding code:
  - `crates/turzx` is a generic screen library and must not know about Claude; the script has an allowlist for it.
  - `crates/claude-activity` must stay usable by other programs: no program names, default paths or
    configuration; the caller passes them in.
  - `crates/display-ultrawide-core` has all layout rules and texts of the monitor (`View`), without UI crates.
- The displays are separate processes on purpose: the USB screen has to work without a desktop, and the monitor's process
  replaces itself when the compositor goes away.
- Both displays, the hook and the status line share the state directory. `Tracker` deletes `models/<session>.json` next to
  `limits_file` when a session ends, which is harmless with two readers.
- `paths.rs` is hand-written on purpose: `directories` would add three crates for two XDG lookups and does not cover
  `~/.claude` or `~/` in config values.
- The hook itself rotates the event log at 2 MB (`events::rotate`), so the displays must not trim it. `EventTail` reads
  `events.jsonl.1` first and keeps watching it, because a hook that opened the log before the rotation still writes there.
  Events are only lost if no reader looks while more than 2 MB arrive (about 25 days on this PC); a session that waited
  all that time then falls back to its registry status.
- A hook run must stay under 5 ms in release builds. `main` dispatches `hook` and `statusline` before clap and logging; keep
  that path cheap. Measured on 2026-12-25 with GPUI linked in, process start included: median 1.1 ms (`claude-turzx` 0.7,
  `claude-ultrawide` 1.0, which both ran per event before). About two thirds of the loader's time is relocations. Under load
  the median reached 3.9 ms, so compare only runs taken side by side.
- `install-hooks` treats entries of `claude-turzx`, `turzx-claude` and `claude-ultrawide` as its own and leaves one per event.
- Boot on this PC: the RTC holds local time (dual boot), so NTP moves the wall clock back an hour shortly after user
  services start. Run the displays' own timers (reconnect, retries, registry poll) on a monotonic clock, never on wall time;
  seen on the USB screen on 2026-12-14, when a wall-clock retry stalled for an hour. At that point its first open has usually
  just failed with EACCES, because the uaccess ACL arrives only once the session is active.
- No Claude Code hook fires while typing in the prompt box. "Stop blinking on typing" uses OS input idle time
  (`crates/input-idle`):
  - Wayland `ext-idle-notify-v1`: verified on KWin. At boot systemd can start a user service before `WAYLAND_DISPLAY` reaches
    the user environment, so the backend also scans `$XDG_RUNTIME_DIR` for `wayland-*` sockets and retries every 30 s
    instead of checking the variable once. `monitor::wait_for_compositor` uses the same search.
  - macOS `ioreg HIDIdleTime`: not yet tested on a Mac.

### USB screen (`crates/display-turzx`, `crates/turzx`)

- Device:
  - USB `1a86:5722`, serial `USB35INCHIPSV2`, rev-A protocol, 320x480 native, driven in landscape 480x320.
  - HELLO gets no answer (sub-revision Turing 3.5); open waits out the 1 s read timeout (1.04 s measured). The
    mounted screen needs `flip = true` (reverse landscape); the smoke example needs `--flip`.
  - Throughput ≈ 165 KB/s: a full frame takes 1.9 s and a 480x3 strip 18 ms, so always send dirty rects only.
    For the same reason card backgrounds take no state tint: a state change or card swap would resend whole cards.
  - The panel shows colour paler than a monitor (washed out even head-on at 100 % backlight). Fixed in the driver
    with a saturation boost on upload (`turzx::Tone`), set by `turzx.saturation`; the mounted screen wants 2.4
    (picked with `examples/tone.rs`). The default is 1.0 (off). A gamma lift made it worse, so it's not the tone curve.
- The Rust driver is a clean-room implementation from the protocol facts. Never copy code from the GPL
  turing-smart-screen-python driver.
- Text is shaped with `rustybuzz`, because Inter kerns through GPOS only, and rasterised with `ab_glyph`. Without
  GPOS shaping every string is about 1 % wider and titles truncate one character early.
- The user is not in `dialout`. Device access comes from `contrib/60-turzx.rules` (uaccess).
- System sleep (`crates/display-turzx/src/power/`): USB stays powered in deep suspend on this PC, so without the logind delay lock
  the panel stayed lit all night. Measured on 2026-12-11:
  - The screen is off 50 ms after `PrepareForSleep(true)`, about 2 s before the kernel suspends.
  - The CDC link survived the suspend (no re-enumeration), and the daemon reconnected and redrew about 1 s after
    resume.
  - zbus 6 has no blocking API: the backend drives the async API with `zbus::block_on` and must never block
    inside that future.

### Monitor (`crates/display-ultrawide`, `crates/display-ultrawide-core`)

- UI framework: official GPUI, `gpui` and `gpui_platform` pinned to `=0.3.0`, not a fork (chosen 2026-12-25; comparison
  and open checks in `docs/ui-framework.md`). Known risk: garbled text after sleep on NVIDIA (upstream issue #115);
  not seen on 2026-12-25 after one short suspend, with the window reopened on waking (`Event::Wake` in `monitor.rs`).
- Off-screen drawing (`crates/display-ultrawide/src/offscreen.rs`) needs GPUI's `test-support` feature, which is therefore on in the
  release binary. Checked in the source of 0.3.0: test behaviour depends on the test dispatcher at run time. Check again
  when updating GPUI.
- `main` turns logging off before it returns: NVIDIA's EGL library logs during process exit, when the thread-local data
  of `tracing` is gone, and that aborted every `render` without `WAYLAND_DISPLAY` and `DISPLAY` (exit code 134).
- Monitor and desktop, observed on the target PC on 2026-12-25:
  - Output `HDMI-A-1`, EDID model `WaveShare088`, native 480x1920 at 59 Hz, rotated by KWin to a logical 1920x480 at
    scale 1. No touch device was found.
  - KWin reports no DDC/CI (`detectedDdcCi: false`), so the PC cannot control the backlight. Brightness is to be a
    factor on the drawn picture. Don't use KWin's per-output brightness: it changes the user's saved display settings.
  - KDE Plasma / KWin 6.6.7 on Wayland offers `zwlr_layer_shell_v1` and `ext_idle_notifier_v1`. The window is a
    layer-shell overlay surface that takes the pointer but never the keyboard focus, not a fullscreen window.
  - GPUI's `write_to_clipboard` works from this surface: KWin 6.6.7 accepts the serial of the mouse press although the
    surface has no keyboard focus (tested on 2026-12-25 in a nested KWin by pasting into Konsole). It does nothing outside
    of a click.
- GPUI 0.3.0 on Wayland, from its source and tests in a nested KWin on 2026-12-25:
  - When the compositor goes away, `Application::run` just returns. `monitor::run` then replaces the process by itself with
    `exec`, which drops everything bound to the old connection. The process id stays, so systemd sees no restart.
  - `open_window` with the id of a vanished display lets the compositor choose any output. `Monitor::look` checks for it.
  - A display's size ignores rotation, and its `uuid` is a v5 UUID of the output name; `outputs` relies on the latter.
  - It reports waking from sleep through logind (`on_system_wake`); the monitor does not use `src/power/` of the USB screen.
- To test the window without touching the real desktop, run `kwin_wayland --virtual --width 1920 --height 480` in
  `dbus-run-session` with its own `XDG_RUNTIME_DIR` and `XDG_CONFIG_HOME`. Without the latter it may change the saved
  display settings. `kscreen-doctor output.Virtual-1.disable` in there acts like unplugging. With
  `KWIN_WAYLAND_NO_PERMISSION_CHECKS=1` a client can click and type through `org_kde_kwin_fake_input`
  (crate `wayland-protocols-plasma`).
- Sofia Sans kerns through GPOS only, and GPUI applies it: line widths of Latin and Cyrillic samples equalled HarfBuzz's
  on 2026-12-25.
- Icon names changed in Lucide: 1.96.0 has `triangle-exclamation-point`, older sets call it `triangle-alert`.

### Claude Code

- Claude Code internals are undocumented; parse them tolerantly as `serde_json::Value` and skip what doesn't parse.
  Checked on 2026-12-25 against transcripts of CLI 2.1.355 to 2.1.358, unless noted:
  - `~/.claude/sessions/<pid>.json`: `status` is busy/idle/waiting (`waiting` = a prompt is open; only `busy` seen
    again since 2.1.341), and `procStart` = `/proc/<pid>/stat` field 22. `nameSource: "auto"` means `name` is a copy of
    the AI title, `derived` a placeholder; neither is a custom name.
  - `claude --resume <id>` finds a session only from the directory it was started in. The transcript's folder is named after
    it, with every character except ASCII letters and digits as `-`; the `cwd` in the records changes during a session.
    `TranscriptInfo::resume_dir` matches the two.
  - `AskUserQuestion` arrives as `PermissionRequest` + `Notification(permission_prompt)`; it counts as `waiting-input`
    with the detail "question", not as a permission prompt.
  - Background tasks: `toolUseResult.backgroundTaskId` when started; background agents: `toolUseResult.status:
    "async_launched"` + `agentId`. When done, a text starting with `<task-notification>` (`<task-id>`, `<status>`)
    arrives as a user message, or, if the model was working, as `type: attachment` with `attachment.type:
    "queued_command"` and the text in `attachment.prompt` (18 of 35 tasks). The model resumes on its own, so the session
    counts as working meanwhile.
  - Transcript `cost-state` records appear only when a session ends. Live cost has to be estimated from `message.usage`.
    A resumed session continues after its old `cost-state`, which is then out of date; the next one usually includes it.
  - `message.usage.speed` was always `standard` here. Fast mode costs twice as much, which the estimate ignores.
  - Streamed assistant records repeat `message.id`; deduplicate by id.
  - Edit/Write results carry `toolUseResult.structuredPatch` (+/- lines), or `type: create` + `content`. Files
    changed by a Bash command (now the usual way) are in `toolUseResult.bashEditDiff.files[].hunks`, in the same form;
    `moreFiles` counts files left out. The totals in `cost-state` do not include them.
  - Remote Control writes `type: bridge-session` records. A non-empty `bridgeSessionId` (repeated while connected) means
    connected; one final record with `bridgeSessionId: ""` means it was turned off (not seen
    again). Neither the registry file nor hook events carry this. Keep only the flag, never the ids.
  - `type: atis-latch` records (`atis`, `sessionId`) carry a server-assigned experiment id; the latest record decides,
    and `atis: ""` means not enrolled. The meaning comes from community reverse-engineering (it can change prompt and
    flags, not the model). Keep only the flag, never the id.
  - Subagent replies live in `<session>/subagents/*.jsonl`; main-transcript records may carry `isSidechain: true`, which
    the served-model check must skip (none seen in main transcripts since 2.1.355). The cost estimate leaves subagents
    out; the exact cost at the end includes them.
- Hook events (documented API) are the primary attention signal:
  - `PermissionRequest` and `Notification(permission_prompt)` → `needs-permission`
  - `Stop` and `idle_prompt` → `waiting-input`
- Hooks and status line input, checked on 2026-12-25 against code.claude.com/docs (`hooks`, `statusline`). The fields we
  read are all still documented; what matters beyond that:
  - `Notification(permission_prompt)` comes only after about six seconds without typing, `PermissionRequest` at once. A
    sandboxed command's network prompt sends only the notification.
  - `Stop` does not fire after an interrupt or an API error; those fire `Interrupt` (since 2.1.335) and `StopFailure`. We
    hook neither, so the state then comes from the registry.
  - `idle_prompt` does not fire while a background agent runs. `quota_auto_resume_stale` means that Claude waits for Enter
    after a usage limit; the tracker ignores it (seen once here).
  - Hooks inside subagents carry the session id of the main session plus `agent_id`, which we do not record. So a
    subagent's `PreToolUse` sets the whole session to working.
  - `Stop` carries `background_tasks`, a documented alternative to reading them from the transcript. Not used.
  - `SessionEnd` hooks share a budget of 1.5 s, raised to the highest `timeout` in the settings (ours: 2 s).
  - `rate_limits` is absent before the first reply and drops a window after its reset. Behind a gateway it can hold only
    `spend_limit`, which we ignore. The docs call `model.id` the current model; we take it as the selected one.
  - Claude Code cancels a status line command that still runs at the next update, and shows nothing if it exits non-zero.
- Plan usage (5h/weekly %) exists only in the status line stdin (`rate_limits`), so the status line has to be wrapped.
- Prices in `crates/claude-activity/src/claude/pricing.rs` were checked against the platform.claude.com pricing docs on 2026-12-25.
  Models match by substring, so a new minor version silently gets the price of its major version until it has its own row.
- IDE hosts leave `claude` running after the user is done with it, so the registry shows it as live and idle. That
  is why dormant sessions and the `close` command exist. Seen 2026-12-15:
  - PyCharm/GoLand Air runs the agent under `air-session host --keep-awake`, a child of `systemd --user` and not
    of the IDE. Closing the tab only detaches; `/run/user/$UID/air-session/logs/<id>.end` appears once it ends.
  - Zed's `claude-agent-acp` keeps one `claude` per thread, with stdin on a socket.
  - SIGTERM to the `claude` pid ended both cleanly: the Air host exited with code 0 and the registry file was
    removed.

### opencode

Checked on 2026-12-27 with opencode 2.4.4 (source: `~/projects/github.com/anomalyco/opencode`, tag `v2.4.4`). Reasons are in
`openspec/changes/add-opencode-support/design.md` (under `archive/` later).

- One server process hosts many sessions, and IDEs start servers of their own (`opencode serve --port 0`). So a pid does not
  identify a session, and `close` and the stop button must never signal one (`Harness::own_process`).
- Permission prompts and questions exist only as events in the server's memory, not in its database. That is why a plugin
  inside the server records them (`crates/claude-activity/src/opencode/plugin.js`) instead of a reader of opencode's files.
- The plugin runs once per location (directory) in each server and loads with the first turn there; creating a session through
  the API alone does not load it. A server that was already running loaded a newly installed plugin without a restart.
- Token counts: `input` leaves out the cache and `output` leaves out reasoning.
- The state file format has a `version`, in `plugin.js` and `store.rs`. Raise both together; files of another version are
  skipped. `plugin.js` has placeholders (`@PROGRAM@`, `@STATE_DIR@`), because this crate must not know the program's name.
- `Store` notices changes by the directory's modification time, which advances only every few milliseconds; hence the second
  look after `TIME_STEP`.
- Tests: `crates/claude-activity/tests/opencode_plugin.rs` needs Node and skips itself without it. The one against a real
  opencode, with a home of its own and a fake model, runs with
  `cargo test --locked -p claude-activity --test opencode_plugin -- --ignored`. Run it after an opencode update.
- Any test that runs `install-hooks` must set `HOME` and clear `XDG_CONFIG_HOME` and `OPENCODE_CONFIG_DIR`, or it writes into
  the real configuration.

## Conventions

- After committing a code change, reinstall and restart the running displays:
  `cargo install --locked --path crates/claude-external-display && systemctl --user restart 'claude-external-display-*'`.
- Run `cargo` with `--locked`. Linters run only through pre-commit, which is not installed on this PC:
  `uvx pre-commit@4.7.0 run --all-files`. It needs `cargo-deny`, `cargo-about` and `jq`, and sees only files known to git.
- After a dependency change run `scripts/notices.sh` and commit `THIRD-PARTY-NOTICES.txt`; keep `accepted` in
  `about.toml` in step with `allow` in `deny.toml`. A new workspace crate has to be listed in
  `scripts/check-crate-graph.sh`.
- Logging is `tracing` to stderr; `crates/turzx` uses the `log` crate, whose messages arrive there too.
- The Rust version is set in both `rust-toolchain.toml` and `rust-version` in `Cargo.toml`. Tool versions in
  `.github/workflows/ci.yml` match the local ones.
- Licence: Apache-2.0. No GPL/LGPL/AGPL dependencies; `deny.toml` holds the allowlist.
- The bundled fonts (OFL 1.1) must stay unmodified: no subsetting, no renaming. Sources and versions of fonts and icons are in
  `NOTICE`; pre-commit skips `crates/display-ultrawide/assets/`.
- Golden images: `crates/display-turzx/tests/golden/` and `crates/display-ultrawide/tests/golden/` (software Vulkan, package
  `mesa-vulkan-drivers`). After an intended change run the `render` tests with `UPDATE_GOLDEN=1` and look at the images;
  `README.md` shows some of them. `Offscreen` can also click, scroll and read the clipboard.
- Don't use the pixel mascot of the USB screen on the monitor: it is Anthropic artwork.
- Never put prompt or response text into state, logs or the screen. Only titles, names and numbers.
