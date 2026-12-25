# Design

## Context

Both programs were written by the same author under Apache-2.0. `claude-ultrawide` was started from `claude-turzx` at commit
`7f807dd`, and its crate `claude-activity` was written to be used by `claude-turzx` too.

## Decisions

1. **One process per display, not one for both.** `run turzx` and `run ultrawide` are separate services. The USB screen works
   without a desktop and starts at boot, the monitor needs the compositor. The monitor's process replaces itself when the
   compositor goes away, and it depends on GPU drivers; neither may take the USB screen along.
2. **Shared state.** Both processes read the same event log and limits. Only the hook writes and rotates the log. Each tracker
   deletes `models/<session>.json` of sessions that end; both see the same sessions, so it does not matter which is first.
3. **Displays stay libraries of their own.** `claude-turzx` (tiny canvas, serial link) and `claude-ultrawide` (GPUI) share no
   drawing code: size, density and latency limits have nothing in common. Shared are `claude-activity`,
   `claude-display-config` and `input-idle`, which has the Wayland backend of both and the macOS one of `claude-turzx`.
4. **Settings by table.** Brightness and saturation have different defaults and meanings per display (backlight or picture).
   Everything about sessions is shared. Keys of the old files at the top level are an error, because a warning in the journal
   would go unnoticed.
5. **The former names count as ours in `settings.json`.** `install-hooks` leaves one hook per event and one wrapper, also if
   both programs were installed.
6. **No automatic move of old settings and state.** There is one known user, and the state rebuilds itself.

## Risks

- The hook now starts from a binary with GPUI linked in. Measured side by side on 2026-12-25: median 1.1 ms, where the two
  hooks it replaces took 0.7 and 1.0 ms.
