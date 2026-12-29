<div align="center">

# BlinkDeck

**A desk screen for your Claude Code and opencode sessions. It blinks when it's your turn.**

[![CI](https://github.com/Tonkonozhenko/blinkdeck/actions/workflows/ci.yml/badge.svg)](https://github.com/Tonkonozhenko/blinkdeck/actions/workflows/ci.yml)
[![Licence: Apache-2.0](https://img.shields.io/badge/licence-Apache--2.0-blue)](LICENSE)
[![Rust 1.101](https://img.shields.io/badge/rust-1.101-orange?logo=rust)](rust-toolchain.toml)
![Linux, macOS experimental](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20(experimental)-lightgrey)
![Local only](https://img.shields.io/badge/telemetry-none-brightgreen)

<img src="docs/screenshots/blink.gif" width="848" alt="The monitor blinking: one of six sessions needs permission, two wait for an answer">

<img src="docs/screenshots/attention.png" width="420" alt="USB screen: a permission prompt, a finished turn and a working session">
<img src="docs/screenshots/many.png" width="420" alt="USB screen: compact list of six sessions; the first shows the Remote Control icon">

<sub>Drawn by <code>blinkdeck render</code> from sample sessions.</sub>

[Try it](#try-it-without-a-display) · [Install](#install) · [Commands](#commands) · [Configuration](#configuration) ·
[How it works](#how-it-works) · [Troubleshooting](#troubleshooting) ·
[Uninstall](#uninstall) · [Contributing](CONTRIBUTING.md)

</div>

Leave a long task running, do something else, and look up when it needs you. BlinkDeck shows your coding sessions on a small
extra display and blinks when one of them waits for a permission or an answer.

It supports two displays:

| Display | Name in commands | Needs |
| --- | --- | --- |
| Turing / TURZX "UsbMonitor" 3.5" USB IPS screen, 480x320 (USB `1a86:5722`, serial `USB35INCHIPSV2`) | `turzx` | Linux; macOS is experimental, not tested yet |
| Waveshare 8.8" HDMI monitor, or another one with 1920x480 pixels | `ultrawide` | Linux, Wayland compositor with layer-shell; made for KDE Plasma |

[Which one to buy](#choosing-a-display) is explained below. Use one of them or both at the same time. No display yet? [Try it as an image file](#try-it-without-a-display). Both show:

- 🔔 permission prompts and finished turns, which make the display blink until you start typing
- 📋 live sessions, the ones that need attention first
- 📡 which sessions are driven through Remote Control, are in an experiment, or got a reply from another model than selected
- 📊 today's tokens, estimated cost, lines changed and plan usage
- 🕰️ a dimmed clock when nothing is running

On the monitor you can also click: [pick up](#picking-up-a-session) or [stop](#stopping-a-session) a session.

Everything stays on this machine. Prompt and response text is never shown, stored or logged, only titles, names and
numbers. With `privacy = true` the displays show project names instead of session titles.

## Choosing a display

**USB screen.** Sellers call it "Turing Smart Screen 3.5"" or "TURZX 3.5"", often "revision A". Similar-looking 3.5" screens
use another protocol and do not work: the XuanFang one, sold as "revision B" or "flagship", has `Q002_V2.0` on its back, and its
Windows program is `UsbPCMonitor.exe` instead of `UsbMonitor.exe`. The
[list of hardware revisions](https://github.com/mathoudebine/turing-smart-screen-python/wiki/Hardware-revisions) of another
project has photos. If you already have the screen, `lsusb -d 1a86:5722` finds it.

**Monitor.** Tested with the [Waveshare 8.8inch Side Monitor](https://www.waveshare.com/8.8inch-side-monitor.htm), 480x1920
pixels, HDMI for the picture and USB for power. Turn it to landscape in the display settings, at a scale of 100 %.

## Install

BlinkDeck is built from source. This needs a Rust toolchain (`rustup`; the version in `rust-toolchain.toml` is fetched
automatically) and, on Linux, the fontconfig and xkbcommon headers (`libfontconfig-dev libxkbcommon-dev` on Ubuntu).

```sh
git clone https://github.com/Tonkonozhenko/blinkdeck && cd blinkdeck
cargo install --locked --path crates/blinkdeck   # -> ~/.cargo/bin/blinkdeck
blinkdeck install-hooks                          # connect to Claude Code and opencode, once for both displays
```

`install-hooks` connects whichever of the two is set up on this computer. To choose one, add `--only claude-code` or
`--only opencode`; run it again if you start using the other one later.
[What it changes](#what-install-hooks-changes) is described below.

Then set up your display. The services below are for Linux; for a Mac, see [macOS](#macos-experimental).

### Try it without a display

After the steps above, BlinkDeck can draw into PNG files:

```sh
blinkdeck render turzx --demo -o out/             # the reference screens from sample data
blinkdeck run turzx --simulate out.png            # your own sessions, redrawn until you press Ctrl+C
```

`ultrawide` works too (Linux only). It then needs a GPU or a software Vulkan driver (`mesa-vulkan-drivers` on Ubuntu).

### TURZX USB screen

```sh
# device access without the dialout group (+ stable /dev/turzx, ModemManager ignore)
sudo cp contrib/60-turzx.rules /etc/udev/rules.d/
sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=tty
# replug the screen, then check:
ls -l /dev/turzx

install -Dm644 -t ~/.config/systemd/user contrib/blinkdeck-turzx.service
systemctl --user daemon-reload
systemctl --user enable --now blinkdeck-turzx
```

Before the computer suspends or hibernates, the screen turns off (Linux, through logind). After wake-up it reconnects and
redraws by itself. Without logind the program notices the pause after wake-up and redraws the whole screen.

### 1920x480 monitor

```sh
install -Dm644 -t ~/.config/systemd/user contrib/blinkdeck-ultrawide.service
systemctl --user daemon-reload
systemctl --user enable --now blinkdeck-ultrawide
```

The dashboard finds the monitor by its model name, or else by its size of 1920x480 after scaling and rotation. Set `output`
if that picks the wrong one; the log lists the names if none matches. It comes back by itself after the monitor was
unplugged, the desktop restarted or the computer slept.

- It covers its monitor completely. Windows that open there are hidden behind it; stop the service to reach them. It never
  takes the keyboard focus, but it does take clicks.
- When the desktop's power saving turns the screens off, this monitor goes dark too, and you will not see it blink. The
  dashboard does not prevent that, because it would also keep your main monitor on.

### macOS (experimental)

Only the USB screen is supported, and nobody has tested it on a Mac yet; reports are welcome. The screen is not found
automatically there. Look for its port with `ls /dev/cu.usbmodem*` and set it as `port` under `[turzx]` in the
[configuration](#configuration).

Try it with `blinkdeck run turzx`. To start it at every login:

```sh
cp contrib/blinkdeck-turzx.plist ~/Library/LaunchAgents/
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/blinkdeck-turzx.plist
```

The log is `/tmp/blinkdeck-turzx.log`. To remove it, run `launchctl bootout gui/$(id -u)/blinkdeck-turzx` and delete the copied
file.

### Logs and updates

`journalctl --user -u 'blinkdeck-*' -f` shows the logs. To update, run `cargo install` again and then
`systemctl --user restart 'blinkdeck-*'`.

## Commands

```sh
blinkdeck status [--json]                           # sessions, today's totals and plan usage, or the whole activity model
blinkdeck close                                     # list the sessions with their pids; ends none
blinkdeck close <target>                            # end one session; pid, session id prefix (4+ characters) or project name
blinkdeck close --dormant                           # end all dormant sessions
blinkdeck run turzx|ultrawide                       # show the dashboard until stopped; -v logs debug messages
blinkdeck run <display> --simulate out.png          # the same, drawn into a PNG file
blinkdeck render <display> --demo -o out/           # the reference screens from sample data as PNG files
blinkdeck install-hooks                             # connect to Claude Code and opencode, as far as set up
blinkdeck uninstall-hooks                           # both take --only claude-code|opencode
```

`close` sends SIGTERM to the session's Claude Code process, waits up to 5 seconds and says whether it exited. It never
sends a stronger signal. If the target matches several sessions, it lists them and closes none. A session that is working
or needs permission is only closed with `--force`.

opencode sessions are listed but never closed, not even with `--force`: one opencode server process can run many sessions,
and ending it would end them all. End or archive them in opencode.

### What install-hooks changes

For Claude Code, `install-hooks` adds two things to `~/.claude/settings.json` and keeps everything else:

- a hook on seven events, which records the event's name, session id, time, notification type, tool name and end reason.
  Permission prompts are only visible with it
- a wrapper around your status line, which records plan usage and the selected model, then runs your command with the same
  input and passes its output and exit status on. `--no-statusline` leaves it out

A copy of the old file is saved next to it as `settings.json.blinkdeck-bak-<time>`. Running the command again
changes nothing, unless the program has moved: then the paths are updated. The event log is moved to `events.jsonl.1` at
2 MB and replaces the previous one, so it takes about 4 MB at most.

For opencode it writes a single file, `~/.config/opencode/plugins/blinkdeck/index.js` (below
`$OPENCODE_CONFIG_DIR` or `$XDG_CONFIG_HOME/opencode` if set), and leaves opencode's configuration alone. The plugin keeps one
small file per session; those not used for a week are deleted when a display starts. A file of that name that this program did
not write is neither overwritten nor deleted.

## Picking up a session

<img src="crates/display-ultrawide/tests/golden/sessions.png" width="848" alt="Monitor: the list of today's sessions">

On the monitor, click "N sessions". The list shows today's sessions, finished and dormant ones too, with the latest activity
first; the mouse wheel scrolls it, and "Show yesterday" is at its end. A click on a session copies a command such as

```sh
cd /home/u/projects/web-shop && claude --resume 7f3c2a10-5b7e-4c55-9d0e-3f1f6a2b9c84
```

to the clipboard, for an opencode session `cd <directory> && opencode --session <id>`. Nothing is started. The list closes with
a second click on "N sessions", with its X, or after a minute in which the mouse was not used on the dashboard.

## Stopping a session

The cross on a tile of the monitor stops that session: its Claude Code process gets SIGTERM, as with `close`. The tile asks
first, unless the session is idle and never got a reply. The question goes away after 10 seconds. If the process is still
running after 5 seconds, the tile says "Could not stop"; the log has the reason. Tiles of opencode sessions have no cross, for
the reason given under [Commands](#commands).

## Configuration

`~/.config/blinkdeck/config.toml`, or another file with `--config FILE`. Every key is optional; these are the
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

## How it works

| Source | What it gives |
| --- | --- |
| `~/.claude/sessions/<pid>.json` | live sessions, busy/idle |
| hook events → `~/.local/state/blinkdeck/events.jsonl` | permission prompt, turn finished, prompt submitted |
| `~/.claude/projects/*/<session>.jsonl` | titles, model, token usage, lines edited, Remote Control on/off |
| status line input → `~/.local/state/blinkdeck/limits.json` and `models/` | plan usage: 5-hour and weekly % (Pro/Max/Ultra), selected model |
| opencode plugin → `~/.local/state/blinkdeck/opencode/<session>.json` | opencode sessions: state, title, model, token usage and cost, lines edited |
| keyboard/mouse idle time (Wayland `ext-idle-notify`, macOS `HIDIdleTime`) | stop blinking when you start typing |
| systemd-logind `PrepareForSleep` | USB screen off before the computer sleeps |

The cost of a Claude Code session is an estimate from token usage and API prices; once it ends, the exact figure
recorded by Claude Code replaces it. For opencode it is the cost that opencode itself calculates.

[opencode](https://opencode.ai) sessions carry the label "opencode" and are otherwise treated the same. This needs opencode 2.x
(checked with 2.4.4). Sessions appear with their first turn after the plugin was installed. Plan usage, Remote Control,
experiments and "another model than selected" exist for Claude Code only.

IDE agent hosts can keep `claude` running after you close their tab or thread (PyCharm/GoLand Air keeps a detached
`air-session` host, Zed keeps its agent adapter running). A session left waiting longer than `dormant_after` becomes
dormant: it gives up its place on the display and no longer keeps the idle screen away. The first prompt in it brings it
back. No session is ever ended without you asking for it.

## Troubleshooting

Start with `blinkdeck status`, which shows the sessions without any display, and with the log:
`journalctl --user -u 'blinkdeck-*' -n 50`.

| Problem | What to do |
| --- | --- |
| No `/dev/turzx` | Check that `lsusb -d 1a86:5722` finds the screen. If it does, install the udev rule and replug the screen. If not, try another cable or port; it may also be [another model](#choosing-a-display). |
| "permission denied opening ..." | The udev rule is missing or the screen was not replugged since. Right after booting the message is normal: access is granted at login and the program tries again. |
| USB screen is upside down | Set `flip = true` under `[turzx]`. |
| USB screen looks pale | Raise `saturation` under `[turzx]`, for example to 2.4. |
| Nothing on the monitor, or on the wrong one | The log says "no output is a Waveshare monitor or has 1920x480 pixels" and lists the outputs. Rotate the monitor to landscape at a scale of 100 %, or set `output` under `[ultrawide]` to one of the names. |
| Monitor service waits for a compositor | It needs a Wayland session; X11 is not supported. |
| Sessions are missing | Claude Code sessions need no setup. opencode sessions appear with their first turn after `install-hooks`. |
| Permission prompts do not show up | Run `blinkdeck install-hooks` again. It changes nothing if all is in place. |
| No plan usage | It comes from the status line: install without `--no-statusline` and wait for the first reply in a session. It exists only for Claude subscriptions, not for API keys. |
| Blinking does not stop on typing | On Linux this needs a Wayland compositor with `ext-idle-notify`. The log says whether it was found. |

Changes to the configuration take effect after `systemctl --user restart 'blinkdeck-*'`.

## Uninstall

```sh
systemctl --user disable --now blinkdeck-turzx blinkdeck-ultrawide
blinkdeck uninstall-hooks   # also restores the original status line command and removes the opencode plugin
rm ~/.config/systemd/user/blinkdeck-*.service
sudo rm /etc/udev/rules.d/60-turzx.rules && sudo udevadm control --reload
cargo uninstall blinkdeck   # last, or the status line stops working
```

## Contributing

[CONTRIBUTING.md](CONTRIBUTING.md) has the development commands, the crates and the rules.

## Disclaimer

BlinkDeck is an independent, unofficial project. It is not affiliated with or endorsed by Anthropic, the makers of opencode or
the makers of the displays; all trademarks belong to their owners. It comes without warranty, and you use it with your device at
your own risk. The full text is in [DISCLAIMER.md](DISCLAIMER.md).

## Licence

Apache-2.0, see `LICENSE` and `NOTICE`. The bundled fonts Inter, JetBrains Mono and Sofia Sans (OFL 1.1) and the Lucide icons
(ISC and MIT) keep their own licences; `THIRD-PARTY-NOTICES.txt` lists them together with the licences of all Rust
dependencies. The mascot on the USB screen is Claude Code artwork and is not covered by the licence (see `NOTICE`).
