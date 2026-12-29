<div align="center">

# claude-external-display

**A desk screen for your Claude Code and opencode sessions. It blinks when it's your turn.**

[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)
[![Rust 1.101](https://img.shields.io/badge/rust-1.101-orange?logo=rust)](rust-toolchain.toml)
![Linux | macOS](https://img.shields.io/badge/platform-Linux%20%7C%20macOS-lightgrey)
![Local only](https://img.shields.io/badge/telemetry-none-brightgreen)

<img src="crates/display-ultrawide/tests/golden/attention.png" width="848" alt="Monitor: one of six sessions needs permission, two wait for an answer">

<img src="docs/screenshots/attention.png" width="420" alt="USB screen: a permission prompt, a finished turn and a working session">
<img src="docs/screenshots/many.png" width="420" alt="USB screen: compact list of six sessions; the first shows the Remote Control icon">

<sub>Drawn by <code>claude-external-display render</code> from sample sessions.</sub>

</div>

One program for two displays, so you can leave a long task running and look up when it needs you:

| Display | Name in commands | Needs |
| --- | --- | --- |
| Turing / TURZX "UsbMonitor" 3.5" USB IPS screen, 480x320 (USB `1a86:5722`, serial `USB35INCHIPSV2`) | `turzx` | Linux, or macOS (not tested there yet) |
| Waveshare 8.8" HDMI monitor, or another one with 1920x480 pixels | `ultrawide` | Linux, Wayland compositor with layer-shell; made for KDE Plasma |

Use one of them or both at the same time. Both show:

- 🔔 permission prompts and finished turns, which make the display blink until you start typing
- 📋 live sessions, the ones that need attention first
- 📡 which sessions are driven through Remote Control, are in an experiment, or got a reply from another model than selected
- 📊 today's tokens, estimated cost, lines changed and plan usage
- 🕰️ a dimmed clock when nothing is running

On the monitor you can also click: [pick up](#picking-up-a-session) or [stop](#stopping-a-session) a session.

This replaces the separate programs `claude-turzx` and `claude-ultrawide`, see
[Coming from claude-turzx or claude-ultrawide](#coming-from-claude-turzx-or-claude-ultrawide).

## How it works

| Source | What it gives |
| --- | --- |
| `~/.claude/sessions/<pid>.json` | live sessions, busy/idle |
| hook events → `~/.local/state/claude-external-display/events.jsonl` | permission prompt, turn finished, prompt submitted |
| `~/.claude/projects/*/<session>.jsonl` | titles, model, token usage, lines edited, Remote Control on/off |
| status line input → `~/.local/state/claude-external-display/limits.json` and `models/` | plan usage: 5-hour and weekly % (Pro/Max/Ultra), selected model |
| opencode plugin → `~/.local/state/claude-external-display/opencode/<session>.json` | opencode sessions: state, title, model, token usage and cost, lines edited |
| keyboard/mouse idle time (Wayland `ext-idle-notify`, macOS `HIDIdleTime`) | stop blinking when you start typing |
| systemd-logind `PrepareForSleep` | USB screen off before the computer sleeps |

Everything stays on this machine. Prompt and response text is never shown, stored or logged, only titles, names and
numbers. The cost of a Claude Code session is an estimate from token usage and API prices; once it ends, the exact figure
recorded by Claude Code replaces it. For opencode it is the cost that opencode itself calculates.

[opencode](https://opencode.ai) sessions carry the label "opencode" and are otherwise treated the same. This needs opencode 2.x
(checked with 2.4.4). Sessions appear with their first turn after the plugin was installed. Plan usage, Remote Control,
experiments and "another model than selected" exist for Claude Code only.

IDE agent hosts can keep `claude` running after you close their tab or thread (PyCharm/GoLand Air keeps a detached
`air-session` host, Zed keeps its agent adapter running). A session left waiting longer than `dormant_after` becomes
dormant: it gives up its place on the display and no longer keeps the idle screen away. The first prompt in it brings it
back. No session is ever ended without you asking for it.

## Install

Needs a Rust toolchain (`rustup`; the version in `rust-toolchain.toml` is fetched automatically). On Linux, building needs
the fontconfig and xkbcommon headers (`libfontconfig-dev libxkbcommon-dev` on Ubuntu).

```sh
git clone https://github.com/Tonkonozhenko/claude-external-display && cd claude-external-display
cargo install --locked --path crates/claude-external-display   # -> ~/.cargo/bin/claude-external-display
claude-external-display install-hooks      # connect to Claude Code and opencode, once for both displays
```

`install-hooks` connects whichever of the two is set up on this computer. To choose one, add `--only claude-code` or
`--only opencode`; run it again if you start using the other one later.

### TURZX USB screen

```sh
# device access without the dialout group (+ stable /dev/turzx, ModemManager ignore)
sudo cp contrib/60-turzx.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=tty
# replug the screen, then check:
ls -l /dev/turzx

install -Dm644 -t ~/.config/systemd/user contrib/claude-external-display-turzx.service
systemctl --user daemon-reload
systemctl --user enable --now claude-external-display-turzx
```

Before the computer suspends or hibernates, the screen turns off (Linux, through logind). After wake-up it reconnects and
redraws by itself. Without logind the program notices the pause after wake-up and redraws the whole screen.

### 1920x480 monitor

```sh
install -Dm644 -t ~/.config/systemd/user contrib/claude-external-display-ultrawide.service
systemctl --user daemon-reload
systemctl --user enable --now claude-external-display-ultrawide
```

The dashboard finds the monitor by its model name, or else by its size of 1920x480 after scaling and rotation. Set `output`
if that picks the wrong one; the log lists the names if none matches. It comes back by itself after the monitor was
unplugged, the desktop restarted or the computer slept.

- It covers its monitor completely. Windows that open there are hidden behind it; stop the service to reach them. It never
  takes the keyboard focus, but it does take clicks.
- When the desktop's power saving turns the screens off, this monitor goes dark too, and you will not see it blink. The
  dashboard does not prevent that, because it would also keep your main monitor on.

### Logs and updates

`journalctl --user -u 'claude-external-display-*' -f` shows the logs. To update, run `cargo install` again and then
`systemctl --user restart 'claude-external-display-*'`.

### Coming from claude-turzx or claude-ultrawide

`install-hooks` replaces the hooks and status line wrappers of both by its own. The rest is yours to move:

```sh
systemctl --user disable --now claude-turzx claude-ultrawide
rm ~/.config/systemd/user/claude-turzx.service ~/.config/systemd/user/claude-ultrawide.service
claude-external-display install-hooks
cargo uninstall claude-turzx claude-ultrawide   # only after install-hooks
```

Put the settings of the old files `~/.config/claude-turzx/config.toml` and `~/.config/claude-ultrawide/config.toml` into the
new one, with everything about one display in its table, see [Configuration](#configuration). `panel_saturation` is now
`saturation` in `[turzx]`. The old state in `~/.local/state/claude-turzx` and `~/.local/state/claude-ultrawide` is not needed
any more: plan usage returns with the next status line, and a prompt that is open during the move with its next event.

## Commands

```sh
claude-external-display status [--json]          # sessions, today's totals and plan usage, or the whole activity model
claude-external-display close                    # list the sessions with their pids; ends none
claude-external-display close <target>           # end one session; pid, session id prefix (4+ characters) or project name
claude-external-display close --dormant          # end all dormant sessions
claude-external-display run turzx|ultrawide      # show the dashboard until stopped; -v logs debug messages
claude-external-display run <display> --simulate out.png   # the same, drawn into a PNG file
claude-external-display render <display> --demo -o out/    # the reference screens from sample data as PNG files
claude-external-display install-hooks            # connect to Claude Code and opencode, as far as set up
claude-external-display uninstall-hooks          # both take --only claude-code|opencode
```

`close` sends SIGTERM to the session's Claude Code process, waits up to 5 seconds and says whether it exited. It never
sends a stronger signal. If the target matches several sessions, it lists them and closes none. A session that is working
or needs permission is only closed with `--force`.

opencode sessions are listed but never closed, not even with `--force`: one opencode server process can run many sessions,
and ending it would end them all. End or archive them in opencode.

`render` and `run --simulate` need no display. For `ultrawide` they need a GPU or a software Vulkan driver
(`mesa-vulkan-drivers` on Ubuntu).

For Claude Code, `install-hooks` adds two things to `~/.claude/settings.json` and keeps everything else:

- a hook on seven events, which records the event's name, session id, time, notification type, tool name and end reason.
  Permission prompts are only visible with it
- a wrapper around your status line, which records plan usage and the selected model, then runs your command with the same
  input and passes its output and exit status on. `--no-statusline` leaves it out

A copy of the old file is saved next to it as `settings.json.claude-external-display-bak-<time>`. Running the command again
changes nothing, unless the program has moved: then the paths are updated. The event log is moved to `events.jsonl.1` at
2 MB and replaces the previous one, so it takes about 4 MB at most.

For opencode it writes a single file, `~/.config/opencode/plugins/claude-external-display/index.js` (below
`$OPENCODE_CONFIG_DIR` or `$XDG_CONFIG_HOME/opencode` if set), and leaves opencode's configuration alone. The plugin keeps one
small file per session; those not used for a week are deleted when a display starts. A file of that name that this program did
not write is neither overwritten nor deleted.

## Picking up a session

On the monitor, click "N sessions". The list shows today's sessions, finished and dormant ones too, with the latest activity
first; the mouse wheel scrolls it, and "Show yesterday" is at its end. A click on a session copies a command such as

```sh
cd /home/u/projects/web-shop && claude --resume 7f3c2a10-5b7e-4c55-9d0e-3f1f6a2b9c84
```

to the clipboard, for an opencode session `cd <directory> && opencode --session <id>`. Nothing is started. The list closes with a second click on "N sessions", with its X, or after a minute in
which the mouse was not used on the dashboard.

## Stopping a session

The cross on a tile of the monitor stops that session: its Claude Code process gets SIGTERM, as with `close`. The tile asks
first, unless the session is idle and never got a reply. The question goes away after 10 seconds. If the process is still
running after 5 seconds, the tile says "Could not stop"; the log has the reason. Tiles of opencode sessions have no cross, for
the reason given under [Commands](#commands).

## Configuration

`~/.config/claude-external-display/config.toml`, or another file with `--config FILE`. Every key is optional; these are the
defaults. A running dashboard reads the file only when it starts.

```toml
idle_timeout = 900            # seconds without live sessions until the idle screen
blink_limit = 600             # seconds of waiting after which a session no longer blinks
blink_resume_idle = 60        # keyboard or mouse input stops blinking; it resumes after this many seconds without
session_idle_threshold = 1800 # seconds of waiting for you until a session counts as idle
dormant_after = 3600          # seconds of waiting or idling until a session is dormant; 0 = never
recent_max = 5                # finished sessions to keep
show_cost = true
privacy = false               # project names instead of session titles

[turzx]
port = "AUTO"                 # or "/dev/turzx", "/dev/ttyACM0"
flip = false                  # true = rotate 180° (depends on how the screen is mounted)
saturation = 1.0              # colour boost, 0.0 to 4.0; pick it with the `tone` example (2.4 on the mounted screen)
brightness = 60               # backlight in percent
brightness_dim = 10           # idle screen
blink_high = 100              # blinking for attention
blink_low = 35

[ultrawide]
# output = "HDMI-A-1"         # monitor to use; default: found by its model, else by its size
saturation = 1.0              # colour saturation of the picture, 0.0 to 4.0
brightness = 100              # brightness of the picture in percent
brightness_dim = 35           # idle screen
blink_high = 100              # blinking for attention
blink_low = 35
```

`claude_dir`, `events_file` and `limits_file` override where Claude Code's files and our own state are read; the hook and
the status line wrapper always write to the default place, and so does the opencode plugin. Its files are read from `opencode/`
next to `limits_file`.

## Uninstall

```sh
systemctl --user disable --now claude-external-display-turzx claude-external-display-ultrawide
claude-external-display uninstall-hooks   # also restores the original status line command and removes the opencode plugin
rm ~/.config/systemd/user/claude-external-display-*.service
sudo rm /etc/udev/rules.d/60-turzx.rules && sudo udevadm control --reload
cargo uninstall claude-external-display   # last, or the status line stops working
```

## Development

```sh
cargo install --locked cargo-deny@0.22.3 cargo-about@0.9.3   # needed by the pre-commit hooks, together with jq
cargo install --locked rust-analyzer-mcp@0.4.0   # optional: rust-analyzer as an MCP server (.mcp.json)
uvx pre-commit@4.7.0 run --all-files   # fmt, clippy, licence allowlist, notices, crate graph
cargo test --workspace --locked        # the monitor's image tests need mesa-vulkan-drivers
UPDATE_GOLDEN=1 cargo test --locked -p display-turzx -p display-ultrawide --test render   # after intended visual changes
scripts/notices.sh                     # regenerate THIRD-PARTY-NOTICES.txt after dependency changes
cargo run -p turzx --example smoke -- [/dev/turzx] [--flip]   # hardware check: colours + brightness pulse
cargo run -p turzx --example tone -- [/dev/turzx] [--flip]    # pick the saturation: swatches per factor
```

| Crate | Folder | What it does |
| --- | --- | --- |
| `claude-external-display` | `crates/claude-external-display` | the program: commands |
| `claude-activity` | `crates/claude-activity` | tracks sessions; hook, status line, opencode plugin, closing sessions, blinking. Knows nothing of the displays |
| `display-config` | `crates/display-config` | configuration and default paths |
| `input-idle` | `crates/input-idle` | when keyboard or mouse were last used |
| `display-turzx` | `crates/display-turzx` | draws for the USB screen and keeps it up to date |
| `turzx` | `crates/turzx` | generic library for the USB screen: serial driver, canvas, text, dirty rects |
| `display-ultrawide` | `crates/display-ultrawide` | the monitor's window and user interface (GPUI) |
| `display-ultrawide-core` | `crates/display-ultrawide-core` | the monitor's layout and texts, without any UI |

`scripts/check-crate-graph.sh` enforces who may depend on whom. Design reference of the USB screen:
[Figma](https://www.figma.com/design/2qQldwLmhxtjOeRBpfvB2X).

## Disclaimer

This is an independent, unofficial open-source project. It is not affiliated with, endorsed, sponsored or
approved by Huizhou Turing Intelligent Display Technology Co., Ltd., the maker of the TURZX / Turing Smart Screen
products (turzx.com), or by any of its parents, subsidiaries, affiliates or distributors.

"TURZX" is a trademark of Huizhou Turing Intelligent Display Technology Co., Ltd. "Turing", "Turing Smart Screen",
"UsbMonitor" and other product names used here may be trademarks of their respective owners. They are used only to
describe the hardware this software works with (nominative use), and their use implies no affiliation or
endorsement. The names `turzx` and `display-turzx` in the code refer to the compatible device and are not a claim to any
trademark.

Likewise, this project is not affiliated with, endorsed, sponsored or approved by Anthropic, PBC or the makers
of opencode, or any of their affiliates. "Claude", "Claude Code" and "Anthropic" are trademarks of Anthropic, PBC and are used only to describe the
software whose activity this tool displays. The tool reads Claude Code's local files and uses its documented hook
and status line interfaces; it does not modify Claude Code. The pixel mascot is Anthropic artwork, is not covered by
this project's licence and is not licensed by Anthropic to this project (see `NOTICE`).

The serial-protocol driver is an independent, clean-room implementation written for interoperability. It contains
no code, firmware or software from the manufacturer and does not modify the device firmware.

The software is provided "as is", without warranty of any kind (see `LICENSE`). Using it with your device is at
your own risk; it is not supported by the manufacturer and may affect your warranty.

## Licence

Apache-2.0, see `LICENSE` and `NOTICE`. The bundled fonts Inter, JetBrains Mono and Sofia Sans (OFL 1.1) and the Lucide icons
(ISC and MIT) keep their own licences; `THIRD-PARTY-NOTICES.txt` lists them together with the licences of all Rust
dependencies. The mascot on the USB screen is Claude Code artwork and is not covered by the licence (see `NOTICE`).
