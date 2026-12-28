//! Hideout without its windows: follows the game's log, keeps the numbers, and answers what the pages ask.
//!
//! The app and the test server both talk to it the same way: `call("farm.pause", {...})` for anything you do, and a
//! listener that gets the fresh state of a topic whenever it changes.

mod builds;
mod friends;
mod minigames;
mod names;
mod net;
mod own;
mod seasons;
mod settings;
mod things;
mod views;

pub use builds::{read_box, Reading};
pub use settings::Settings;

use hideout_core::items::Items;
use hideout_core::log::{EventKind, Mark, Reader, Tail};
use hideout_core::prices::{PriceBook, Shared};
use hideout_core::store::Store;
use hideout_core::track::Tracker;
use hideout_sight::Pc;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PRICE_EVERY_MS: i64 = 10 * 60_000;
const SAVE_EVERY_MS: i64 = 3_000;
const LOOK_EVERY_MS: i64 = 3_000;
/// How long a short message is still worth showing.
const SAID_MS: i64 = 3_000;
/// How often the numbers go out while something is happening.
const TELL_EVERY_MS: i64 = 400;

pub struct Config {
    /// Where Hideout keeps its own files.
    pub data: PathBuf,
    pub pc: Arc<dyn Pc>,
    /// The shared price list. None keeps Hideout offline.
    pub prices_url: Option<String>,
    /// The friends board. None: it isn't online yet.
    pub friends_url: Option<String>,
    pub version: String,
}

type Listener = Box<dyn Fn(&str, &Value) + Send + Sync>;

pub struct Engine {
    pub(crate) state: Mutex<State>,
    pub(crate) config: Config,
    listeners: Mutex<Vec<Listener>>,
    /// The last short message, for a window that opened just after it.
    said: Mutex<(i64, Value)>,
    pub(crate) games: Mutex<minigames::Games>,
    /// Held while the friends board is asked for something: one thing at a time, in the order you did them.
    pub(crate) asking: Mutex<()>,
    /// What the windows were last told about the minigame helpers.
    pub(crate) game_view: minigames::View,
    stop: AtomicBool,
}

pub(crate) struct State {
    settings: Settings,
    store: Store,
    items: Items,
    tracker: Tracker,
    reader: Reader,
    tail: Option<Tail>,
    log_path: Option<PathBuf>,
    /// When the game last wrote to its log.
    written: Option<i64>,
    window: bool,
    /// It started with the whole screen to itself: no window of ours can show over that.
    fullscreen: bool,
    /// When we last looked for the game itself: its window and its log.
    looked: i64,
    closing: bool,
    /// The game's screens that are open, the newest last.
    screens: Vec<String>,
    /// New lines of the log that Vorax's helper goes by.
    vorax_lines: Vec<String>,
    prices: PriceBook,
    price_error: Option<String>,
    /// When the price site was asked for the names of everything.
    names_asked: i64,
    seasons: seasons::Seasons,
    builds: builds::Builds,
    friends: friends::Friends,
    things: things::Things,
    version: String,
    dirty: BTreeSet<&'static str>,
    told: i64,
    saved: i64,
    unsaved: bool,
    /// What the pages were last told about the game, to notice changes that come with time alone.
    last_status: Value,
    /// It worked at least once on this PC, so you know the three steps.
    ready: bool,
}

/// Where we were, kept together so the count and the place in the log always match.
#[derive(Serialize, Deserialize)]
struct Now {
    tracker: Tracker,
    mark: Mark,
    path: PathBuf,
    #[serde(default)]
    fullscreen: bool,
    /// The game's screens that are open.
    #[serde(default)]
    screens: Vec<String>,
}

/// How far our clock is ahead of the PC's: for trying out a day that's still to come.
static AHEAD: AtomicI64 = AtomicI64::new(0);

pub fn clock() -> i64 {
    ms(SystemTime::now())
}

/// From now on it's this time.
pub fn set_clock(now: i64) {
    AHEAD.fetch_add(now - clock(), Ordering::Relaxed);
}

/// Whether this much time has gone by. A moment that is still to come was noted before the PC's clock was set back:
/// waiting for it could take hours.
pub(crate) fn past(then: i64, now: i64, wait: i64) -> bool {
    !(0..wait).contains(&(now - then))
}

fn ms(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) + AHEAD.load(Ordering::Relaxed)
}

/// Notes something that went badly wrong, for the report a friend can send. Only the last ones are kept.
pub fn note_problem(data: &std::path::Path, what: &str) {
    let file = data.join("problems.txt");
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let line = format!("{} {}", hideout_core::log::time::write_stamp(clock()), what.split_whitespace().collect::<Vec<_>>().join(" "));
    let mut lines: Vec<&str> = before.lines().rev().take(19).collect();
    lines.reverse();
    lines.push(&line);
    let _ = std::fs::create_dir_all(data).and_then(|_| std::fs::write(file, lines.join("\n") + "\n"));
}

impl Engine {
    /// Loads everything and gets ready, without starting to follow anything yet.
    pub fn new(config: Config) -> Result<Arc<Engine>, String> {
        std::fs::create_dir_all(&config.data).map_err(|e| format!("Couldn't make Hideout's folder: {e}"))?;
        let store = Store::open(&config.data.join("hideout.db"))?;
        let settings = Settings::load(&config.data.join("settings.json"));
        let mut items = Items::built_in();
        for (id, item) in names::learned(&store) {
            items.learn(id, item);
        }
        let mut prices: PriceBook = store.kept("prices").unwrap_or_default();
        learn_names(&mut items, &prices);
        (prices.now, prices.swaps) = (clock(), items.swaps());
        let now: Option<Now> = store.kept("now");
        let fullscreen = now.as_ref().is_some_and(|n| n.fullscreen);
        let (tracker, place) = now.map_or_else(|| (Tracker::default(), None), |n| (n.tracker, Some((n.path, n.mark, n.screens))));
        let builds = builds::Builds::load(&store);
        let friends = friends::Friends::load(&store, config.friends_url.clone());
        let seasons = seasons::Seasons::load(&store);
        let things = things::Things::load(&store);
        let ready = store.kept("ready").unwrap_or(false) || (tracker.bag.sorted() && store.keep("ready", &true).is_ok());
        let names_asked = store.kept("names-asked").unwrap_or(0);
        let mut state = State {
            settings,
            store,
            builds,
            friends,
            things,
            items,
            tracker,
            reader: Reader::new(),
            tail: None,
            log_path: None,
            written: None,
            window: false,
            fullscreen,
            looked: 0,
            closing: false,
            screens: Vec::new(),
            vorax_lines: Vec::new(),
            prices,
            price_error: None,
            names_asked,
            seasons,
            version: config.version.clone(),
            dirty: BTreeSet::new(),
            told: 0,
            saved: 0,
            unsaved: false,
            last_status: Value::Null,
            ready,
        };
        state.turn_season(clock());
        state.friends_prices();
        state.find_log(config.pc.as_ref());
        if let (Some((path, mark, screens)), Some(now)) = (place, &state.log_path) {
            if path == *now {
                state.tail = Some(Tail::new(path, mark));
                // Everything it says from there on is about where it was.
                state.reader = Reader::going_on(state.tracker.talking, state.tracker.whole);
                screens.iter().for_each(|name| state.screen(name, true));
                state.screens = screens;
            }
        }
        let games = Mutex::new(minigames::Games::load(&state));
        let game_view = Mutex::new(json!({ "shown": false }));
        Ok(Arc::new(Engine { state: Mutex::new(state), config, listeners: Mutex::new(Vec::new()), said: Mutex::default(), asking: Mutex::default(), games, game_view, stop: AtomicBool::new(false) }))
    }

    /// Starts following the log and the prices.
    pub fn start(self: &Arc<Self>) {
        let me = Arc::clone(self);
        spawn("log", move || {
            while !me.stop.load(Ordering::Relaxed) {
                if turn(|| me.step()) != Some(true) {
                    std::thread::sleep(Duration::from_millis(250));
                }
            }
        });
        let me = Arc::clone(self);
        spawn("minigames", move || {
            while !me.stop.load(Ordering::Relaxed) {
                let wait = turn(|| me.games_step()).unwrap_or(Duration::from_secs(2));
                std::thread::sleep(wait);
            }
        });
        let me = Arc::clone(self);
        spawn("gear", move || {
            let mut pointing = builds::Pointing::default();
            while !me.stop.load(Ordering::Relaxed) {
                let wait = turn(|| me.gear_step(&mut pointing)).unwrap_or(Duration::from_secs(2));
                std::thread::sleep(wait);
            }
        });
        let me = Arc::clone(self);
        spawn("crafter", move || {
            let mut still = minigames::Still::default();
            while !me.stop.load(Ordering::Relaxed) {
                let wait = turn(|| me.bench_step(&mut still)).unwrap_or(Duration::from_secs(2));
                std::thread::sleep(wait);
            }
        });
        let me = Arc::clone(self);
        spawn("pictures", move || {
            let mut still = minigames::Still::default();
            while !me.stop.load(Ordering::Relaxed) {
                let wait = turn(|| me.things_step(&mut still)).unwrap_or(Duration::from_secs(2));
                std::thread::sleep(wait);
            }
        });
        let me = Arc::clone(self);
        spawn("friends", move || {
            while !me.stop.load(Ordering::Relaxed) {
                turn(|| me.friends_step());
                std::thread::sleep(Duration::from_secs(3));
            }
        });
        let me = Arc::clone(self);
        spawn("seasons", move || {
            // The price list comes first.
            let mut wait = Duration::from_secs(3);
            loop {
                let until = std::time::Instant::now() + wait;
                while std::time::Instant::now() < until {
                    if me.stop.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(250).min(wait));
                }
                wait = turn(|| me.seasons_step()).unwrap_or(Duration::from_secs(600));
            }
        });
        let me = Arc::clone(self);
        spawn("prices", move || {
            while !me.stop.load(Ordering::Relaxed) {
                let due = me.state.lock().prices_due(clock());
                if due {
                    let _ = turn(|| me.refresh_prices());
                }
                // After a failure, try again a bit sooner than the usual ten minutes.
                for _ in 0..60 {
                    if me.stop.load(Ordering::Relaxed) {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        });
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.state.lock().save();
    }

    pub fn listen(&self, f: impl Fn(&str, &Value) + Send + Sync + 'static) {
        self.listeners.lock().push(Box::new(f));
    }

    pub(crate) fn tell(&self, topic: &str, value: &Value) {
        if topic == "say" {
            *self.said.lock() = (clock(), value.clone());
        }
        for l in self.listeners.lock().iter() {
            l(topic, value);
        }
    }

    /// Reads what's new in the log once. True when there is more to read right away.
    pub fn step(&self) -> bool {
        let now = clock();
        let (more, news) = {
            let mut s = self.state.lock();
            let more = s.follow(self.config.pc.as_ref());
            s.prices.now = now;
            let news = if more { Vec::new() } else { s.news(now) };
            if s.unsaved && past(s.saved, now, SAVE_EVERY_MS) && !more {
                s.save();
            }
            (more, news)
        };
        for (topic, value) in news {
            self.tell(topic, &value);
        }
        more
    }

    pub fn refresh_prices(&self) -> Result<(), String> {
        let Some(url) = &self.config.prices_url else { return Err("Prices are switched off here.".into()) };
        // First which season the site is at: its list is of that one.
        let named = net::get(&format!("{}leagues", url.strip_suffix("prices").unwrap_or(url))).ok().and_then(|a| hideout_core::seasons::season(&a));
        let got = net::get(url).and_then(|t| Shared::parse(&t, clock()));
        let mut s = self.state.lock();
        s.dirty.extend(["farm", "bag", "status"]);
        let now = clock();
        if let Some(season) = named {
            s.site_says(season, now);
        }
        s.turn_season(now);
        let on = s.seasons.on();
        let got = got.and_then(|list| {
            if s.seasons.named().is_some_and(|n| Some(n) != on) {
                // It's still at the old season. What things cost then says nothing now.
                return Ok(Shared { at: list.at, season: on, ..Shared::default() });
            }
            if list.items.is_empty() && !s.prices.shared.items.is_empty() {
                return Err("the price list came back empty".into());
            }
            Ok(Shared { season: on, ..list })
        });
        match got {
            Ok(shared) => {
                s.prices.shared = shared;
                s.price_error = None;
                let State { items, prices, store, .. } = &mut *s;
                learn_names(items, prices);
                store.keep("prices", prices)?;
                s.note_prices(now);
                Ok(())
            }
            Err(e) => {
                s.price_error = Some(e.clone());
                Err(e)
            }
        }
    }

    /// Everything the pages can ask for or do.
    pub fn call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        let now = clock();
        let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        let number = |k: &str| args.get(k).and_then(Value::as_i64).ok_or_else(|| format!("{cmd} needs {k}"));
        let answer = match cmd {
            "prices.refresh" => {
                self.refresh_prices()?;
                return Ok(self.state.lock().bag(now));
            }
            "status" => self.state.lock().status(now),
            "farm" => self.state.lock().farm(now),
            "bag" => self.state.lock().bag(now),
            "settings" => json!(self.state.lock().settings),
            "said" => {
                let (at, said) = self.said.lock().clone();
                if past(at, now, SAID_MS) { Value::Null } else { said }
            }
            "closed" => {
                // That closing the window doesn't stop the counting. Said the first few times: once is easy to miss.
                let s = self.state.lock();
                let told = s.store.kept::<u8>("told-tray").unwrap_or(0);
                if told < 3 {
                    s.store.keep("told-tray", &(told + 1))?;
                    drop(s);
                    self.tell("say", &json!({ "text": "Hideout keeps counting. Its icon is next to the clock", "good": true }));
                }
                Value::Null
            }
            "report" => {
                let problems = std::fs::read_to_string(self.config.data.join("problems.txt")).unwrap_or_default();
                let last: Vec<&str> = problems.lines().rev().take(5).collect();
                let report = self.state.lock().report(now);
                json!(if last.is_empty() { report } else { format!("{report}\nProblems, the last first:\n{}", last.join("\n")) })
            }
            "licences" => json!(include_str!("../../../data/licences.txt")),
            c if ["build", "piece", "craft", "line.", "pictu"].iter().any(|p| c.starts_with(p)) => self.build_call(cmd, &args)?,
            c if c.starts_with("friends") => self.friend_call(cmd, &args)?,
            c if ["minigame", "tartarus.", "sea.", "arcana.", "mistville."].iter().any(|p| c.starts_with(p)) => return self.game_call(cmd, &args),
            "prices" => self.state.lock().price_list(now),
            "price.set" => {
                let mut s = self.state.lock();
                s.type_price(number("id")?, &args["each"])?;
                s.price_list(now)
            }
            "maps" => self.state.lock().maps_view(),
            "things" => self.state.lock().things_view(args.get("id").and_then(Value::as_i64)),
            "price.find" => self.state.lock().find_price(&text("text")),
            "price.history" => self.price_history(number("id")?)?,
            "farm.pause" | "farm.resume" | "farm.end" => {
                let mut s = self.state.lock();
                match cmd {
                    "farm.pause" => s.tracker.pause(now),
                    "farm.resume" => s.tracker.resume(now),
                    _ => s.tracker.finish(now),
                }
                s.changed("farm");
                s.file_away();
                s.farm(now)
            }
            "farm.forget" => {
                let id = number("id")? as u64;
                let mut s = self.state.lock();
                s.tracker.forget_run(id);
                s.changed("farm");
                s.farm(now)
            }
            "nights" => {
                let s = self.state.lock();
                json!(s.store.sessions(200)?.iter().map(|p| s.night(p)).collect::<Vec<_>>())
            }
            "night" => {
                let s = self.state.lock();
                let (past, session) = s.store.session(number("id")?)?.ok_or("That night isn't here anymore.")?;
                let prices = s.prices_of(past.end);
                let sum = hideout_core::track::summary(&session, None, prices.as_ref(), past.end);
                json!({ "past": s.night(&past), "runs": s.runs(&session, &sum, prices.as_ref(), past.end) })
            }
            "night.delete" => json!(self.state.lock().store.delete_session(number("id")?)?),
            "settings.set" => {
                let mut s = self.state.lock();
                s.settings = s.settings.patched(&args)?;
                s.settings.save(&self.config.data.join("settings.json"))?;
                s.dirty.insert("settings");
                json!(s.settings)
            }
            "game.folder" => {
                let picked = PathBuf::from(text("path"));
                let log = log_under(&picked).ok_or("There's no Torchlight: Infinite in that folder. Pick the folder called \"Torchlight Infinite\".")?;
                let mut s = self.state.lock();
                s.settings.log_file = Some(log);
                s.settings.save(&self.config.data.join("settings.json"))?;
                s.find_log(self.config.pc.as_ref());
                s.dirty.extend(["settings", "status"]);
                s.status(now)
            }
            _ => return Err(format!("Hideout doesn't know \"{cmd}\".")),
        };
        self.flush_news();
        Ok(answer)
    }

    /// A key was pressed somewhere, most likely in the game. What happened is told in a short message over the game.
    pub fn key(&self, name: &str) {
        let done = match name {
            "savePiece" => self.save_piece().map(|v| v["say"].as_str().map(String::from)),
            "craft" => self.craft_key().map(|_| None),
            "look" => self.look_now(),
            "bar" => {
                let (shown, big) = { let s = self.state.lock(); (s.settings.bar.shown, s.settings.bar.big) };
                let next = match (shown, big) {
                    (true, false) => json!({ "bar": { "big": true } }),
                    (true, true) => json!({ "bar": { "shown": false, "big": false } }),
                    _ => json!({ "bar": { "shown": true, "big": false } }),
                };
                self.call("settings.set", next).map(|_| None)
            }
            "lock" => {
                let on = !self.state.lock().settings.bar.locked;
                self.call("settings.set", json!({ "bar": { "locked": on } })).map(|_| Some(if on { "Locked. Clicks go to the game" } else { "Unlocked. You can move it now" }.to_string()))
            }
            _ => Ok(None),
        };
        match done {
            Ok(Some(say)) => self.tell("say", &json!({ "text": say, "good": true })),
            Err(e) => self.tell("say", &json!({ "text": e, "good": false })),
            Ok(None) => {}
        }
        self.flush_news();
    }

    /// Tells the other windows right away about something you did in this one.
    pub(crate) fn flush_news(&self) {
        let news = {
            let mut s = self.state.lock();
            s.told = 0;
            s.news(clock())
        };
        for (topic, value) in news {
            self.tell(topic, &value);
        }
    }
}

/// One turn of a thread's work. A crash in it doesn't end the thread: a night goes on being counted, whatever odd line
/// the game wrote.
pub fn turn<T>(work: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).ok()
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().name(name.into()).spawn(f);
}

fn learn_names(items: &mut Items, prices: &PriceBook) {
    for (id, p) in &prices.shared.items {
        items.learn_name(*id, &p.name);
    }
}

/// The log for a folder someone picked: the game's folder, one above it, or one inside it.
fn log_under(picked: &std::path::Path) -> Option<PathBuf> {
    const PARTS: [&str; 5] = ["UE_game", "TorchLight", "Saved", "Logs", "UE_game.log"];
    if picked.file_name().is_some_and(|n| n == "UE_game.log") {
        return Some(picked.to_path_buf());
    }
    let tries = std::iter::once(picked.to_path_buf()).chain(picked.ancestors().skip(1).take(4).map(PathBuf::from)).chain([picked.join("Torchlight Infinite"), picked.join("Game")]);
    for base in tries {
        if base.join("UE_game").join("TorchLight").is_dir() {
            return Some(PARTS.iter().fold(base, |p, s| p.join(s)));
        }
    }
    None
}

impl State {
    fn find_log(&mut self, pc: &dyn Pc) {
        let path = self.settings.log_file.clone().or_else(|| pc.find_log());
        if path != self.log_path {
            self.tail = None;
            self.log_path = path;
        }
        if self.tail.is_none() {
            self.tail = self.log_path.clone().map(|p| Tail::new(p, Mark::default()));
        }
    }

    fn prices_due(&self, now: i64) -> bool {
        past(self.prices.shared.at, now, PRICE_EVERY_MS)
    }

    pub(crate) fn changed(&mut self, topic: &'static str) {
        self.dirty.insert(topic);
        self.unsaved = true;
    }

    fn follow(&mut self, pc: &dyn Pc) -> bool {
        let now = clock();
        self.turn_season(now);
        if past(self.looked, now, LOOK_EVERY_MS) {
            // The game may be installed, moved or found later.
            self.looked = now;
            self.find_log(pc);
            self.window = pc.open();
        }
        let Some(tail) = &mut self.tail else { return false };
        let Ok(poll) = tail.poll() else { return false };
        if let Some(w) = poll.written {
            self.written = Some(ms(w));
        }
        let mut events = Vec::new();
        if poll.fresh {
            self.reader.quiet(&mut events);
            for e in events.drain(..) {
                self.tracker.apply(&e);
            }
            self.reader = Reader::new();
            self.tracker.new_log();
            self.no_screens();
            (self.closing, self.fullscreen) = (false, false);
            self.changed("farm");
        }
        let vorax = self.settings.helpers.on;
        for line in &poll.lines {
            self.reader.feed(line, &mut events);
            if vorax && self.vorax_lines.len() < 4000 && minigames::about_vorax(line) {
                self.vorax_lines.push(line.clone());
            }
        }
        if poll.lines.is_empty() {
            self.reader.quiet(&mut events);
        } else {
            self.unsaved = true;
            self.tracker.heard(self.reader.now());
        }
        for e in &events {
            match &e.kind {
                EventKind::View { name, open } => {
                    self.screens.retain(|s| s != name);
                    if *open {
                        self.screens.push(name.clone());
                    }
                    self.dirty.insert("screens");
                    self.screen(name, *open);
                    continue;
                }
                EventKind::Price { item, units } => {
                    if self.prices.saw(*item, units, e.at).is_some() {
                        let _ = self.store.keep("prices", &self.prices);
                    }
                    self.dirty.insert("bag");
                }
                EventKind::Worn(worn) => self.wear(worn),
                // Another league has an auction house of its own.
                EventKind::Login { season, .. } if !season.is_empty() && !self.tracker.season.is_empty() && *season != self.tracker.season => self.other_league(),
                EventKind::Area { .. } => self.no_screens(),
                EventKind::Started { fullscreen } => self.fullscreen = *fullscreen,
                EventKind::Closing => self.closing = true,
                EventKind::Stacks { .. } | EventKind::Page { .. } => {
                    self.dirty.insert("bag");
                }
                _ => {}
            }
            self.tracker.apply(e);
            self.dirty.insert("farm");
        }
        if !poll.more {
            // All of it is read, so nothing in there says that you went on.
            self.tracker.away(now);
        }
        if !self.tracker.done.is_empty() {
            self.dirty.insert("farm");
            self.file_away();
        }
        poll.more
    }

    /// A new place begins without any of the game's screens, and those from before don't say that they closed.
    fn no_screens(&mut self) {
        for name in std::mem::take(&mut self.screens) {
            self.screen(&name, false);
            self.dirty.insert("screens");
        }
    }

    /// Puts finished sessions in the drawer.
    fn file_away(&mut self) {
        for s in std::mem::take(&mut self.tracker.done) {
            let past = self.past(&s);
            if self.store.save_session(&past, &s).is_err() {
                // Keep it for the next try rather than lose a night.
                self.tracker.done.push(s);
            }
            self.dirty.insert("nights");
            self.unsaved = true;
        }
    }

    /// What changed since the pages were last told.
    fn news(&mut self, now: i64) -> Vec<(&'static str, Value)> {
        if !past(self.told, now, TELL_EVERY_MS) {
            return Vec::new();
        }
        let mut status = self.status(now);
        if !self.ready && status["state"] == "ok" {
            self.ready = self.store.keep("ready", &true).is_ok();
            status = self.status(now);
        }
        if let Some(p) = status.pointer_mut("/prices/now") {
            *p = Value::Null;
        }
        if status != self.last_status {
            self.last_status = status;
            // Whether the clock runs depends on whether the game does.
            self.dirty.extend(["status", "farm"]);
        }
        if self.dirty.is_empty() {
            return Vec::new();
        }
        self.told = now;
        std::mem::take(&mut self.dirty)
            .into_iter()
            .map(|t| {
                let v = match t {
                    "status" => self.status(now),
                    "farm" => self.farm(now),
                    "bag" => self.bag(now),
                    "settings" => json!(self.settings),
                    "screens" => json!(self.screens),
                    "builds" => self.builds_view(),
                    "craft" => self.craft_view(),
                    "friends" => self.friends_view(now),
                    _ => Value::Null,
                };
                (t, v)
            })
            .collect()
    }

    /// What to send along when something doesn't work. No names and no account numbers.
    fn report(&self, now: i64) -> String {
        let status = self.status(now);
        let size = self.log_path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len());
        let mut out = vec![format!("Hideout {} on {}", self.version, std::env::consts::OS)];
        out.push(format!("State: {}", status["state"].as_str().unwrap_or_default()));
        out.push(format!("Log: {}", self.log_path.as_ref().map_or("not found".into(), |p| p.display().to_string())));
        out.push(format!("Log size: {}, last written {}", size.map_or("no file".into(), |s| s.to_string()), self.written.map_or("never".into(), |w| format!("{} seconds ago", (now - w) / 1000))));
        out.push(format!("Enable Log: {:?}, bag sorted: {}, game window: {}", self.tracker.talking, self.tracker.bag.sorted(), if self.fullscreen { "fullscreen".to_string() } else { self.window.to_string() }));
        out.push(format!("Maps this session: {}", self.tracker.session.as_ref().map_or(0, |s| s.runs.len())));
        out.push(format!("Prices: {}{}", self.prices.shared.items.len(), self.price_error.as_ref().map_or(String::new(), |e| format!(", {e}"))));
        out.push(format!("Screens open: {}", self.screens.join(", ")));
        out.extend(self.builds.read.as_ref().map(|r| format!("Last item box: {r}")));
        out.extend(self.builds.crafter.as_ref().map(|r| format!("Last look at the crafter: {r}")));
        out.join("\n")
    }

    fn save(&mut self) {
        let (Some(tail), Some(path)) = (&self.tail, &self.log_path) else { return };
        let now = Now { tracker: self.tracker.clone(), mark: tail.mark(), path: path.clone(), fullscreen: self.fullscreen, screens: self.screens.clone() };
        if self.store.keep("now", &now).is_ok() {
            self.unsaved = false;
        }
        self.saved = clock();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_crash_ends_the_turn_and_not_the_thread() {
        let lock = parking_lot::Mutex::new(1);
        assert_eq!(super::turn(|| *lock.lock()), Some(1));
        assert_eq!(super::turn(|| { let _held = lock.lock(); if *_held == 1 { panic!("odd line") } }), None);
        assert_eq!(super::turn(|| *lock.lock()), Some(1), "and nothing stays locked");
    }

    #[test]
    fn a_clock_set_back_stops_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let e = super::Engine::new(super::Config { data: dir.path().into(), pc: std::sync::Arc::new(hideout_sight::pretend::PretendPc::default()), prices_url: None, friends_url: None, version: "test".into() }).unwrap();
        // The PC's clock was two hours ahead when these were noted.
        let ahead = super::clock() + 2 * 3_600_000;
        {
            let mut s = e.state.lock();
            (s.told, s.saved, s.prices.shared.at) = (ahead, ahead, ahead);
            s.changed("farm");
        }
        let heard = std::sync::Arc::new(parking_lot::Mutex::new(0));
        let h = heard.clone();
        e.listen(move |_, _| *h.lock() += 1);
        e.step();
        assert!(*heard.lock() > 0, "the pages hear what's new");
        assert!(e.state.lock().prices_due(super::clock()), "and the prices are fetched");
        assert!(super::past(ahead, super::clock(), super::SAVE_EVERY_MS));
        assert!(!super::past(1000, 1500, 501) && super::past(1000, 1500, 500));
    }
}
