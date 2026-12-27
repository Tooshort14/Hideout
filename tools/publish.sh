#!/bin/bash
# Gives everybody the version in this folder (the branch "next"): tools/publish.sh <folder>. This is what "Run workflow"
# does, on GitHub's machine. It uses only what's there already: installing something fails on some of them.
set -euo pipefail
cd "$(dirname "$0")/.."
from=$1
version=$(jq -r .version "$from/latest.json")
if gh release view "v$version" > /dev/null 2>&1; then echo "::notice::Version $version is out already. Nothing to do."; exit 0; fi
node tools/signed.mjs "$from/Hideout-setup.exe" "$from/latest.json" app/update.pub
gh release create "v$version" "$from/Hideout-setup.exe" "$from/latest.json" --target "$(cat "$from/source")" --title "Hideout $version" --notes-file "$from/whats-new.md" --latest
