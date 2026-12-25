# Tasks

## 1. Pointer and clipboard

- [x] 1.1 Remove the empty input region and, with a temporary click handler on the "N sessions" total, copy a fixed text
      through GPUI; verify on the monitor that pasting in a window on the main monitor gives the text and that this window
      kept the keyboard focus. If the clipboard stays unchanged, build the fallback of design decision 5 and verify the same
- [x] 1.2 Update "clicks go through it" in `README.md` and the window facts in `CLAUDE.md`, including which clipboard way
      works on KWin; verify no text still says that the dashboard ignores the pointer

## 2. Sessions of a day

- [x] 2.1 Keep the resume directory in the transcript reader (design decision 4); verify with tests for a session that
      changed its directory before its first reply, a directory with dots and spaces, and no matching directory
- [x] 2.2 Add `Tracker::sessions_of` and share the "counted on this day" test with `daily_totals`; verify with tests that
      its length equals the totals' session count with live, dormant and finished sessions, that order and states are
      right, and that a session active on both days is only in today's list

## 3. View

- [x] 3.1 Remove finished tiles, "N more finished" and "N dormant" from the layout rules, and the sample data that only served
      them; the last tile only shows "+N more". Verify with tests for two live, three finished and two dormant sessions, six
      live with dormant ones (still two columns), and only dormant ones, and adapt the tests this breaks
- [x] 3.2 Build the resume command in `core` with quoting; verify with tests for a plain path, a space, a single quote and
      a missing directory
- [x] 3.3 Add the list to `View` with today, yesterday, empty states, privacy and hidden cost, replacing tiles or idle
      screen while open, with the blink frame unchanged; verify with a test per scenario of "Today's sessions", "Load
      yesterday's sessions" and "Attention while the list is open"

## 4. Colours and text size

- [x] 4.1 Apply the palette of design decision 7, with separate colours for `+` and `−` in the totals; verify by updating
      and reviewing the golden images, and with a test that less than 5 % of the pixels of `calm` are vivid
- [x] 4.2 Adjust the block colours expected in `tests/simulate.rs` if needed; verify the test passes
- [x] 4.3 Enlarge the line of details (design decision 8); verify with the golden images that no project name of the sample
      screens is cut except on a model mismatch, and that long names still end with an ellipsis

## 5. List on the screen

- [x] 5.1 Bundle the `copy`, `check` and `x` icons from Lucide 1.96.0 and name them in `NOTICE` as the others; verify they are
      byte-identical to the release
- [x] 5.2 Draw the list (design decision 6) and add `sessions` to the `render --demo` screens; verify with golden images
      for today, today with yesterday, no sessions today, and long titles
- [x] 5.3 Add the actions and the list state to the engine, with closing after 60 seconds; verify with tests on a
      controlled clock for toggling, use extending the time, closing, and yesterday being reset
- [x] 5.4 Connect clicks, wheel, hover and "Copied" in the UI, on the dashboard and the idle screen; verify with off-screen
      tests that dispatch mouse events: open, scroll, load yesterday, copy (reading GPUI's test clipboard) and close
- [x] 5.5 Describe the list, the copied command and the new meaning of `recent_max` in `README.md`, and add a
      screenshot of the list; verify the README example test passes

## 6. Stopping sessions and line counts

- [x] 6.1 Count lines from `bashEditDiff` (design decision 10); verify with a test, and that today's totals in `status`
      are no longer zero
- [x] 6.2 Add the stop states to `View` and the engine (design decision 9); verify with tests that a confirmation without a
      question ends nothing, that questions expire, and that a real child process gets SIGTERM
- [x] 6.3 Draw the button and the question; verify with golden images for both tile sizes and off-screen clicks
- [x] 6.4 Describe the button in `README.md`

## 7. Integration checks

- [x] 7.1 On the monitor, open the list, load yesterday, copy a finished session whose directory changed, and run the
      pasted command; verify Claude Code resumes that session
- [ ] 7.2 Measure CPU time over 5 minutes with two working sessions, list closed; verify it is under 6 seconds. Then move the
      mouse over the open list for 30 seconds; verify the list follows without visible delay
- [x] 7.3 Let the user judge the colours on the panel in calm, attention and list screens; store accepted changes in
      `theme.rs` and design decision 7
- [x] 7.4 On the monitor, stop an idle session and a working one; verify that the second asks first and both tiles disappear

## Workflow follow-up

- Archive this change after the user's review.
