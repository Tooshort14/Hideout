#!/bin/bash
# The windows over the game, in the real app (Linux build) with a real window manager: they stay where you put them, and
# they keep off the app's own window while you use that. Needs Xvfb, openbox and xdotool.
set -u
cd "$(dirname "$0")/.."
export HIDEOUT_ALWAYS=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1
D=$(mktemp -d); export HIDEOUT_LOG="$D/UE_game.log" XDG_DATA_HOME="$D/share" XDG_CONFIG_HOME="$D/config"
# A night from just now: one from hours ago is over.
if [ -n "${1:-}" ]; then cp "$1" "$HIDEOUT_LOG"; else node tests/ui/make-night.mjs "$HIDEOUT_LOG"; fi
# A screen of its own, whatever others are there.
Xvfb -displayfd 3 -screen 0 1920x1080x24 3>"$D/screen" >/dev/null 2>&1 & X=$!
until [ -s "$D/screen" ]; do sleep .1; done
export DISPLAY=":$(cat "$D/screen")"
openbox >/dev/null 2>&1 & W=$!
sleep 1
./target/debug/hideout > "$D/out.txt" 2>&1 & A=$!
trap 'kill $A 2>/dev/null; sleep .5; kill -9 $A 2>/dev/null; kill $W $X 2>/dev/null; rm -rf "$D"' EXIT
bad=0
is() { if [ "$2" = "$3" ]; then echo "yes  $1"; else echo "NO   $1: $2, not $3"; bad=1; fi; }
over() { xdotool search --onlyvisible --name '^Hideout over the game$' 2>/dev/null | wc -l; }
at() { xdotool getwindowgeometry "$1" | awk '/Position/ {print $2}'; }
# left, top, width, height, and where its bottom is
box() { xdotool getwindowgeometry --shell "$1" 2>/dev/null | awk -F= '{v[$1] = $2} END {print v["X"], v["Y"], v["WIDTH"], v["HEIGHT"], v["Y"] + v["HEIGHT"]}'; }

for _ in $(seq 40); do [ "$(over)" -ge 1 ] && break; sleep .5; done
sleep 2
MAIN=$(xdotool search --onlyvisible --name '^Hideout$' | tail -1)
# Out of the way first: the small bar is what this is about.
xdotool windowminimize "$MAIN"; sleep 1.2
BAR=$(xdotool search --onlyvisible --name '^Hideout over the game$' | head -1)
is "the small bar shows" "$(over)" 1
import -window root out/shots/over-strip.png
HOME_=$(at "$BAR"); read -r X0 Y0 W0 H0 B0 <<< "$(box "$BAR")"
is "in its usual corner, the bottom left" "$X0 $B0" "18 1062"
# (No window is lower than 200 on this system, so the line is at the top of a bigger, see-through one. Not on Windows.)
Y=$((Y0 + 15))
kept() { tr -d ' \n' < "$(ls "$D"/share/*/settings.json 2>/dev/null || echo /dev/null)" | grep -o '"bar":{[^}]*' | grep -o '"at":[^t]*' | sed 's/,"$//'; }
# Windows shuffles windows around when a screen changes. That is not you moving it.
xdotool windowmove "$BAR" 900 300; sleep 2
is "moved by something else, it goes back" "$(at "$BAR")" "$HOME_"
is "and that isn't remembered" "$(kept)" ""

# Taken hold of with the mouse, with a pause on the way.
xdotool mousemove 60 $Y; sleep .2; xdotool mousedown 1; sleep .3
for i in $(seq 1 12); do xdotool mousemove $((60 + i * 30)) $((Y - i * 25)); sleep .03; done
sleep 1.2
for i in $(seq 13 20); do xdotool mousemove $((60 + i * 30)) $((Y - i * 25)); sleep .03; done
sleep .1; xdotool mouseup 1
seen=$(for _ in $(seq 140); do at "$BAR"; sleep .03; done | uniq | tr '\n' ' ')
to=$(at "$BAR")
is "dragged, it stays there without jumping back" "$seen" "$to "
is "it went along with the mouse" "$(echo "$to" | awk -F, '{print ($1 > 600 && $1 < 700 && $2 > 330 && $2 < 400) ? "yes" : $0}')" yes
is "and remembers the place" "$(kept)" "\"at\":[$to],\"size\":[$W0,$H0]"

# Its corner makes it bigger, words and all. The corner across from it, here the top left one, stays where it is.
read -r X1 Y1 W1 H1 B1 <<< "$(box "$BAR")"
GX=$((X1 + W1 - 5)); GY=$((Y1 + 28))
# (After a drag this system's web view misses the first press, so there's one that doesn't count.)
xdotool mousemove $GX $GY; sleep .2; xdotool click 1; sleep .4; import -window root out/shots/over-grip.png
xdotool mousedown 1; sleep .2
for i in $(seq 1 20); do xdotool mousemove $((GX + i * 10)) $((GY + i)); sleep .03; done
sleep .4; read -r X2 Y2 W2 H2 B2 <<< "$(box "$BAR")"
is "pulling its corner makes it bigger while you pull" "$([ "$W2" -gt $((W1 + 150)) ] && echo yes || echo "$W1, $W2")" yes
xdotool mouseup 1; sleep 1.2; read -r X3 Y3 W3 H3 B3 <<< "$(box "$BAR")"
is "and it stays that big" "$W3 $H3" "$W2 $H2"
is "with the corner across from it in its place" "$X3 $Y3" "$X1 $Y1"
import -window root out/shots/over-pulled.png
to=$(at "$BAR")
# What you change about it shows for a moment, wherever it is.
sleep 5

xdotool windowmap "$MAIN" windowactivate "$MAIN" 2>/dev/null; sleep .5
xdotool windowmove "$MAIN" 100 100; xdotool windowactivate --sync "$MAIN" 2>/dev/null; sleep 1.2
is "it keeps off Hideout's own window while you use that" "$(over)" 0
import -window root out/shots/over-main.png
xdotool windowminimize "$MAIN"; sleep 1.2
is "and is back when you go on playing" "$(over)" 1
is "at its place" "$(at "$BAR")" "$to"
xdotool windowmap "$MAIN" windowactivate "$MAIN" 2>/dev/null; sleep .5
xdotool windowmove "$MAIN" 1330 10; xdotool windowactivate --sync "$MAIN" 2>/dev/null; sleep 1.2
is "next to that window it just stays" "$(over)" 1
# Closing the app's window: a message says where it went. Its size is right from the first moment on. (Its place takes one
# more turn here, not on Windows: a window that never showed has no size on this system.)
xdotool windowactivate --sync "$MAIN" 2>/dev/null; sleep .3; xdotool key alt+F4
said() { for w in $(xdotool search --onlyvisible --name '^Hideout over the game$' 2>/dev/null); do [ "$w" = "$BAR" ] || xdotool getwindowgeometry --shell "$w" 2>/dev/null | awk -F= '/^(X|Y|WIDTH|HEIGHT)=/ {printf "%s ", $2}'; done; echo; }
seen=$(for _ in $(seq 70); do said; done | grep . | uniq)
import -window root out/shots/over-closed.png
is "a message says where the closed window went, at its size from the start" "$(echo "$seen" | awk '{print $3, $4}' | uniq | wc -l)" 1
is "in the middle, near the top" "$(echo "$seen" | tail -1 | awk '{c = $1 + $3 / 2; print (c > 950 && c < 970 && $2 == 90 && $3 > 300) ? "yes" : $0}')" yes
sleep 3
is "and goes again" "$(said | grep -c .)" 0
# Without the game: what you ask for in the app shows anyway, so nobody thinks a button is broken.
kill $A; sleep 1; kill -9 $A 2>/dev/null
CODE=${2:-samples/api/rosa.tob1}
if [ -f "$CODE" ]; then
  unset HIDEOUT_ALWAYS HIDEOUT_LOG
  export XDG_DATA_HOME="$D/share2"
  node tests/ui/make-desk.mjs "$CODE" "$XDG_DATA_HOME/app.hideout.companion" || bad=1
  ./target/debug/hideout > "$D/out2.txt" 2>&1 & A=$!
  MAIN=""; for _ in $(seq 40); do MAIN=$(xdotool search --onlyvisible --name '^Hideout$' 2>/dev/null | tail -1); [ -n "$MAIN" ] && break; sleep .5; done
  xdotool windowmove "$MAIN" 100 100; xdotool windowactivate --sync "$MAIN" 2>/dev/null; sleep 2.5
  is "with the game closed nothing shows by itself" "$(over)" 0
  # The page: Builds, and the first "Craft it".
  click() { xdotool mousemove --window "$MAIN" "$1" "$2"; sleep .15; xdotool click 1; }
  click 66 328; sleep 1.2; click 1186 365; sleep 1.8
  import -window root out/shots/over-craft-it.png
  is "Craft it shows the crafting window" "$(over)" 1
  xdotool windowminimize "$MAIN"; sleep 1.2
  is "it goes when you go do something else" "$(over)" 0
  xdotool windowmap "$MAIN" windowactivate "$MAIN" 2>/dev/null; sleep 1.5
  is "and is back with the app" "$(over)" 1
  # Farming, "Big": the mini window shows for a moment.
  click 66 112; sleep 1; click 1027 316; sleep 1.5
  import -window root out/shots/over-peek.png
  is "a change to the mini window shows it" "$(over)" 2
  sleep 7
  is "for a moment" "$(over)" 1
fi
[ $bad = 0 ] && echo "all good" || { echo FAILED; exit 1; }
