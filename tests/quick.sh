#!/bin/bash
# The quick check: does it build, do the tests pass that need nothing special, and does every page still work. Under a
# minute once everything was built before. It runs by itself before Claude may finish (tools/before-done.mjs).
# It is less than tests/all.sh, and it isn't Windows: for that there's tests/windows.
set -u
cd "$(dirname "$0")/.."
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT

# Without one of these a part would go unchecked, so that counts as failed.
missing=()
for p in cargo node npm; do command -v $p >/dev/null || missing+=("$p"); done
if [ "$(uname)" = Linux ] && ! pkg-config --exists webkit2gtk-4.1 ayatana-appindicator3-0.1 librsvg-2.0; then
  missing+=("the app's libraries: apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libssl-dev")
fi
(cd tests/ui && node -e "require('playwright')" 2>/dev/null) || missing+=("Playwright, with its Chrome")
if [ ${#missing[@]} -gt 0 ]; then echo "Can't check, this is missing:"; printf '  %s\n' "${missing[@]}"; exit 1; fi
for d in ui server; do [ -d $d/node_modules ] || (cd $d && npm ci) > "$D/install" 2>&1 || { echo "NO   npm ci in $d"; tail -20 "$D/install"; exit 1; }; done

bad=0
# What belongs together runs at the same time. What failed is shown, the rest only by name.
start() { local n=$1; shift; ( timeout 900 "$@" > "$D/$n.out" 2>&1; echo $? > "$D/$n.code" ) & }
show() {
  wait
  for n in "$@"; do
    if [ "$(cat "$D/$n.code" 2>/dev/null)" = 0 ]; then echo "yes  $n"; continue; fi
    bad=1; echo "NO   $n"
    grep -vE '^ *(ok|✔|Compiling|Fresh|Running|Finished|Downloaded|Downloading) |^test .* ok$|^running |^$' "$D/$n.out" | tail -40
  done
}
start the-pages-build npm --prefix ui run build
start friends-board npm --prefix server test
start publishing node --test tests/publish.test.mjs
start before-done node --test tests/before-done.test.mjs
start rust cargo test -q --workspace
show the-pages-build friends-board publishing before-done rust
# Old pages or an old program would say nothing about this change.
if [ $bad = 0 ]; then start test-server cargo build -q -p hideout-devserver; show test-server; fi
if [ $bad = 0 ]; then start every-page node tests/ui/quick.mjs; show every-page; else echo "     every-page: not tried, because of the above"; fi
[ $bad = 0 ] && echo "The quick check is good." || { echo "The quick check FAILED."; exit 1; }
