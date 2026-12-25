# claude-ultrawide

Planned Rust app (`claude-ultrawide`) that shows Claude Code session activity fullscreen on a Waveshare 8.8" 1920x480
HDMI monitor. It has the same features as `claude-turzx` (a TURZX 3.5" USB screen) and runs next to it.

- Status on 2026-12-25: the workspace and its checks exist, both crates are empty shells. Anything marked "planned"
  below does not exist; update this file when it does.
- The plan is in `openspec/changes/claude-ultrawide-dashboard/`: `proposal.md`, `design.md` (decisions and reasons),
  `specs/`, `tasks.md`.
- Reference implementation: `../claude-turzx`, commit `7f807dd`. The tracking code will be an independent copy from that
  commit, not a shared crate, and `claude-turzx` is not changed. A change in Claude Code's formats must therefore be
  fixed in both repos.
- Visual reference: [Figma](https://www.figma.com/design/Op7sQVSaK3lBS5k3XGSnqi), pages "Screens" and "Components". The
  page "Directions" holds alternatives that were not chosen.

## Facts not obvious from the code

- UI framework: official GPUI, `gpui` and `gpui_platform` pinned to `=0.3.0`, not a fork (chosen 2026-12-25; comparison
  and open checks in `docs/ui-framework.md`). Known risks: garbled text after sleep on NVIDIA (upstream issue #115), and
  off-screen rendering only with the `test-support` feature.
- Cargo workspace with two crates (contents planned):
  - `crates/core` (`claude-ultrawide-core`): tracking, limits, pricing, blink, layout, config, hooks, close. It must not
    depend on UI or windowing crates; `scripts/check-crate-graph.sh` (a pre-commit hook) enforces it.
  - `crates/app` (`claude-ultrawide`): binary, CLI, UI and Wayland parts.
- Monitor and desktop, observed on the target PC on 2026-12-25:
  - Output `HDMI-A-1`, EDID model `WaveShare088`, native 480x1920 at 59 Hz, rotated by KWin to a logical 1920x480 at
    scale 1. No touch device was found.
  - KWin reports no DDC/CI (`detectedDdcCi: false`), so the PC cannot control the backlight. Brightness is to be a
    factor on the drawn picture. Don't use KWin's per-output brightness: it changes the user's saved display settings.
  - KDE Plasma / KWin 6.6.7 on Wayland offers `zwlr_layer_shell_v1` and `ext_idle_notifier_v1`. The plan is a layer-shell
    overlay surface without focus or input, not a fullscreen window (`design.md` decision 7).
- Claude Code internals are undocumented; parse them tolerantly as `serde_json::Value` and skip what doesn't parse.
  These facts were verified in `claude-turzx` with CLI 2.1.341, not yet re-checked here:
  - `~/.claude/sessions/<pid>.json`: `status` is busy/idle/waiting (`waiting` = a prompt is open), and `procStart` =
    `/proc/<pid>/stat` field 22.
  - `AskUserQuestion` arrives as `PermissionRequest` + `Notification(permission_prompt)`; it counts as `waiting-input`
    with the detail "question", not as a permission prompt.
  - Background tasks: `toolUseResult.backgroundTaskId` when started, then a user message starting with
    `<task-notification>` (`<task-id>`, `<status>`) when done; the model resumes on its own, so the session counts as
    working meanwhile.
  - Transcript `cost-state` records appear only when a session ends. Live cost has to be estimated from `message.usage`.
  - Streamed assistant records repeat `message.id`; deduplicate by id.
  - Edit/Write results carry `toolUseResult.structuredPatch` (+/- lines), or `type: create` + `content`.
  - Remote Control writes `type: bridge-session` records. A non-empty `bridgeSessionId` (repeated while connected) means
    connected; one final record with `bridgeSessionId: ""` means it was turned off. Neither the registry file nor hook
    events carry this. Keep only the flag, never the ids.
  - `type: atis-latch` records (`atis`, `sessionId`) carry a server-assigned experiment id; the latest record decides,
    and `atis: ""` means not enrolled. The meaning comes from community reverse-engineering (it can change prompt and
    flags, not the model). Keep only the flag, never the id.
  - Subagent replies live in `<session>/subagents/*.jsonl`; main-transcript records may carry `isSidechain: true`, which
    the served-model check must skip.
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
- Prices in `../claude-turzx/crates/claude-turzx/src/claude/pricing.rs` were taken from the platform.claude.com pricing
  docs on 2026-12-10. Check them again when copying.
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
