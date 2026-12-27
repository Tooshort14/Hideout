//! The Void Sea: which Seal Whisper to take. The way drops are worked out comes from Apheliops' TLI Blessing Helper
//! (GPL-3.0), and the numbers a Whisper can have from the list kept by SmartTorch (MIT).

use crate::{Advice, Choice, Look, Mark};
use hideout_sight::{Frame, Rect, TextLine};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

const NAME: &str = "Void Sea";
/// Whispers in one run.
const PICKS: usize = 6;
/// Hero Memories in a run without any Whisper, and how many of them are red. Only how options compare rests on these.
const MEMORIES: f64 = 10.0;
const RED: f64 = 0.05;
/// Scraps and Threads in a run without any Whisper.
const SCRAPS: f64 = 40.0;
const THREADS: f64 = 2.0;
/// Two options this close are as good as each other.
const CLOSE: f64 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum What {
    Appear,
    Quantity,
    More,
    Lucky,
    Base,
    Treasure,
    Rarity,
    ScrapAppear,
    ScrapQuantity,
    ScrapMore,
    ScrapLucky,
    ScrapTimes,
    ThreadAppear,
    ThreadQuantity,
    ThreadMore,
    ThreadLucky,
    ThreadTimes,
    Invitation,
}
use What::*;

/// A Whisper: what it does and its number, as printed. `times` only counts for "multiplied by 2".
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Whisper {
    pub what: What,
    pub n: f64,
    pub times: f64,
}

impl What {
    /// The numbers it can have: plain ones first (white, blue, purple, gold), then the doubled ones.
    fn known(self) -> [f64; 8] {
        match self {
            Base => [9., 14., 18., 36., 18., 28., 36., 72.],
            Appear => [28., 42., 56., 112., 56., 84., 112., 224.],
            Quantity | ThreadQuantity => [21., 32., 42., 84., 42., 64., 84., 168.],
            More => [2., 3., 4., 8., 4., 6., 8., 16.],
            Lucky => [8., 12., 17., 33., 17., 25., 33., 66.],
            Treasure => [14., 21., 28., 56., 28., 42., 56., 112.],
            Rarity => [25., 37., 49., 98., 49., 74., 98., 196.],
            ScrapAppear => [14., 21., 28., 56., 28., 42., 56., 112.],
            ScrapQuantity => [35., 53., 70., 140., 70., 105., 140., 280.],
            ScrapMore => [10., 15., 19., 39., 19., 29., 39., 78.],
            ScrapLucky => [49., 73., 97., 194., 97., 146., 194., 388.],
            ThreadAppear => [35., 53., 70., 140., 70., 106., 140., 280.],
            ThreadMore => [1., 1., 1., 2., 2., 2., 2., 4.],
            ThreadLucky => [3., 4., 5., 10., 6., 8., 10., 20.],
            ScrapTimes | ThreadTimes => [21., 32., 42., 84., 42., 64., 84., 84.],
            Invitation => [5., 10., 20., 40., 10., 20., 40., 80.],
        }
    }
}

impl Whisper {
    fn new(what: What, n: f64) -> Whisper {
        Whisper { what, n, times: 2.0 }
    }

    /// In a few words, for a list.
    pub fn label(&self) -> String {
        let n = self.n;
        match self.what {
            Appear => format!("Hero Memories appear +{n}%"),
            Quantity => format!("Hero Memory quantity +{n}%"),
            More => format!("{n} more Hero Memories"),
            Lucky => format!("20% chance of {n} more Hero Memories"),
            Base => format!("Base drops +{n}%"),
            Treasure => format!("All treasure drops +{n}%"),
            Rarity => format!("Drop rarity +{n}%"),
            ScrapAppear => format!("Memory Scraps appear +{n}%"),
            ScrapQuantity => format!("Memory Scrap quantity +{n}%"),
            ScrapMore => format!("{n} more Memory Scraps"),
            ScrapLucky => format!("20% chance of {n} more Memory Scraps"),
            ScrapTimes => format!("{n}% chance of {} times the Memory Scraps", self.times),
            ThreadAppear => format!("Memory Threads appear +{n}%"),
            ThreadQuantity => format!("Memory Thread quantity +{n}%"),
            ThreadMore => format!("{n} more Memory Thread{}", if n == 1.0 { "" } else { "s" }),
            ThreadLucky => format!("20% chance of {n} more Memory Threads"),
            ThreadTimes => format!("{n}% chance of {} times the Memory Threads", self.times),
            Invitation => format!("{n}% chance of a Void Sea Invitation"),
        }
    }
}

/// What the player is after.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Goal {
    /// Red Hero Memories.
    #[default]
    Memories,
    /// Scraps, Threads and Invitations, to sell.
    Sell,
}

/// What one sells for, after tax.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Prices {
    pub scrap: f64,
    pub thread: f64,
    pub invitation: f64,
}

/// What six Whispers are worth: red memories, or Flame Elementium when selling. Bonuses of one kind add up, and the
/// kinds multiply each other. Rarity only helps the base drops, not the memories a Whisper adds.
fn worth(have: &[Whisper], goal: Goal, p: &Prices) -> f64 {
    let sum = |w: What| have.iter().filter(|x| x.what == w).map(|x| x.n).sum::<f64>();
    let up = |w: What| 1.0 + sum(w) / 100.0;
    let times = |w: What| 1.0 + have.iter().filter(|x| x.what == w).map(|x| x.n * (x.times - 1.0)).sum::<f64>() / 100.0;
    match goal {
        Goal::Memories => {
            let base = MEMORIES * up(Base) * up(Treasure) * up(Appear) * up(Quantity);
            let more = sum(More) + 0.2 * sum(Lucky);
            base * (RED * up(Rarity)).min(1.0) + more * RED
        }
        Goal::Sell => {
            let scraps = (SCRAPS * up(Base) * up(ScrapAppear) * up(ScrapQuantity) + sum(ScrapMore) + 0.2 * sum(ScrapLucky)) * up(Treasure) * times(ScrapTimes);
            let threads = (THREADS * up(Base) * up(ThreadAppear) * up(ThreadQuantity) + sum(ThreadMore) + 0.2 * sum(ThreadLucky)) * up(Treasure) * times(ThreadTimes);
            scraps * p.scrap + threads * p.thread + sum(Invitation) / 100.0 * up(Treasure) * p.invitation
        }
    }
}

/// How much more a run is worth with one more Whisper, as a part of what it was.
fn gain(have: &[Whisper], more: Whisper, goal: Goal, p: &Prices) -> f64 {
    let before = worth(have, goal, p);
    let mut with = have.to_vec();
    with.push(more);
    if before > 0.0 { worth(&with, goal, p) / before - 1.0 } else { 0.0 }
}

struct Pattern {
    what: What,
    re: Regex,
}

fn patterns() -> &'static [Pattern] {
    static P: OnceLock<Vec<Pattern>> = OnceLock::new();
    P.get_or_init(|| {
        const N: &str = r"(\d+(?:[.,]\d+)?)";
        let p = |what, re: String| Pattern { what, re: Regex::new(&format!("(?i){re}")).expect("a pattern that works") };
        let mut out = vec![
            p(Lucky, format!(r"chance\s*for\s*{N}\s*additional\s*hero\s*memor")),
            p(Appear, format!(r"{N}\s*%?\s*chance\s*for\s*hero\s*memor\w*\s*to\s*appear")),
            p(Quantity, format!(r"{N}\s*%?\s*additional\s*hero\s*memor\w*\s*drop\s*quantit")),
            p(More, format!(r"{N}\s*additional\s*hero\s*memor")),
            p(Rarity, format!(r"{N}\s*%?\s*void\s*sea\s*treasure\W*s?\W*dro\w*\W*rarit")),
            p(Treasure, format!(r"{N}\s*%?\s*void\s*sea\s*treasure\W*s?\W*dro\w*\W*quantit")),
            p(Invitation, format!(r"{N}\s*%?\s*chance\s*for\s*\d+\s*additional\s*(?:void\s*sea\s*)?invit")),
        ];
        for (word, times, appear, quantity, lucky, more) in [
            (r"scraps?", ScrapTimes, ScrapAppear, ScrapQuantity, ScrapLucky, ScrapMore),
            (r"threads?", ThreadTimes, ThreadAppear, ThreadQuantity, ThreadLucky, ThreadMore),
        ] {
            let item = format!(r"memor\S?\s*{word}(?:\(s\))?");
            out.push(p(times, format!(r"{N}\s*%?\s*chance\s*for\s*{item}\s*\S{{0,2}}ropped.*?(?:multiplied\s*by\s*(\d)|(doubled)|(tripled))")));
            out.push(p(appear, format!(r"{N}\s*%?\s*chance\s*for\s*{item}\s*to\s*appear")));
            out.push(p(quantity, format!(r"{N}\s*%?\s*additional\s*{item}\s*drop\s*quantit")));
            out.push(p(lucky, format!(r"chance\s*for\s*{N}\s*additional\s*{item}")));
            out.push(p(more, format!(r"{N}\s*additional\s*{item}")));
        }
        out.push(p(Base, format!(r"{N}\s*%[^%]*?base\s*drop\s*quantit")));
        out
    })
}

/// The Whispers a text speaks of, in the order they stand, and whether every number is one the game has.
pub fn parse(text: &str) -> (Vec<Whisper>, bool) {
    static MARKS: OnceLock<Regex> = OnceLock::new();
    // A percent sign can be read as o/o, 0/0 or °/o.
    let marks = MARKS.get_or_init(|| Regex::new(r"(\d)\s*(?:o/o|0/0|[°º]/o)").expect("a pattern that works"));
    let text = marks.replace_all(text, "$1%");
    let mut found: Vec<(usize, usize, Whisper, bool)> = Vec::new();
    for p in patterns() {
        for c in p.re.captures_iter(&text) {
            let whole = c.get(0).expect("the whole match");
            if found.iter().any(|(a, b, _, _)| whole.start() < *b && *a < whole.end()) {
                continue;
            }
            let printed = &c[1];
            let known = p.what.known();
            let n: f64 = printed.replace(',', ".").parse().unwrap_or(0.0);
            // "21%" can come out as "2196" or "2100".
            let fixed = [Some(n), printed.strip_suffix("96").or(printed.strip_suffix("00")).and_then(|s| s.parse().ok())];
            let hit = fixed.into_iter().flatten().find(|v| known.contains(v));
            let times = c.get(2).and_then(|t| t.as_str().parse().ok()).unwrap_or(if c.get(4).is_some() { 3.0 } else { 2.0 });
            found.push((whole.start(), whole.end(), Whisper { what: p.what, n: hit.unwrap_or(n), times }, hit.is_some()));
        }
    }
    found.sort_by_key(|f| f.0);
    let sure = found.iter().all(|f| f.3);
    (found.into_iter().map(|f| f.2).collect(), sure)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Armament,
    Wonder,
    Wealth,
    Boss,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Side::Armament => "Armament",
            Side::Wonder => "Wonder",
            Side::Wealth => "Wealth",
            Side::Boss => "Boss",
        }
    }

    /// What its Whispers can be. The base drops come only from the Switch card.
    fn pool(self) -> &'static [What] {
        match self {
            Side::Armament => &[Appear, Quantity, More, Lucky],
            Side::Wonder => &[Treasure, Rarity, ScrapTimes, ThreadTimes],
            Side::Wealth => &[ScrapAppear, ScrapQuantity, ScrapMore, ScrapLucky, ThreadAppear, ThreadQuantity, ThreadMore, ThreadLucky],
            Side::Boss => &[Invitation],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Card {
    whisper: Option<Whisper>,
    sure: bool,
    at: Rect,
}

/// The run as far as it's known.
#[derive(Default)]
pub struct VoidSea {
    pub goal: Goal,
    pub prices: Prices,
    have: Vec<Whisper>,
    cards: Vec<Card>,
    /// The base drops behind the Switch button, once looked at.
    switch: Option<f64>,
}

type Read<'a> = &'a mut dyn FnMut(&Frame, Rect) -> Vec<TextLine>;

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("a pattern that works"))
}

/// The side a card's title names.
fn title(text: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"(?i)^\W*(?:whisper\s*of\s*(?:armament|wonder|wealth)|boss\s*whisper)\W*$").is_match(text)
}

fn joined(lines: &[&TextLine]) -> String {
    let mut l = lines.to_vec();
    // Row by row: lines whose middles are within half a line of each other share a row.
    l.sort_by_key(|t| t.at.y + t.at.h / 2);
    let mut rows: Vec<Vec<&TextLine>> = Vec::new();
    for t in l {
        let mid = t.at.y + t.at.h / 2;
        match rows.last_mut().filter(|r| (mid - (r[0].at.y + r[0].at.h / 2)).abs() * 2 <= r[0].at.h.max(t.at.h)) {
            Some(r) => r.push(t),
            None => rows.push(vec![t]),
        }
    }
    rows.iter_mut().for_each(|r| r.sort_by_key(|t| t.at.x));
    rows.concat().iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join(" ")
}

impl VoidSea {
    /// A new run starts.
    pub fn restart(&mut self) {
        self.have.clear();
        self.cards.clear();
        self.switch = None;
    }

    pub fn look(&mut self, frame: &Frame, read: Read) -> Look {
        static FLAMES: OnceLock<Regex> = OnceLock::new();
        static NEED: OnceLock<Regex> = OnceLock::new();
        static TERMINAL: OnceLock<Regex> = OnceLock::new();
        let (w, h) = (frame.w as i32, frame.h as i32);
        let panel_x = w * 4 / 5;
        let main = read(frame, Rect::new(0, 0, panel_x, h));
        let all = main.iter().map(|l| l.text.as_str()).collect::<Vec<_>>().join(" ");
        let flames = re(&FLAMES, r"(?i)put\s*in\s*void\s*sea|void\s*sea\s*flames").is_match(&all);
        let need = re(&NEED, r"(?i)need\s*(\d)\s*more\b.*whisper").is_match(&all);
        let terminal = re(&TERMINAL, r"(?i)\bswitch\b|select\s*a\s*seal|void\s*sea\s*terminal").is_match(&all);
        if !flames && !need && !terminal && !main.iter().any(|l| title(&l.text)) {
            return Look::NotHere;
        }
        let panel = self.panel(&read(frame, Rect::new(panel_x, 0, w - panel_x, h)));
        let mut advice = if flames {
            self.flames(&all)
        } else {
            let cards = self.read_cards(frame, &main, read);
            if cards.is_empty() {
                Advice { headline: "Nothing to choose on this screen".into(), ..Advice::default() }
            } else {
                self.choose(cards)
            }
        };
        if !panel && advice.headline != "Nothing to choose on this screen" {
            let note = "Open the Seal Whispers Owned panel on the right, so it can count the ones you have.";
            advice.doubt = Some(advice.doubt.map_or(note.to_string(), |d| format!("{d} {note}")));
        }
        advice.game = NAME;
        advice.unit = "gain";
        Look::Advice(advice)
    }

    /// The Whispers you own, from the panel on the right. False when it isn't there or can't be read.
    fn panel(&mut self, lines: &[TextLine]) -> bool {
        static COUNT: OnceLock<Regex> = OnceLock::new();
        let count = re(&COUNT, r"(\d)\s*/\s*6\s*$");
        let said = lines.iter().find_map(|l| count.captures(l.text.trim()).and_then(|c| c[1].parse::<usize>().ok()));
        let text = joined(&lines.iter().filter(|l| !count.is_match(l.text.trim())).collect::<Vec<_>>());
        let (found, sure) = parse(&text);
        let n = said.unwrap_or(found.len());
        if said.is_none() && found.is_empty() {
            return false;
        }
        if n == 0 {
            self.restart();
        } else if found.len() == n && sure {
            self.have = found;
        } else {
            return self.have.len() == n;
        }
        true
    }

    fn read_cards(&mut self, frame: &Frame, main: &[TextLine], read: Read) -> Vec<Card> {
        let h = frame.h as i32;
        let mut titles: Vec<Rect> = main.iter().filter(|l| title(&l.text)).map(|l| l.at).collect();
        titles.sort_by_key(|t| t.x);
        // Cards are about a third of the screen's height apart.
        let half = titles.windows(2).map(|t| (t[1].x + t[1].w / 2 - t[0].x - t[0].w / 2) / 2).filter(|d| *d > h / 20).min().unwrap_or(h * 16 / 100).min(h * 17 / 100);
        titles
            .iter()
            .map(|t| {
                let cx = t.x + t.w / 2;
                let body = Rect::new(cx - half, t.bottom(), half * 2, h * 13 / 100);
                let near: Vec<&TextLine> = main.iter().filter(|l| body.holds(l.at.x + l.at.w / 2, l.at.y + l.at.h / 2)).collect();
                let mut got = parse(&joined(&near));
                if got.0.len() != 1 || !got.1 {
                    // Once more, the card by itself and bigger.
                    let area = body.overlap(&frame.whole()).unwrap_or_default();
                    let closer = frame.crop(area).bigger(2);
                    let lines = read(&closer, closer.whole());
                    let again = parse(&joined(&lines.iter().collect::<Vec<_>>()));
                    if again.0.len() == 1 && (again.1 || got.0.len() != 1) {
                        got = again;
                    }
                }
                let at = Rect::new(cx - half * 9 / 10, t.y - t.h, half * 18 / 10, h * 16 / 100);
                Card { whisper: (got.0.len() == 1).then(|| got.0[0]), sure: got.1, at }
            })
            .collect()
    }

    fn choose(&mut self, cards: Vec<Card>) -> Advice {
        // Behind the Switch button there is one card, always base drops, instead of the three.
        if let [Card { whisper: Some(Whisper { what: Base, n, .. }), .. }] = cards.as_slice() {
            self.switch = Some(*n);
            if self.cards.is_empty() {
                let g = gain(&self.have, Whisper::new(Base, *n), self.goal, &self.prices);
                return Advice { headline: "Press Switch to see the other three".into(), why: format!("This one is worth {}.", percent(g)), ..Advice::default() };
            }
        } else {
            let same = |a: &[Card], b: &[Card]| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.whisper.is_none() || y.whisper.is_none() || x.whisper == y.whisper);
            if same(&self.cards, &cards) {
                // The same three again: a card that glows can be hard to read, so what was read before stands.
                for (old, new) in self.cards.iter_mut().zip(cards) {
                    if new.whisper.is_some() && (new.sure || !old.sure) {
                        *old = new;
                    }
                }
            } else {
                self.cards = cards;
                self.switch = None;
            }
        }
        if self.have.len() >= PICKS {
            return Advice { headline: "You have all six".into(), why: "Go in whenever you\u{2019}re ready.".into(), ..Advice::default() };
        }
        let unread: Vec<usize> = self.cards.iter().enumerate().filter(|(_, c)| c.whisper.is_none() || !c.sure).map(|(i, _)| i).collect();
        if !unread.is_empty() || self.cards.len() < 3 {
            return Advice { headline: "Can\u{2019}t read every card".into(), why: "Move the mouse off the cards and look again.".into(), ..Advice::default() };
        }
        if self.goal == Goal::Sell && self.prices == Prices::default() {
            return Advice { headline: "No prices yet".into(), why: "Without what Scraps and Threads sell for, the cards can\u{2019}t be compared.".into(), ..Advice::default() };
        }
        let place = |i: usize| ["the left card", "the middle card", "the right card"].get(i).copied().unwrap_or("Switch, then the card there");
        let mut options: Vec<(usize, Whisper, f64)> = self.cards.iter().enumerate().filter_map(|(i, c)| c.whisper.map(|w| (i, w))).chain(self.switch.map(|n| (3, Whisper::new(Base, n)))).map(|(i, w)| (i, w, gain(&self.have, w, self.goal, &self.prices))).collect();
        options.sort_by(|a, b| b.2.total_cmp(&a.2));
        let best = options[0];
        let mut a = Advice::default();
        let what = if self.goal == Goal::Memories { "red Hero Memories" } else { "what the run sells for" };
        if best.2 <= 1e-9 {
            a.headline = "None of these helps".into();
            a.why = if self.switch.is_none() { "Press Switch: the card there raises everything a little.".into() } else { format!("None of them raises {what}.") };
        } else if options.get(1).is_some_and(|o| best.2 - o.2 <= best.2 * CLOSE) {
            a.headline = format!("Take {} or {}", place(best.0), place(options[1].0));
            a.why = format!("They are worth the same: {} more {what}.", percent(best.2).trim_start_matches('+'));
        } else {
            a.headline = format!("Take {}", place(best.0));
            a.why = format!("{} raises {what} by {}.", best.1.label(), percent(best.2).trim_start_matches('+'));
        }
        a.choices = options.iter().map(|(i, w, g)| Choice { label: w.label(), value: percent(*g), best: *i == best.0 && best.2 > 1e-9 }).collect();
        if best.2 > 1e-9 {
            if let Some(c) = self.cards.get(best.0) {
                a.marks.push(Mark { x: f64::from(c.at.x), y: f64::from(c.at.y), w: f64::from(c.at.w), h: f64::from(c.at.h), turn: 0.0 });
            }
        }
        a
    }

    /// The seal screen: two flames, each promising a kind of Whisper of at least some quality. The colours are easy to
    /// see and hard to read off a picture, so this says how the flames compare and leaves the looking to the player.
    fn flames(&self, text: &str) -> Advice {
        if self.goal == Goal::Sell && self.prices == Prices::default() {
            return Advice { headline: "No prices yet".into(), why: "Without what Scraps and Threads sell for, the flames can\u{2019}t be compared.".into(), ..Advice::default() };
        }
        static PICKED: OnceLock<Regex> = OnceLock::new();
        let sides: &[Side] = if self.goal == Goal::Memories { &[Side::Armament, Side::Wonder] } else { &[Side::Wealth, Side::Wonder, Side::Boss] };
        let mut list: Vec<(f64, String, String)> = Vec::new();
        for side in sides {
            for (tier, color) in ["blue", "purple", "yellow"].iter().enumerate() {
                let all: Vec<f64> = side.pool().iter().flat_map(|w| w.known()[tier..4].iter().map(|n| gain(&self.have, Whisper::new(*w, *n), self.goal, &self.prices)).collect::<Vec<_>>()).collect();
                list.push((all.iter().sum::<f64>() / all.len() as f64, format!("{} flame, {color}", side.name()), format!("a {color} {}", side.name())));
            }
        }
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
        let picked = re(&PICKED, r"(?i)whisper\W*of\W*(arm|won|wea)\w*|(boss)\W*whisper").captures(text).and_then(|c| {
            let s = c.get(1).or(c.get(2))?.as_str().to_lowercase();
            [Side::Armament, Side::Wonder, Side::Wealth, Side::Boss].into_iter().find(|x| x.name().to_lowercase().starts_with(&s))
        });
        let mut why = String::from("Click a flame to see which Whisper it promises, then go by this list.");
        if let Some(p) = picked {
            why = format!("The one you picked promises a {} Whisper. {why}", p.name());
        }
        Advice {
            headline: format!("Best flame: {}", list[0].2),
            why,
            choices: list.iter().enumerate().map(|(i, (g, l, _))| Choice { label: l.clone(), value: percent(*g), best: i == 0 }).collect(),
            ..Advice::default()
        }
    }
}

fn percent(part: f64) -> String {
    format!("+{:.0}%", part * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(text: &str) -> Whisper {
        let (w, sure) = parse(text);
        assert!(sure, "{text}: {w:?}");
        assert_eq!(w.len(), 1, "{text}: {w:?}");
        w[0]
    }

    #[test]
    fn every_kind_is_read() {
        for (text, what, n) in [
            ("+28% chance for Hero Memories to appear among Void Sea Treasures' base drops", Appear, 28.),
            ("+32% additional Hero Memory drop quantity among Void Sea Treasures' base drops", Quantity, 32.),
            ("Void Sea Treasures drop 4 additional Hero Memory(s)", More, 4.),
            ("Void Sea Treasures have a 20% chance for 12 additional Hero Memory(s) to drop", Lucky, 12.),
            ("+18% Void Sea Treasure base drop quantity", Base, 18.),
            ("+21% Void Sea Treasure Drop Quantity", Treasure, 21.),
            ("+49% Void Sea Treasure DropRarity", Rarity, 49.),
            ("+14% chance for Memory Scraps to appear", ScrapAppear, 14.),
            ("+53% additional Memory Scrap drop quantity", ScrapQuantity, 53.),
            ("15 additional Memory Scrap(s)", ScrapMore, 15.),
            ("20% chance for 49 additional Memory Scrap(s) to drop", ScrapLucky, 49.),
            ("+42% chance for Memory Threads dropped by Void Sea Treasures to be multiplied by 2 time(s)", ThreadTimes, 42.),
            ("+84% chance for Memory Scraps dropped by Void Sea Treasures to be multiplied by 3 time(s)", ScrapTimes, 84.),
            ("40% chance for 1 additional Void Sea Invitation(s) to drop from Void Sea Treasures", Invitation, 40.),
        ] {
            let w = one(text);
            assert_eq!((w.what, w.n), (what, n), "{text}");
        }
        assert_eq!(one("+84% chance for Memory Scraps dropped to be multiplied by 3 time(s)").times, 3.0);
        assert_eq!(one("+21% chance for Memory Scraps dropped to be doubled").times, 2.0);
    }

    #[test]
    fn misread_numbers_are_fixed_or_said() {
        assert_eq!(one("+2196 additional Hero Memory drop quantity").n, 21.0);
        assert_eq!(one("+112o/o chance for Hero Memories to appear").n, 112.0);
        assert!(!parse("+77% chance for Hero Memories to appear").1, "77 isn't a number this can have");
        let (all, sure) = parse("+28% chance for Hero Memories to appear 2 additional Hero Memory(s) +14% Void Sea Treasure Drop Quantity");
        assert_eq!((all.iter().map(|w| w.what).collect::<Vec<_>>(), sure), (vec![Appear, More, Treasure], true));
    }

    #[test]
    fn kinds_multiply_and_repeats_add() {
        let p = Prices::default();
        let a = Whisper::new(Appear, 112.0);
        // A second one of the same kind helps less than the first, and a new kind isn't held back.
        assert!(gain(&[a], a, Goal::Memories, &p) < gain(&[], a, Goal::Memories, &p));
        let q = Whisper::new(Quantity, 42.0);
        assert!((gain(&[a], q, Goal::Memories, &p) - gain(&[], q, Goal::Memories, &p)).abs() < 1e-9);
        // Scraps do nothing for memories, and are everything when selling.
        let s = Whisper::new(ScrapQuantity, 140.0);
        assert_eq!(gain(&[], s, Goal::Memories, &p), 0.0);
        assert!(gain(&[], s, Goal::Sell, &Prices { scrap: 0.1, thread: 0.5, invitation: 8.0 }) > 0.5);
    }

    /// A made-up screen: three cards and the panel, as lines of text.
    fn screen(cards: [&str; 3], owned: &[&str]) -> impl FnMut(&Frame, Rect) -> Vec<TextLine> {
        let mut lines = vec![TextLine { text: "Switch".into(), at: Rect::new(1230, 350, 100, 30) }];
        for (i, c) in cards.iter().enumerate() {
            let cx = 1280 + (i as i32 - 1) * 454;
            lines.push(TextLine { text: "Whisper of Armament".into(), at: Rect::new(cx - 120, 830, 240, 26) });
            for (k, half) in c.split('|').enumerate() {
                lines.push(TextLine { text: half.into(), at: Rect::new(cx - 200, 880 + 26 * k as i32, 400, 20) });
            }
        }
        lines.push(TextLine { text: format!("Seal Whispers Owned {} / 6", owned.len()), at: Rect::new(2100, 300, 400, 30) });
        for (i, o) in owned.iter().enumerate() {
            lines.push(TextLine { text: (*o).into(), at: Rect::new(2100, 350 + 60 * i as i32, 400, 24) });
        }
        move |_, area| lines.iter().filter(|l| area.holds(l.at.x + l.at.w / 2, l.at.y + l.at.h / 2)).cloned().collect()
    }

    fn advice(v: &mut VoidSea, mut read: impl FnMut(&Frame, Rect) -> Vec<TextLine>) -> Advice {
        match v.look(&Frame::new(2560, 1440), &mut read) {
            Look::Advice(a) => a,
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn the_best_card_is_named_and_ringed() {
        let mut v = VoidSea::default();
        let a = advice(&mut v, screen(["2 additional Hero|Memory(s)", "+112% chance for Hero|Memories to appear", "+14% chance for Memory|Scraps to appear"], &["+9% Void Sea Treasure base drop quantity"]));
        assert_eq!(a.headline, "Take the middle card");
        assert_eq!(a.why, "Hero Memories appear +112% raises red Hero Memories by 112%.");
        assert_eq!(a.choices.iter().map(|c| c.value.as_str()).collect::<Vec<_>>(), ["+112%", "+18%", "+0%"]);
        assert!(a.choices[0].best && !a.choices[1].best && a.doubt.is_none());
        let m = a.marks[0];
        assert!(m.x < 1280.0 && m.x + m.w > 1280.0 && m.x > 1050.0 && m.y < 830.0 && m.y + m.h > 920.0, "{m:?}");
        // The Switch card joins the three once it has been looked at.
        let mut alone = vec![
            TextLine { text: "Switch".into(), at: Rect::new(1230, 350, 100, 30) },
            TextLine { text: "Whisper of Wonder".into(), at: Rect::new(1160, 830, 240, 26) },
            TextLine { text: "+36% Void Sea Treasure base drop quantity".into(), at: Rect::new(1080, 880, 400, 20) },
        ];
        alone.push(TextLine { text: "1 / 6".into(), at: Rect::new(2100, 300, 100, 30) });
        let a = advice(&mut v, move |_, area| alone.iter().filter(|l| area.holds(l.at.x + 5, l.at.y + 5)).cloned().collect());
        assert_eq!(a.choices.len(), 4);
        assert_eq!(a.headline, "Take the middle card");
    }

    #[test]
    fn a_card_that_cannot_be_read_gives_no_advice() {
        let mut v = VoidSea::default();
        let a = advice(&mut v, screen(["2 additional Hero Memory(s)", "+1l2% chnce Heo Mem", "+14% chance for Memory Scraps to appear"], &[]));
        assert_eq!(a.headline, "Can\u{2019}t read every card");
        assert!(a.marks.is_empty() && a.choices.is_empty());
        // Read again, now it works, and it's still the same three cards.
        let a = advice(&mut v, screen(["2 additional Hero Memory(s)", "+42% chance for Hero Memories to appear", "+14% chance for Memory Scraps to appear"], &[]));
        assert_eq!(a.headline, "Take the middle card");
    }

    #[test]
    fn flames_and_other_screens() {
        let mut v = VoidSea::default();
        let lines = vec![
            TextLine { text: "Put in Void Sea Flames".into(), at: Rect::new(1000, 100, 500, 40) },
            TextLine { text: "After defeating Pirates, a Whisper of Wonder of Rare quality or higher is guaranteed".into(), at: Rect::new(900, 1000, 700, 30) },
        ];
        let a = advice(&mut v, move |_, area| lines.iter().filter(|l| area.holds(l.at.x, l.at.y)).cloned().collect());
        assert_eq!(a.headline, "Best flame: a yellow Armament");
        assert_eq!(a.choices.len(), 6);
        assert!(a.why.starts_with("The one you picked promises a Wonder Whisper."));
        assert!(a.doubt.unwrap().contains("Seal Whispers Owned"));
        assert_eq!(v.look(&Frame::new(1920, 1080), &mut |_, _| vec![TextLine { text: "Backpack".into(), at: Rect::new(10, 10, 80, 20) }]), Look::NotHere);
    }
}
