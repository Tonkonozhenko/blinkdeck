# Spec Delta

## ADDED Requirements

### Requirement: opencode sessions
The model SHALL contain recorded opencode sessions together with those of Claude Code, and name the harness of each. States, attention, order, idle and dormant thresholds, finished sessions, daily totals and sessions of a day SHALL work the same for both.

#### Scenario: Mixed sessions
- **WHEN** a Claude Code session is working and an opencode session needs permission
- **THEN** one session needs attention, and the opencode session comes first

#### Scenario: Totals
- **WHEN** today 3 Claude Code and 2 opencode sessions were active
- **THEN** today's totals count 5 sessions with the tokens and cost of all of them

#### Scenario: opencode not connected
- **WHEN** nothing was ever recorded for opencode
- **THEN** the model contains the same sessions and totals as without opencode support

### Requirement: Live opencode sessions
An opencode session SHALL be live while the server process that last worked on it runs and the session is neither archived nor deleted. Otherwise it SHALL be finished. A process id reused by another process SHALL NOT count as running.

#### Scenario: Server ends
- **WHEN** the opencode server of two live sessions exits or crashes
- **THEN** both sessions are finished

#### Scenario: Terminal closed, service still running
- **WHEN** the user closes opencode's terminal interface, its background service keeps running, and the session waits for longer than the dormant threshold
- **THEN** the session is dormant

#### Scenario: Archived
- **WHEN** the user archives a live session in opencode
- **THEN** it is finished

### Requirement: States of opencode sessions
An opencode session SHALL be `working` while opencode executes it, `needs-permission` with the requested action as detail while a permission request is open, and `waiting-input` with the detail "question" while a question is open. When an execution ends, is interrupted or fails, it SHALL be `waiting-input`. A session that has had no prompt SHALL be `idle`.

#### Scenario: Permission granted
- **WHEN** opencode asks for permission for `shell` and the user allows it
- **THEN** the state is `needs-permission` with the detail `shell`, then `working`

#### Scenario: Turn fails
- **WHEN** the model provider returns an error and opencode stops
- **THEN** the state is `waiting-input`

#### Scenario: Background command
- **WHEN** a turn has ended and a background command it started still runs
- **THEN** the state is `working` with the detail that 1 background task runs

### Requirement: opencode subagents
A subagent SHALL NOT appear as a session of its own. Its open permission requests and questions, activity, tokens, cost and changed lines SHALL count for the session that started it, directly or through other subagents.

#### Scenario: Subagent needs permission
- **WHEN** a subagent asks for permission
- **THEN** the session of the user needs permission, and no additional session is listed

### Requirement: Usage of opencode sessions
Tokens and cost of opencode sessions SHALL be those that opencode reports. Usage from before the session was first recorded SHALL count for the session, not for the current day.

#### Scenario: Local model
- **WHEN** a session uses a local model without a price
- **THEN** its tokens are counted and its cost is $0.00

#### Scenario: Older session continued
- **WHEN** a session that cost $2.00 before opencode was connected is continued today for $0.10
- **THEN** the session shows $2.10 and today's totals grow by $0.10

## MODIFIED Requirements

### Requirement: Cost estimate
While a Claude Code session runs, its cost SHALL be estimated from token usage and the API prices of the models used. When Claude Code records an exact cost at the end of the session, that figure SHALL replace the estimate.

#### Scenario: Session ends
- **WHEN** a session estimated at $0.95 ends and its transcript records a cost of $0.97
- **THEN** the finished session and today's totals use $0.97

### Requirement: Local, read-only and private
The system SHALL NOT modify Claude Code's registry or transcripts or opencode's sessions and database, and SHALL NOT send activity data off the machine. Prompt, response and tool input text SHALL NOT appear on the screen, in state files or in logs; only titles, names and numeric metadata may.

#### Scenario: Transcript text
- **WHEN** a transcript contains prompts and tool output
- **THEN** none of that text appears on the screen, in state files or in logs
