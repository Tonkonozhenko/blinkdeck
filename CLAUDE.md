# claude-ultrawide

Planned Rust app (`claude-ultrawide`) that shows Claude Code session activity fullscreen on a Waveshare 8.8" 1920x480
HDMI monitor. It has the same features as `claude-turzx` (a TURZX 3.5" USB screen) and runs next to it.

- Status on 2026-12-25: tracking, configuration and the `status` and `close` commands exist (task groups 1 to 3). Hooks,
  status line, blinking, view and UI do not. Anything marked "planned" below does not exist; update this file when it
  does.
- The plan is in `openspec/changes/claude-ultrawide-dashboard/`: `proposal.md`, `design.md` (decisions and reasons),
  `specs/`, `tasks.md`.
- Reference implementation: `../claude-turzx`, commit `7f807dd`. The tracking code comes from that commit
  and lives in the reusable crate `claude-activity`. `claude-turzx` still has its own copy, so until it moves to the crate
  (a separate change in its repo) a change in Claude Code's formats must be fixed in both.
- Visual reference: [Figma](https://www.figma.com/design/Op7sQVSaK3lBS5k3XGSnqi), pages "Screens" and "Components". The
  page "Directions" holds alternatives that were not chosen.

## Facts not obvious from the code

- UI framework: official GPUI, `gpui` and `gpui_platform` pinned to `=0.3.0`, not a fork (chosen 2026-12-25; comparison
  and open checks in `docs/ui-framework.md`). Known risks: garbled text after sleep on NVIDIA (upstream issue #115), and
  off-screen rendering only with the `test-support` feature.
- Cargo workspace with three crates; `scripts/check-crate-graph.sh` (a pre-commit hook) enforces who may depend on whom,
  and that only the app uses UI or windowing crates:
  - `crates/activity` (`claude-activity`): tracking, limits, pricing, close; planned: blink, hooks, status line. Written to
    be used by `claude-turzx` too: no program names, default paths or configuration (the caller passes them in), Rust
    1.100, and module names as in `claude-turzx`, which can then re-export them.
  - `crates/core` (`claude-ultrawide-core`): config, default paths; planned: layout.
  - `crates/app` (`claude-ultrawide`): binary and CLI; planned: UI and Wayland parts.
- `paths.rs` is hand-written on purpose: `directories` would add three crates for two XDG lookups and does not cover
  `~/.claude` or `~/` in config values.
- `Tracker` deletes `models/<session>.json` next to `limits_file` when a session ends, so `limits_file` must never point
  at the state directory of `claude-turzx`. To compare both tools' `status --json`, copy that directory first.
- Monitor and desktop, observed on the target PC on 2026-12-25:
  - Output `HDMI-A-1`, EDID model `WaveShare088`, native 480x1920 at 59 Hz, rotated by KWin to a logical 1920x480 at
    scale 1. No touch device was found.
  - KWin reports no DDC/CI (`detectedDdcCi: false`), so the PC cannot control the backlight. Brightness is to be a
    factor on the drawn picture. Don't use KWin's per-output brightness: it changes the user's saved display settings.
  - KDE Plasma / KWin 6.6.7 on Wayland offers `zwlr_layer_shell_v1` and `ext_idle_notifier_v1`. The plan is a layer-shell
    overlay surface without focus or input, not a fullscreen window (`design.md` decision 7).
- Claude Code internals are undocumented; parse them tolerantly as `serde_json::Value` and skip what doesn't parse.
  Checked on 2026-12-25 against transcripts of CLI 2.1.355 to 2.1.358, unless noted:
  - `~/.claude/sessions/<pid>.json`: `status` is busy/idle/waiting (`waiting` = a prompt is open; only `busy` seen
    again since 2.1.341), and `procStart` = `/proc/<pid>/stat` field 22. `nameSource: "auto"` means `name` is a copy of
    the AI title, `derived` a placeholder; neither is a custom name.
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
  - Edit/Write results carry `toolUseResult.structuredPatch` (+/- lines), or `type: create` + `content`. The newest
    non-empty patch seen is from 2.1.351; later transcripts contain no edits.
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
- Plan usage (5h/weekly %) exists only in the status line stdin (`rate_limits`), so the status line has to be wrapped.
- Both tools hook into the same `~/.claude/settings.json`. `claude-turzx` has a hook on seven events and wraps the status
  line as `claude-turzx statusline --wrap ccstatusline` (observed 2026-12-25). Our planned wrapper goes inside that one,
  because `claude-turzx uninstall-hooks` only recognises its own wrapper when it is outermost:
  `claude-turzx statusline --wrap 'claude-ultrawide statusline --wrap ccstatusline'`.
- A hook run must stay under 5 ms in release builds, and now two run per event. `claude-turzx` dispatches `hook` and
  `statusline` in `main` before clap and logging; keep that path as cheap here.
- Prices in `crates/activity/src/claude/pricing.rs` were checked against the platform.claude.com pricing docs on 2026-12-25.
  Models match by substring, so a new minor version (`opus-5-6`) silently gets the price of `opus-5` until it has its own
  row, as happens in `claude-turzx` at `7f807dd`.
- No Claude Code hook fires while typing in the prompt box, so "stop blinking on typing" uses OS input idle time through
  Wayland `ext-idle-notify-v1` (verified on KWin in `claude-turzx`).
- At boot systemd can start a user service before `WAYLAND_DISPLAY` reaches the user environment. The idle backend in
  `claude-turzx` therefore also scans `$XDG_RUNTIME_DIR` for `wayland-*` sockets and retries every 30 s instead of
  checking the variable once. Our window needs a retry too.
- Boot on this PC: the RTC holds local time (dual boot), so NTP moves the wall clock back an hour shortly after user
  services start. Run the app's own timers (retries, registry poll) on a monotonic clock, never on wall time; seen in
  `claude-turzx` on 2026-12-14, when a wall-clock retry stalled for an hour.
- zbus 6 has no blocking API: the resume watcher to be copied from `claude-turzx` drives the async API with
  `zbus::block_on` and must never block inside that future.
- IDE hosts leave `claude` running after the user is done with it, so the registry shows it as live and idle. That is why
  dormant sessions and the `close` command are part of the plan. Seen in `claude-turzx` on 2026-12-15:
  - PyCharm/GoLand Air runs the agent under `air-session host --keep-awake`, a child of `systemd --user` and not of the
    IDE. Closing the tab only detaches; `/run/user/$UID/air-session/logs/<id>.end` appears once it ends.
  - Zed's `claude-agent-acp` keeps one `claude` per thread, with stdin on a socket.
  - SIGTERM to the `claude` pid ended both cleanly: the Air host exited with code 0 and the registry file was removed.
- To check for GPUI: does it apply GPOS kerning? In `claude-turzx`, Inter kerns through GPOS only, and
  without GPOS shaping every string was about 1 % wider and titles were truncated one character early. The planned
  typeface here is Sofia Sans, which has not been checked for this.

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
- Bundled fonts (planned: Sofia Sans, OFL 1.1) must stay unmodified: no subsetting, no renaming.
- Don't copy the pixel mascot from `claude-turzx`: it is Anthropic artwork.
- Never put prompt or response text into state, logs or the screen. Only titles, names and numbers.
