# claude-ultrawide

Shows Claude Code session activity fullscreen on a Waveshare 8.8" 1920x480 monitor. Made for KDE Plasma
on Wayland; other compositors need the layer-shell protocol.

![One of six sessions needs permission, two wait for an answer](crates/app/tests/golden/attention.png)

Up to six sessions:

![Two sessions are working](crates/app/tests/golden/calm.png)

More than six:

![Eleven sessions in three columns](crates/app/tests/golden/many.png)

A click on the number of sessions lists all of today's, and yesterday's on request:

![List of today's sessions, two of them working](crates/app/tests/golden/sessions.png)

No session for 15 minutes:

![Dimmed screen with the clock and today's totals](crates/app/tests/golden/idle.png)

```sh
cargo install --locked --path crates/app   # -> ~/.cargo/bin/claude-ultrawide
```

Everything stays on this machine. Prompt and response text is never shown, stored or logged, only titles, names and
numbers. The cost is an estimate from token usage and API prices; once a session ends, the exact figure recorded by
Claude Code replaces it.

## Commands

```sh
claude-ultrawide status              # live sessions (pid, project, state, title), dormant ones last, and today's totals
claude-ultrawide status --json       # the whole activity model
claude-ultrawide close <target>      # end one session; target = pid, session id prefix (4+ characters) or project name
claude-ultrawide close --dormant     # end all dormant sessions
claude-ultrawide run                 # show the dashboard until stopped
claude-ultrawide run --simulate out.png  # the same, drawn into a PNG file instead of on the monitor
claude-ultrawide render --demo -o out/   # draw the reference screens from sample data into PNG files
claude-ultrawide install-hooks       # connect to Claude Code, see below
claude-ultrawide uninstall-hooks
```

`close` sends SIGTERM to the session's Claude Code process, waits up to 5 seconds and says whether it exited. It never
sends a stronger signal. If the target matches several sessions, it lists them and closes none. A session that is working
or needs permission is only closed with `--force`.

A session is dormant when it has been waiting for you or idle for longer than `dormant_after`. IDEs often leave such
sessions running after you close their tab.

`render` and `run --simulate` need no monitor or desktop, but a GPU or a software Vulkan driver (`mesa-vulkan-drivers` on Ubuntu).

## Picking up a session

Click "N sessions" on the dashboard or the idle screen. The list shows today's sessions, finished and dormant ones too, with
the latest activity first; the mouse wheel scrolls it, and "Show yesterday" is at its end. A click on a session copies a command
such as

```sh
cd /home/u/projects/web-shop && claude --resume 7f3c2a10-5b7e-4c55-9d0e-3f1f6a2b9c84
```

to the clipboard. Nothing is started. The list closes with a second click on "N sessions", with its X, or after a minute in
which the mouse was not used on the dashboard.

## Stopping a session

The cross on a tile stops that session: its Claude Code process gets SIGTERM, as with `close`. The tile asks first, unless the
session is idle and never got a reply. The question goes away after 10 seconds. If the process is still running after 5
seconds, the tile says "Could not stop"; the log has the reason.

## Connecting to Claude Code

```sh
claude-ultrawide install-hooks                  # hooks and status line wrapper
claude-ultrawide install-hooks --no-statusline  # hooks only: no plan usage and no model check
claude-ultrawide uninstall-hooks                # remove both
```

`install-hooks` adds two things to `~/.claude/settings.json` and keeps everything else:

- a hook on seven events, which records the event's name, session id, time, notification type, tool name and end reason.
  Permission prompts are only visible with it
- a wrapper around your status line, which records plan usage and the selected model, then runs your command with the same
  input and passes its output and exit status on

A copy of the old file is saved next to it as `settings.json.claude-ultrawide-bak-<time>`. Running the command again
changes nothing, unless the program has moved: then the paths are updated. Before `cargo uninstall`, run
`uninstall-hooks`, or the status line stops working.

What the hooks record is in `~/.local/state/claude-ultrawide/` (or below `$XDG_STATE_HOME`). The event log is moved to
`events.jsonl.1` at 2 MB and replaces the previous one, so it takes about 4 MB at most.

### Together with claude-turzx

Both tools can be installed, updated and removed in any order. Each has its own hooks and its own state files. Our status
line wrapper always goes inside the one of `claude-turzx`, because that tool only finds its own wrapper when it is the
outer one:

```
claude-turzx statusline --wrap 'claude-ultrawide statusline --wrap ccstatusline'
```

## Starting at login

```sh
cargo install --locked --path crates/app
install -Dm644 contrib/claude-ultrawide.service ~/.config/systemd/user/claude-ultrawide.service
systemctl --user daemon-reload
systemctl --user enable --now claude-ultrawide
```

The log is in `journalctl --user -u claude-ultrawide`. After an update, run the first command again and then
`systemctl --user restart claude-ultrawide`.

The dashboard finds the monitor by its model name, or else by its size of 1920x480 after scaling and rotation. Set `output`
if that picks the wrong one; the log lists the names if none matches. It comes back by itself after the monitor was
unplugged, the desktop restarted or the computer slept.

Good to know:

- It covers its monitor completely. Windows that open there are hidden behind it; stop the service to reach them:
  `systemctl --user stop claude-ultrawide`. It never takes the keyboard focus, but it
  does take clicks.
- When the desktop's power saving turns the screens off, this monitor goes dark too, and you will not see it blink. The
  dashboard does not prevent that, because it would also keep your main monitor on.

## Configuration

`~/.config/claude-ultrawide/config.toml`, or another file with `--config FILE`. Every key is optional; these are the
defaults. A running dashboard reads the file only when it starts.

```toml
# output = "HDMI-A-1"         # monitor to use; default: found by its model, else by its size
saturation = 1.0              # colour saturation of the picture, 0.0 to 4.0
brightness = 100              # brightness of the picture in percent
brightness_dim = 35           # idle screen
blink_high = 100              # blinking for attention
blink_low = 35
idle_timeout = 900            # seconds without live sessions until the idle screen
blink_limit = 600             # seconds of waiting after which a session no longer blinks
blink_resume_idle = 60        # keyboard or mouse input stops blinking; it resumes after this many seconds without
session_idle_threshold = 1800 # seconds of waiting for you until a session counts as idle
dormant_after = 3600          # seconds of waiting or idling until a session is dormant; 0 = never
recent_max = 5                # finished sessions in `status --json`
show_cost = true
privacy = false               # project names instead of session titles
```

`claude_dir`, `events_file` and `limits_file` override where Claude Code's files and our own state are read; the hook and
the status line wrapper always write to the default place. Never point
the last two at the files of `claude-turzx`: the tools must not share state.

## Licence

Apache-2.0, see `LICENSE`, `NOTICE` and `THIRD-PARTY-NOTICES.txt`. The bundled typeface Sofia Sans (OFL 1.1) and the Lucide
icons (ISC and MIT) keep their own licences, next to the files in `crates/app/assets/`.
