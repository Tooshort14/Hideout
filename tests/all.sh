#!/bin/bash
# Every test there is, one after the other. Takes about ten minutes the first time. Needs what the tests themselves name:
# Playwright's Chrome, and Xvfb, openbox and xdotool.
set -u
cd "$(dirname "$0")/.."
bad=0
run() { local out; echo "== $1"; shift; out=$(timeout 900 "$@" 2>&1); [ $? = 0 ] || { bad=1; echo "$out" | grep -E "^error|NO |FAILED|panicked|not ok|Error" | head -20; }; echo "$out" | grep -E "^test result|^. (tests|pass|fail) |all good"; }
(cd ui && npm run build >/dev/null) || exit 1
run rust cargo test --workspace
run "the friends board" npm --prefix server test
run "publishing a version" node --test tests/publish.test.mjs
run "the check before finishing" node --test tests/before-done.test.mjs
cargo build -q -p hideout-devserver -p hideout || exit 1
for t in quick main-pages launch things bag prices maps builds minigames friends sizes contrast over-size; do run "$t" node "tests/ui/$t.mjs"; done
run "windows over the game" bash tests/over.sh
[ $bad = 0 ] && echo EVERYTHING GOOD || { echo SOMETHING FAILED; exit 1; }
