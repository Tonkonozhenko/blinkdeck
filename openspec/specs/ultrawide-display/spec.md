# ultrawide-display Specification

## Purpose

Shows Claude Code activity on a 1920×480 monitor as a dashboard readable from across the room, and draws the user's eye
when a session needs them.

## Requirements

### Requirement: Owns the monitor
The dashboard SHALL cover the whole target monitor, above panels and windows, without decorations, from login until it is stopped. It SHALL accept the pointer, SHALL NOT take keyboard focus, and SHALL NOT appear on any other monitor.

#### Scenario: Login
- **WHEN** the user logs in with the monitor connected and the service enabled
- **THEN** the dashboard covers the monitor within 10 seconds, with no user action

#### Scenario: Typing elsewhere
- **WHEN** the dashboard appears or redraws while the user types in a window on the main monitor
- **THEN** that window keeps the keyboard focus

#### Scenario: Clicking the dashboard
- **WHEN** the user clicks anywhere on the dashboard while a window on the main monitor has the keyboard focus
- **THEN** that window keeps the keyboard focus, and no window behind the dashboard receives the click

### Requirement: Monitor selection
The system SHALL find the target monitor automatically by the Waveshare model name, or else by a logical size of 1920×480. A configured output name SHALL override this.

#### Scenario: Automatic
- **WHEN** no output is configured and the Waveshare monitor is connected next to a 4K monitor
- **THEN** the dashboard appears on the Waveshare monitor

#### Scenario: Not found
- **WHEN** no monitor matches
- **THEN** the dashboard is shown nowhere, one log message lists the outputs that exist, and the system keeps waiting for a match

### Requirement: Survives monitor and compositor changes
The system SHALL keep running when the monitor is unplugged or the compositor is absent or restarts, and SHALL show the dashboard again within 10 seconds of the monitor being available.

#### Scenario: Replug
- **WHEN** the monitor is unplugged for 30 seconds and plugged in again
- **THEN** the dashboard returns on it without a restart of the service, and was never shown on another monitor

#### Scenario: Started before the compositor
- **WHEN** the service starts before the Wayland compositor accepts connections
- **THEN** the dashboard appears once the compositor is up

### Requirement: Session tiles
While a live session exists, the system SHALL show one tile per session, in the order defined by activity tracking, with state label, detail, elapsed time, title, project, model, tokens, cost and lines changed. Elapsed time SHALL be the waiting time for sessions that wait or are idle, and the running time otherwise. Lines changed MAY be left out when there are none, or on a model mismatch, where both model names need the room.

All session tiles on a screen SHALL be wider than tall and have the same size.

#### Scenario: Three working sessions
- **WHEN** three sessions are working
- **THEN** three tiles of the same size are shown, each with all of its details

#### Scenario: Long title
- **WHEN** a title does not fit on the title line of its tile
- **THEN** it is cut with an ellipsis

### Requirement: States are distinct without colour
Each state SHALL have its own text label, icon and colour: "Needs permission" red, "Your turn" amber, "Working" blue, "Idle" grey. Tiles of sessions that need attention SHALL be filled with the state colour; other tiles SHALL be dark.

#### Scenario: Permission prompt
- **WHEN** a session needs permission to run `Bash`
- **THEN** its tile is filled red and reads "Needs permission", "to run Bash" and the time waited

### Requirement: Attention first
Sessions that need attention SHALL be placed before all others, in tiles of the same size as the others.

#### Scenario: One of four needs attention
- **WHEN** four sessions are live and one needs permission
- **THEN** that session's tile comes first and has the same size as the others

### Requirement: Many sessions
Up to six tiles SHALL be shown in two columns. When live sessions need more, the system SHALL use three columns with up to nine tiles, showing at least state, elapsed time, title, project and model. Live sessions that still do not fit SHALL be counted as "+N more" in the last tile.

#### Scenario: Eleven sessions
- **WHEN** eleven sessions are live and two of them need attention
- **THEN** those two come first, eight sessions have a tile, and the last tile shows "+3 more"

#### Scenario: Six live and some dormant
- **WHEN** six sessions are live and two more are dormant
- **THEN** six tiles are shown in two columns

### Requirement: No live sessions
When no session is live but one finished within the idle timeout, the system SHALL show "No live sessions" with the time since the last one ended.

#### Scenario: Last session just ended
- **WHEN** the only session ended 3 minutes ago
- **THEN** the screen shows "No live sessions" and "Last one ended 3 min ago" at normal brightness, and no tile for the finished session

### Requirement: Clock, plan usage and totals
The dashboard SHALL always show the time and date, plan usage, and today's sessions, tokens, cost and lines changed. For each plan window it SHALL show the percentage, a bar and the reset time, with the 5-hour window most prominent. Bars SHALL be green below 50 %, amber below 80 % and red from 80 %.

#### Scenario: Plan usage known
- **WHEN** the 5-hour window is 42 % used and resets in 2 h 10 min, and the week is 85 % used
- **THEN** a large "42%" with a green bar and "resets in 2 h 10 min" is shown, and "Week 85%" with a red bar and its reset time

#### Scenario: No plan usage
- **WHEN** no plan usage is known
- **THEN** no limits are shown and today's totals take their place

### Requirement: Session markers
A tile SHALL show an icon while Remote Control is connected, an "EXP" tag while the session is in an experiment, and a warning icon with the served and selected model on a model mismatch. In three columns the warning SHALL show the served model only. Markers SHALL follow a change within 2 seconds and SHALL also show in privacy mode.

#### Scenario: Model mismatch
- **WHEN** Opus 5.5 is selected and Sonnet 5.5 replied
- **THEN** the tile shows the warning icon and "Sonnet 5.5, not Opus 5.5"

#### Scenario: Remote Control turned off
- **WHEN** the user disconnects Remote Control
- **THEN** the icon disappears within 2 seconds

### Requirement: Blinking
While a session needs attention, the whole screen SHALL blink once per second between full brightness with a frame in the state colour and a dimmed picture. It SHALL start within 2 seconds of the session needing attention and stop within 2 seconds after none does. After the blink limit (default 10 minutes) of waiting, a session SHALL no longer cause blinking, but its tile SHALL stay filled.

#### Scenario: Answered
- **WHEN** the screen blinks for a permission prompt and the user approves it
- **THEN** blinking stops within 2 seconds

#### Scenario: Blink limit
- **WHEN** the only waiting session has waited for 11 minutes
- **THEN** the screen does not blink and the session's tile is still filled

### Requirement: Blinking yields to user input
Blinking SHALL stop within 1 second of keyboard or mouse input made after the session started waiting, and SHALL resume after the resume delay (default 60 seconds) without input. Only the time of input SHALL be used, never its content. If input times are unavailable, the screen SHALL blink until attention ends.

#### Scenario: Typing, then leaving
- **WHEN** the screen blinks and the user presses a key
- **THEN** blinking stops within 1 second and the tile stays filled
- **AND WHEN** the user then makes no input for 60 seconds and the session still waits
- **THEN** blinking resumes

### Requirement: Idle screen
When no session is live and none finished within the idle timeout (default 15 minutes), the system SHALL show a dimmed screen with clock, date, today's totals, plan limits and the last session. Dormant sessions SHALL NOT count as live. The picture SHALL shift by a few pixels at least every 5 minutes.

#### Scenario: Only dormant sessions left
- **WHEN** every remaining session is dormant and none finished in the last 15 minutes
- **THEN** the idle screen is shown

#### Scenario: Wake up
- **WHEN** a session starts, or a dormant one gets a prompt, while the idle screen is shown
- **THEN** the dashboard is shown at normal brightness within 3 seconds

### Requirement: Update latency
A hook event SHALL be visible on the screen within 200 ms. Clock and elapsed times SHALL be at most 1 second behind.

#### Scenario: Permission prompt
- **WHEN** a working session raises a permission prompt
- **THEN** its tile is filled red within 200 ms of the hook event

### Requirement: Low background load
While nothing but clock and elapsed times changes, the system SHALL use less than 2 % of one CPU core on average.

#### Scenario: Quiet hour
- **WHEN** two sessions are working and no state changes for 5 minutes
- **THEN** the process used less than 6 seconds of CPU time in that period

### Requirement: Correct after system sleep
After the computer resumes from sleep, the system SHALL show the current state within 10 seconds of the monitor being on again.

#### Scenario: Resume
- **WHEN** the computer resumes after a night
- **THEN** the screen shows the current time and sessions without a restart of the service

### Requirement: Clean stop
When stopped, the system SHALL remove the dashboard from the monitor, so no stale state stays visible.

#### Scenario: Service stopped
- **WHEN** the service receives SIGTERM
- **THEN** the process exits within 5 seconds and the monitor shows the normal desktop

### Requirement: Brightness without backlight control
Brightness levels SHALL be applied to the picture itself, and the monitor's and desktop's own brightness settings SHALL stay unchanged.

#### Scenario: Idle dimming
- **WHEN** the idle screen appears
- **THEN** its picture is dimmed to the idle level and the desktop's brightness setting for the monitor is the same as before

### Requirement: Screens as images
The system SHALL render its reference screens from sample data to PNG files, and SHALL be able to run with a PNG file as its output instead of a monitor. Both SHALL work without a display server.

#### Scenario: Demo render
- **WHEN** the user runs `blinkdeck render ultrawide --demo -o out/` on a machine without a monitor
- **THEN** `out/` contains a 1920×480 PNG for each reference screen

### Requirement: Only live sessions have tiles
The tiles SHALL show live sessions that are not dormant. Finished and dormant sessions SHALL have neither a tile nor a count among the tiles, and space that the shown sessions leave free SHALL stay empty.

#### Scenario: Calm afternoon
- **WHEN** two sessions are working, three finished today and two are dormant
- **THEN** exactly two tiles are shown

### Requirement: Bright colours on small parts only
Backgrounds of tiles, icon blocks and cards SHALL be dark and close to neutral. Vivid colours SHALL be used for icons, state labels, added and removed lines, and usage bars. Tiles that need attention, the attention frame and the model warning are exempt. Without them, vivid colours SHALL cover less than 5 % of the picture.

#### Scenario: Calm screen
- **WHEN** two sessions are working and none needs attention
- **THEN** less than 5 % of the pixels have a difference of more than 90 (of 255) between their strongest and weakest colour channel

#### Scenario: Lines changed
- **WHEN** lines were added and removed today
- **THEN** the added count is green and the removed count is red, in dark tiles and in today's totals

### Requirement: Harness label
Tiles and rows of the session list SHALL show the label "opencode" for opencode sessions, also in privacy mode. Claude Code sessions SHALL NOT show a label. A long model name SHALL be cut with an ellipsis so that the label stays readable.

#### Scenario: Mixed sessions
- **WHEN** one Claude Code and one opencode session are live
- **THEN** only the tile of the opencode session has the label

#### Scenario: Long name of a local model
- **WHEN** the model of an opencode session is `qwen3.8-flash-next-custom-sc117-iq3-s` and three columns are shown
- **THEN** the model name is cut, and label and tile borders are intact

### Requirement: Latency for opencode sessions
A state change of an opencode session SHALL be visible within 200 ms after it was recorded.

#### Scenario: Permission prompt in opencode
- **WHEN** a working opencode session asks for permission
- **THEN** its tile is filled red within 200 ms after it was recorded
