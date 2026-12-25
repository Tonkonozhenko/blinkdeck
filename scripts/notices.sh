#!/usr/bin/env sh
# Regenerate THIRD-PARTY-NOTICES.txt from the licences of the Rust dependencies.
set -eu
cd "$(dirname "$0")/.."
out=THIRD-PARTY-NOTICES.txt
cargo about generate --locked --fail about.hbs > "$out.tmp"
mv "$out.tmp" "$out"
