# Tasks

## 1. Plugin

- [x] 1.1 `crates/claude-activity/src/opencode/plugin.js`: subscribe to the events of design decision 3, keep one record per root session
      and write it atomically (decision 2). Verify with an ignored-by-default test that runs a turn in a real opencode with an isolated
      home and a fake local model: the file goes through `working`, `needs-permission` (`shell`) and `waiting-input`
- [x] 1.2 Usage per local day with a baseline for older sessions, and lines of `edit`, `patch` and `write` (decisions 6 and 7). Verify in the
      same test: tokens and cost equal what opencode reports, a created file of 2 lines counts 2 added
- [x] 1.3 Subagents count for their root, background work from `experimental.idle`, questions, archive and delete. Verify by feeding recorded
      events to the plugin with a stub context (Node or Bun script called by a test, skipped if neither is installed)
- [x] 1.4 Privacy and robustness: the turn uses marker words in prompt, reply, command and file, and none is in the state directory; with a
      read-only state directory the turn still succeeds. Verify in the test of 1.1

## 2. Reader and model

- [x] 2.1 `Harness` in `Session` and `DaySession`, and in `status --json`. Verify: `cargo test --workspace --locked`, golden images unchanged
- [x] 2.2 `opencode::store`: read the state files tolerantly, `is_alive` by pid and start time, `has_new()`, delete files after 7 days. Unit
      tests for a dead server, a reused pid, a half-valid file and an ended session
- [x] 2.3 `Tracker::with_opencode`: merge into live, dormant, finished, totals and `sessions_of`, with one function for the thresholds of both
      harnesses. Unit tests for the mixed scenarios of the `activity-tracking` delta, including a session on two days
- [x] 2.4 `display-config` passes the directory next to `limits_file`; both displays also wake on `has_new()`. Verify: the simulate tests show
      a permission prompt from a state file within the limits of the display specs

## 3. Commands

- [x] 3.1 `opencode::install`: write, update and remove the plugin with its mark, `$OPENCODE_CONFIG_DIR` and XDG paths. Unit tests: second run
      changes nothing, a foreign file is refused, other plugins stay
- [x] 3.2 `install-hooks` and `uninstall-hooks` with `--only`, connecting what is set up. Subprocess tests in `tests/claude_code.rs` or a new
      `tests/opencode.rs` for both, one and neither
- [x] 3.3 `close` refuses opencode sessions, also by pid and with `--force`; `close --dormant` leaves them out; `status` and lists name the
      harness. Subprocess test with a dummy process as the server that must survive
- [x] 3.4 README: sources, install, opencode 2.x as requirement, `--only`, resuming, why stopping is not offered, uninstall. Verify that the
      commands run as written

## 4. Displays

- [x] 4.1 USB screen: label on the meta line, long model names. New golden image with mixed sessions; the others are unchanged
- [x] 4.2 Monitor: label on tiles and list rows, model names cut, no stop button on opencode tiles. New golden images for one and three
      columns and the list; the others are unchanged
- [x] 4.3 `resume_command` by harness. Unit test, and the click test of the list with an opencode row

## 5. Checks on the target PC

- [x] 5.1 `uvx pre-commit@4.7.0 run --all-files` and `cargo test --workspace --locked` pass; hook run still under 5 ms (release build,
      measured side by side with the old binary)
- [ ] 5.2 Install, run `install-hooks`, restart the displays. A real turn in the opencode TUI and one in an IDE appear on both displays, and a
      permission prompt makes both blink
- [ ] 5.3 Paste a copied command: the opencode session continues
- [x] 5.4 Record in CLAUDE.md what the code does not show: opencode versions checked, events in memory only, one server for many sessions, and
      whether running servers loaded the plugin without a restart
