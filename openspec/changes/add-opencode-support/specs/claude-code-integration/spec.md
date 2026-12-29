# Spec Delta

## ADDED Requirements

### Requirement: Claude Code not set up
Without `--only claude-code`, `install-hooks` SHALL NOT create settings for Claude Code if its configuration directory does not exist. If neither Claude Code nor opencode is set up, the command SHALL say so and exit non-zero.

#### Scenario: Only opencode is used
- **WHEN** opencode is set up, `~/.claude` does not exist and the user runs `install-hooks`
- **THEN** opencode is connected and `~/.claude` still does not exist

#### Scenario: Neither
- **WHEN** neither is set up and the user runs `install-hooks`
- **THEN** nothing is written and the command fails with a message naming both
