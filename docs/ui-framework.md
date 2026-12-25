# UI framework: official GPUI

Decided by the user on 2026-12-25: `gpui` and `gpui_platform` 0.3.0 from
[zed-industries/gpui](https://github.com/zed-industries/gpui) (Apache-2.0), pinned to the exact version.

The decision rests on source code, release history and issue trackers. Drawing off-screen has been tried since then; CPU
use, latency, replug and sleep behaviour are still unmeasured.

## Frameworks

Looked up in the crate sources, except where marked.

| Framework | Finding |
|---|---|
| GPUI 0.3.0 | Layer-shell window kind, output choice, input region, `line_clamp` with ellipsis, off-screen renderer. Chosen. |
| iced 0.14 | Layer-shell through `iced_layershell`, off-screen CPU renderer; no ellipsis in its text widget |
| egui 0.38 | Ellipsis after N rows and GPOS kerning; no layer-shell crate found, so the window code would be ours |
| Slint 1.19 | GPL, commercial, or a royalty-free licence with an attribution duty; `layer-shika`, its layer-shell crate, is AGPL |
| GTK 4, webview | Not examined in detail; LGPL system libraries, and not expected to render without a display server |

## GPUI variants on 2026-12-25

| Variant | State | Verdict |
|---|---|---|
| `gpui` (official) | 0.3.0 on 2026-12-09, the first release since 0.2.2 in October 2025; own repository, daily commits | chosen |
| `gpui-fast` (Longbridge) | 0.1.24, weekly releases, syncs from upstream; its authors call it experimental | runner-up; nearly the same API |
| `gpui-ce` (community) | 0.3.0 from October, 0.4 in alpha; API moving away from upstream | no |
| `gpui-pre` | snapshots of Zed's code, last on 2026-12-07 | no, the official release replaces it; `gpui-kit` 1.1.0 uses the official crates too |
| `gpui-unofficial` | automated republish of upstream releases | no, adds nothing |

## To check during implementation

- [Garbled text after sleep](https://github.com/zed-industries/gpui/issues/115): open, reported on Linux with NVIDIA
  cards, possibly a driver fault. The target PC has an NVIDIA and an Intel GPU.
- GPUI exposes neither name nor model of an output. A display's `uuid()` is UUID v5 (DNS namespace) of the output name,
  so a known name can be matched to a display.

## Checked on 2026-12-25

- Off-screen rendering needs GPUI's `test-support` feature and a GPU or software Vulkan. The feature is fit for the
  release binary: all changed behaviour depends on the test dispatcher at run time.
- Two runs with software Vulkan (lavapipe) give identical files.
- Sofia Sans is kerned: widths of Latin and Cyrillic samples equal those of HarfBuzz.
