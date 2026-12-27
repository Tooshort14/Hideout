//! Vorax's Surgical Preparation. The reader and the solver are DinoRaos' vorax-solver-rs (MIT), and `look` follows its
//! pipeline.rs: read the board, follow the instruments through the game, ask the advisor.

use crate::{Advice, Choice, Look, Mark};
use hideout_sight::Frame;
use vorax::advisor::{advise_plan, Best, ScreenPhase};
use vorax_scan::layout::layout_at;
use vorax_scan::live::{carried_round, Settler, Trigger};
pub use vorax_scan::live::Trigger as Why;
use vorax_scan::pixels::Img;
use vorax_scan::reading::{Problem, Reading};
use vorax_scan::titles::{pictures, read_best, read_icons};
use vorax_scan::track::{track_instruments, InstrumentTracker};
use vorax_scan::window::{crop_to, windowed_game};
use vorax_scan::{scan, scan_data};

/// Games played out for every option.
const FUTURES: u32 = 1024;
/// A card's face, in the reader's reference pixels.
const CARD: (f64, f64) = (230.0, 340.0);

pub struct Vorax {
    settler: Settler,
    tracker: InstrumentTracker,
    /// The Intern Shelley level.
    pub shelley: i32,
    instrument_rerolls: Option<i32>,
    potion_rerolls: Option<i32>,
    round: Option<i32>,
    /// Rounds 11 to 13 were reached.
    protocols: bool,
}

/// 512000 as "512,000".
fn thousands(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 && c != '-' {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn from_img(i: &Img) -> Frame {
    Frame { w: i.width, h: i.height, rgba: i.data.clone() }
}

impl Vorax {
    pub fn new(shelley: i32) -> Vorax {
        Vorax { settler: Settler::default(), tracker: InstrumentTracker::default(), shelley, instrument_rerolls: None, potion_rerolls: None, round: None, protocols: false }
    }

    /// New lines of the game's log: they say when the board changed.
    pub fn feed(&mut self, lines: &[String], now_ms: f64) {
        self.settler.feed(lines, now_ms);
    }

    /// Whether it's time to look, and why.
    pub fn due(&mut self, now_ms: f64) -> Option<Trigger> {
        self.settler.due(now_ms)
    }

    /// The Vorax screen was closed.
    pub fn over(&self) -> bool {
        self.settler.over
    }

    /// `read`: text in a picture of dark letters on white. Without one, cards go by their pictures.
    pub fn look(&mut self, frame: Frame, trigger: Option<Trigger>, read: Option<&mut dyn FnMut(&Frame) -> String>) -> Look {
        let data = scan_data();
        let whole = Img { width: frame.w, height: frame.h, data: frame.rgba };
        let area = windowed_game(&whole);
        let (dx, dy) = area.as_ref().map_or((0.0, 0.0), |a| (a.x, a.y));
        let img = area.map_or_else(|| whole.clone(), |a| crop_to(&whole, &a));
        let names = scan(&img, data, false);
        let (hand_dy, ui) = (names.hand_dy.unwrap_or(0.0), names.ui());
        let pics = |phase: &str, size: usize, slots: &[usize]| pictures(&img, data, phase, size, slots, hand_dy, ui);
        let mut reading = match read {
            Some(read) => {
                let mut f = |i: &Img| read(&from_img(i));
                read_best(&img, names, data, &mut f, Some(&pics))
            }
            None => read_icons(&img, names, data, Some(&pics)),
        };
        if reading.has(|p| matches!(p, Problem::Animating)) {
            return Look::Again;
        }
        if reading.has(|p| matches!(p, Problem::NotFound)) {
            return Look::NotHere;
        }
        // The same game opened again (Escape and back) goes on; anything else that opens is a new one.
        let sure_round = reading.fields.get("round").is_some_and(|f| f.sure).then_some(reading.state.round.unwrap_or(1));
        let opened = trigger.map(|t| t.name()) == Some("screen");
        let goes_on = opened && matches!((self.round, sure_round), (Some(b), Some(n)) if n > 1 && b < 13 && n >= b);
        let fresh = opened && !goes_on;
        if fresh {
            (self.instrument_rerolls, self.potion_rerolls, self.protocols) = (None, None, false);
        }
        let protocol = reading.state.phase == ScreenPhase::Protocol;
        if self.protocols && !protocol && reading.state.hand.is_empty() {
            return Look::NotHere;
        }
        self.protocols |= protocol;
        let tr = track_instruments(&self.tracker, &reading, fresh.then_some("screen").or_else(|| trigger.filter(|_| !opened).map(|t| t.name())));
        self.tracker = tr.tracker.clone();
        reading.state.instruments = tr.instruments.clone();
        reading.state.instrument_rounds = Some(tr.rounds.clone());
        self.settle_round(&mut reading, goes_on);
        reading.state.shelley = Some(self.shelley);
        self.settle_rerolls(&mut reading);
        self.round = reading.state.round;
        if protocol {
            return Look::Advice(Advice { game: "Vorax", headline: "Last rounds".into(), why: "Nothing to pick between here.".into(), ..Advice::default() });
        }
        Look::Advice(self.advise(&reading, &img, (dx, dy)))
    }

    fn settle_round(&self, reading: &mut Reading, goes_on: bool) {
        let read = reading.state.round.unwrap_or(1);
        let impossible = (reading.state.phase == ScreenPhase::Protocol && read < 11) || (goes_on && self.round.is_some_and(|b| read < b));
        if let Some(f) = reading.fields.get("round").filter(|f| !f.sure || impossible) {
            reading.state.round = Some(carried_round(self.round.or(Some(1)), reading.state.phase, f.guess.as_deref()));
        }
    }

    /// Rerolls left: as read for sure, else as last read this game, else what a game starts with.
    fn settle_rerolls(&mut self, reading: &mut Reading) {
        let sure = reading.fields.get("refreshes").is_some_and(|f| f.sure);
        if reading.state.phase == ScreenPhase::Instrument {
            if sure {
                self.instrument_rerolls = reading.state.instrument_refreshes;
            }
            return;
        }
        if reading.state.phase == ScreenPhase::Potion {
            if sure && reading.state.potion_refreshes.is_some() {
                self.potion_rerolls = reading.state.potion_refreshes;
            }
            reading.state.potion_refreshes = Some(self.potion_rerolls.unwrap_or(vorax::data().default_settings.potion_refreshes));
        }
        if reading.state.instrument_refreshes.is_none() {
            let start = [0, 1, 1, 2, 2, 2].get((self.shelley - 1).clamp(0, 5) as usize).copied().unwrap_or(0);
            reading.state.instrument_refreshes = Some(self.instrument_rerolls.unwrap_or(start));
        }
    }

    fn advise(&self, reading: &Reading, img: &Img, (dx, dy): (f64, f64)) -> Advice {
        let state = &reading.state;
        let plan = advise_plan(state, Some(FUTURES), true);
        let l = layout_at(img.width, img.height, reading.ui()).shifted_hand(reading.hand_dy.unwrap_or(0.0));
        let size = reading.hand_ranks.as_ref().map(|r| r.len()).filter(|n| *n > 0).or(reading.hand_size).unwrap_or(3);
        // Cards that couldn't be read are missing from the hand: which place on the screen each of the others has.
        let unread: Vec<usize> = reading
            .problems
            .iter()
            .filter_map(|p| match p {
                Problem::UnknownArt { field, .. } => field.strip_prefix("hand").and_then(|j| j.parse().ok()),
                _ => None,
            })
            .collect();
        let at: Vec<usize> = (0..size).filter(|j| !unread.contains(j)).collect();
        let pos = l.hand_at(size);
        // Counted up to the target, so an average close to it means nearly every game gets there.
        let score = |x: f64| thousands((x / 1000.0).round() as i64 * 1000);
        let goal = thousands(vorax::value::TARGET);
        let card = |i: usize| state.hand.get(i).cloned().unwrap_or_else(|| format!("card {}", i + 1));
        let mut a = Advice { game: "Vorax", unit: "score", ..Advice::default() };
        let tanks = |targets: &[u8]| {
            let t: Vec<String> = targets.iter().map(|t| (t + 1).to_string()).collect();
            match t.len() {
                0 => String::new(),
                1 => format!(" on tank {}", t[0]),
                _ => format!(" on tanks {}", t.join(" and ")),
            }
        };
        let mut reached = None;
        match &plan.best {
            Best::Nothing => {
                a.headline = "Take any card".into();
                a.why = "None of them changes the score.".into();
            }
            Best::Refresh => {
                a.headline = "Reroll the cards".into();
                reached = plan.refresh_end;
                let r = l.refresh;
                a.marks.push(Mark { x: r.x - 0.35 * r.w + dx, y: r.y - 0.45 * r.h + dy, w: r.w * 1.7, h: r.h * 1.9, turn: 0.0 });
            }
            Best::Card(r) => {
                a.headline = format!("Take {}{}", card(r.index), tanks(&r.targets));
                reached = r.end;
                if let Some(c) = at.get(r.index).and_then(|slot| pos.get(*slot)) {
                    let (w, h) = (CARD.0 * l.k, CARD.1 * l.k);
                    a.marks.push(Mark { x: c.cx - w / 2.0 + dx, y: c.cy - h / 2.0 + dy, w, h, turn: c.angle });
                }
                for t in r.targets.iter().filter(|t| **t < 6) {
                    let g = l.tank_glass[*t as usize];
                    a.marks.push(Mark { x: g.x + dx, y: g.y + dy, w: g.w, h: g.h, turn: 0.0 });
                }
            }
        }
        if let Some(e) = reached {
            a.why = format!("Playing on from here ends around {}.", score(e.activity));
            if e.reached >= 0.01 {
                a.why.push_str(&format!(" {:.0}% of the time it reaches {goal}.", e.reached * 100.0));
            }
        } else if plan.note.is_some() {
            a.why = "This one is always worth taking.".into();
        }
        // Each card once, with the best it can do.
        let best_card = match &plan.best {
            Best::Card(r) => Some(r.index),
            _ => None,
        };
        for i in 0..state.hand.len() {
            let Some(r) = plan.ranking.iter().filter(|r| r.index == i).max_by(|x, y| x.value.total_cmp(&y.value)) else { continue };
            let value = r.end.as_ref().map(|e| score(e.activity)).unwrap_or_default();
            a.choices.push(Choice { label: card(i), value, best: best_card == Some(i) });
        }
        if let Some(e) = &plan.refresh_end {
            a.choices.push(Choice { label: "Reroll".into(), value: score(e.activity), best: matches!(plan.best, Best::Refresh) });
        }
        if at.is_empty() && !unread.is_empty() {
            return Advice { game: "Vorax", headline: "Can\u{2019}t read the cards".into(), why: "No advice for this board.".into(), ..Advice::default() };
        }
        if !unread.is_empty() {
            let which: Vec<String> = unread.iter().map(|j| (j + 1).to_string()).collect();
            a.doubt = Some(if which.len() == 1 { format!("Card {} couldn\u{2019}t be read, so the advice leaves it out.", which[0]) } else { format!("Cards {} couldn\u{2019}t be read, so the advice leaves them out.", which.join(" and ")) });
        }
        a
    }
}
