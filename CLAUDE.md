# claude-ultrawide

Rust app (`claude-ultrawide`) that shows Claude Code session activity fullscreen on a Waveshare 8.8" 1920x480
HDMI monitor. It has the same features as `claude-turzx` (a TURZX 3.5" USB screen) and runs next to it.

- Status on 2026-12-25: the dashboard is complete and runs as a user service on this PC. The start at login was
  only checked in parts, without a real logout. Not checked yet: that it and `claude-turzx` agree on a permission prompt, a question, a finished turn and
  Remote Control; text sizes, brightness and colours seen from across the room (change the defaults if needed).
- Current behaviour is specified in `openspec/specs/`. The finished plan is in
  `openspec/changes/archive/2026-12-25-claude-ultrawide-dashboard/`; "`design.md`" below means the one there (decisions
  and reasons). Mouse, session list, stop button and the current colours are in
  `openspec/changes/archive/2026-12-25-interactive-sessions/`, whose `design.md` replaces decision 6 on colours and the
  finished and dormant tiles of decision 5. Its CPU measurement (task 7.2) was skipped at the user's wish.
- Reference implementation: `../claude-turzx`, commit `7f807dd`. The tracking code comes from that commit
  and lives in the reusable crate `claude-activity`. `claude-turzx` still has its own copy, so until it moves to the crate
  (a separate change in its repo) a change in Claude Code's formats must be fixed in both.
- Visual reference: [mockup](https://claude.ai/artifact/7Z5YweKth83oo4Ae31EGcL) (private), with layout and colours in
  `design.md` decisions 5 and 6. The [Figma file](https://www.figma.com/design/Op7sQVSaK3lBS5k3XGSnqi) shows the earlier,
  replaced design; its MCP call limit (Starter plan) was used up on 2026-12-25.

## Facts not obvious from the code

- UI framework: official GPUI, `gpui` and `gpui_platform` pinned to `=0.3.0`, not a fork (chosen 2026-12-25; comparison
  and open checks in `docs/ui-framework.md`). Known risk: garbled text after sleep on NVIDIA (upstream issue #115);
  not seen on 2026-12-25 after one short suspend, with the window reopened on waking (`Event::Wake` in `monitor.rs`).
- Off-screen drawing (`crates/app/src/offscreen.rs`) needs GPUI's `test-support` feature, which is therefore on in the
  release binary. Checked in the source of 0.3.0: test behaviour depends on the test dispatcher at run time. Check again
  when updating GPUI.
- `main` turns logging off before it returns: NVIDIA's EGL library logs during process exit, when the thread-local data
  of `tracing` is gone, and that aborted every `render` without `WAYLAND_DISPLAY` and `DISPLAY` (exit code 134).
- Cargo workspace with three crates; `scripts/check-crate-graph.sh` (a pre-commit hook) enforces who may depend on whom,
  and that only the app uses UI or windowing crates:
  - `crates/activity` (`claude-activity`): tracking, limits, pricing, close, hook, status line, installing both,
    blink. Written to be used by `claude-turzx` too: no program names, default paths or configuration (the caller passes
    them in), Rust 1.100, and module names as in `claude-turzx`, which can then re-export them.
  - `crates/core` (`claude-ultrawide-core`): config, default paths, `View` (what is on the screen, all
    layout rules and texts), sample data for `render --demo`.
  - `crates/app` (`claude-ultrawide`): binary and CLI, UI, off-screen drawing, input idle time, `engine`
    (thread that turns activity into views), `outputs` (choice of the monitor), `monitor` (the window).
- `paths.rs` is hand-written on purpose: `directories` would add three crates for two XDG lookups and does not cover
  `~/.claude` or `~/` in config values.
- `Tracker` deletes `models/<session>.json` next to `limits_file` when a session ends, so `limits_file` must never point
  at the state directory of `claude-turzx`. To compare both tools' `status --json`, copy that directory first.
- The hook itself rotates the event log at 2 MB (`events::rotate`), so the dashboard must not trim it. `EventTail` reads
  `events.jsonl.1` first and keeps watching it, because a hook that opened the log before the rotation still writes there.
  Events are only lost if no reader looks while more than 2 MB arrive (about 25 days on this PC); a session that waited
  all that time then falls back to its registry status.
- `real_claude_turzx` in `crates/app/tests/claude_code.rs` walks through every order of installing and uninstalling both
  tools with the real binary; it is ignored by default. Run it after changing `hooks_install.rs`:
  `CLAUDE_TURZX=~/.cargo/bin/claude-turzx cargo test --locked -- --ignored real_claude_turzx`.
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
    counts as working meanwhile. `claude-turzx` at `7f807dd` handles neither agents nor attachments.
  - Transcript `cost-state` records appear only when a session ends. Live cost has to be estimated from `message.usage`.
    A resumed session continues after its old `cost-state`, which is then out of date; the next one usually includes it.
  - `message.usage.speed` was always `standard` here. Fast mode costs twice as much, which the estimate ignores.
  - Streamed assistant records repeat `message.id`; deduplicate by id.
  - Edit/Write results carry `toolUseResult.structuredPatch` (+/- lines), or `type: create` + `content`. Files
    changed by a Bash command (now the usual way) are in `toolUseResult.bashEditDiff.files[].hunks`, in the same form;
    `moreFiles` counts files left out. The totals in `cost-state` do not include them. `claude-turzx` at `7f807dd` does not
    read `bashEditDiff`, so it shows too few lines.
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
- Both tools hook into the same `~/.claude/settings.json`. `claude-turzx` has a hook on seven events and wraps the status
  line as `claude-turzx statusline --wrap ccstatusline` (observed 2026-12-25). Our wrapper goes inside that one,
  because `claude-turzx uninstall-hooks` only recognises its own wrapper when it is outermost:
  `claude-turzx statusline --wrap 'claude-ultrawide statusline --wrap ccstatusline'`.
- A hook run must stay under 5 ms in release builds, and two run per event. `main` dispatches `hook` and `statusline`
  before clap and logging; keep that path cheap. Measured on 2026-12-25: 1.2 to 1.7 ms including
  process start; an empty process took 0.6 to 1.3 ms.
  With GPUI linked in, the same day: about 3 ms from a shell loop, where `/bin/true` took 1.1 ms.
- Prices in `crates/activity/src/claude/pricing.rs` were checked against the platform.claude.com pricing docs on 2026-12-25.
  Models match by substring, so a new minor version (`opus-5-6`) silently gets the price of `opus-5` until it has its own
  row, as happens in `claude-turzx` at `7f807dd`.
- No Claude Code hook fires while typing in the prompt box, so "stop blinking on typing" uses OS input idle time through
  Wayland `ext-idle-notify-v1` (verified on KWin in `claude-turzx`).
- At boot systemd can start a user service before `WAYLAND_DISPLAY` reaches the user environment. The idle backend in
  `claude-turzx` therefore also scans `$XDG_RUNTIME_DIR` for `wayland-*` sockets and retries every 30 s instead of
  checking the variable once. `monitor::wait_for_compositor` uses the same search.
- Boot on this PC: the RTC holds local time (dual boot), so NTP moves the wall clock back an hour shortly after user
  services start. Run the app's own timers (retries, registry poll) on a monotonic clock, never on wall time; seen in
  `claude-turzx` on 2026-12-14, when a wall-clock retry stalled for an hour.
- GPUI 0.3.0 on Wayland, from its source and tests in a nested KWin on 2026-12-25:
  - When the compositor goes away, `Application::run` just returns. `monitor::run` then replaces the process by itself with
    `exec`, which drops everything bound to the old connection. The process id stays, so systemd sees no restart.
  - `open_window` with the id of a vanished display lets the compositor choose any output. `Monitor::look` checks for it.
  - A display's size ignores rotation, and its `uuid` is a v5 UUID of the output name; `outputs` relies on the latter.
  - It reports waking from sleep through logind (`on_system_wake`), so no resume watcher was copied from `claude-turzx`.
- To test the window without touching the real desktop, run `kwin_wayland --virtual --width 1920 --height 480` in
  `dbus-run-session` with its own `XDG_RUNTIME_DIR` and `XDG_CONFIG_HOME`. Without the latter it may change the saved
  display settings. `kscreen-doctor output.Virtual-1.disable` in there acts like unplugging. With
  `KWIN_WAYLAND_NO_PERMISSION_CHECKS=1` a client can click and type through `org_kde_kwin_fake_input`
  (crate `wayland-protocols-plasma`).
- IDE hosts leave `claude` running after the user is done with it, so the registry shows it as live and idle. That is why
  dormant sessions and the `close` command are part of the plan. Seen in `claude-turzx` on 2026-12-15:
  - PyCharm/GoLand Air runs the agent under `air-session host --keep-awake`, a child of `systemd --user` and not of the
    IDE. Closing the tab only detaches; `/run/user/$UID/air-session/logs/<id>.end` appears once it ends.
  - Zed's `claude-agent-acp` keeps one `claude` per thread, with stdin on a socket.
  - SIGTERM to the `claude` pid ended both cleanly: the Air host exited with code 0 and the registry file was removed.
- Sofia Sans kerns through GPOS only, and GPUI applies it: line widths of Latin and Cyrillic samples equalled HarfBuzz's
  on 2026-12-25.
- Icon names changed in Lucide: 1.96.0 has `triangle-exclamation-point`, older sets call it `triangle-alert`.

## Conventions

- Run `cargo` with `--locked`. Linters run only through pre-commit, which is not installed on this PC:
  `uvx pre-commit@4.7.0 run --all-files`. It needs `cargo-deny`, `cargo-about` and `jq`, and sees only files known to git.
- After a dependency change run `scripts/notices.sh` and commit `THIRD-PARTY-NOTICES.txt`; keep `accepted` in
  `about.toml` in step with `allow` in `deny.toml`. A new workspace crate has to be listed in
  `scripts/check-crate-graph.sh`.
- Logging is `tracing` to stderr, not `log`/`env_logger` as in `claude-turzx`; change it when copying code.
- The Rust version is set in both `rust-toolchain.toml` and `rust-version` in `Cargo.toml`. Tool versions in
  `.github/workflows/ci.yml` match the local ones.
- Licence: Apache-2.0. No GPL/LGPL/AGPL dependencies.
- Bundled fonts (Sofia Sans, OFL 1.1) must stay unmodified: no subsetting, no renaming. Sources and versions of fonts and
  icons are in `NOTICE`; pre-commit skips `crates/app/assets/`.
- `crates/app/tests/render.rs` compares all screens with `tests/golden/*.png` on software Vulkan (lavapipe, package
  `mesa-vulkan-drivers`). After an intended change run it with `UPDATE_GOLDEN=1` and look at the images; `README.md`
  shows some of them. `Offscreen` can also click, scroll and read the clipboard.
- Don't copy the pixel mascot from `claude-turzx`: it is Anthropic artwork.
- Never put prompt or response text into state, logs or the screen. Only titles, names and numbers.
