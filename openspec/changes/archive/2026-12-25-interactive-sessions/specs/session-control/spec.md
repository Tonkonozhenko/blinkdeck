# Spec Delta

## MODIFIED Requirements

### Requirement: Signal only the registered process
Only the `close` command and the stop button on the dashboard SHALL signal processes, and only a session's registered process whose start time still matches. The dashboard SHALL never signal a process without a click of the user, and parent or host processes SHALL never be signalled.

#### Scenario: Reused process id
- **WHEN** a registered process id now belongs to another process
- **THEN** that process is not signalled

#### Scenario: Dormant for a day
- **WHEN** a session has been dormant for a day while the dashboard runs
- **THEN** its process is still running

## ADDED Requirements

### Requirement: Stop button on tiles
Every session tile SHALL have a button that stops its session with SIGTERM to its Claude Code process. The tile SHALL read "Stopping…" until the session is gone, or "Could not stop" for 10 seconds if the process still runs after 5 seconds. A stronger signal SHALL NOT be sent.

#### Scenario: Stopped
- **WHEN** the user clicks the button of a session that is idle and never got a reply
- **THEN** its process gets SIGTERM and its tile disappears once the process has ended

#### Scenario: Does not exit
- **WHEN** the process is still running 5 seconds after the signal
- **THEN** the tile reads "Could not stop" and offers the button again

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
