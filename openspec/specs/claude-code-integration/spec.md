# claude-code-integration Specification

## Purpose

Connects to Claude Code through its hook and status line interfaces, and installs and removes that connection without
disturbing the user's settings or other tools that use the same interfaces.

## Requirements

### Requirement: Hook command
The system SHALL provide a hook command that records session id, event name, notification type, tool name and time of each event. It SHALL print nothing, always exit 0, and finish within 5 ms on the target PC, so it never affects Claude Code.

#### Scenario: Malformed input
- **WHEN** Claude Code passes input that is not valid JSON
- **THEN** nothing is recorded, nothing is printed and the exit status is 0

#### Scenario: Prompt text
- **WHEN** a prompt submission event carries the prompt's text
- **THEN** the recorded event does not contain it

### Requirement: Event log stays bounded
The recorded events SHALL NOT grow without limit, and trimming them SHALL NOT lose events that were not yet processed.

#### Scenario: Months of use
- **WHEN** the event log exceeds its size limit
- **THEN** it is trimmed and the dashboard keeps showing correct states

### Requirement: Status line wrapper
The system SHALL provide a status line command that records plan usage and each session's selected model with the time it was first seen, then runs the wrapped command with the same input. Output and exit status SHALL be those of the wrapped command, even if recording fails.

#### Scenario: Output unchanged
- **WHEN** the status line `ccstatusline` is wrapped
- **THEN** Claude Code shows exactly what `ccstatusline` prints

#### Scenario: Same model again
- **WHEN** the status line runs twice for a session with the same selected model
- **THEN** the recorded selection time is that of the first run

### Requirement: Install
`install-hooks` SHALL add the hook to every event it needs and wrap the status line, keeping all other settings and hooks. It SHALL back up the settings file first, replace it atomically, and change nothing when run again. An option SHALL skip the status line.

#### Scenario: Second run
- **WHEN** `install-hooks` runs twice
- **THEN** the second run reports no changes and the settings file is unchanged

#### Scenario: Unexpected settings
- **WHEN** the settings file is not valid JSON
- **THEN** the command fails with a message and leaves the file untouched

### Requirement: Uninstall
`uninstall-hooks` SHALL remove only this tool's hook entries and its status line wrapper, and restore the command it wrapped, wherever in a chain of wrappers it is.

#### Scenario: Only tool installed
- **WHEN** hooks were installed over the status line `ccstatusline` and are then uninstalled
- **THEN** the status line command is `ccstatusline` and none of this tool's hooks remain

### Requirement: Claude Code not set up
Without `--only claude-code`, `install-hooks` SHALL NOT create settings for Claude Code if its configuration directory does not exist. If neither Claude Code nor opencode is set up, the command SHALL say so and exit non-zero.

#### Scenario: Only opencode is used
- **WHEN** opencode is set up, `~/.claude` does not exist and the user runs `install-hooks`
- **THEN** opencode is connected and `~/.claude` still does not exist

#### Scenario: Neither
- **WHEN** neither is set up and the user runs `install-hooks`
- **THEN** nothing is written and the command fails with a message naming both
