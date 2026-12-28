#!/bin/bash
# Opens the real app (Linux build) on a pretend screen with a pretend night, and takes a picture.
set -u
cd "$(dirname "$0")/.."
export DISPLAY=:78 HIDEOUT_ALWAYS=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1
D=$(mktemp -d); export HIDEOUT_LOG="$D/UE_game.log" XDG_DATA_HOME="$D/share" XDG_CONFIG_HOME="$D/config"
# A night from just now: one from hours ago is over.
if [ -n "${1:-}" ]; then cp "$1" "$HIDEOUT_LOG"; else node tests/ui/make-night.mjs "$HIDEOUT_LOG"; fi
Xvfb :78 -screen 0 1920x1080x24 >/dev/null 2>&1 & X=$!
sleep 1
xsetroot -solid '#3B4341' 2>/dev/null
./target/debug/hideout > "$D/out.txt" 2>&1 & A=$!
sleep "${2:-9}"
import -window root out/shots/app.png
# Anything else to do while it's open: tests/shell.sh night.log 9 "xdotool ..."
[ -n "${3:-}" ] && { eval "$3"; import -window root out/shots/app-after.png; }
xdotool search --name . getwindowname %@ 2>/dev/null | sort | uniq -c
kill $A; sleep 1; kill -9 $A 2>/dev/null; kill $X
grep -vE 'dconf|MESA|libEGL|Gtk|GLib' "$D/out.txt" | head -12
find "$D/share" -name '*.db' -o -name 'settings.json' | sed "s|$D||"
