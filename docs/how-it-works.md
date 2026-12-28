# How Hideout works

For whoever wants to change something. What the app does for you is in the [read-me](../README.md).

## What it's for

A group of friends used a loot tracker, a build planner, a minigame helper and a price site next to each other. This is one app for all of it, made by one of them.

- Every part works before it ships. Broken is worse than missing.
- Easy to read: big text, plain words, a size for every window over the game.
- A new season comes as an update. Nobody installs anything again.
- It never says that something is done, right or complete when it can't know that.

## Rules it keeps

- It only reads: the game's log, the lists the game saves, and the picture of the game's window when a helper, the crafting window, your open bag or a key asks for it. Never the game's memory, never a click or a key press, never a change to one of the game's files.
- What leaves the PC: asking tlicompanion.com for prices, looking for a new version, and what the Friends page shows to your group, once you're in one. Nothing else.
- Prices come with their credit and link, and at most once every ten minutes.

## How it looks

Like the game's own windows, so nobody has to learn it: dark gray, gold for where you are, light blue for what you gained or have, red for what it cost, and things on cards with a price under them. All colors are at the top of `ui/src/style.css`. The pictures on the cards (`ui/src/things.tsx`) are our own, one for each kind of thing: the game's belong to its makers, so none of them is in this project or comes with the app. There a card's color only says what kind of thing it is, not how rare.

The real ones come from your own screen (`crates/engine/src/things.rs`). The log says when your bag is open and what's in which place. `crates/sight/src/bag.rs` finds the cards on the screen and works out which part of the bag that is, by how many digits the numbers have and whether the same digit looks the same everywhere. When it isn't sure it takes nothing. A picture is cut out of its card and kept in `hideout.db`, and a bigger one takes the place of a smaller one. They never leave the PC.

## The game's log

`TorchLight/Saved/Logs/UE_game.log`. It's off at every start of the game until somebody presses Enable Log (Esc, Other). `crates/core/src/log/reader.rs` turns it into events, `crates/core/src/track` counts them.

- `TLLua:`, `TLGame:`, `TLShipping:`, `TLNetBase:`, and socket messages as `TLNetGame: Display: [Game] ----Socket SendMessage STT----...`.
- The bag (`BagMgr@`, `ItemChange@`) is there as soon as the log is on. The socket messages, with prices and the gear you wear in them, come only after a login after that.
- A season has a number: season 14 is 1601. Another number at login means a new season, and everything starts over by itself: session, bag, prices, your gear.
- Areas: towns have `+checkType [MainCity]`, maps `[Mystic]`, the story has neither.
- Screens: `OpenFlow0! Switch = true NAME`, `OpenFlow5! OpenView NAME`, and `BackFlow0! Switch = true 2253_NAMECtrl` when one closes. When the game takes you to another area nothing says that they close. `ForgeV2` is the crafter; `BDReferenceEntry`, `BDReference` and `ViewPlayerBDReference` show somebody's build.
- A search in the trade house isn't in the log. A Price Check is (`XchgSearchPrice`).

`cargo run -p hideout-core --example readlog -- <log>` prints what Hideout understands from a log.

## Gear

- Another player's gear isn't in the log. Their item box is read off the screen by Windows' own reader, and every line is matched against the game's own list of about 7,800 lines (`HelpManualV2AffixData`), so a misread word gets corrected. A long box is put together while you scroll through it.
- Your own gear comes out of the log at login.
- The crafting window reads which piece is in the crafter, turns to theirs and ticks off what's on yours.
- What every weapon of a kind has is left out of copied builds.

## Prices, and sell or keep

- A price check in the game beats the shared price for a day and counts for nothing after two weeks. The newest one counts, yours or a friend's.
- What nobody has a price for can get one from you. It counts last of all: any real price goes over it, your friends don't get it, and a new season forgets it.
- A price that went up more than five times in a week is a mistake in the list, so that change isn't shown.
- Sell or keep goes by the same days of the season before. The rules were measured on season 14 (170 things, 6,901 prices). Something that lost 30% in two weeks goes on losing, three times out of four. Something that went up is a coin flip, so this season alone never says "keep". Whether a new season goes like the last one, nobody can measure yet.

## Which maps pay best

- Maps opened with the same things are one setup (`crates/core/src/track/setups.rs`): the map, its tier, and the compasses and probes it cost. How much resonance it took goes with the tier. Everything of this season counts, at today's prices, so setups from different weeks can be compared.
- Time is only the time inside. Lucky drops are told apart, or one of them would make its setup look the best. Under 20 maps a setup is never called the best, and neither is one with a cost nobody knows.
- In a group, the board gets a line for each setup you ran at least three times: how many maps, how long, what they cost and made. Everybody's app adds those up by itself.

## The minigames

- Vorax and Tartarus are read off the screen and solved by vorax-solver-rs and Warden, the Void Sea goes by the model of TLI Blessing Helper. Arcana and Mistville are clicked in by hand: there are no pictures we may use to teach a reader. "Save a picture of the board" collects them.
- A helper says nothing on a screen that was only half read.
- A new one is a file in `crates/boards`, then `Game` in its `lib.rs`.

## Windows over the game

- They keep off the app's own window while you use that. Only a place you dragged one to is remembered.
- On Windows they're shown and hidden by our own few lines (`crates/sight/src/windows/own.rs`), not by the window library: that one activates a window every time it shows it or changes how it takes clicks. So nothing in the app may call the library's `show`, `hide` or `set_ignore_cursor_events` on them.

## Friends

A Cloudflare Worker with a database, in `server`. It has room for 40 groups and 120 people, so it stays free. The app asks it every two minutes while the game is open. A day starts at six in the morning. Price checks go by the game's own number for the season, because every league has an auction house of its own. You can share your own gear or a build you follow. Which maps you run goes by the same number. Whoever starts a group can take people out and change the invite; if they leave, the longest-standing member takes over.

## When a season ends and a new one begins

1. Before the old one ends, because tlicompanion.com only has the season that's on: `python3 tools/seasons.py <hideout.db>` with the database of somebody who played it (`%LOCALAPPDATA%\app.hideout.companion`, with its `-wal`). That writes `data/seasons.json`, which everyone gets with the app.
2. The day the new season opens goes into `OPENED` in `crates/core/src/seasons.rs`. Without it, the app takes the day it first sees a new season number.
3. New item names: `python3 tools/make-data.py`. The app also reads the game's own list on each PC, and what the game writes about an item it sees for the first time.
4. Read the first log of the season with `readlog` and compare it with what happened in the game.

## A new version

The version is in `app/tauri.conf.json`, what's new in `docs/whats-new.md`. `tools/release.sh` builds and signs it and puts it on the branch `next`. There it waits until the project's owner says yes to it. Then `tools/release.sh publish <version>` gives it to everybody, or the button on GitHub does: Actions, Publish, Run workflow. The app looks for a new version every hour, and right away when you ask it to in Setup. It shows what's new and updates with one click. It only takes one that was signed with the project's key, which isn't in here.

The installer isn't signed with a Windows certificate, so Windows warns the first time.

## Left for later

- The board doesn't check that what the apps say about maps is true. It's for friends.
- Two friends who join at the same instant could get the same name.
- Starting together with Windows.
