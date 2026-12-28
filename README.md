# Hideout

One app for Torchlight: Infinite, made by a player for friends. It counts your loot, knows what your bag is worth, puts the gear you're copying next to the crafter, helps in the minigames, and keeps score for your group.

![The Farming page: what every map made, after its costs](docs/pictures/farming.png)

## Get it

**[Download Hideout for Windows](https://github.com/Tooshort14/Hideout/releases/latest/download/Hideout-setup.exe)** and open it.

Windows may say "Windows protected your PC", because the app isn't signed with a paid certificate. Click **More info**, then **Run anyway**.

Then Hideout takes you through three steps: it finds the game, you press **Enable Log** in the game's settings, and you log in again. That's all. When there's a new version, it says so and updates with one click.

## What it does

**Farming.** What every map made after its costs, and what an hour is worth, with and without the lucky drops. A thin line over the game counts along.

**Maps.** Which maps pay best with which compasses, from your own maps and your friends'.

![The Maps page: what each setup makes in a map and in a minute](docs/pictures/maps.png)

**Bag.** What everything is worth after the tax, and what's better sold now, going by how prices went last season.

![The Bag page: a card for everything, with what it's worth and whether to sell it](docs/pictures/bag.png)

![One item: what it cost last season, what it costs now, and whether to sell it](docs/pictures/price.png)

**Prices.** Every price there is, by kind, and what's going up or down. Something nobody has a price for can get one from you.

![The Prices page: every price, what you get after the tax, and how it went this week](docs/pictures/prices.png)

**Builds.** Copy a build out of the game by pointing at its gear. When you open the crafter, their piece is next to it, with the lines you still need.

<img src="docs/pictures/crafting.png" width="360" alt="The window next to the crafter: their amulet, the lines you still need and the ones you have">

**Minigames.** Advice for Vorax, Tartarus, the Void Sea, Arcana and Mistville.

**Friends.** Who made how much this week, who's playing, and builds you can copy from each other. A price one of you checks in the game counts for all of you, which helps most in a season's first days, when nobody has prices yet. Somebody starts a group and sends the others an invite.

## What it does to the game

Nothing. It reads the game's own log, the lists the game saves, and the picture of the game's window when a helper, the crafting window or your open bag needs it. From your bag it takes the pictures of your things, and they stay on your PC. It never clicks or types, and never changes one of the game's files.

XD, who make the game, haven't approved it. They've said that loot calculators are fine, but nothing about programs that read the screen. Those parts can be turned off.

What leaves your PC: it asks tlicompanion.com for prices, looks here for new versions, and once you're in a group, it tells your friends what the Friends page shows. There's no account and nothing else is sent.

## Something's wrong?

In Hideout: Setup, **It's stuck, help me**, **Copy what Hideout sees**. Send that to whoever gave you the app, or put it in [an issue](https://github.com/Tooshort14/Hideout/issues).

## For programmers

| Folder | What's in it |
|---|---|
| `crates/core` | The game's log, counting loot and maps, prices, builds, storage |
| `crates/boards` | The minigame helpers |
| `crates/sight` | Finding the game's window, its picture, and the text in it |
| `crates/engine` | Everything the app does, behind one `call` and a stream of news |
| `crates/devserver` | The same engine in a browser with a pretend game, for trying and testing |
| `app` | The Windows app: windows, tray, keys, updates (Tauri) |
| `ui` | The pages (Preact) |
| `server` | The friends board (a Cloudflare Worker) |
| `vendor` | The Vorax and Tartarus solvers, by others |
| `data` | Item names, last season's prices, and the licences of every part |

How it works, and what to do when a new season comes: [docs/how-it-works.md](docs/how-it-works.md).

Trying it, with a pretend game in a browser:

```
cd ui && npm install && npm run build && cd ..
cargo run -p hideout-devserver -- /tmp/hideout 4599
```

Then open http://127.0.0.1:4599. `tests/ui/make-night.mjs` plays a pretend night into it.

Testing it:

```
(cd ui && npm install) && (cd server && npm install)
bash tests/all.sh
```

That's all of them: the Rust ones, the friends board, the pages in a browser, and the real app with its windows over a pretend game. On top of Rust and Node they need Playwright's Chrome, Xvfb, openbox, xdotool and a log from `tests/ui/make-night.mjs`. Some need pictures and lists from the game that aren't part of this project (a folder `samples`); the Rust ones skip themselves without them.

`bash tests/quick.sh` is the short one, under a minute once everything was built, and needs no `samples`. Claude can't finish while it fails. On a push to a branch `claude/...`, GitHub also installs the app on a Windows PC, clicks through it next to a pretend game and takes pictures: `node tools/try-on-windows.mjs` fetches them.

Building the installer, on Linux: `tools/build-windows.sh`. What it needs is explained at its top.

## Licence

GPL-3.0, see [LICENSE](LICENSE). Hideout has parts in it by others: vorax-solver-rs (DinoRaos, tidewarden, Moebing; MIT), Warden (arcasti; GPL-3.0), TLI Blessing Helper (Apheliops; GPL-3.0), SmartTorch (lauhinsnsd-dotcom; MIT), tli-tracker (ArtemNA; MIT), and game data and prices from [tlicompanion.com](https://tlicompanion.com). All of it is listed in `data/licences.txt` and on the app's Credits page.

Torchlight: Infinite and everything in it belongs to XD. This is a fan project and has nothing to do with them.
