#!/bin/sh
# Build the optimised game, unless it came built, and add it to your applications.
#   ./install.sh            into ~/.local, or on a Mac into ~/Applications (no root needed)
#   PREFIX=/usr/local ./install.sh
#   PREFIX=/Applications ./install.sh          on a Mac, for everyone who uses it
#   ./install.sh --remove   take it out again; saves and settings stay
set -eu
cd "$(dirname "$0")"
system=$(uname -s)
if [ "$system" = Darwin ]; then
    prefix=${PREFIX:-$HOME/Applications}
    app="$prefix/Clay & Crown.app"
else
    prefix=${PREFIX:-$HOME/.local}
    bin=$prefix/bin/clay-and-crown
    entry=$prefix/share/applications/clay-and-crown.desktop
    icon=$prefix/share/icons/hicolor/scalable/apps/clay-and-crown.svg
fi

if [ "${1:-}" = --remove ]; then
    if [ "$system" = Darwin ]; then rm -rf "$app"; else rm -f "$bin" "$entry" "$icon"; fi
    echo "Removed Clay & Crown from $prefix."
    exit
fi
# What people download brings the program along; the source has to be built.
built=clay-and-crown
if [ ! -f "$built" ]; then
    command -v cargo >/dev/null 2>&1 || PATH=$HOME/.cargo/bin:$PATH
    command -v cargo >/dev/null 2>&1 || { echo "Rust is needed to build the game: https://rustup.rs" >&2; exit 1; }
    cargo build --profile dist --locked
    built=target/dist/clay-and-crown
fi

if [ "$system" = Darwin ]; then
    # The oldest system Rust builds for, unless a newer one is asked for.
    oldest=${MACOSX_DEPLOYMENT_TARGET:-$(rustc --print deployment-target | sed 's/.*=//')}
    version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
    # Put it together to one side, so that a failure leaves an older one as it was.
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    new="$work/Clay & Crown.app/Contents"
    mkdir -p "$new/MacOS" "$new/Resources" "$work/AppIcon.iconset"
    # Menus and Activity Monitor show the name of the file.
    cp "$built" "$new/MacOS/Clay & Crown"
    sed -e "s/VERSION/$version/" -e "s/MINIMUM/$oldest/" packaging/macos/Info.plist > "$new/Info.plist"
    for n in 16 32 128 256 512; do
        sips -s format png -z $n $n packaging/macos/icon.svg --out "$work/AppIcon.iconset/icon_${n}x$n.png" >/dev/null
        sips -s format png -z $((n * 2)) $((n * 2)) packaging/macos/icon.svg --out "$work/AppIcon.iconset/icon_${n}x$n@2x.png" >/dev/null
    done
    iconutil -c icns -o "$new/Resources/AppIcon.icns" "$work/AppIcon.iconset"
    sh packaging/licences.sh > "$new/Resources/Licences.txt"
    # Signed for this Mac only: enough to run here, and for the system to know it again.
    codesign --force --sign - "$work/Clay & Crown.app"
    mkdir -p "$prefix"
    rm -rf "$app"
    mv "$work/Clay & Crown.app" "$app"
    echo "Installed. Start Clay & Crown from $prefix or with Spotlight."
    exit
fi
install -Dm755 "$built" "$bin"
install -Dm644 packaging/clay-and-crown.svg "$icon"
install -Dm644 packaging/clay-and-crown.desktop "$entry"
# The desktop may not search ~/.local/bin, so name the program in full.
sed -i "s|^Exec=.*|Exec=\"$bin\"|" "$entry"
echo "Installed. Start Clay & Crown from your applications, or run $bin"
