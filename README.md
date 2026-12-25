# claude-ultrawide

Shows Claude Code session activity fullscreen on a Waveshare 8.8" 1920x480 monitor. In development: tracking, the command
line and the Claude Code hooks work. The screens can be drawn into image files, but not yet on the monitor.

![One of six sessions needs permission, two wait for an answer](crates/app/tests/golden/attention.png)

Up to six sessions, with free tiles showing finished ones:

![Two sessions are working, three have finished](crates/app/tests/golden/calm.png)

More than six:

![Eleven sessions in three columns](crates/app/tests/golden/many.png)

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
claude-ultrawide render --demo -o out/   # draw the reference screens from sample data into PNG files
claude-ultrawide install-hooks       # connect to Claude Code, see below
claude-ultrawide uninstall-hooks
```

`close` sends SIGTERM to the session's Claude Code process, waits up to 5 seconds and says whether it exited. It never
sends a stronger signal. If the target matches several sessions, it lists them and closes none. A session that is working
or needs permission is only closed with `--force`.

A session is dormant when it has been waiting for you or idle for longer than `dormant_after`. IDEs often leave such
sessions running after you close their tab.

`render` needs no monitor or desktop, but a GPU or a software Vulkan driver (`mesa-vulkan-drivers` on Ubuntu).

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

## Configuration

`~/.config/claude-ultrawide/config.toml`, or another file with `--config FILE`. Every key is optional; these are the
defaults. `output` and the blinking keys have no effect until the dashboard runs on the monitor.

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
recent_max = 5                # finished sessions to list
show_cost = true
privacy = false               # project names instead of session titles
```

`claude_dir`, `events_file` and `limits_file` override where Claude Code's files and our own state are read; the hook and
the status line wrapper always write to the default place. Never point
the last two at the files of `claude-turzx`: the tools must not share state.

## Licence

Apache-2.0, see `LICENSE`, `NOTICE` and `THIRD-PARTY-NOTICES.txt`. The bundled typeface Sofia Sans (OFL 1.1) and the Lucide
icons (ISC and MIT) keep their own licences, next to the files in `crates/app/assets/`.
