# Proposal

## Why

`claude-turzx` shows Claude Code activity on a 480×320 USB screen, which fits three session cards with truncated
titles. A Waveshare 8.8" 1920×480 HDMI monitor is now connected to the same PC and has room for every live session,
readable from across the room, but `claude-turzx` can only drive its own serial screen.

## What Changes

- New Rust application `claude-ultrawide` that owns the Waveshare monitor and shows Claude Code activity on it, always
  fullscreen.
- Everything `claude-turzx` does today is available here:
  - live sessions with state, waiting time, title, project, model, and detail (tool awaiting permission, question,
    background tasks)
  - blinking when a session needs the user, which stops on keyboard or mouse input and resumes when they walk away
  - markers for Remote Control, experiments, and a served model that differs from the selected one
  - plan usage (5-hour and weekly), today's totals, finished sessions, dormant sessions, idle clock
  - privacy mode, hidden costs, configurable timings and brightness
  - CLI: `run`, `run --simulate`, `status [--json]`, `close`, `render --demo`, `install-hooks`, `uninstall-hooks`
- The larger screen additionally shows, from data already tracked: tokens, cost and lines per session, several finished
  sessions instead of one, and when the weekly limit resets.
- New visual design (horizontal tiles of one size, one per session), not derived from the `claude-turzx` screens:
  [mockup](https://claude.ai/artifact/7Z5YweKth83oo4Ae31EGcL).
- Runs next to `claude-turzx`: both can be installed, running and uninstalled independently.
- The tracking logic is a crate of its own, `claude-activity`, that `claude-turzx` can use later. `claude-turzx` is not
  changed here.
- The UI is built with the official GPUI crates (see `docs/ui-framework.md`).

Not carried over, because the desktop already does it for an HDMI monitor: serial port selection, 180° rotation
(`flip`), partial screen uploads, and switching the panel off before system sleep. macOS is out of scope.

## Capabilities

### New Capabilities
- `activity-tracking`: the live picture of Claude Code sessions, their states, usage totals and plan limits, built from
  local files.
- `activity-display`: what the Waveshare monitor shows and when: fullscreen output, tiles, attention, idle, settings.
- `claude-code-integration`: the hook and status line commands Claude Code runs, and installing and removing them
  alongside other tools.
- `session-control`: ending live sessions from the command line.

### Modified Capabilities

None.

## Impact

- New code in this repository only; it is empty today apart from `openspec/`.
- `~/.claude/settings.json`: `install-hooks` adds hook entries and one status line wrapper, after a backup.
- New per-user files: `~/.config/claude-ultrawide/`, `~/.local/state/claude-ultrawide/`, one systemd user service.
- Needs a Wayland session; verified target is KDE Plasma 6.6 (KWin).
