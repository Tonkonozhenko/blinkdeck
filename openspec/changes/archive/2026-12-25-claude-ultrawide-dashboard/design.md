# Design

## Context

See proposal.md for motivation. The repository is empty; `../claude-turzx` (Rust 2024, Apache-2.0, same author) is the
reference for behaviour and the source of the tracking code. Observed on the target PC on 2026-12-25:

- Monitor: Waveshare 8.8", output `HDMI-A-1`, EDID model `WaveShare088`, native 480×1920 at 59 Hz, rotated by KWin to a
  logical 1920×480 at scale 1. No touch device was found.
- KWin reports no DDC/CI for it (`detectedDdcCi: false`), so its backlight cannot be controlled from the PC.
- KDE Plasma / KWin 6.6.7 on Wayland offers `zwlr_layer_shell_v1` and `ext_idle_notifier_v1`.
- `claude-turzx` is running, has a hook on all seven events, and wraps the status line as
  `claude-turzx statusline --wrap ccstatusline`.

Visual reference: [mockup](https://claude.ai/artifact/7Z5YweKth83oo4Ae31EGcL) (private, five screens at
1920×480, 2026-12-25). It replaces the [Figma file](https://www.figma.com/design/Op7sQVSaK3lBS5k3XGSnqi),
which still shows the earlier layout with a wide lead tile.

## Goals / Non-Goals

**Goals:**
- Everything except drawing and window handling is independent of GPUI, so it can be replaced without touching tracking,
  layout rules or the CLI.
- Every screen can be tested as an image without a monitor.

**Non-Goals:**
- Changing `claude-turzx`; it can move to the shared crate later (decision 3).
- macOS, X11, touch input, other monitor sizes.
- Switching a sleeping display on (see Risks).

## Decisions

### 1. UI framework: official GPUI 0.3.0
The user chose GPUI, and the official crates over the forks, on 2026-12-25; the comparison is in `docs/ui-framework.md`.
Pin `gpui` and `gpui_platform` to `=0.3.0`, because pre-1.0 releases can break the API. It has a layer-shell window kind,
output choice, an input region and text cut after N lines.

No prototype was built, so two points are checked early in their task groups: text after system sleep (upstream issue
#115), and off-screen rendering, which needs GPUI's `test-support` feature and a GPU or software Vulkan. If GPUI fails on
a point that cannot be worked around, `gpui-fast` is the first alternative, then direct layer-shell with software drawing.

### 2. Three crates
- `crates/activity` (`claude-activity`): everything about Claude Code that is not specific to this program: readers,
  events, limits, pricing, model, tracker, close; later the hook and status line recording, installing hooks, and blink
  decisions. No configuration, default paths, program names or UI: the caller passes them in.
- `crates/core` (`claude-ultrawide-core`): configuration, default paths, layout. No UI or windowing dependency.
- `crates/app` (`claude-ultrawide`): the binary, CLI, UI and Wayland parts.

A check in pre-commit enforces the dependency directions. A single crate was considered; it would let framework types
leak into the logic.

### 3. Tracking is a reusable crate
On 2026-12-25 the user replaced the earlier decision (an independent copy) by a crate that `claude-turzx` can use later, so
that format changes in Claude Code are fixed once. The code comes from `claude-turzx` commit `7f807dd`, with its tests:
`claude/*`, `tracker`, `model`, `close`, `blink`, `hook`, `statusline` and `hooks_install` go to `crates/activity`;
`config`, `paths` and `render/format` to `crates/core`; `input/*` to `crates/app`. Leave out the macOS
backend, serial code and renderer. The commit is recorded in `NOTICE`.

For `claude-turzx` the crate keeps its module and type names, supports Rust 1.100, and sends its messages to the `log`
crate when there is no `tracing` subscriber. Moving `claude-turzx` over is a separate change in that repository.

Changes to the copied code:
- model mismatch carries the selected model as well as the served one
- `power/*` is not copied: GPUI reports resume from the same source (logind), and the panel needs no switching off, because
  the HDMI signal stops in sleep
- `port` and `flip` settings go, `output` comes; `panel_saturation` becomes `saturation` (default 1.0) and is applied to
  the picture
- the hook rotates the event log, not the dashboard at its start: the log is also bounded while no dashboard runs, and the
  reader finishes the rotated file, so unread events are not lost (`claude-turzx` moves them away before reading)
- the pixel mascot is not copied: it is Anthropic artwork

### 4. A framework-free view model
`core` turns snapshot, time, input time and configuration into a `View`: which screen, the tiles with position, size and
finished strings, rail contents, picture brightness, frame colour. The UI only draws it. Layout and texts are then tested
as plain data, and golden PNGs cover drawing only.

### 5. Layout: horizontal tiles of one size
All in logical pixels. Outer padding 16, gap 12, rail 392 wide on the right, session area 1484×448. The user chose this
on 2026-12-25 over a wide lead tile with half-height pairs, and over 3×2 taller tiles.

- All tiles on a screen have the same size, in three rows, filled row by row in the tracker's order.
- Two columns (736×141) hold up to six cells, three columns (about 487×141) up to nine. Live sessions count as one cell
  each, plus one summary cell if there are dormant sessions; more than six cells switch to three columns.
- The summary cell is always the last one. It shows "+N more" for live sessions that do not fit, "N more finished" and
  "N dormant", each only when needed.
- Finished sessions fill the cells that are left, newest first. They never cause a switch to three columns.
- Without live sessions the first cell says "No live sessions", and finished ones follow.
- A tile has a state icon block on the left (96 wide, 76 in three columns), then a line with state, detail and markers, one
  line of title, and a line of details; the elapsed time is large at the top right. Three-column tiles leave out tokens,
  cost and lines. A long project name is cut before anything else in the details. On a model mismatch a two-column tile
  leaves out the lines, or the two model names would push the project name out. Lines are also left out when none changed.

### 6. Attention is a filled tile, and brightness is part of the picture
Colour area is what is visible from a distance, so a waiting session fills its tile instead of getting a border. Only
those tiles, the blink frame, the model warning and high plan usage have strong colours. All else is muted: many hues, but
dark or low in saturation (user's wish, 2026-12-25).

| State | Tile | Icon block | Icon |
|---|---|---|---|
| Needs permission | `#B8382F` | `#8F2820` | `#FFFFFF` |
| Your turn | `#D9A03A` | `#B57F22` | `#1F1300` |
| Working | `#151D2E` | `#263C66` | `#A9C3F2` |
| Idle | `#19191F` | `#2E2D38` | `#A6A3B5` |
| Finished | `#131E1B` | `#1E4236` | `#8CCBB0` |

In dark tiles the project icon is `#C9AB6E` and the model icon has a colour per family: Opus `#B3A0D6`, Sonnet `#7DB7C4`,
Haiku `#A5BC7C`, Fable `#CC97B1`. Icons for tokens, cost and lines are neutral `#8E99B3`. In filled tiles everything has
the text colour.

Without
backlight control all brightness levels are a factor on the drawn picture. Defaults: normal 100 %, idle 35 %, blink 100 %
and 35 %. KWin's per-output brightness was rejected: it changes the user's saved display settings, and a crash would leave
them changed.

### 7. Overlay layer on the matched output
The surface uses the layer-shell overlay layer, all edges anchored, exclusive zone −1, no keyboard interactivity, empty
input region. The output is matched by configured name, else EDID model, else logical size, and never falls back to
"any output". GPUI does not expose the model, so it is read from `wl_output` and mapped to the GPUI display by output
name. A fullscreen window was rejected: it takes focus, appears in the task switcher and can be moved.

GPUI's event loop ends when the compositor goes away. The program then replaces itself with a new process image (`exec`),
which is simpler and safer than cleaning up GPU and Wayland objects of a dead connection. The event log restores the state.

### 8. Status line wrapper goes inside the claude-turzx wrapper
`claude-turzx uninstall-hooks` only recognises its own wrapper when it is outermost. If ours were outside, it could not
remove itself, and the status line would break once its binary is gone. So `install-hooks` looks through a
`claude-turzx statusline --wrap` layer and wraps the innermost command:

`claude-turzx statusline --wrap 'claude-ultrawide statusline --wrap ccstatusline'`

If `claude-turzx` is installed later, it wraps ours and the same order results. `uninstall-hooks` finds our layer at any
depth. State lives in `~/.local/state/claude-ultrawide/`, so neither tool reads or trims the other's files.

### 9. Typeface: Sofia Sans
Semi Condensed for text, Extra Condensed for numerals. SIL OFL, bundled unmodified, covers Cyrillic session titles, and
the narrow widths leave room for long titles. The smallest text is 21 px.

### 10. Icons: Lucide, bundled as SVG
GPUI 0.3.0 has no icon set, only an `svg()` element that draws an SVG in one colour, the text colour. That fits Lucide's
single-colour line icons. Only the 25 SVG files in use are bundled, with their licence (ISC, allowed in `deny.toml`).
KubePulse shows the same icons through `gpui-kit` 0.9.1, which is built on the fork `gpui-pre`. Since then `gpui-kit` moved
to the official GPUI: 1.1.0 needs `gpui` `=0.3.0` (feature `gpui-pre`, a leftover name; checked on 2026-12-25). Its asset
crate `gpui-kit-assets` would work here, with compile-time checked names, but has Lucide 1.43 (we bundle 1.96), draws by
path, and pins the `gpui` version; for 25 files that is not worth a dependency.

Embed the files with `include_bytes!` and pass them to `svg().data()`. With `svg().path()`, a missing asset source or file
draws nothing and reports no error, as happened in KubePulse.

### 11. systemd user service bound to the graphical session
`WantedBy=graphical-session.target`, restart on failure. The app still retries the compositor connection itself, because
on this PC services have started before the Wayland socket existed.

## Risks / Trade-offs

- [The desktop's power saving turns all displays off when the user is away, and then blinking is invisible] → Accepted
  for now and documented in the README. An idle inhibitor would also keep the main monitor on.
- [Windows opened on the Waveshare output are hidden behind the dashboard] → Accepted: the user wants it to own the
  screen. README tells how to stop the service.
- [GPUI shows garbled text after sleep on NVIDIA, upstream issue #115] → The window is reopened after resume, which
  gives it new textures. The text was intact after a short
  suspend (deep) on the target PC on 2026-12-25.
- [Off-screen images differ between GPUs] → Golden images are always rendered with software Vulkan.
- [`render --demo` and `run --simulate` depend on GPUI's feature `test-support`] → Checked on 2026-12-25 and fit for the
  release binary: GPUI keeps test behaviour behind run-time checks for its test dispatcher, and says in its source that
  applications may enable the feature. The licences pass.
- [Dimming the picture leaves the backlight on, so the idle screen still glows and uses power] → Hardware limit; idle
  uses little lit area.
- [Two hooks per event] → Each must stay under 5 ms; measured in the tasks.
- [Claude Code's local formats are undocumented] → Tolerant parsing, copied tests, unknown data is skipped.

## Migration Plan

1. `cargo install`, `claude-ultrawide install-hooks`, enable the service. `claude-turzx` keeps running.
2. Rollback: disable the service, `claude-ultrawide uninstall-hooks`, `cargo uninstall`. The settings backup made by
   `install-hooks` is the last resort.
