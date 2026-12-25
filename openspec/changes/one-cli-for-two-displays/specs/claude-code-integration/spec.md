# Spec Delta

## ADDED Requirements

### Requirement: Replaces the former programs
`install-hooks` SHALL replace all hooks and status line wrappers of `claude-turzx`, `turzx-claude` and `claude-ultrawide` by one hook per event and one wrapper, keeping the user's own status line command. `uninstall-hooks` SHALL remove leftovers of these programs too.

#### Scenario: Both were installed
- **WHEN** both `claude-turzx` and `claude-ultrawide` are installed over the status line `ccstatusline` and `install-hooks` runs
- **THEN** each event has exactly one hook of this program, and one wrapper runs `ccstatusline`

## REMOVED Requirements

### Requirement: Coexists with claude-turzx
**Reason**: `claude-turzx` is part of this program.
**Migration**: Run `claude-external-display install-hooks`, which replaces its hooks and wrapper.
