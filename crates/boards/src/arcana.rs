//! Arcana's Tarot Path: 80 cells, a die that is always there, notes in hand and chests to gather. Written from the
//! rules players have published. Nobody has published how often each kind of cell comes up or what a "?" does, so for
//! cells further ahead than you can see this uses the boards you've filled in, and a guess until there are some.

use crate::dice::Dice;
use crate::{Advice, Choice};
use serde::{Deserialize, Serialize};

const NAME: &str = "Arcana";
pub const LAST: i32 = 80;
const MAX_LIFE: i32 = 6;
const MAX_CHESTS: usize = 7;
const MAX_NOTES: usize = 10;
/// You see the row you're on and the next four.
pub const ROWS_SEEN: i32 = 5;
/// Boards played out for every move.
const GAMES: u64 = 700;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rarity {
    Green,
    Blue,
    Purple,
    Gold,
    Red,
    Rainbow,
}

impl Rarity {
    pub const ALL: [Rarity; 6] = [Rarity::Green, Rarity::Blue, Rarity::Purple, Rarity::Gold, Rarity::Red, Rarity::Rainbow];

    fn up(self) -> Rarity {
        Self::ALL[(self as usize + 1).min(5)]
    }

    fn name(self) -> &'static str {
        ["green", "blue", "purple", "gold", "red", "rainbow"][self as usize]
    }

    /// Every step up is worth about twice as much, and rainbow holds what nothing else does.
    fn points(self) -> f64 {
        [1.0, 2.0, 4.0, 8.0, 16.0, 40.0][self as usize]
    }
}

/// How likely a chest is each rarity, as players read it from the game's files.
const CHEST_ODDS: [f64; 6] = [40.0, 30.0, 20.0, 8.0, 1.6, 0.4];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Cell {
    Empty,
    Chest { rarity: Rarity },
    Trap,
    Heal,
    Notes { n: u8 },
    /// Raises `n` chests you hold by one step, none of them past `cap`.
    Raise { cap: Rarity, n: u8 },
    /// A "?".
    Event,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Note {
    /// Moves you by one of the faces it lets you choose from: bit 0 is a one, bit 5 a six.
    Move { back: bool, faces: u8 },
    Raise { cap: Rarity, n: u8 },
}

impl Note {
    pub fn label(&self) -> String {
        match self {
            Note::Move { back, faces } => {
                let list: Vec<String> = (1..=6).filter(|f| faces & (1 << (f - 1)) != 0).map(|f| f.to_string()).collect();
                let way = if *back { "Back" } else { "Move" };
                match *faces {
                    0b111111 => format!("{way} any"),
                    0b010101 => format!("{way} odd"),
                    0b101010 => format!("{way} even"),
                    _ => format!("{way} {}", list.join(" or ")),
                }
            }
            Note::Raise { cap, n } => format!("Raise up to {}{}", cap.name(), if *n > 1 { format!(" \u{d7}{n}") } else { String::new() }),
        }
    }
}

/// How often each kind of cell came up: empty, chest, trap, heal, notes, raise, "?".
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Seen(pub [f64; 7]);

impl Default for Seen {
    /// A guess worth about one board's view, soon outweighed by real cells.
    fn default() -> Self {
        Seen([9.0, 3.0, 3.5, 1.0, 1.5, 1.0, 1.0])
    }
}

fn kind_of(c: &Cell) -> usize {
    match c {
        Cell::Empty => 0,
        Cell::Chest { .. } => 1,
        Cell::Trap => 2,
        Cell::Heal => 3,
        Cell::Notes { .. } => 4,
        Cell::Raise { .. } => 5,
        Cell::Event => 6,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Path {
    pub at: i32,
    pub life: i32,
    pub die: u8,
    pub hand: Vec<Note>,
    pub chests: Vec<Rarity>,
    /// Cells you filled in, by number. A cell in view that isn't here is empty.
    pub cells: std::collections::BTreeMap<i32, Cell>,
    pub seen: Seen,
    /// A note came from a cell and hasn't been filled in yet.
    pub owed: u8,
    pub over: bool,
}

impl Default for Path {
    fn default() -> Self {
        Path { at: 1, life: 3, die: 0, hand: Vec::new(), chests: Vec::new(), cells: Default::default(), seen: Seen::default(), owed: 0, over: false }
    }
}

/// Something you can do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "do")]
pub enum Play {
    Die,
    Note { i: usize, face: u8 },
    Stop,
}

/// A board being played out: only what matters for the outcome.
#[derive(Clone)]
struct Game {
    at: i32,
    life: i32,
    die: u8,
    hand: Vec<Note>,
    chests: Vec<Rarity>,
    cells: Vec<Cell>,
}

impl Game {
    fn points(&self) -> f64 {
        self.chests.iter().map(|c| c.points()).sum()
    }

    fn raise(&mut self, cap: Rarity, n: u8) {
        // The rarest that may still go up goes first.
        self.chests.sort_unstable_by(|a, b| b.cmp(a));
        for c in self.chests.iter_mut().filter(|c| **c < cap).take(n as usize) {
            *c = c.up();
        }
    }

    fn raise_worth(&self, cap: Rarity, n: u8) -> f64 {
        let mut up: Vec<f64> = self.chests.iter().filter(|c| **c < cap).map(|c| c.up().points() - c.points()).collect();
        up.sort_unstable_by(|a, b| b.total_cmp(a));
        up.iter().take(n as usize).sum()
    }

    /// What landing on a cell is worth right away, roughly.
    fn landing(&self, cell: &Cell) -> f64 {
        let room = self.chests.len() < MAX_CHESTS;
        let left = f64::from(LAST - self.at) / f64::from(LAST);
        match cell {
            Cell::Empty => 0.0,
            Cell::Chest { rarity } => if room { rarity.points() } else { 0.0 },
            // At one life a trap ends the board: everything still ahead is lost.
            Cell::Trap => if self.life <= 1 { -12.0 * left - 0.5 } else { -2.0 * left / f64::from(self.life - 1).max(1.0) - 0.1 },
            Cell::Heal => if self.life < MAX_LIFE { 1.6 * left / f64::from(self.life).max(1.0) } else { 0.0 },
            Cell::Notes { n } => 0.9 * left * f64::from(*n).min((MAX_NOTES - self.hand.len().min(MAX_NOTES)) as f64),
            Cell::Raise { cap, n } => self.raise_worth(*cap, *n),
            Cell::Event => 0.4,
        }
    }

    /// Where a move ends: nobody walks past the last cell or before the first.
    fn after(&self, back: bool, face: u8) -> i32 {
        (self.at + if back { -i32::from(face) } else { i32::from(face) }).clamp(1, LAST)
    }

    fn land(&mut self, to: i32, dice: &mut Dice) {
        self.at = to;
        let cell = self.cells[to as usize];
        if !matches!(cell, Cell::Trap) {
            self.cells[to as usize] = Cell::Empty;
        }
        self.feel(cell, dice);
    }

    fn feel(&mut self, cell: Cell, dice: &mut Dice) {
        match cell {
            Cell::Empty => {}
            Cell::Chest { rarity } => {
                if self.chests.len() < MAX_CHESTS {
                    self.chests.push(rarity);
                }
            }
            Cell::Trap => self.life -= 1,
            Cell::Heal => self.life = (self.life + 1).min(MAX_LIFE),
            Cell::Notes { n } => {
                for _ in 0..n {
                    if self.hand.len() < MAX_NOTES {
                        self.hand.push(random_note(dice));
                    }
                }
            }
            Cell::Raise { cap, n } => self.raise(cap, n),
            Cell::Event => {
                let c = match dice.pick(&[3.0, 2.0, 2.0, 1.5, 1.5]) {
                    0 => Cell::Empty,
                    1 => Cell::Heal,
                    2 => Cell::Trap,
                    3 => Cell::Notes { n: 1 },
                    _ => Cell::Raise { cap: Rarity::Purple, n: 1 },
                };
                self.feel(c, dice);
            }
        }
    }

    fn plays(&self) -> Vec<Play> {
        let mut out = vec![Play::Die];
        for (i, n) in self.hand.iter().enumerate() {
            if self.hand[..i].contains(n) {
                continue;
            }
            match n {
                Note::Move { faces, .. } => out.extend((1..=6).filter(|f| faces & (1 << (f - 1)) != 0).map(|face| Play::Note { i, face })),
                Note::Raise { .. } => out.push(Play::Note { i, face: 0 }),
            }
        }
        out
    }

    fn play(&mut self, p: Play, dice: &mut Dice) {
        match p {
            Play::Die => {
                let to = self.after(false, self.die);
                self.die = dice.face();
                self.land(to, dice);
            }
            Play::Note { i, face } => match self.hand.remove(i) {
                Note::Move { back, .. } => {
                    let to = self.after(back, face);
                    self.land(to, dice);
                }
                Note::Raise { cap, n } => self.raise(cap, n),
            },
            Play::Stop => {}
        }
    }

    /// Plays the rest the way a careful player would: take the best landing, mind how much path it uses up, and keep
    /// notes for when they matter.
    fn finish(&mut self, dice: &mut Dice) -> f64 {
        for _ in 0..120 {
            if self.life <= 0 {
                break;
            }
            let end = self.at >= LAST;
            let ahead = f64::from(LAST - self.at);
            let mut best = (f64::NEG_INFINITY, Play::Stop);
            for p in self.plays() {
                let (to, keep) = match p {
                    Play::Die => (self.after(false, self.die), 0.0),
                    Play::Note { i, face } => match self.hand[i] {
                        Note::Move { back, .. } => (self.after(back, face), 0.55 * (ahead / 40.0).min(1.0)),
                        // A raise costs nothing but the note: play it once every chest it can lift is there.
                        Note::Raise { cap, n } => {
                            let now = self.raise_worth(cap, n);
                            let fits = self.chests.iter().filter(|c| **c < cap).count() >= n as usize;
                            let score = if now > 0.0 && (fits || ahead < 12.0) { now + 1.0 } else { -1.0 };
                            if score > best.0 {
                                best = (score, p);
                            }
                            continue;
                        }
                    },
                    Play::Stop => continue,
                };
                if end && to >= self.at {
                    continue;
                }
                let score = self.landing(&self.cells[to as usize]) - keep - 0.28 * f64::from(to - self.at);
                if score > best.0 {
                    best = (score, p);
                }
            }
            if best.1 == Play::Stop || (end && best.0 < 0.0) {
                break;
            }
            self.play(best.1, dice);
        }
        self.points()
    }
}

/// A note out of nowhere: mostly moves, now and then something better.
fn random_note(dice: &mut Dice) -> Note {
    let one = 1u8 << dice.below(6);
    match dice.pick(&[5.0, 3.0, 1.0, 1.0, 0.6, 1.2]) {
        0 => Note::Move { back: false, faces: one },
        1 => Note::Move { back: true, faces: one },
        2 => Note::Move { back: false, faces: 0b010101 },
        3 => Note::Move { back: false, faces: 0b101010 },
        4 => Note::Move { back: false, faces: 0b111111 },
        _ => Note::Raise { cap: Rarity::ALL[2 + dice.below(3)], n: 1 + dice.below(2) as u8 },
    }
}

pub fn row(cell: i32) -> i32 {
    (cell - 1) / 4
}

impl Path {
    /// The last cell in view.
    pub fn view(&self) -> i32 {
        ((row(self.at) + ROWS_SEEN) * 4).min(LAST)
    }

    /// A board in the head: what you filled in, empty where you see nothing, and chance beyond that.
    fn game(&self, dice: &mut Dice) -> Game {
        let view = self.view();
        let cells = (0..=LAST)
            .map(|n| match self.cells.get(&n) {
                Some(c) => *c,
                None if n <= view => Cell::Empty,
                None => match dice.pick(&self.seen.0) {
                    0 => Cell::Empty,
                    1 => Cell::Chest { rarity: Rarity::ALL[dice.pick(&CHEST_ODDS)] },
                    2 => Cell::Trap,
                    3 => Cell::Heal,
                    4 => Cell::Notes { n: 1 + dice.below(3) as u8 },
                    5 => Cell::Raise { cap: Rarity::ALL[1 + dice.below(4)], n: 1 + dice.below(2) as u8 },
                    _ => Cell::Event,
                },
            })
            .collect();
        Game { at: self.at, life: self.life, die: self.die.clamp(1, 6), hand: self.hand.clone(), chests: self.chests.clone(), cells }
    }

    /// Every move with what the board ends at on average, the best first.
    pub fn rank(&self, games: u64) -> Vec<(Play, f64)> {
        let start = self.game(&mut Dice::new(1));
        let mut plays = start.plays();
        // Only what raises something, and no standing still at the end.
        plays.retain(|p| match p {
            Play::Note { i, face } => match self.hand[*i] {
                Note::Raise { cap, n } => start.raise_worth(cap, n) > 0.0,
                Note::Move { back, .. } => start.after(back, *face) != self.at,
            },
            _ => true,
        });
        plays.push(Play::Stop);
        let mut out: Vec<(Play, f64)> = plays
            .into_iter()
            .map(|p| {
                if p == Play::Stop {
                    return (p, start.points());
                }
                let total: f64 = (0..games)
                    .map(|k| {
                        let mut dice = Dice::new(k + 11);
                        let mut g = self.game(&mut dice);
                        g.play(p, &mut dice);
                        if g.life > 0 { g.finish(&mut dice) } else { g.points() }
                    })
                    .sum();
                (p, total / games as f64)
            })
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        out
    }

    fn say(&self, p: Play) -> String {
        let start = self.game(&mut Dice::new(1));
        let to = |back, face| start.after(back, face);
        let onto = |n: i32| match self.cells.get(&n) {
            Some(Cell::Chest { rarity }) => format!(", a {} chest", rarity.name()),
            Some(Cell::Trap) => ", a trap".into(),
            Some(Cell::Heal) => ", a life".into(),
            Some(Cell::Notes { n }) => format!(", {n} note{}", if *n == 1 { "" } else { "s" }),
            Some(Cell::Raise { cap, .. }) => format!(", which raises chests up to {}", cap.name()),
            Some(Cell::Event) => ", a \u{201c}?\u{201d}".into(),
            _ => String::new(),
        };
        match p {
            Play::Die => format!("Use the die, to cell {}{}", to(false, self.die), onto(to(false, self.die))),
            Play::Stop => "Start the Contest".into(),
            Play::Note { i, face } => match self.hand[i] {
                Note::Move { back, faces } => {
                    let with = if faces.count_ones() > 1 { format!(" with a {face}") } else { String::new() };
                    format!("Play {}{with}, to cell {}{}", self.hand[i].label(), to(back, face), onto(to(back, face)))
                }
                Note::Raise { .. } => format!("Play {}", self.hand[i].label()),
            },
        }
    }

    pub fn advice(&self) -> Advice {
        self.advised().0
    }

    /// The advice, and the move behind each of its choices, the best first.
    pub fn advised(&self) -> (Advice, Vec<Play>) {
        let mut a = Advice { game: NAME, unit: "points", ..Advice::default() };
        if self.over || self.life <= 0 {
            a.headline = "This board is over".into();
            a.why = "Your chests stay. Press New board for the next one.".into();
            return (a, Vec::new());
        }
        if self.owed > 0 {
            a.ask = Some("notes");
            a.headline = format!("Add the {} you got", if self.owed == 1 { "note".to_string() } else { format!("{} notes", self.owed) });
            return (a, Vec::new());
        }
        if self.die == 0 {
            a.ask = Some("die");
            a.headline = "What does the die show?".into();
            return (a, Vec::new());
        }
        let ranked = self.rank(GAMES);
        let (best, points) = ranked[0];
        a.headline = self.say(best);
        a.why = match best {
            Play::Stop => "Nothing ahead is likely to make your chests better.".into(),
            _ => format!("Boards played out from there end with {points:.1} chest points on average. You have {:.0} now.", self.chests.iter().fold(0.0, |n, c| n + c.points())),
        };
        a.choices = ranked.iter().take(5).map(|(p, v)| Choice { label: self.say(*p), value: format!("{v:.1}"), best: *p == best }).collect();
        (a, ranked.iter().take(5).map(|r| r.0).collect())
    }

    /// You did this in the game: the board here follows. What the die shows next is yours to say.
    pub fn did(&mut self, p: Play) -> Result<(), String> {
        let mut g = self.game(&mut Dice::new(1));
        let known = |n: i32| self.cells.get(&n).copied().unwrap_or(Cell::Empty);
        let to = match p {
            Play::Stop => {
                self.over = true;
                return Ok(());
            }
            Play::Die => {
                if self.die == 0 {
                    return Err("Say what the die shows first.".into());
                }
                let to = g.after(false, self.die);
                self.die = 0;
                Some(to)
            }
            Play::Note { i, face } => {
                if i >= self.hand.len() {
                    return Err("That note isn\u{2019}t in your hand anymore.".into());
                }
                match self.hand.remove(i) {
                    Note::Move { back, .. } => Some(g.after(back, face)),
                    Note::Raise { cap, n } => {
                        g.chests = self.chests.clone();
                        g.raise(cap, n);
                        self.chests = g.chests.clone();
                        None
                    }
                }
            }
        };
        let Some(to) = to else { return Ok(()) };
        // Rows that scroll out of view were real cells: remember what kinds they were.
        for n in ((row(self.at) * 4) + 1)..=(row(to) * 4) {
            self.seen.0[kind_of(&known(n))] += 1.0;
        }
        self.at = to;
        let cell = known(to);
        if cell != Cell::Trap {
            self.cells.remove(&to);
        }
        match cell {
            Cell::Empty | Cell::Event => {}
            Cell::Chest { rarity } => {
                if self.chests.len() < MAX_CHESTS {
                    self.chests.push(rarity);
                }
            }
            Cell::Trap => self.life -= 1,
            Cell::Heal => self.life = (self.life + 1).min(MAX_LIFE),
            Cell::Notes { n } => self.owed = n.min((MAX_NOTES - self.hand.len().min(MAX_NOTES)) as u8),
            Cell::Raise { cap, n } => {
                g.chests = self.chests.clone();
                g.raise(cap, n);
                self.chests = g.chests;
            }
        }
        Ok(())
    }

    /// A fresh board. What was learned about boards stays.
    pub fn fresh(&self) -> Path {
        Path { seen: self.seen, ..Path::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(at: i32, life: i32, die: u8) -> Path {
        Path { at, life, die, ..Path::default() }
    }

    #[test]
    fn the_guides_own_example() {
        // Cell 77, one life, a blue chest, the die on 1: 78 is a trap, 79 raises up to blue... to purple, 80 is empty.
        let mut p = at(77, 1, 1);
        p.chests = vec![Rarity::Blue];
        p.hand = vec![Note::Move { back: false, faces: 0b10 }];
        p.cells.insert(78, Cell::Trap);
        p.cells.insert(79, Cell::Raise { cap: Rarity::Purple, n: 1 });
        let r = p.rank(200);
        assert_eq!(r[0].0, Play::Note { i: 0, face: 2 });
        assert!((r[0].1 - 4.0).abs() < 1e-9, "blue becomes purple: {r:?}");
        let die = r.iter().find(|x| x.0 == Play::Die).unwrap();
        assert!((die.1 - 2.0).abs() < 1e-9, "the trap ends it and blue stays: {r:?}");
        assert_eq!(p.advice().headline, "Play Move 2, to cell 79, which raises chests up to purple");
    }

    #[test]
    fn full_slots_and_the_rarest_first() {
        let mut p = at(70, 3, 2);
        p.chests = vec![Rarity::Green; 7];
        p.cells.insert(72, Cell::Chest { rarity: Rarity::Rainbow });
        p.did(Play::Die).unwrap();
        assert_eq!(p.chests, vec![Rarity::Green; 7], "no room for an eighth");
        let mut g = p.game(&mut Dice::new(3));
        g.chests = vec![Rarity::Green, Rarity::Gold, Rarity::Purple, Rarity::Red];
        g.raise(Rarity::Gold, 2);
        g.chests.sort();
        assert_eq!(g.chests, vec![Rarity::Blue, Rarity::Gold, Rarity::Gold, Rarity::Red], "purple first, then green; gold and red are at or over the cap");
    }

    #[test]
    fn doing_a_move_moves_the_board_along() {
        let mut p = at(3, 2, 4);
        p.cells.insert(7, Cell::Notes { n: 2 });
        p.cells.insert(1, Cell::Trap);
        let before = p.seen.0;
        p.did(Play::Die).unwrap();
        assert_eq!((p.at, p.die, p.owed), (7, 0, 2));
        assert_eq!(p.seen.0[2], before[2] + 1.0, "the row left behind is remembered");
        assert_eq!(p.seen.0[0], before[0] + 3.0);
        assert_eq!(p.advice().headline, "Add the 2 notes you got");
        p.owed = 0;
        assert_eq!(p.advice().headline, "What does the die show?");
        assert!(p.did(Play::Die).is_err());
        assert_eq!(p.view(), 24, "row two and the four after it");
        p.die = 6;
        p.cells.insert(13, Cell::Trap);
        p.life = 1;
        p.did(Play::Die).unwrap();
        assert_eq!(p.advice().headline, "This board is over");
        assert_eq!(p.fresh().seen, p.seen);
    }

    #[test]
    fn it_plays_better_than_just_rolling() {
        // The same 60 boards, once with the die alone and once by the advice.
        let (mut rolls, mut advised) = (0.0, 0.0);
        for k in 0..60 {
            let mut dice = Dice::new(k * 31 + 5);
            let hidden = Path::default().game(&mut Dice::new(k * 17 + 3));
            let hand: Vec<Note> = (0..6).map(|_| random_note(&mut dice)).collect();
            let start = Game { at: 1, life: 3, die: dice.face(), hand, chests: vec![], cells: hidden.cells };
            let mut g = start.clone();
            let mut d = dice.clone();
            while g.life > 0 && g.at < LAST {
                g.play(Play::Die, &mut d);
            }
            rolls += g.points();
            let mut g = start;
            let mut d = dice;
            for _ in 0..90 {
                if g.life <= 0 {
                    break;
                }
                let mut p = at(g.at, g.life, g.die);
                p.hand = g.hand.clone();
                p.chests = g.chests.clone();
                let view = p.view();
                p.cells = (1..=view).filter(|n| g.cells[*n as usize] != Cell::Empty).map(|n| (n, g.cells[n as usize])).collect();
                let best = p.rank(60)[0].0;
                if best == Play::Stop {
                    break;
                }
                g.play(best, &mut d);
            }
            advised += g.points();
        }
        eprintln!("rolls {:.1}, advised {:.1}", rolls / 60.0, advised / 60.0);
        assert!(advised > rolls * 1.5, "advised {advised}, rolls {rolls}");
    }

    #[test]
    fn notes_say_what_they_do() {
        assert_eq!(Note::Move { back: true, faces: 0b111 }.label(), "Back 1 or 2 or 3");
        assert_eq!(Note::Move { back: false, faces: 0b101010 }.label(), "Move even");
        assert_eq!(Note::Raise { cap: Rarity::Gold, n: 3 }.label(), "Raise up to gold \u{d7}3");
        let text = serde_json::to_string(&Cell::Chest { rarity: Rarity::Blue }).unwrap();
        assert_eq!(text, r#"{"kind":"chest","rarity":"blue"}"#);
    }
}
