# Proposal

## Why

A mouse works on the Waveshare monitor, but the dashboard ignores it. Finished sessions take up most of a calm screen,
although the useful thing to do with one, resuming it, is not possible from there. The icons and numbers are also so
muted that they are hard to tell apart.

## What Changes

- Finished sessions no longer get tiles, and the tile with "N more finished" and "N dormant" goes away. Free space stays
  empty.
- The dashboard reacts to the mouse. It still never takes the keyboard focus.
- A click on "N sessions" opens a list of all of today's sessions, live and finished. Yesterday's can be loaded below.
- A click on a session in the list copies `cd <directory> && claude --resume <session id>` to the clipboard.
- Every tile gets a button that stops its session. It asks first, unless the session is idle and never got a reply.
- Lines changed through shell commands are counted. Claude Code now edits files mostly that way, so the counts were nearly
  always `+0 −0`.
- New colours: neutral dark surfaces, with vivid colours only on small parts such as icons, state labels, `+`/`−` line
  counts and usage bars. Tiles of sessions that need attention stay filled, because they have to be seen from afar.
- Larger text in the line with project, model, tokens, cost and lines.
- **BREAKING**: clicks on this monitor no longer go through to windows hidden behind the dashboard.

## Capabilities

### New Capabilities
- `session-list`: the list of today's and yesterday's sessions on the monitor, opening and closing it with the mouse, and
  copying the command that resumes a session.

### Modified Capabilities
- `activity-display`: the dashboard accepts the pointer; finished and dormant sessions have no tiles; rules for where
  bright colours are used.
- `activity-tracking`: provides the sessions of a day, and the directory from which a session can be resumed; counts lines
  changed by shell commands.
- `session-control`: sessions can be stopped from the dashboard, which so far must never signal a process.

## Impact

- `crates/activity`: tracker and transcript reader. `claude-turzx` is meant to use this crate later, so the change only
  adds to its interface.
- `crates/core`: view rules, sample data. `crates/app`: window, engine, drawing, colours, three more Lucide icons.
- `recent_max` keeps working for `status --json`, but no longer changes the dashboard.
- All golden images, and the README screenshots taken from them.
- No new crates: `shlex`, now also used by `crates/core`, is already a dependency of `crates/activity`.
