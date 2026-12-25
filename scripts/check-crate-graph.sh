#!/usr/bin/env sh
# Keep UI and windowing out of all crates but the app, and claude-activity free of our other
# crates, so that other programs can use it (design decisions 2 and 3).
# Every workspace crate must be listed here; changing the table is a deliberate edit.
set -eu
cd "$(dirname "$0")/.."
metadata=$(cargo metadata --format-version 1 --locked --no-deps)
errors=$(printf "%s" "$metadata" | jq -r '
  # workspace crate -> workspace crates it may depend on
  { "claude-activity": [],
    "claude-ultrawide-core": ["claude-activity"],
    "claude-ultrawide": ["claude-activity", "claude-ultrawide-core"] } as $allowed
  # external crates that only the app may use, by name prefix
  | ["gpui", "wayland", "smithay", "winit", "wgpu"] as $ui
  | [.packages[].name] as $ws
  | .packages[]
  | .name as $crate
  | if ($allowed | has($crate) | not) then
      "\($crate): not listed in scripts/check-crate-graph.sh"
    else
      # dev and build dependencies count too
      .dependencies[].name as $dep
      | if ($ws | index($dep)) then
          select(($allowed[$crate] | index($dep)) | not)
          | "\($crate): may not depend on workspace crate \($dep)"
        else
          select($crate != "claude-ultrawide" and any($ui[]; . as $p | $dep | startswith($p)))
          | "\($crate): may not depend on \($dep), UI and windowing belong to claude-ultrawide"
        end
    end
')
if [ -n "$errors" ]; then
    printf '%s\n' "$errors" >&2
    exit 1
fi
