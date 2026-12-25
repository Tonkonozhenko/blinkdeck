# Design

## Context

See proposal.md for motivation. What shapes the approach:

- The window is a layer-shell overlay with an empty input region and no keyboard interactivity (`monitor.rs`).
- Data flows one way: the engine thread builds a `View` every 50 ms and sends it to the window when it changed. All
  rules and texts are in `core`; the UI only draws.
- Checked on 2026-12-25 on this PC:
  - GPUI 0.3.0 sets the Wayland clipboard with the serial of the last mouse press, and only needs the pointer, not the
    keyboard, to be on one of its windows. KWin accepts that from this surface: tried during implementation in a nested
    KWin, by pasting into a terminal that kept the focus.
  - KWin 6.6.7 offers `ext_data_control_manager_v1`, which sets the clipboard without focus or serial.
  - `claude --resume` looks for a session in the folder named after the directory it was started in. Of 196 transcripts
    from the last 14 days, 125 name several directories. `TranscriptInfo::cwd` differs from the folder in 11 and is
    missing in 6; in all other cases one of the recorded directories matches.
  - Transcripts changed since midnight: 47 MB; since yesterday's midnight: 54 MB.

## Goals / Non-Goals

**Goals:**
- Rows, texts and the command are plain data in `core`, testable without a window.
- Clicks are testable off-screen.

**Non-Goals:**
- Starting a terminal or resuming a session directly; stopping sessions from the list, which includes dormant ones
  (`close` does that).
- Other actions on tiles, keyboard control, touch, days before yesterday, search.
- Changing what `status` prints.

## Decisions

### 1. The window accepts the pointer everywhere
Drop the empty input region; keep `KeyboardInteractivity::None`, so a click does not move the focus. Limiting the region
to clickable parts was rejected: clicks between them would reach windows the user cannot see.

### 2. The engine owns the list state
The UI sends `Action`s (`ToggleList`, `CloseList`, `ShowYesterday`, `Touched`) through a channel; the engine drains it
on each 50 ms tick. It keeps whether the list is open, whether yesterday is loaded, and when it was last used, on a
monotonic clock. `View::new` gets this and the sessions, and returns the list in place of the tiles:
`Dashboard.area` is either `Tiles` or `List`. An open list also replaces the idle screen and its dimming.

Keeping the state in the UI was rejected: it would need tracker data and layout rules there. Only scroll position, hover
and the 2-second "Copied" stay in the UI. `Touched` is sent at most once per second.

### 3. The sessions of a day come from the tracker
`Tracker::sessions_of(day)` uses the same test for "counted on this day" as `daily_totals`, moved into one function, so
the list always has as many rows as the total says. It is only called while the list is open, on opening and then every
5 seconds like the totals; yesterday only after the click. It is separate from `ActivitySnapshot`, so `status --json`
stays the same. The existing `recent` list does not fit: it is capped by `recent_max` and covers 24 hours, not a day.

### 4. The resume directory is matched against the transcript's folder
Claude Code names the folder after the start directory, with every character other than ASCII letters and digits replaced
by `-`. The transcript reader keeps the first recorded directory whose encoded name equals the folder, else the first
one. Decoding the folder name was rejected, because `-` is ambiguous. `TranscriptInfo::cwd` stays as it is and a field
is added, so project names do not change.

### 5. Clipboard through GPUI
Use `cx.write_to_clipboard`, one call and no new code. `ext_data_control_v1` on a thread of our own would also work, but is
not needed. Calling `wl-copy` was rejected: it is not installed.

The command is built in `core` with `shlex::try_quote`. A path that cannot be quoted (it contains NUL) counts as unknown.

### 6. List layout
In the session area (1484×448): a header line of 48 px with "Today", the number of sessions and a close button, then one
column of rows, 52 px high with a gap of 4, which shows seven at once. A row has the state icon and label, title,
project, cost, time of last activity, and a copy icon that turns into a check with "Copied". The title gives way first.
Two columns would show more, but make the order by time harder to follow, and a normal day here has 7 to 14 sessions.
"Show yesterday" is a row of the same size at the end. New Lucide icons: `copy`, `check`, `x`.

### 7. Colours
Surfaces lose their tint, small parts gain saturation. Tried on 2026-12-25 with the sample screens: the share of vivid
pixels on `calm` goes from 0.3 % to 1.1 %.

| Part | Now | New |
|---|---|---|
| Card, clock card | `#141821`, `#1E1B33` | `#10141C` |
| Bar background | `#2A3040` | `#232936` |
| Working: tile, block, icon | `#151D2E`, `#263C66`, `#A9C3F2` | `#10151F`, `#16233D`, `#5C9DFF` |
| Idle: tile, block | `#19191F`, `#2E2D38` | `#121217`, `#1D1C25` |
| Blue: working, sessions, Sonnet | `#8FAEE6` | `#5C9DFF` |
| Green: added lines, cost, finished | `#7DB89E` | `#3DDC84` |
| Red: removed lines | `#D08F89` | `#FF6B6B` |
| Amber: project | `#C9AB6E` | `#FFC24A` |
| Violet: Opus, date | `#B3A0D6` | `#B18CFF` |
| Teal: tokens, 5-hour window | `#7DB7C4` | `#2FD0E6` |
| Lime: Haiku, experiment | `#A5BC7C` | `#9BE04A` |
| Pink: Fable, week, Remote Control | `#CC97B1` | `#FF7AB8` |
| Orange: lines icon | (pink or grey) | `#FF9F5A` |
| Usage bar below 50 % | `#5FA98A` | `#3DDC84` |

- Icons for tokens, cost and lines in tiles take the colours they have in the totals instead of grey.
- Sonnet moves from teal to blue, or it would look like the tokens icon next to it.
- In the totals, `+` and `−` counts get their own colours, so `Totals.lines` becomes a pair.
- Texts stay near white or grey. Attention tiles, the frame, and amber and red bars keep their colours.

Raising the `saturation` setting instead was rejected: it also makes the large surfaces more colourful.

### 8. Larger line of details
The line with project, model, tokens, cost and lines grows from 22 px to 24 px in two columns and 25 px in three, with a
line height of 30. Tried on 2026-12-25 with the sample screens: at 25 px in two columns a project name as short as
"media-sync" is cut when all details are shown. To make room, the gap between details shrinks from 13 to 10 (14 to 12 in
three columns) and the one between icon and text from 6 to 5. Icons stay at 24 px. On a model mismatch the project name is
cut sooner than today ("auth-portal" in the samples). Dropping the lines icon to reach 25 px was rejected, because
coloured icons are wanted.

### 9. Stopping a session from its tile
The button is a cross at the bottom of the icon block, 44 px high: always visible, because the pointer has no hover hint on a
screen seen from afar, and without taking room from the texts. The question takes the place of the details line in the same
tile. Its buttons are elsewhere than the cross, so a double click cannot confirm.

The engine keeps the state per session (asking, stopping, failed) and accepts a confirmation only while it is asking, so a
click that arrives late stops nothing. It looks the session up in the registry again and calls `close::terminate`, which
checks the start time and never sends more than SIGTERM, on a thread, because that takes up to 5 seconds. Unlike `close`,
which demands `--force` for busy sessions, the question is the only barrier.

The user asked for a confirmation for "active and non-empty" sessions. That is taken as either of the two: only an idle
session without any reply stops at once.

### 10. Lines changed by shell commands
Claude Code records them in `toolUseResult.bashEditDiff.files[].hunks`, in the form of `structuredPatch`. Seen in 1,529
results of the last 14 days (CLI 2.1.322 to 2.1.358). `moreFiles` counts files it left out, so the numbers can be too low.
Its own totals in `cost-state` leave these lines out; they still win once a session has ended, as before.

## Risks / Trade-offs

- [A later KWin refuses the clipboard request] → `ext_data_control_v1` is the way out (decision 5).
- [An open list hides sessions that need attention] → Frame and blinking still show it, and the list closes after 60
  seconds without use.
- [Resuming a session that is still running elsewhere] → The row shows its live state; the user decides.
- [The directory was deleted since] → The pasted `cd` fails with a clear message and `claude` does not start (4 of 196
  transcripts). Not marked in the list.
- [Reading yesterday's transcripts blocks the engine] → About 7 MB more on this PC, once per click. The window keeps
  drawing meanwhile.
- [Pointer movement causes redraws] → GPUI redraws only when the hovered part changes; measured in the tasks.
- [Forgotten IDE sessions are no longer noticed on the dashboard] → `status` lists them and `close --dormant` ends them; the
  list shows those active today.
- [Half the screen is empty on a calm day] → Wanted by the user. Tiles keep their size, so nothing jumps.

## Migration Plan

Install and restart the service; no change to configuration or stored state. Rollback: install the previous version.
