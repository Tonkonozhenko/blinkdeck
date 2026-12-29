# session-control Specification

## Purpose

Lets the user inspect and end live Claude Code sessions from the command line, so sessions that IDEs leave running can be
closed without finding their processes by hand.

## Requirements

### Requirement: Show status
`status` SHALL print the current sessions with process id, project, state and title, dormant ones last, and today's totals. `status --json` SHALL print the whole activity model as JSON.

#### Scenario: JSON
- **WHEN** the user runs `blinkdeck status --json` with one dormant session
- **THEN** the output is valid JSON and lists that session as dormant

### Requirement: Close a session
`close <target>` SHALL end one live Claude Code session with SIGTERM to its Claude Code process, wait up to 5 seconds, and report whether it exited. The target SHALL be a process id, a session id prefix of at least 4 characters, or a project name.

#### Scenario: Close by project
- **WHEN** exactly one live session has project `dataops`, it is idle, and the user runs `blinkdeck close dataops`
- **THEN** its process gets SIGTERM and exits, and the command reports that and exits 0

#### Scenario: Does not exit
- **WHEN** the process is still running after 5 seconds
- **THEN** the command says so and exits non-zero without a stronger signal

### Requirement: List sessions to close
`close` without a target and without `--dormant` SHALL signal nothing, list all live sessions with process id, project, state and title, dormant ones last, and exit 0. `--force` alone SHALL be rejected.

#### Scenario: No target
- **WHEN** one session is working, one is dormant, and the user runs `blinkdeck close`
- **THEN** both are listed with their process ids, no process is signalled, and the command exits 0

#### Scenario: No sessions
- **WHEN** no session is live and the user runs `blinkdeck close`
- **THEN** the command says that there are no live sessions and exits 0

### Requirement: Refuse unclear or busy targets
`close` SHALL signal nothing when the target matches no or several live sessions, or when the session is `working` or `needs-permission` and `--force` is not given. It SHALL list the candidates and exit non-zero.

#### Scenario: Ambiguous project
- **WHEN** two live sessions have project `shop-web` and the user runs `blinkdeck close shop-web`
- **THEN** no process is signalled and both sessions are listed with their process ids

#### Scenario: Busy session
- **WHEN** the target is `working` and `--force` is not given
- **THEN** no process is signalled and the message suggests `--force`

### Requirement: Close all dormant sessions
`close --dormant` SHALL close every dormant Claude Code session, leave out opencode sessions and say how many, report each result, and exit non-zero if any did not exit.

#### Scenario: Two dormant, one working
- **WHEN** two sessions are dormant and one is working
- **THEN** only the two dormant ones are signalled

### Requirement: Signal only the registered process
Only the `close` command and the stop button on the dashboard SHALL signal processes, and only a session's registered process whose start time still matches. The dashboard SHALL never signal a process without a click of the user, and parent or host processes SHALL never be signalled.

#### Scenario: Reused process id
- **WHEN** a registered process id now belongs to another process
- **THEN** that process is not signalled

#### Scenario: Dormant for a day
- **WHEN** a session has been dormant for a day while the dashboard runs
- **THEN** its process is still running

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

### Requirement: Confirm before stopping
The button SHALL first ask "Stop this session?" on the tile, with "Stop" and "Cancel", unless the session is idle and has not had a reply yet. Nothing SHALL be signalled before "Stop" is clicked. The question SHALL go away on "Cancel", after 10 seconds, or when the button of another session is clicked.

#### Scenario: Working session
- **WHEN** the user clicks the button of a session that is working
- **THEN** the tile asks, and the process keeps running until the user clicks "Stop"

#### Scenario: Idle session with a conversation
- **WHEN** the user clicks the button of an idle session that has had a reply
- **THEN** the tile asks

#### Scenario: No answer
- **WHEN** the tile has asked and the user does nothing for 10 seconds
- **THEN** the tile shows its state again and the process still runs

### Requirement: Sessions that share a process
The system SHALL NOT signal the process of an opencode session, because it can run other sessions too. `close` with such a session as its target SHALL signal nothing, with `--force` too, say why and exit non-zero. Lists of sessions SHALL name the harness of opencode sessions.

#### Scenario: Close an opencode session
- **WHEN** the user runs `close` with the id of a waiting opencode session
- **THEN** its server keeps running, and the message says that it can run other sessions and that the session is to be ended in opencode

#### Scenario: Process id of a server
- **WHEN** the user runs `close --force` with the process id of an opencode server
- **THEN** no process is signalled
