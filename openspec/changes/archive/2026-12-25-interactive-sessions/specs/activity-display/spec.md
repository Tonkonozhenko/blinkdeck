# Spec Delta

## MODIFIED Requirements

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

### Requirement: No live sessions
When no session is live but one finished within the idle timeout, the system SHALL show "No live sessions" with the time since the last one ended.

#### Scenario: Last session just ended
- **WHEN** the only session ended 3 minutes ago
- **THEN** the screen shows "No live sessions" and "Last one ended 3 min ago" at normal brightness, and no tile for the finished session

### Requirement: Many sessions
Up to six tiles SHALL be shown in two columns. When live sessions need more, the system SHALL use three columns with up to nine tiles, showing at least state, elapsed time, title, project and model. Live sessions that still do not fit SHALL be counted as "+N more" in the last tile.

#### Scenario: Eleven sessions
- **WHEN** eleven sessions are live and two of them need attention
- **THEN** those two come first, eight sessions have a tile, and the last tile shows "+3 more"

#### Scenario: Six live and some dormant
- **WHEN** six sessions are live and two more are dormant
- **THEN** six tiles are shown in two columns

## ADDED Requirements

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

## REMOVED Requirements

### Requirement: Finished sessions
**Reason**: Finished sessions took most of a calm screen, and nothing could be done with them there.
**Migration**: The session list (`session-list`) shows them, and lets the user resume them.

### Requirement: Dormant count
**Reason**: The user does not want dormant sessions on the dashboard; a tile for their number took space without being useful.
**Migration**: The session list (`session-list`) shows today's dormant sessions as "Dormant". `status` still lists all of them.
