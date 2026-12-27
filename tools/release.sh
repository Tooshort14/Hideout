#!/bin/bash
# A new version for everybody who has the app: the one in app/tauri.conf.json, with what's new from docs/whats-new.md.
#
#   KEY=<file with the project's private key> tools/release.sh build
#   tools/release.sh publish
#
# `build` makes out/Hideout-setup.exe and out/latest.json. Install that one on a real PC and look at it, then `publish`
# puts the same file on GitHub. Every app that's open finds it within three hours. `publish` needs `gh`, signed in.
set -euo pipefail
cd "$(dirname "$0")/.."
place=https://github.com/Tooshort14/Hideout
version=$(python3 -I -c "import json; print(json.load(open('app/tauri.conf.json'))['version'])")
# The first line says which version it's about. The rest is what people read.
[ "$(head -1 docs/whats-new.md)" = "# $version" ] || { echo "docs/whats-new.md isn't about $version yet"; exit 1; }
new=$(tail -n +2 docs/whats-new.md | tr '\n' ' ' | sed 's/  */ /g; s/^ //; s/ $//')

case ${1:-} in
  build)
    : "${KEY:?the file with the private key}"
    export HIDEOUT_FRIENDS=https://hideout-friends.familychristmas.workers.dev
    export HIDEOUT_UPDATES=$place/releases/latest/download/latest.json
    export HIDEOUT_UPDATE_KEY; HIDEOUT_UPDATE_KEY=$(cat app/update.pub)
    export VITE_SOURCE=$place DOWNLOADS=$place/releases/download/v$version NOTES=$new
    export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD=; TAURI_SIGNING_PRIVATE_KEY=$(cat "$KEY")
    bash tools/build-windows.sh
    ;;
  publish)
    grep -q "\"version\": \"$version\"" out/latest.json || { echo "out/latest.json isn't version $version"; exit 1; }
    git fetch -q "$place" main
    [ "$(git rev-parse HEAD)" = "$(git rev-parse FETCH_HEAD)" ] || { echo "Push main first: the source of a version has to be there with it."; exit 1; }
    gh release create "v$version" out/Hideout-setup.exe out/latest.json --repo "${place#https://github.com/}" --target "$(git rev-parse HEAD)" --title "Hideout $version" --notes "$new"
    ;;
  *) sed -n '2,8p' "$0"; exit 1 ;;
esac
