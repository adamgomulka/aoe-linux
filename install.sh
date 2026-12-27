#!/bin/sh
# Build the optimised game and add it to your applications.
#   ./install.sh            into ~/.local (no root needed)
#   PREFIX=/usr/local ./install.sh
#   ./install.sh --remove   take it out again; saves and settings stay
set -eu
cd "$(dirname "$0")"
prefix=${PREFIX:-$HOME/.local}
bin=$prefix/bin/clay-and-crown
entry=$prefix/share/applications/clay-and-crown.desktop
icon=$prefix/share/icons/hicolor/scalable/apps/clay-and-crown.svg

if [ "${1:-}" = --remove ]; then
    rm -f "$bin" "$entry" "$icon"
    echo "Removed Clay & Crown from $prefix."
    exit
fi
command -v cargo >/dev/null 2>&1 || PATH=$HOME/.cargo/bin:$PATH
command -v cargo >/dev/null 2>&1 || { echo "Rust is needed to build the game: https://rustup.rs" >&2; exit 1; }
cargo build --profile dist --locked
install -Dm755 target/dist/clay-and-crown "$bin"
install -Dm644 packaging/clay-and-crown.svg "$icon"
install -Dm644 packaging/clay-and-crown.desktop "$entry"
# The desktop may not search ~/.local/bin, so name the program in full.
sed -i "s|^Exec=.*|Exec=\"$bin\"|" "$entry"
echo "Installed. Start Clay & Crown from your applications, or run $bin"
