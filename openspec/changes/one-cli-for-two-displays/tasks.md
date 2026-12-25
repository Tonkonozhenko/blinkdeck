# Tasks

## 1. Repository

- [x] 1.1 Bring the crates, docs, CI, specs and archived changes of `claude-ultrawide` here; Rust 1.101 and current dependencies
- [x] 1.2 Archive `dormant-sessions-and-close` and put the specs of both repositories side by side; `openspec validate --all`
- [x] 1.3 Crate graph, notices, NOTICE, README and CLAUDE.md for the merged workspace

## 2. Program

- [x] 2.1 `claude-turzx` uses `claude-activity`; its golden images are unchanged
- [x] 2.2 Shared crates `claude-display-config` and `input-idle`; unit tests for the tables and for old layouts
- [x] 2.3 `claude-external-display` with the display as argument; subprocess tests for `render` with both
- [x] 2.4 `install-hooks` leaves one hook per event when both former programs were installed; unit and subprocess test

## 3. On the target PC

- [x] 3.1 Hook run under 5 ms in the release build (median 1.1 ms)
- [x] 3.2 Move the settings, replace both services, run `install-hooks`, uninstall the old programs
- [ ] 3.3 Both displays show the same sessions; a permission prompt makes both blink
- [ ] 3.4 A session idle past `dormant_after` becomes the "+N dormant" line on the USB screen (left open by
      `dormant-sessions-and-close`, task 4.3)
