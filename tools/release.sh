#!/bin/bash
# A new version for everybody who has the app: the one in app/tauri.conf.json, with what's new from docs/whats-new.md.
#
#   KEY=<file with the project's private key> tools/release.sh build
#   tools/release.sh note
#   tools/release.sh next
#   tools/release.sh publish <version>
#
# `note` says what people will read. `build` makes out/Hideout-setup.exe and out/latest.json. Install that one on a real PC and look at it. `next` puts the
# same file on the branch "next", where it waits. `publish` gives it to everybody, within an hour: only after the project's
# owner said yes to that very version. It's the same as pressing Run workflow on GitHub, under Actions, Publish.
set -euo pipefail
cd "$(dirname "$0")/.."
place=https://github.com/Tooshort14/Hideout
version=$(python3 -I -c "import json; print(json.load(open('app/tauri.conf.json'))['version'])")
# The first line says which version it's about. What follows, up to an older version, is what people read.
[ "$(head -1 docs/whats-new.md)" = "# $version" ] || { echo "docs/whats-new.md isn't about $version yet"; exit 1; }
new=$(awk 'NR > 1 && /^# /{exit} NR > 1' docs/whats-new.md | tr '\n' ' ' | sed 's/  */ /g; s/^ //; s/ $//')

case ${1:-} in
  note) echo "$new" ;;
  build)
    : "${KEY:?the file with the private key}"
    export HIDEOUT_FRIENDS=https://hideout-friends.familychristmas.workers.dev
    export HIDEOUT_UPDATES=$place/releases/latest/download/latest.json
    export HIDEOUT_UPDATE_KEY; HIDEOUT_UPDATE_KEY=$(cat app/update.pub)
    export VITE_SOURCE=$place DOWNLOADS=$place/releases/download/v$version NOTES=$new
    export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD=; TAURI_SIGNING_PRIVATE_KEY=$(cat "$KEY")
    bash tools/build-windows.sh
    ;;
  next)
    grep -q "\"version\": \"$version\"" out/latest.json || { echo "out/latest.json isn't version $version"; exit 1; }
    node tools/signed.mjs out/Hideout-setup.exe out/latest.json app/update.pub
    git fetch -q "$place" main
    source=$(git rev-parse HEAD)
    [ "$source" = "$(git rev-parse FETCH_HEAD)" ] || { echo "Push main first: the source of a version has to be there with it."; exit 1; }
    dir=$(mktemp -d); trap 'rm -rf "$dir"' EXIT
    cp out/Hideout-setup.exe out/latest.json "$dir"
    echo "$source" > "$dir/source"
    echo "$new" > "$dir/whats-new.md"
    # One commit and nothing before it: the versions that are out are on the releases page.
    git -C "$dir" init -q -b next
    git -C "$dir" add -A
    git -C "$dir" -c user.name="$(git config user.name)" -c user.email="$(git config user.email)" commit -q -m "Hideout $version"
    git -C "$dir" push -q --force "$place" next
    echo "Hideout $version waits for its owner: $place/actions/workflows/publish.yml"
    ;;
  publish)
    [ -n "${2:-}" ] || { echo "Which version did the owner say yes to? tools/release.sh publish <version>"; exit 1; }
    api=repos/${place#https://github.com/}
    waits=$(gh api -H 'Accept: application/vnd.github.raw' "$api/contents/latest.json?ref=next" --jq .version)
    [ "$waits" = "$2" ] || { echo "$waits waits there, not $2"; exit 1; }
    last() { gh api "$api/actions/workflows/publish.yml/runs?per_page=1" --jq '.workflow_runs[0] | "\(.id) \(.status) \(.conclusion)"'; }
    before=$(last | cut -d' ' -f1)
    gh api -X POST "$api/actions/workflows/publish.yml/dispatches" -f ref=main
    for _ in {1..60}; do
      sleep "${PAUSE:-5}"
      read -r id state result < <(last)
      [ "$id" != "$before" ] && [ "$state" = completed ] && break
    done
    [ "$id" != "$before" ] && [ "$result" = success ] && [ "$(gh api "$api/releases/latest" --jq .tag_name)" = "v$2" ] || { echo "It isn't out. What happened: $place/actions/workflows/publish.yml"; exit 1; }
    echo "Hideout $2 is out."
    ;;
  *) sed -n '2,10p' "$0"; exit 1 ;;
esac
