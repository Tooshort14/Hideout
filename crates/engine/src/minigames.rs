//! The minigame helpers: which minigame is on the screen, when to look at it, and what to show for it.
//!
//! The game's log says which of its screens are open, so nothing is looked at the rest of the time. When the log
//! doesn't say, a key starts it, and the helper learns that screen's name for next time.

use crate::settings::Helpers;
use crate::{clock, Engine, State};
use hideout_boards::arcana::{self, Cell, Note, Path, Play, Rarity};
use hideout_boards::mistville::{Day, Spot, Step};
use hideout_boards::tartarus::Tartarus;
use hideout_boards::voidsea::{Prices, VoidSea};
use hideout_boards::vorax::Vorax;
use hideout_boards::{Advice, Game, Look};
use hideout_core::track::Worth;
use hideout_sight::{thumb_diff, Frame, Pc, Rect, TextLine};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::time::Duration;

/// Between two looks at a board that is followed by its picture.
const TARTARUS_EVERY: Duration = Duration::from_millis(250);
const PICTURE_EVERY: Duration = Duration::from_millis(450);
const IDLE: Duration = Duration::from_millis(300);
/// Looks in a row without finding the minigame before the key's search is over.
const LOST: u8 = 12;
const SCRAP: i64 = 5140;
/// The best kind first: that is what high maps drop.
const THREADS: [i64; 3] = [5144, 5143, 5142];
const INVITATION: i64 = 410201;

pub(crate) struct Games {
    vorax: Vorax,
    tartarus: Tartarus,
    sea: VoidSea,
    path: Path,
    day: Day,
    on_show: Option<Game>,
    /// The minigame the log says is open.
    said: Option<Game>,
    /// Found with the key, and how many looks in a row it hasn't been there.
    follow: Option<(Game, u8)>,
    /// Closed by the player: stays closed until that minigame opens again.
    dismissed: bool,
    advice: Option<Advice>,
    /// The board you fill in, worked out for the windows. Made again only when something on it changes.
    board: Value,
    /// The size of the picture the rings belong to.
    size: (usize, usize),
    busy: bool,
    /// The log tells when Vorax's board changes, so its picture needn't be watched.
    told: bool,
    watch: Still,
}

/// Notices a new picture once it has stopped moving.
#[derive(Default)]
pub(crate) struct Still {
    read: Vec<u8>,
    last: Vec<u8>,
    waited: u32,
}

impl Still {
    pub fn new_picture(&mut self, f: &Frame) -> bool {
        self.new_thumb(f.thumb())
    }

    pub fn new_thumb(&mut self, t: Vec<u8>) -> bool {
        const SAME: f32 = 1.0;
        self.new_by(t, |a, b| thumb_diff(a, b) > SAME)
    }

    /// The same for a page of text, where one other number is something new.
    pub fn new_text(&mut self, f: &Frame) -> bool {
        const SAME: u8 = 14;
        self.new_by(f.thumb(), |a, b| a.len() != b.len() || a.iter().zip(b).any(|(x, y)| x.abs_diff(*y) > SAME))
    }

    fn new_by(&mut self, t: Vec<u8>, other: impl Fn(&[u8], &[u8]) -> bool) -> bool {
        let moving = other(&self.last, &t);
        let new = other(&self.read, &t);
        self.last.clone_from(&t);
        self.waited = if new { self.waited + 1 } else { 0 };
        // Something that never stops moving is read anyway after a while.
        if !new || (moving && self.waited < 6) {
            return false;
        }
        self.read = t;
        self.waited = 0;
        true
    }
}

impl Games {
    pub fn load(s: &State) -> Games {
        Games {
            vorax: Vorax::new(i32::from(s.settings.helpers.shelley)),
            tartarus: Tartarus::default(),
            sea: VoidSea::default(),
            path: s.store.kept("arcana").unwrap_or_default(),
            day: s.store.kept("mistville").unwrap_or_default(),
            on_show: None,
            said: None,
            follow: None,
            dismissed: false,
            advice: None,
            board: Value::Null,
            size: (0, 0),
            busy: false,
            told: false,
            watch: Still::default(),
        }
    }

    fn show(&mut self, game: Game) {
        if self.on_show != Some(game) {
            self.advice = None;
            self.busy = false;
            self.watch = Still::default();
        }
        self.on_show = Some(game);
        self.dismissed = false;
        self.work_out();
    }

    fn work_out(&mut self) {
        self.board = match self.on_show {
            Some(Game::Arcana) => path_view(&self.path),
            Some(Game::Mistville) => day_view(&self.day),
            _ => Value::Null,
        };
    }

    fn hide(&mut self) {
        self.on_show = None;
        self.follow = None;
        self.advice = None;
        self.busy = false;
    }

    fn take(&mut self, a: Advice, size: (usize, usize)) {
        self.advice = Some(a);
        self.size = size;
        self.busy = false;
    }

    fn view(&self, helpers: &Helpers) -> Value {
        let shown = self.on_show.filter(|_| !self.dismissed);
        let reads = shown.is_some_and(Game::reads_screen);
        let marks = self.advice.as_ref().filter(|_| reads && helpers.rings && !self.busy).map(|a| a.marks.clone()).unwrap_or_default();
        json!({
            "shown": shown.is_some(), "game": shown, "name": shown.map(Game::name), "busy": self.busy,
            "advice": self.advice.as_ref().filter(|_| reads), "marks": marks, "size": self.size,
            "trouble": (reads && helpers.on).then(Tartarus::problem).flatten(),
            "path": (shown == Some(Game::Arcana)).then_some(&self.board),
            "day": (shown == Some(Game::Mistville)).then_some(&self.board),
        })
    }
}

fn path_view(p: &Path) -> Value {
    let (advice, plays) = p.advised();
    let play = plays.first().copied();
    let to = play.and_then(|x| match x {
        Play::Die => Some((p.at + i32::from(p.die)).min(arcana::LAST)),
        Play::Note { i, face } => match p.hand.get(i)? {
            Note::Move { back, .. } => Some((p.at + if *back { -i32::from(face) } else { i32::from(face) }).clamp(1, arcana::LAST)),
            Note::Raise { .. } => None,
        },
        Play::Stop => None,
    });
    let first = arcana::row(p.at) * 4 + 1;
    // Rows from the top of the screen down. They snake: every other row runs the other way.
    let rows: Vec<Vec<Value>> = (0..arcana::ROWS_SEEN)
        .rev()
        .filter(|r| first + r * 4 <= arcana::LAST)
        .map(|r| {
            let mut row: Vec<i32> = (0..4).map(|i| first + r * 4 + i).collect();
            if (arcana::row(row[0])) % 2 == 0 {
                row.reverse();
            }
            row.into_iter().map(|n| json!({ "n": n, "cell": p.cells.get(&n), "here": n == p.at, "to": to == Some(n) })).collect()
        })
        .collect();
    json!({
        "at": p.at, "life": p.life, "die": p.die, "chests": p.chests, "owed": p.owed, "over": p.over || p.life <= 0,
        "hand": p.hand.iter().map(|n| json!({ "note": n, "label": n.label() })).collect::<Vec<_>>(),
        "rows": rows, "advice": advice, "plays": plays,
    })
}

fn day_view(d: &Day) -> Value {
    let (advice, pick) = d.advised();
    let ranked = d.rank(200);
    let pick = pick.and_then(|s| match s {
        Step::Explore { cell } | Step::Remove { cell } => Some(cell),
        Step::Enter => d.cells.iter().find(|c| *c.1 == Spot::Tower).map(|c| *c.0),
    });
    let chance = |cell: usize| ranked.iter().find(|c| c.step == Step::Explore { cell });
    let towers = d.towers();
    let grid: Vec<Value> = (0..25)
        .map(|c| {
            let spot = if c == d.start { Some(json!("start")) } else { d.cells.get(&c).map(|s| json!(s)) };
            json!({ "spot": spot, "finish": chance(c).map(|x| x.finish), "maybe": towers.len() > 1 && towers.contains(&c), "pick": pick == Some(c) })
        })
        .collect();
    json!({ "day": d.day, "sanity": d.sanity, "most": d.most, "cost": d.cost, "usual": d.usual_cost(), "start": d.start, "grid": grid, "advice": advice })
}

/// The minigame whose screen opened last, among those you want help with.
fn open_now(screens: &[String], h: &Helpers) -> Option<Game> {
    screens.iter().rev().find_map(|s| Game::on_screen(s).or_else(|| h.screens.get(s).copied())).filter(|g| wants(h, *g))
}

fn wants(h: &Helpers, g: Game) -> bool {
    !h.skip.contains(&g) && (h.on || !g.reads_screen())
}

/// Log lines Vorax's helper goes by.
pub(crate) fn about_vorax(line: &str) -> bool {
    ["S13GamePlay", "KYZ_", "ProtoId = 56", "normal-click"].iter().any(|k| line.contains(k))
}

fn text_of(pc: &dyn Pc, f: &Frame, area: Rect) -> Vec<TextLine> {
    pc.read(f, area).unwrap_or_default()
}

impl State {
    fn sea_prices(&self) -> Prices {
        let sell = |i: i64| self.prices.sell(i).unwrap_or(0.0);
        Prices { scrap: sell(SCRAP), thread: THREADS.iter().map(|t| sell(*t)).find(|p| *p > 0.0).unwrap_or(0.0), invitation: sell(INVITATION) }
    }
}

impl Engine {
    /// One turn of the helpers. Answers how long to wait before the next.
    pub(crate) fn games_step(&self) -> Duration {
        let (helpers, screens, lines, prices) = {
            let mut s = self.state.lock();
            (s.settings.helpers.clone(), s.screens.clone(), std::mem::take(&mut s.vorax_lines), s.sea_prices())
        };
        let mut g = self.games.lock();
        let pc = self.config.pc.as_ref();
        let now = clock() as f64;

        let said = open_now(&screens, &helpers);
        if said != g.said {
            g.said = said;
            match said {
                Some(game) => {
                    g.follow = None;
                    g.show(game);
                    if game == Game::Tartarus {
                        g.tartarus.look_again();
                    }
                }
                // Its screen closed. One found with the key goes on as long as it can be seen.
                None if g.follow.is_none() => g.hide(),
                None => {}
            }
        }
        if g.on_show.is_some_and(|x| !wants(&helpers, x)) {
            g.hide();
        }

        if wants(&helpers, Game::Vorax) {
            g.vorax.shelley = i32::from(helpers.shelley);
            if !lines.is_empty() {
                g.vorax.feed(&lines, now);
            }
            if let Some(why) = g.vorax.due(now) {
                g.told = true;
                g.show(Game::Vorax);
                if let Ok(f) = pc.look_when_still() {
                    self.vorax_look(&mut g, &helpers, f, Some(why));
                }
            } else if g.vorax.over() && g.on_show == Some(Game::Vorax) && g.said.is_none() {
                g.hide();
            }
        }

        let game = g.said.or(g.follow.map(|f| f.0)).filter(|_| !g.dismissed);
        let playing = pc.window().is_some_and(|w| w.focused);
        let wait = match game {
            Some(Game::Tartarus) if playing => {
                if let Ok(f) = pc.look() {
                    let size = (f.w, f.h);
                    g.tartarus.see(f);
                    if g.tartarus.poll() || g.advice.is_none() {
                        match g.tartarus.advice() {
                            Some(a) => {
                                g.missed(false);
                                g.take(a, size);
                            }
                            None => g.missed(true),
                        }
                    }
                }
                TARTARUS_EVERY
            }
            Some(Game::Vorax) if playing && !g.told => {
                match pc.look() {
                    Ok(f) if g.watch.new_picture(&f) => self.vorax_look(&mut g, &helpers, f, None),
                    // Still the picture it wasn't on.
                    _ => g.missed_if_blank(),
                }
                PICTURE_EVERY
            }
            Some(Game::VoidSea) if playing => {
                match pc.look() {
                    Ok(f) if g.watch.new_picture(&f) => {
                        g.busy = true;
                        self.tell_games(&g, &helpers);
                        g.sea.goal = helpers.sea;
                        g.sea.prices = prices;
                        let look = g.sea.look(&f, &mut |f, area| text_of(pc, f, area));
                        g.look_came_to(look, (f.w, f.h));
                    }
                    _ => g.missed_if_blank(),
                }
                PICTURE_EVERY
            }
            _ => IDLE,
        };
        self.tell_games(&g, &helpers);
        wait
    }

    fn vorax_look(&self, g: &mut Games, helpers: &Helpers, f: Frame, why: Option<hideout_boards::vorax::Why>) {
        let pc = self.config.pc.as_ref();
        g.busy = true;
        self.tell_games(g, helpers);
        let size = (f.w, f.h);
        let look = g.vorax.look(f, why, Some(&mut |f: &Frame| text_of(pc, f, f.whole()).into_iter().map(|l| l.text).collect::<Vec<_>>().join("\n")));
        if look == Look::Again {
            // The cards are still moving: the next turn looks again.
            g.watch = Still::default();
            g.told = false;
        }
        g.look_came_to(look, size);
    }

    /// Tells the windows when something about the helpers changed.
    fn tell_games(&self, g: &Games, helpers: &Helpers) {
        let v = g.view(helpers);
        let mut last = self.game_view.lock();
        if *last != v {
            last.clone_from(&v);
            drop(last);
            self.tell("minigame", &v);
        }
    }

    fn after_change(&self, g: &Games) -> Value {
        let helpers = self.state.lock().settings.helpers.clone();
        self.tell_games(g, &helpers);
        self.game_view.lock().clone()
    }

    /// The key: looks at the screen now, whatever the log says.
    pub(crate) fn look_now(&self) -> Result<Option<String>, String> {
        let (helpers, prices, screen) = {
            let s = self.state.lock();
            (s.settings.helpers.clone(), s.sea_prices(), s.screens.iter().rev().find(|n| Game::on_screen(n).is_none()).cloned())
        };
        if !helpers.on {
            return Err("The minigame helpers are off. Turn them on in Hideout, under Minigames".into());
        }
        let pc = self.config.pc.as_ref();
        let f = pc.look_when_still()?;
        let size = (f.w, f.h);
        let mut g = self.games.lock();
        let mut found = None;
        if wants(&helpers, Game::Vorax) && found.is_none() {
            g.vorax.shelley = i32::from(helpers.shelley);
            let look = g.vorax.look(f.clone(), None, Some(&mut |f: &Frame| text_of(pc, f, f.whole()).into_iter().map(|l| l.text).collect::<Vec<_>>().join("\n")));
            found = (look != Look::NotHere).then_some((Game::Vorax, look));
        }
        if wants(&helpers, Game::VoidSea) && found.is_none() {
            g.sea.goal = helpers.sea;
            g.sea.prices = prices;
            let look = g.sea.look(&f, &mut |f, area| text_of(pc, f, area));
            found = (look != Look::NotHere).then_some((Game::VoidSea, look));
        }
        if wants(&helpers, Game::Tartarus) && found.is_none() {
            g.tartarus.look_again();
            g.tartarus.see(f);
            g.tartarus.wait();
            found = g.tartarus.advice().filter(|_| g.tartarus.seen_now()).map(|a| (Game::Tartarus, Look::Advice(a)));
        }
        let Some((game, look)) = found else {
            return Err("There\u{2019}s no minigame on the screen that Hideout can read".into());
        };
        g.show(game);
        g.look_came_to(look, size);
        if g.said != Some(game) {
            g.follow = Some((game, 0));
        }
        self.tell_games(&g, &helpers);
        drop(g);
        // The log knew this screen by a name we didn't: next time it starts by itself.
        if let Some(name) = screen.filter(|n| !crate::builds::everyday(n) && !helpers.screens.contains_key(n)) {
            let mut s = self.state.lock();
            s.settings.helpers.screens.insert(name, game);
            let _ = s.settings.save(&self.config.data.join("settings.json"));
            s.dirty.insert("settings");
        }
        Ok(None)
    }

    pub(crate) fn game_call(&self, cmd: &str, args: &Value) -> Result<Value, String> {
        let int = |k: &str| args.get(k).and_then(Value::as_i64);
        let part = |k: &str| args.get(k).cloned().unwrap_or(Value::Null);
        fn is<T: serde::de::DeserializeOwned>(v: Value) -> Result<T, String> {
            serde_json::from_value(v).map_err(|e| format!("That doesn\u{2019}t fit here: {e}"))
        }
        match cmd {
            "minigame" => return Ok(self.game_view.lock().clone()),
            "minigame.look" => {
                self.look_now()?;
                return Ok(self.game_view.lock().clone());
            }
            "minigame.keep" => return self.keep_picture(&args.get("game").and_then(Value::as_str).unwrap_or("board").to_lowercase()),
            _ => {}
        }
        let mut g = self.games.lock();
        match cmd {
            "minigame.open" => {
                let game: Game = is(part("game"))?;
                g.follow = None;
                g.show(game);
            }
            "minigame.close" => {
                g.dismissed = true;
                if g.said.is_none() {
                    g.hide();
                }
            }
            "tartarus.days" => {
                let days = int("days").filter(|d| (0..=60).contains(d)).ok_or("Days go from 0 to 60.")?;
                g.tartarus.set_days(days as u32);
                g.advice = None;
            }
            "sea.new" => {
                g.sea.restart();
                g.watch = Still::default();
            }
            "arcana.new" => g.path = g.path.fresh(),
            "arcana.did" => {
                let play: Play = is(part("play"))?;
                g.path.did(play)?;
            }
            "arcana.cell" => {
                let n = int("n").filter(|n| (1..=80).contains(n)).ok_or("That cell isn\u{2019}t on the board.")? as i32;
                let cell: Option<Cell> = is(part("cell"))?;
                match cell.filter(|c| *c != Cell::Empty) {
                    Some(c) => g.path.cells.insert(n, c),
                    None => g.path.cells.remove(&n),
                };
            }
            "arcana.set" => {
                let p = &mut g.path;
                if let Some(at) = int("at") {
                    p.at = at.clamp(1, 80) as i32;
                }
                if let Some(life) = int("life") {
                    p.life = life.clamp(0, 6) as i32;
                }
                if let Some(die) = int("die") {
                    p.die = die.clamp(0, 6) as u8;
                }
                if args.get("chests").is_some() {
                    let mut c: Vec<Rarity> = is(part("chests"))?;
                    c.truncate(7);
                    p.chests = c;
                }
                if args.get("hand").is_some() {
                    let mut h: Vec<Note> = is(part("hand"))?;
                    h.truncate(10);
                    p.owed = p.owed.saturating_sub(h.len().saturating_sub(p.hand.len()) as u8);
                    p.hand = h;
                }
                if args.get("owed").is_some() {
                    p.owed = int("owed").unwrap_or(0).clamp(0, 3) as u8;
                }
            }
            "mistville.new" => g.day = Day::default(),
            "mistville.next" => g.day = g.day.next(),
            "mistville.cell" => {
                let c = int("cell").filter(|c| (0..25).contains(c)).ok_or("That cell isn\u{2019}t on the board.")? as usize;
                let spot: Option<Spot> = is(part("spot"))?;
                match spot {
                    // Opening a cell costs what it costs: the Sanity here follows.
                    Some(s) => {
                        let fresh = g.day.cells.insert(c, s).is_none();
                        if fresh && args["paid"].as_bool().unwrap_or(false) {
                            let price = g.day.cost_now();
                            let back = if s == Spot::Sanatorium { 20 } else { 0 };
                            g.day.sanity = (g.day.sanity - price + back).clamp(0, g.day.most);
                        }
                    }
                    None => {
                        g.day.cells.remove(&c);
                    }
                }
            }
            "mistville.set" => {
                let d = &mut g.day;
                if let Some(v) = int("day") {
                    d.day = v.clamp(1, 15) as usize;
                }
                if let Some(v) = int("most") {
                    d.most = v.clamp(20, 999) as i32;
                }
                if let Some(v) = int("sanity") {
                    d.sanity = v.clamp(0, 999) as i32;
                }
                d.sanity = d.sanity.min(d.most);
                if args.get("cost").is_some() {
                    d.cost = int("cost").map(|c| c.clamp(0, 200) as i32);
                }
                if let Some(v) = int("start") {
                    d.start = v.clamp(0, 24) as usize;
                    let start = d.start;
                    d.cells.remove(&start);
                }
            }
            _ => return Err(format!("Hideout doesn't know \"{cmd}\".")),
        }
        if cmd.starts_with("arcana.") {
            self.state.lock().store.keep("arcana", &g.path)?;
        }
        if cmd.starts_with("mistville.") {
            self.state.lock().store.keep("mistville", &g.day)?;
        }
        g.work_out();
        Ok(self.after_change(&g))
    }

    /// Keeps the game's picture as it is now, to teach a helper to read that board later.
    fn keep_picture(&self, game: &str) -> Result<Value, String> {
        let f = self.config.pc.look()?;
        let dir = self.config.data.join("boards");
        std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn\u{2019}t make a folder for it: {e}"))?;
        let name: String = game.chars().filter(char::is_ascii_alphanumeric).collect();
        let file = dir.join(format!("{name}-{}.png", clock()));
        std::fs::write(&file, f.to_png()?).map_err(|e| format!("Couldn\u{2019}t save the picture: {e}"))?;
        let many = std::fs::read_dir(&dir).map_or(1, |d| d.count());
        Ok(json!({ "file": file, "folder": dir, "many": many }))
    }
}

impl Games {
    fn look_came_to(&mut self, look: Look, size: (usize, usize)) {
        match look {
            Look::Advice(a) => {
                self.missed(false);
                self.take(a, size);
            }
            Look::Again => {}
            Look::NotHere => {
                self.busy = false;
                self.advice = None;
                self.missed(true);
            }
        }
    }

    fn missed_if_blank(&mut self) {
        if self.advice.is_none() {
            self.missed(true);
        }
    }

    /// Counts looks that didn't find a minigame started with the key, and lets go of it after a while.
    fn missed(&mut self, missed: bool) {
        if let Some((_, n)) = &mut self.follow {
            *n = if missed { *n + 1 } else { 0 };
            if *n > LOST {
                self.hide();
            }
        }
    }
}

pub(crate) type View = Mutex<Value>;
