# activity-tracking Specification

## Purpose

Builds a live picture of Claude Code activity on the local machine: which sessions run, what each one is doing, which
ones need the user, and how much was used. The display and the command line use it as their single source of truth.

## Requirements

### Requirement: Discover live sessions
The system SHALL treat every session in Claude Code's local session registry whose owning process is still alive as a live session. It SHALL expose its id, process id, project name (from the working directory) and start time. A process id reused by another process SHALL NOT count as alive.

#### Scenario: Running session is listed
- **WHEN** a Claude Code session runs in `/home/u/projects/shop-api`
- **THEN** the model contains a live session with project `shop-api` and the session's start time

#### Scenario: Stale registry entry
- **WHEN** a registry entry exists but its process is gone, or its process id now belongs to a process with another start time
- **THEN** the session is not live and appears in the finished sessions

### Requirement: Derive session state
The system SHALL classify each live session as exactly one of `needs-permission`, `waiting-input`, `working` or `idle`. Hook events SHALL take precedence over the registry status when they are newer.

#### Scenario: Busy session
- **WHEN** the registry reports a session as busy and no newer attention event exists
- **THEN** its state is `working`

#### Scenario: Permission prompt
- **WHEN** a permission event for the tool `Bash` arrives for a session
- **THEN** its state is `needs-permission` with the detail `Bash`

#### Scenario: Turn finished
- **WHEN** a session finishes its turn or reports an idle prompt
- **THEN** its state is `waiting-input`

#### Scenario: User replies
- **WHEN** the user submits a prompt in a session that was waiting
- **THEN** its state is `working` again

#### Scenario: Question to the user
- **WHEN** a session asks the user a question (a permission request for `AskUserQuestion`)
- **THEN** its state is `waiting-input` with the detail "question", and its waiting time counts from the question

#### Scenario: Waiting too long
- **WHEN** a session has been `waiting-input` for longer than the idle threshold (default 30 minutes)
- **THEN** its state is `idle`

### Requirement: Background tasks count as work
A session whose turn has ended while background tasks it started are still running SHALL be `working`, with the number of running tasks as its detail. A task without a completion record SHALL stop counting after 12 hours.

#### Scenario: Task still running
- **WHEN** a session finished its turn and one of its background tasks has not reported completion
- **THEN** its state is `working`, its detail says 1 background task, and it does not need attention

#### Scenario: Lost completion
- **WHEN** a background task started 13 hours ago never reported completion
- **THEN** it no longer keeps the session `working`

### Requirement: Attention
A session SHALL need attention while it is `needs-permission` or `waiting-input`. Live sessions SHALL be ordered `needs-permission`, `waiting-input`, `working`, `idle`; sessions needing attention with the longest wait first, the others with the most recently started first.

#### Scenario: Two sessions blocked
- **WHEN** one session needs permission for 1 minute and another has waited for input for 10 minutes
- **THEN** 2 sessions need attention and the one that needs permission comes first

### Requirement: Dormant sessions
The system SHALL mark a live session dormant when it has been `waiting-input` or `idle` for longer than the dormant threshold (default 60 minutes, 0 = never). Dormant sessions SHALL be exposed separately and SHALL NOT count as working or as needing attention.

#### Scenario: Forgotten IDE session
- **WHEN** a session kept alive by an IDE has been `idle` for 4 hours
- **THEN** it is listed as dormant, not among the other live sessions

#### Scenario: Activity wakes it
- **WHEN** a dormant session receives a prompt
- **THEN** it is a normal live session in the next update

#### Scenario: Permission prompts never go dormant
- **WHEN** a session has been `needs-permission` for 3 hours
- **THEN** it is still a live session that needs attention

#### Scenario: Turned off
- **WHEN** the dormant threshold is 0
- **THEN** no session becomes dormant

### Requirement: Session details
The system SHALL expose for each session a title (custom name, else AI-generated title, else project name), the model of its newest main-thread reply, input and output tokens, cost, and lines added and removed. Usage repeated across records of one reply SHALL be counted once.

#### Scenario: AI title
- **WHEN** a session has the AI-generated title "Checkout API refactor" and no custom name
- **THEN** its title is "Checkout API refactor"

#### Scenario: Streamed reply
- **WHEN** a transcript holds three records of the same reply, each repeating its token usage
- **THEN** the session's tokens include that usage once

### Requirement: Cost estimate
While a session runs, its cost SHALL be estimated from token usage and the API prices of the models used. When Claude Code records an exact cost at the end of the session, that figure SHALL replace the estimate.

#### Scenario: Session ends
- **WHEN** a session estimated at $0.95 ends and its transcript records a cost of $0.97
- **THEN** the finished session and today's totals use $0.97

### Requirement: Finished sessions
The system SHALL expose the most recently finished sessions of the last 24 hours, newest first, up to a configured maximum (default 5), with title, project, duration, end time and cost.

#### Scenario: Session ends
- **WHEN** a live session's process exits
- **THEN** the session is first in the finished list with its duration and cost

### Requirement: Daily totals
The system SHALL compute the number of sessions, tokens, cost, and lines added and removed for the current local day across running and finished sessions.

#### Scenario: Day rollover
- **WHEN** the local date changes
- **THEN** the totals cover only activity of the new day

### Requirement: Plan limits
The system SHALL expose usage and reset time of the 5-hour and the weekly plan window as last reported by the status line. A window whose reset time has passed SHALL count as 0 % used.

#### Scenario: Window rolled over
- **WHEN** the 5-hour window was 80 % used and its reset time passes with no newer report
- **THEN** its usage is 0 %

#### Scenario: No plan
- **WHEN** no plan usage was ever reported
- **THEN** the model contains no plan limits

### Requirement: Remote Control flag
The system SHALL expose whether Claude Code Remote Control is connected to a live session, decided by the latest Remote Control record in its transcript. Only the flag SHALL be kept; bridge, account and organisation ids SHALL NOT be stored, logged or shown.

#### Scenario: Connected, then disconnected
- **WHEN** a transcript has a Remote Control record with an id, followed later by one with an empty id
- **THEN** the session is marked remote after the first record and not after the second

### Requirement: Experiment flag
The system SHALL expose whether Claude Code enrolled a live session in a server-side experiment, decided by the latest enrolment record in its transcript. Only the flag SHALL be kept, never the experiment id.

#### Scenario: Enrolled, then cleared
- **WHEN** a transcript has an enrolment record with a value, followed later by one with an empty value
- **THEN** the session is marked as in an experiment after the first record and not after the second

### Requirement: Model mismatch
The system SHALL mark a live session when its newest main-thread reply after the model was selected names a different model than the selected one. Suffixes in brackets, subagent replies and synthetic replies SHALL be ignored. Without a recorded selection the session SHALL NOT be marked.

#### Scenario: Other model served
- **WHEN** `claude-opus-5-5` is selected and the newest reply after that names `claude-sonnet-5-5`
- **THEN** the session is marked and both the served and the selected model are exposed

#### Scenario: Suffix only
- **WHEN** `claude-opus-5-5[1m]` is selected and the reply names `claude-opus-5-5`
- **THEN** the session is not marked

#### Scenario: Reply from before the switch
- **WHEN** the user switches models and the newest reply is older than the switch
- **THEN** the session is not marked

### Requirement: Local, read-only and private
The system SHALL NOT modify Claude Code's registry or transcripts and SHALL NOT send activity data off the machine. Prompt, response and tool input text SHALL NOT appear on the screen, in state files or in logs; only titles, names and numeric metadata may.

#### Scenario: Transcript text
- **WHEN** a transcript contains prompts and tool output
- **THEN** none of that text appears on the screen, in state files or in logs

### Requirement: Tolerate unknown data
The system SHALL skip registry files, transcript lines and events it cannot parse and continue with the rest.

#### Scenario: Half-written line
- **WHEN** the last line of a transcript is still being written
- **THEN** it is ignored for now and the rest of the session's data is reported

### Requirement: Sessions of a day
The system SHALL provide the sessions of the current and of the previous local day, live and finished, with id, title, project, state if live, time of last activity and cost, latest activity first. The current day's sessions SHALL be the ones counted in the daily totals. A session active on both days SHALL be listed only under the current day.

#### Scenario: Same number as the totals
- **WHEN** today's totals count 9 sessions
- **THEN** the current day has exactly 9 sessions

#### Scenario: Worked past midnight
- **WHEN** a session was active yesterday at 23:50 and today at 00:10
- **THEN** it is among today's sessions and not among yesterday's

### Requirement: Lines changed by commands
Added and removed lines SHALL include the changes that Claude Code records for shell commands, not only those of its editing tools.

#### Scenario: Edit through the shell
- **WHEN** a shell command in a session replaced 2 lines of a file by 3 others
- **THEN** the session's tile and today's totals count 3 lines added and 2 removed

### Requirement: Resume directory
For each session of a day the system SHALL provide the directory under which Claude Code filed it, which is where it can be resumed, even if the session changed its working directory. If that directory is not known, the first recorded one SHALL be used.

#### Scenario: Session changed its directory
- **WHEN** a session was started in `/home/u/shop` and its first reply was recorded after a change to `/home/u/shop/api`
- **THEN** its resume directory is `/home/u/shop`
