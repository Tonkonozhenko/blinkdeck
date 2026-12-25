# Spec Delta

## Purpose

One program serves every supported display, so hooks, settings and commands exist once.

## ADDED Requirements

### Requirement: Choose the display
`run` and `render` SHALL take the display as an argument: `turzx` for the TURZX USB screen, `ultrawide` for the 1920×480 monitor. The monitor SHALL be offered on Linux only.

#### Scenario: USB screen
- **WHEN** the user runs `claude-external-display run turzx`
- **THEN** the dashboard appears on the USB screen and nothing is shown on any monitor

#### Scenario: No display given
- **WHEN** the user runs `claude-external-display run`
- **THEN** the command fails and names the possible displays

### Requirement: Displays run independently
Both displays SHALL be able to run at the same time as separate processes that show the same sessions. A failure or restart of one SHALL NOT affect the other.

#### Scenario: Both running
- **WHEN** both displays run and a session needs permission
- **THEN** both show it, from one recorded hook event

#### Scenario: Compositor restarts
- **WHEN** the Wayland compositor restarts
- **THEN** the USB screen keeps showing the dashboard without interruption
