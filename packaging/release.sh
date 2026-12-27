#!/bin/sh
# Build what people download, into target/download: on a Mac an installer, on Linux an archive.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p target/download

if [ "$(uname -s)" = Darwin ]; then
    out=target/download/clay-and-crown-$version-macos-arm64.pkg
    PREFIX="$work/root" ./install.sh >/dev/null
    oldest=$(plutil -extract LSMinimumSystemVersion raw "$work/root/Clay & Crown.app/Contents/Info.plist")
    # Always into Applications, never over a copy that lies somewhere else.
    pkgbuild --quiet --analyze --root "$work/root" "$work/parts.plist"
    plutil -replace 0.BundleIsRelocatable -bool NO "$work/parts.plist"
    mkdir "$work/parts"
    pkgbuild --quiet --root "$work/root" --component-plist "$work/parts.plist" --install-location /Applications \
        --identifier io.github.adamgomulka.clay-and-crown --version "$version" "$work/parts/game.pkg"
    sed -e "s/VERSION/$version/" -e "s/MINIMUM/$oldest/" packaging/macos/Distribution.xml > "$work/Distribution.xml"
    productbuild --quiet --distribution "$work/Distribution.xml" --package-path "$work/parts" "$out"
else
    name=clay-and-crown-$version-linux-$(uname -m)
    out=target/download/$name.tar.gz
    cargo build --profile dist --locked
    mkdir -p "$work/$name/packaging"
    cp target/dist/clay-and-crown install.sh "$work/$name/"
    cp packaging/clay-and-crown.svg packaging/clay-and-crown.desktop "$work/$name/packaging/"
    sh packaging/licences.sh > "$work/$name/LICENCES.txt"
    tar -C "$work" --owner=0 --group=0 -czf "$out" "$name"
fi
ls -lh "$out"
