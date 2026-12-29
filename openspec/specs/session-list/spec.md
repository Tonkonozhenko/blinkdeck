# session-list Specification

## Purpose

Lets the user look through today's and yesterday's Claude Code sessions on the monitor with the mouse, and pick one to
continue in a terminal.

## Requirements

### Requirement: Open and close the list
A click on the number of today's sessions SHALL open the session list, on the dashboard and on the idle screen. A second click there, or on the list's close button, SHALL close it. The list SHALL take the place of the tiles at normal brightness, while clock, plan usage and totals stay visible.

#### Scenario: Open
- **WHEN** the user clicks "9 sessions"
- **THEN** within 200 ms the list replaces the tiles and "9 sessions" is highlighted

#### Scenario: Open from the idle screen
- **WHEN** the idle screen is shown and the user clicks the number of sessions
- **THEN** the list is shown at normal brightness with clock, plan usage and totals next to it

### Requirement: Close when unused
The list SHALL close by itself after 60 seconds without pointer movement, scrolling or clicks on the dashboard, so that it does not hide live sessions for long.

#### Scenario: Left open
- **WHEN** the list is open and the pointer was last used on the dashboard 60 seconds ago
- **THEN** the list closes and the tiles or the idle screen are shown

### Requirement: Attention while the list is open
A session that needs attention SHALL cause the same blinking and frame while the list is open as without it, and SHALL NOT close the list.

#### Scenario: Permission prompt while reading
- **WHEN** the list is open and a session starts to need permission
- **THEN** the screen blinks with a red frame until the user makes any input, and the list stays open

### Requirement: Today's sessions
The list SHALL show all of today's sessions, latest activity first, each with its state, title, project, time of last activity and cost. Live sessions SHALL show the state used on their tile or "Dormant", others "Finished". Sessions that do not fit SHALL be reachable with the mouse wheel. Privacy mode and hidden costs SHALL apply.

#### Scenario: Live and finished
- **WHEN** today had 9 sessions, two of which are live
- **THEN** the list has 9 rows, two of them with a live state and seven "Finished"

#### Scenario: More than fit
- **WHEN** the list has more rows than the screen has room for and the user turns the mouse wheel over it
- **THEN** the remaining rows scroll into view

#### Scenario: Privacy mode
- **WHEN** privacy mode is on
- **THEN** rows show project names instead of titles

### Requirement: Load yesterday's sessions
After today's sessions the list SHALL offer "Show yesterday". A click SHALL add yesterday's sessions below a "Yesterday" heading, or "No sessions yesterday" if there were none. Closing the list SHALL reset it to today.

#### Scenario: Load
- **WHEN** the user clicks "Show yesterday" and yesterday had 6 sessions
- **THEN** within 2 seconds 6 rows follow under "Yesterday", and the scroll position is unchanged

#### Scenario: No session yet today
- **WHEN** today has no sessions and the user opens the list
- **THEN** it reads "No sessions today" and offers "Show yesterday"

### Requirement: Copy the resume command
A click on a session SHALL put `cd <resume directory> && claude --resume <session id>` on the clipboard, or `cd <directory> && opencode --session <session id>` for an opencode session, with both values quoted where a POSIX shell needs it. The row SHALL show "Copied" for 2 seconds. The dashboard SHALL NOT run the command. If no directory is known, the command SHALL lack the `cd` part.

#### Scenario: Copy
- **WHEN** the user clicks a session with id `7f3c` from `/home/u/shop`
- **THEN** pasting in another window gives `cd /home/u/shop && claude --resume 7f3c`, and the row shows "Copied"

#### Scenario: Directory with a space
- **WHEN** the directory is `/home/u/my shop`
- **THEN** running the pasted command in bash or zsh changes to that directory

#### Scenario: opencode session
- **WHEN** the user clicks an opencode session with id `ses_7f3c` from `/home/u/shop`
- **THEN** pasting in another window gives `cd /home/u/shop && opencode --session ses_7f3c`

### Requirement: Clickable parts are recognisable
Everything that reacts to a click SHALL show a pointing-hand cursor and a lighter background while the pointer is over it.

#### Scenario: Pointer over a row
- **WHEN** the pointer moves onto a session row
- **THEN** that row is highlighted and the cursor is a pointing hand
