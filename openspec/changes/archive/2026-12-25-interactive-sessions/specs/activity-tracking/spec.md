# Spec Delta

## ADDED Requirements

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
