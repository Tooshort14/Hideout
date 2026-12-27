# Hideout

A Windows app for Torchlight: Infinite, made for a group of friends. Read `docs/how-it-works.md` before changing anything: it has the rules the app keeps, what the game's log looks like, and what to do when a season begins.

- **Test first.** A change starts with a test that fails for the right reason. `bash tests/all.sh` runs everything, in about ten minutes; the read-me says what it needs. Look at the pictures in `out/shots` after a change to a page.
- **Done means tried.** `bash tests/quick.sh` runs by itself before Claude finishes (`.claude/settings.json`). It sends a broken change back, and after three failed tries Claude has to stop and say what's wrong. Before saying that a change to the app works, use the skill `verify`: it tries the real app on Windows and shows pictures.
- **The app only reads.** Never the game's memory, never a click or a key press, never a change to one of its files.
- **It never says what it can't know.** Nothing is called complete, right or saved unless it is. A number it isn't sure of gets a word about it.
- **Words** are short and plain, the way friends talk. No jargon, no exclamation marks. What things are called in the game, they're called here.
- **Big enough to read**: at least 18 px, high contrast, and a sign or a word next to every color. `tests/ui/contrast.mjs` and `sizes.mjs` check it.
- **Nothing personal goes in here.** The project is public. Notes about anybody's PC, character or name stay out, and so does the key that updates are signed with.
- **A new version** goes on the branch `next` with `tools/release.sh`, after it was tried on a real PC. Publishing gives it to everybody, so ask the project's owner first: one yes is for one version. Then `tools/release.sh publish <version>`, or the owner presses Run workflow under Actions, Publish.
- **The friends board** in `server` runs on the owner's Cloudflare account. A change there reaches people the moment it's deployed, also those with an older app: keep old apps working.
