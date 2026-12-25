wi# Tasks

## 1. Framework investigation

- [x] 1.1 Compare the UI frameworks and the GPUI forks and record the user's choice in `docs/ui-framework.md` and
      design.md decision 1; done when the user has chosen

## 2. Workspace

- [x] 2.1 Create the Cargo workspace with `crates/core` and `crates/app`, `rust-toolchain.toml`, `LICENSE` (Apache-2.0),
      `NOTICE` and `.gitignore`; verify `cargo build --workspace --locked`
- [x] 2.2 Add `.pre-commit-config.yaml` (fmt, clippy with `-D warnings`, cargo-deny licences, and a check that `core` has
      no UI or windowing dependency); verify `pre-commit run --all-files` passes, and that the check fails when a UI crate
      is added to `core`
- [x] 2.3 Update `CLAUDE.md`: the crates and checks that now exist are no longer "planned"; verify each file path it
      names exists

## 3. Tracking and command line

- [x] 3.1 Copy the Claude data readers, `model` and `tracker` with their tests, and name the source commit in `NOTICE`;
      verify `cargo test -p claude-ultrawide-core`
- [x] 3.2 Expose the selected model next to the served one on a mismatch; verify with tests for the scenarios of
      "Model mismatch"
- [x] 3.3 Copy `config` and `paths` with the new file locations; replace `port` and `flip` by `output`, rename
      `saturation`, set the brightness defaults of decision 6; verify with tests for defaults, `output`, and an
      out-of-range brightness naming its key
- [x] 3.4 Add the `status` and `close` commands; verify the copied close tests pass, and that `status --json | jq .`
      matches `claude-turzx status --json` for the sessions live at that moment
- [x] 3.5 Document configuration, `status` and `close` in `README.md`; verify the example configuration loads
- [x] 3.6 Move the readers, `model`, `tracker` and `close` into the reusable crate `crates/activity` (decision 3); verify
      that a scratch copy of `claude-turzx` passes its tests with its own modules replaced by the crate

## 4. Claude Code integration

The logic of 4.1 to 4.3 goes to `crates/activity`, with program name and state directory passed in.

- [x] 4.1 Copy the hook command and event log handling with the new state directory; verify the copied tests, and measure
      a release-build hook run under 5 ms
- [x] 4.2 Copy the status line wrapper; verify with a test that output and exit status of the wrapped command pass
      through, also when the state directory is not writable
- [x] 4.3 Make `install-hooks` wrap inside an existing `claude-turzx` wrapper and `uninstall-hooks` remove our layer at
      any depth (decision 8); verify with tests for each order of installing, reinstalling and uninstalling both tools,
      and for a second run changing nothing
- [x] 4.4 Run `install-hooks` against a copy of the real settings file; verify with `jq` that all `claude-turzx` hooks are
      still there and that uninstalling restores the original content
- [x] 4.5 Document install, uninstall and coexistence with `claude-turzx` in `README.md`; verify the commands run as
      written

## 5. View and screens

- [x] 5.1 Copy the blink logic (to `crates/activity`) and the input-time source (to `crates/app`); verify the copied tests, including the late-compositor one
- [x] 5.2 Implement the `View` in `core` with the layout rules of decision 5; verify with tests for 0, 1, 3, 6, 7, 9
      and 10 live sessions, 6 with dormant ones, 12 all needing attention, finished sessions filling free tiles and not
      fitting, equal tile sizes in every case, privacy mode and hidden cost
- [x] 5.3 Bundle the Sofia Sans fonts and the Lucide icons in use with their licences, and define colours and text sizes
      from decision 6 and the mockup; verify the font and icon files are byte-identical to the upstream releases
- [x] 5.4 Add `gpui` and `gpui_platform` `=0.3.0` and render one tile off-screen without a display server; verify two runs
      with software Vulkan give identical PNGs with correct kerning, `cargo deny` accepts the licences, and the
      `test-support` feature is fit for the release binary (else stop and ask the user)
- [x] 5.5 Draw tiles in both sizes, all states and markers; verify with golden PNGs reviewed against the mockup
- [x] 5.6 Draw rail, finished and summary tiles, empty screen and idle screen, plus brightness, saturation and attention
      frame; verify with golden PNGs reviewed against the mockup's five screens
- [x] 5.7 Add `render --demo`; verify it writes the reference screens with `WAYLAND_DISPLAY` and `DISPLAY` unset, and add the
      images to `README.md`

## 6. On the monitor

- [x] 6.1 Show the dashboard as an overlay surface on the matched output (decision 7), without focus or input; verify that
      typing in a window on the main monitor continues while it starts, that a wrong `output` name logs the outputs, and
      that text is intact after suspending and resuming the PC
      (focus checked on 2026-12-25 on the target PC: the window never got a keyboard enter event; not by typing)
- [x] 6.2 Add the main loop: wake on hook events, update once per second, blink at 1 Hz, redraw after resume; add
      `run --simulate`; verify with a test that a new event changes the simulated PNG within 200 ms
- [x] 6.3 Handle output removal and compositor loss with retries; verify by unplugging the monitor for 30 seconds, and by
      starting the program before a nested `kwin_wayland`
      (checked on 2026-12-25 by turning an output of a nested KWin off for 30 seconds; the HDMI cable was not pulled)
- [x] 6.4 Exit cleanly on SIGTERM; verify the desktop is visible again and the process ends within 5 seconds
- [x] 6.5 Add `contrib/claude-ultrawide.service` and its install steps to `README.md`, with the display power-saving and
      hidden-window notes from design.md; verify the dashboard appears after logging out and in
      (checked on 2026-12-25 without a real logout: the unit is started by graphical-session.target after KWin, and the
      program found the monitor without WAYLAND_DISPLAY and when started before the compositor)

## 7. Integration checks

- [ ] 7.1 With both tools running, trigger a permission prompt, a question, a finished turn and Remote Control in a real
      session; verify both screens show the same states and the status line looks as before
- [x] 7.2 Measure CPU time over 5 minutes with two working sessions; verify it is under 6 seconds
- [x] 7.3 Suspend and resume the PC; verify the current state is on the screen within 10 seconds of the monitor turning on
- [ ] 7.4 View the attention and idle screens on the panel from across the room; verify the user accepts text sizes,
      brightness levels and saturation, and store changed values as defaults

## Workflow follow-up

- Archive the change after the user's review and sync the specs into `openspec/specs/`.
