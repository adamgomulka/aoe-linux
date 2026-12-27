#!/bin/sh
# Print the licences of what goes into the game besides its own code: typefaces and Rust libraries.
set -eu
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
from=$(echo "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/)

echo "Clay & Crown contains the works below, under the licences that follow each of them."
for f in assets/fonts/*_OFL.txt; do
    printf '\n\n======== Typeface in %s\n\n' "$(basename "$f" _OFL.txt)"
    cat "$f"
done
cargo tree -p clay-and-crown -e normal --prefix none --locked --format '{p}|{l}' | sed 's/ (.*)//' | sort -u > "$work/list"
while IFS='|' read -r what licence; do
    name=${what% v*}-${what#* v}
    [ -d "$from$name" ] || continue
    # Where there is a choice, the short one. The same words are printed once for all that share them.
    files=$(find "$from$name" -maxdepth 1 -type f -iname '*mit*')
    [ -n "$files" ] || files=$(find "$from$name" -maxdepth 1 -type f \( -iname 'licen[sc]e*' -o -iname 'copying*' -o -iname 'unlicense*' -o -iname 'notice*' \))
    if [ -z "$files" ]; then
        echo "$name ($licence)" >> "$work/bare"
        continue
    fi
    echo "$files" | sort | while read -r f; do
        sum=$(cksum < "$f" | tr ' ' -)
        echo "$name ($licence)" >> "$work/$sum.names"
        cp "$f" "$work/$sum.text"
    done
done < "$work/list"
for f in "$work"/*.names; do
    printf '\n\n======== Rust libraries\n'
    cat "$f"
    echo
    cat "${f%.names}.text"
done
if [ -f "$work/bare" ]; then
    printf '\n\n======== Rust libraries that name their licence but bring no text of it\n'
    cat "$work/bare"
fi
