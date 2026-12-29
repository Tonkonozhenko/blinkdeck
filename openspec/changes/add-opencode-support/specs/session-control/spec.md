# Spec Delta

## ADDED Requirements

### Requirement: Sessions that share a process
The system SHALL NOT signal the process of an opencode session, because it can run other sessions too. `close` with such a session as its target SHALL signal nothing, with `--force` too, say why and exit non-zero. Lists of sessions SHALL name the harness of opencode sessions.

#### Scenario: Close an opencode session
- **WHEN** the user runs `close` with the id of a waiting opencode session
- **THEN** its server keeps running, and the message says that it can run other sessions and that the session is to be ended in opencode

#### Scenario: Process id of a server
- **WHEN** the user runs `close --force` with the process id of an opencode server
- **THEN** no process is signalled

## MODIFIED Requirements

### Requirement: Close a session
`close <target>` SHALL end one live Claude Code session with SIGTERM to its Claude Code process, wait up to 5 seconds, and report whether it exited. The target SHALL be a process id, a session id prefix of at least 4 characters, or a project name.

#### Scenario: Close by project
- **WHEN** exactly one live session has project `dataops`, it is idle, and the user runs `claude-external-display close dataops`
- **THEN** its process gets SIGTERM and exits, and the command reports that and exits 0

#### Scenario: Does not exit
- **WHEN** the process is still running after 5 seconds
- **THEN** the command says so and exits non-zero without a stronger signal

### Requirement: Close all dormant sessions
`close --dormant` SHALL close every dormant Claude Code session, leave out opencode sessions and say how many, report each result, and exit non-zero if any did not exit.

#### Scenario: Two dormant, one working
- **WHEN** two sessions are dormant and one is working
- **THEN** only the two dormant ones are signalled

### Requirement: Stop button on tiles
Every tile of a Claude Code session SHALL have a button that stops its session with SIGTERM to its Claude Code process. The tile SHALL read "Stopping…" until the session is gone, or "Could not stop" for 10 seconds if the process still runs after 5 seconds. A stronger signal SHALL NOT be sent.

#### Scenario: Stopped
- **WHEN** the user clicks the button of a session that is idle and never got a reply
- **THEN** its process gets SIGTERM and its tile disappears once the process has ended

#### Scenario: Does not exit
- **WHEN** the process is still running 5 seconds after the signal
- **THEN** the tile reads "Could not stop" and offers the button again

#### Scenario: opencode session
- **WHEN** a tile shows an opencode session
- **THEN** it has no stop button
