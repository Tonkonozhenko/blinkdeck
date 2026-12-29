# Contributing to BlinkDeck

[CLAUDE.md](CLAUDE.md) records facts about the devices, Claude Code and opencode that the code does not show. The current
behaviour is specified in `openspec/specs/`.

## Commands

```sh
cargo install --locked cargo-deny@0.22.3 cargo-about@0.9.3   # needed by the pre-commit hooks, together with jq
cargo install --locked rust-analyzer-mcp@0.4.0   # optional: rust-analyzer as an MCP server (.mcp.json)
uvx pre-commit@4.7.0 run --all-files   # fmt, clippy, licence allowlist, notices, crate graph
cargo test --workspace --locked        # the monitor's image tests need mesa-vulkan-drivers
UPDATE_GOLDEN=1 cargo test --locked -p display-turzx -p display-ultrawide --test render   # after intended visual changes
scripts/notices.sh                     # regenerate THIRD-PARTY-NOTICES.txt after dependency changes
cargo run -p turzx --example smoke -- [/dev/turzx] [--flip]   # hardware check: colours + brightness pulse
cargo run -p turzx --example tone -- [/dev/turzx] [--flip]    # pick the saturation: swatches per factor
```

## Crates

| Crate | Folder | What it does |
| --- | --- | --- |
| `blinkdeck` | `crates/blinkdeck` | the program: commands |
| `claude-activity` | `crates/claude-activity` | tracks sessions; hook, status line, opencode plugin, closing sessions, blinking. Knows nothing of the displays |
| `display-config` | `crates/display-config` | configuration and default paths |
| `input-idle` | `crates/input-idle` | when keyboard or mouse were last used |
| `display-turzx` | `crates/display-turzx` | draws for the USB screen and keeps it up to date |
| `turzx` | `crates/turzx` | generic library for the USB screen: serial driver, canvas, text, dirty rects |
| `display-ultrawide` | `crates/display-ultrawide` | the monitor's window and user interface (GPUI) |
| `display-ultrawide-core` | `crates/display-ultrawide-core` | the monitor's layout and texts, without any UI |

`scripts/check-crate-graph.sh` enforces who may depend on whom. Design reference of the USB screen:
[Figma](https://www.figma.com/design/2qQldwLmhxtjOeRBpfvB2X).

## Rules

- Run `cargo` with `--locked`. Pull requests have to pass the pre-commit hooks and the tests, as in CI.
- Prompt and response text must never reach the state files, the logs or a display. Only titles, names and numbers.
- Dependencies need a licence on the list in `deny.toml`; GPL, LGPL and AGPL are not accepted.
- `crates/turzx` is a clean-room driver. Do not copy code from GPL projects for the same screens.
- After an intended visual change, update the golden images and look at them before you commit.

## Releases

Pushing a tag such as `v0.3.0`, equal to the version in `Cargo.toml`, runs `.github/workflows/release.yml`. It builds the Linux
x86_64 binary and attaches it to a draft release, which has to be published by hand.

Before the first release is published, the pixel mascot of the USB screen has to be replaced: it is Anthropic artwork that this
project may not redistribute (see `NOTICE`).
