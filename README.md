# claude-ultrawide

Shows Claude Code session activity fullscreen on a Waveshare 8.8" 1920x480 monitor. In development: so far only the
`status` and `close` commands work, there is no dashboard yet.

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
```

`close` sends SIGTERM to the session's Claude Code process, waits up to 5 seconds and says whether it exited. It never
sends a stronger signal. If the target matches several sessions, it lists them and closes none. A session that is working
or needs permission is only closed with `--force`.

A session is dormant when it has been waiting for you or idle for longer than `dormant_after`. IDEs often leave such
sessions running after you close their tab.

Until hooks can be installed, states come only from Claude Code's session registry, so permission prompts and plan usage
are missing.

## Configuration

`~/.config/claude-ultrawide/config.toml`, or another file with `--config FILE`. Every key is optional; these are the
defaults. The monitor, brightness, blinking and content keys have no effect until the dashboard exists.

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

`claude_dir`, `events_file` and `limits_file` override where Claude Code's files and our own state are read. Never point
the last two at the files of `claude-turzx`: the tools must not share state.

## Licence

Apache-2.0, see `LICENSE`, `NOTICE` and `THIRD-PARTY-NOTICES.txt`.
