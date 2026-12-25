#!/usr/bin/env sh
# Regenerate THIRD-PARTY-NOTICES.txt: Rust dependency licences (cargo-about) followed by the
# licences of the fonts and icons embedded in the binary.
set -eu
cd "$(dirname "$0")/.."
out=THIRD-PARTY-NOTICES.txt
cargo about generate --locked --fail about.hbs > "$out.tmp"

# section <title> <licence file> <embedded files>...
section() {
    title=$1 licence=$2
    shift 2
    {
        printf '\n================================================================================\n'
        printf '%s\n\nEmbedded files:' "$title"
        for f in "$@"; do printf ' %s' "$(basename "$f")"; done
        printf '\n\n'
        cat "$licence"
    } >> "$out.tmp"
}

fonts=crates/display-turzx/assets/fonts
for f in "$fonts"/*-OFL.txt; do
    family=$(basename "$f" -OFL.txt)
    section "SIL Open Font License 1.1: $family font" "$f" "$fonts/$family"-*.ttf
done
assets=crates/display-ultrawide/assets
section "SIL Open Font License 1.1: Sofia Sans font" "$assets/fonts/OFL.txt" "$assets"/fonts/*.ttf
section "ISC and MIT Licences: Lucide icons" "$assets/icons/LICENSE" "$assets"/icons/*.svg
mv "$out.tmp" "$out"
