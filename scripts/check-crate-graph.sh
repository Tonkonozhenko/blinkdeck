#!/usr/bin/env sh
# Keep the crates apart: `turzx` is a generic screen library, `claude-activity` knows none of our
# other crates, and only the crates that need a desktop connection use UI or windowing crates.
# Every workspace crate must be listed here; changing the table is a deliberate edit.
set -eu
cd "$(dirname "$0")/.."
metadata=$(cargo metadata --format-version 1 --locked --no-deps)
errors=$(printf "%s" "$metadata" | jq -r '
  # workspace crate -> workspace crates it may depend on
  { "claude-activity": [],
    "input-idle": [],
    "turzx": [],
    "claude-display-config": ["claude-activity"],
    "claude-turzx": ["claude-activity", "claude-display-config", "input-idle", "turzx"],
    "claude-ultrawide-core": ["claude-activity", "claude-display-config"],
    "claude-ultrawide": ["claude-activity", "claude-display-config", "claude-ultrawide-core", "input-idle"],
    "claude-external-display": ["claude-activity", "claude-display-config", "claude-turzx",
      "claude-ultrawide", "claude-ultrawide-core"] } as $allowed
  # UI and windowing crates, by name prefix -> crates that may use them
  | { "gpui": ["claude-ultrawide"],
      "wayland": ["claude-ultrawide", "input-idle"],
      "smithay": [], "winit": [], "wgpu": [] } as $ui
  # turzx: allowed normal (non-dev) external dependencies
  | ["ab_glyph", "log", "png", "rustybuzz", "serialport", "thiserror", "tiny-skia"] as $turzx_ext
  | [.packages[].name] as $ws
  | .packages[]
  | .name as $crate
  | if ($allowed | has($crate) | not) then
      "\($crate): not listed in scripts/check-crate-graph.sh"
    else
      # dev and build dependencies count too
      .dependencies[]
      | .name as $dep
      | if ($ws | index($dep)) then
          select(($allowed[$crate] | index($dep)) | not)
          | "\($crate): may not depend on workspace crate \($dep)"
        elif $crate == "turzx" and .kind != "dev" and ($turzx_ext | index($dep) | not) then
          "turzx: dependency \($dep) is not in the generic-library allowlist"
        else
          $ui | to_entries[]
          | select(.key as $p | $dep | startswith($p))
          | select(.value | index($crate) | not)
          | "\($crate): may not depend on \($dep), a UI or windowing crate"
        end
    end
')
if [ -n "$errors" ]; then
    printf '%s\n' "$errors" >&2
    exit 1
fi
