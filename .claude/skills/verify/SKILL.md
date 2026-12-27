---
name: verify
description: Tries a change in the real Hideout on real Windows and shows pictures of it. Use before saying that a change to the app, its pages, its windows over the game or its installer works or is done, and when asked to verify, try or show a change.
---

# Verify

Tests on Linux can't show that the app works on Windows. This installs the real app on one of GitHub's Windows PCs, next to a pretend game, clicks through it and takes pictures.

1. **Look at what changed**: `git diff origin/main...HEAD`, and what isn't committed yet. List what somebody would see or click differently.
2. **Make sure the walk clicks it.** `tests/ui/walk.mjs` goes through every page. If it doesn't click what changed, add that: the click, what has to happen after it, and `shot('a-name')` with the change in view. What only exists on Windows (windows over the game, the tray, the installer) goes in `tests/windows/try.mjs`.
3. **Quick check**: `bash tests/quick.sh`. Fix what it finds first.
4. **Commit and push** to the session's `claude/...` branch. Pushing starts the workflow "Try on Windows". If only files changed that don't start it, there's nothing new to try.
5. **Wait for it**, in the background, about ten minutes: `node tools/try-on-windows.mjs`. It only ends well if this very commit was tried and all was good.
6. **Look at every picture yourself** in `out/windows`, with Read. A green run with a wrong picture has failed. Something cut off, empty, overlapping or not what was asked for: fix it and start again at 3.
7. **Show the pictures** of what changed, with SendUserFile, and one of the whole screen. Say in a few short sentences what was clicked and what happened.

## Say what wasn't tried

- The game there is a colored window with a pretend log. Reading the real game's screen (gear, crafter, minigames) isn't tried.
- The friends board and updates are off in this build, on purpose: it must not touch the real ones.
- Never say "it works on Windows" about something no picture or line of the run shows. If the run failed or couldn't start, say that first.

This publishes nothing. It doesn't replace trying a version on a real PC before `tools/release.sh next`, or the owner's yes.
