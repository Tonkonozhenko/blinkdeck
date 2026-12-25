# session-control Specification

## Purpose

Lets the user inspect and end live Claude Code sessions from the command line, so sessions that IDEs leave running can be
closed without finding their processes by hand.

## Requirements

### Requirement: Show status
`status` SHALL print the current sessions with process id, project, state and title, dormant ones last, and today's totals. `status --json` SHALL print the whole activity model as JSON.

#### Scenario: JSON
- **WHEN** the user runs `claude-ultrawide status --json` with one dormant session
- **THEN** the output is valid JSON and lists that session as dormant

### Requirement: Close a session
`close <target>` SHALL end one live session with SIGTERM to its Claude Code process, wait up to 5 seconds, and report whether it exited. The target SHALL be a process id, a session id prefix of at least 4 characters, or a project name.

#### Scenario: Close by project
- **WHEN** exactly one live session has project `dataops`, it is idle, and the user runs `claude-ultrawide close dataops`
- **THEN** its process gets SIGTERM and exits, and the command reports that and exits 0

#### Scenario: Does not exit
- **WHEN** the process is still running after 5 seconds
- **THEN** the command says so and exits non-zero without a stronger signal

### Requirement: Refuse unclear or busy targets
`close` SHALL signal nothing when the target matches no or several live sessions, or when the session is `working` or `needs-permission` and `--force` is not given. It SHALL list the candidates and exit non-zero.

#### Scenario: Ambiguous project
- **WHEN** two live sessions have project `shop-web` and the user runs `claude-ultrawide close shop-web`
- **THEN** no process is signalled and both sessions are listed with their process ids

#### Scenario: Busy session
- **WHEN** the target is `working` and `--force` is not given
- **THEN** no process is signalled and the message suggests `--force`

### Requirement: Close all dormant sessions
`close --dormant` SHALL close every dormant session, report each result, and exit non-zero if any did not exit.

#### Scenario: Two dormant, one working
- **WHEN** two sessions are dormant and one is working
- **THEN** only the two dormant ones are signalled

### Requirement: Signal only the registered process
Only the `close` command SHALL signal processes, and only a session's registered process whose start time still matches. The dashboard SHALL never signal a process, and parent or host processes SHALL never be signalled.

#### Scenario: Reused process id
- **WHEN** a registered process id now belongs to another process
- **THEN** that process is not signalled

#### Scenario: Dormant for a day
- **WHEN** a session has been dormant for a day while the dashboard runs
- **THEN** its process is still running
