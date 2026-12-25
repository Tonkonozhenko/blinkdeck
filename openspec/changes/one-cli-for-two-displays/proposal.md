# Proposal

## Why

`claude-turzx` (TURZX USB screen) and `claude-ultrawide` (1920x480 monitor) show the same activity and run next to each other,
but each has its own repository, binary, hooks, status line wrapper, state and configuration. The tracking code exists
twice: `claude-ultrawide` has the newer version in the reusable crate `claude-activity`, while `claude-turzx` misses fixes such
as background agents and lines changed by shell commands. Every Claude Code event starts two processes.

## What Changes

- One program, `claude-external-display`, in one repository. **BREAKING**: it replaces both programs.
- `run` and `render` take the display as an argument: `turzx` or `ultrawide`. All other commands are the same for both.
- Both displays read the activity through `claude-activity`; the copy in `claude-turzx` is gone.
- One hook and one status line wrapper serve both displays. `install-hooks` replaces those of the former programs.
- One configuration file with shared settings at the top level and the tables `[turzx]` and `[ultrawide]`.
  `panel_saturation` becomes `turzx.saturation`.
- Rust 1.101, current dependencies, CI, and one set of specs.

## Capabilities

### New Capabilities
- `command-line`: one program for all displays.
- `configuration`: one file for all displays.

### Modified Capabilities
- `claude-code-integration`: replaces the former programs instead of living next to `claude-turzx`.
- `turzx-display`: its settings moved to `configuration`; the colour correction setting has a new name.
- `ultrawide-display`: its settings moved to `configuration`.

Before this change the specs of both repositories were put side by side: `activity-display` became `turzx-display` and
`ultrawide-display`, and `activity-tracking` replaced the older `claude-activity-tracking`. Archived changes keep the old names.

## Impact

- The user has to move settings to the new file, replace the services and run `install-hooks` once (README, "Coming from
  claude-turzx or claude-ultrawide").
- Building needs what GPUI needs on Linux (fontconfig, xkbcommon), also for users of the USB screen only.
