# Proposal

## Why

The displays only know Claude Code. Sessions of opencode, which is also used on this PC (from the terminal and through the IDEs),
do not appear, so a permission prompt there goes unnoticed.

## What Changes

- opencode sessions appear on both displays next to those of Claude Code: same states, order, blinking, dormancy, history and
  totals, marked with the label "opencode". Needs opencode 2.x; checked with 2.4.4.
- `install-hooks` also connects opencode, by a small plugin in its global plugin directory, if opencode is set up on the machine.
  `--only claude-code|opencode` limits it to one of them. `uninstall-hooks` removes both.
- The session list copies `opencode --session <id>` for opencode sessions.
- `close` and the stop button do not end opencode sessions: one opencode server process runs many sessions, and ending it would end all
  of them. The tile has no stop button, and `close` says why it refuses.
- `status --json` has a new field `harness` per session.
- The part that merges sessions does not depend on opencode, so a further harness only needs its own reader and connection.

Not included: plan usage, Remote Control, experiment and model mismatch for opencode, which has no equivalent we can read;
interrupting or stopping opencode sessions; opencode 1.x; opencode servers on other machines; renaming the program.

## Capabilities

### New Capabilities
- `opencode-integration`: connects to opencode through a plugin, and what is recorded about its sessions.

### Modified Capabilities
- `activity-tracking`: sessions of several harnesses in one model; estimating costs is for Claude Code only.
- `claude-code-integration`: `install-hooks` leaves Claude Code alone where it is not set up.
- `session-control`: sessions that share a process are not ended.
- `session-list`: the copied command depends on the harness.
- `turzx-display`: label on cards of opencode sessions.
- `ultrawide-display`: label on tiles and in the list.

## Impact

- `claude-activity`: new module for opencode, `Tracker`, `model::Session` and `DaySession`, `close`. `display-config`, both display crates
  and the commands follow.
- A JavaScript file, embedded in the binary and written to `~/.config/opencode/plugins/claude-external-display/`. opencode runs it inside
  its server process.
- New state directory `~/.local/state/claude-external-display/opencode/`. No new Rust dependencies.
- Without opencode nothing changes on the displays.
