//! Tartarus, the prison board of season 14. The reader and the solver are arcasti's Warden (GPL-3.0).

use crate::{Advice, Choice, Mark};
use hideout_sight::Frame;
use warden::app::session::{fingerprint, Session, Watch};
use warden::reader::model::WarningKind;
use warden::reader::panels::Screen;
use warden::reader::Rgba;

const NAME: &str = "Tartarus";
/// Games played out for every option.
const PLAYOUTS: usize = 600;
/// The cards and buttons under the board, on the reader's 1918 pixels wide picture: their middle and how far apart.
const MIDDLE: f64 = 959.0;
const PITCH: f64 = 345.0;
const OFF_BY: f64 = 30.0;
/// How often a row of choices with a gap in it is read again before saying so.
const TRIES: u32 = 4;

/// Away from Windows, text is read with the `tesseract` program, so the whole helper can be tested.
#[cfg(not(windows))]
pub fn read_with_tesseract() {
    let _ = warden::reader::ocr::STAND_IN.set(|i| {
        let f = Frame { w: i.w, h: i.h, rgba: i.data.clone() };
        let lines = hideout_sight::pretend::tesseract(&f).unwrap_or_default();
        lines.into_iter().map(|l| (l.text, [l.at.x as f32, l.at.y as f32, l.at.w as f32, l.at.h as f32])).collect()
    });
}

pub struct Tartarus {
    session: Session,
    watch: Watch,
    again: u32,
}

impl Default for Tartarus {
    fn default() -> Self {
        Tartarus { session: Session::new(PLAYOUTS, Vec::new(), None, None), watch: Watch::default(), again: 0 }
    }
}

impl Tartarus {
    /// A new picture of the game, four times a second. The board is read once it has stopped moving.
    pub fn see(&mut self, frame: Frame) {
        let img = Rgba { w: frame.w, h: frame.h, data: frame.rgba };
        if self.watch.sample(fingerprint(&img)) {
            self.session.read_live(img);
        }
    }

    /// Reads the next picture whatever it looks like.
    pub fn look_again(&mut self) {
        self.watch.read_next();
        self.again = 0;
    }

    /// Whether the advice may have changed since the last time.
    pub fn poll(&mut self) -> bool {
        let changed = self.session.poll();
        if self.session.wants_reread() {
            self.watch.read_next();
        }
        if changed && !self.session.scanning() {
            if self.whole() {
                self.again = 0;
            } else if self.again < TRIES {
                self.again += 1;
                self.watch.read_next();
            }
        }
        changed
    }

    /// Reads what's waiting and works it out before coming back, for tests.
    pub fn wait(&mut self) {
        self.session.wait();
    }

    /// Whether the board has been on the screen.
    pub fn here(&self) -> bool {
        self.session.reading.is_some() || self.session.run_over.is_some()
    }

    /// Whether the last picture showed the prison, and not only what was read before.
    pub fn seen_now(&self) -> bool {
        self.session.run_over.is_some() || self.session.reading.as_ref().is_some_and(|r| !r.kept_lines().iter().any(|l| l.contains("not on screen")))
    }

    /// The days left until the riot, told by the player.
    pub fn set_days(&mut self, days: u32) {
        let (tools, theme) = (self.session.tools.clone(), self.session.theme);
        self.session = Session::new(PLAYOUTS, tools, theme, Some(days));
        self.look_again();
    }

    /// Why nothing can be read on this PC at all.
    pub fn problem() -> Option<String> {
        warden::reader::ocr::problem().map(|_| "Windows can\u{2019}t read English text on this PC yet. In Windows Settings, add English (United States) under Language and region, with its text recognition.".to_string())
    }

    /// What was read, for finding out why something looks wrong.
    pub fn told(&self) -> String {
        let row = self.session.panels().map(|p| format!("{:?} {:?} at {:?}", p.doors, p.decision, p.spots.iter().map(|s| s.2 .0).collect::<Vec<_>>())).unwrap_or_default();
        match &self.session.reading {
            Some(r) => format!("{:?}, {:?} days left, {row}, {:?}", r.screen, r.days_left, r.warnings.iter().map(|w| w.text.as_str()).collect::<Vec<_>>()),
            None => format!("nothing read{}", self.session.missed.as_ref().map(|m| format!(": {m}")).unwrap_or_default()),
        }
    }

    /// Whether every card or button in the row under the board was read. They always sit evenly around the middle, so
    /// a missing one shows as a gap or a row that is off to one side.
    fn whole(&self) -> bool {
        let Some(p) = self.session.panels() else { return true };
        if !matches!(p.screen, Screen::Patrol | Screen::Manage) {
            return true;
        }
        if p.doors.iter().any(Option::is_none) || p.spots.is_empty() {
            return false;
        }
        // One card alone could be any stray number, unless the heading says it's the door screen.
        if p.screen == Screen::Patrol && p.spots.len() == 1 && !p.headed {
            return false;
        }
        let xs: Vec<f64> = p.spots.iter().map(|s| f64::from(s.2 .0)).collect();
        let middle = xs.iter().sum::<f64>() / xs.len() as f64;
        (middle - MIDDLE).abs() <= OFF_BY && xs.windows(2).all(|w| (w[1] - w[0] - PITCH).abs() <= OFF_BY)
    }

    pub fn advice(&self) -> Option<Advice> {
        let say = |headline: &str, why: &str| Some(Advice { game: NAME, headline: headline.into(), why: why.into(), ..Advice::default() });
        if self.session.run_over.is_some() {
            return say("This run is over", "");
        }
        let r = self.session.reading.as_ref()?;
        let kept = !r.kept_lines().is_empty();
        if !kept && !self.whole() {
            return say("Can\u{2019}t read every choice", "Move the mouse off the cards. It looks again by itself.");
        }
        if r.days_left.is_none() {
            return Some(Advice { ask: Some("days"), ..say("How many days are left?", "The number at the top couldn\u{2019}t be read. Click it once and it counts along.")? });
        }
        let picks = matches!(r.screen, Screen::InstrumentPick | Screen::TreasurePick);
        let Some(best) = self.session.advice() else {
            return if self.session.solving { say("Working it out", "") } else { say("Nothing to choose right now", "") };
        };
        if r.screen == Screen::PrisonStatus {
            return say("Nothing to choose on this screen", "");
        }
        let mut a = Advice { game: NAME, headline: best.label.clone(), why: plain(&self.session.why_shown(&best)), ..Advice::default() };
        let ranking = &self.session.ranking;
        if ranking.len() > 1 {
            a.unit = "loot";
            a.choices = ranking.iter().enumerate().take(4).map(|(i, o)| Choice { label: o.label.clone(), value: format!("{:.2}", o.mean), best: best.option == Some(i) }).collect();
        }
        if let Some((x, y, w, h)) = self.session.mark() {
            let (x, y, w, h) = (f64::from(x), f64::from(y), f64::from(w), f64::from(h));
            a.marks.push(Mark { x: x - w, y: y - h, w: w * 2.0, h: h * 2.0, turn: 0.0 });
        }
        let blind = picks && r.warnings.iter().any(|w| w.kind == WarningKind::Read && w.text.starts_with("The pick covers the board and no board"));
        a.doubt = if kept {
            Some("This is from the last time the whole board was in view.".into())
        } else if blind {
            Some("It hasn\u{2019}t seen your board yet. Press View Prison Status once so it can.".into())
        } else {
            hard_to_read(&r.warnings.iter().filter(|w| w.kind == WarningKind::Read && !w.text.contains("shows no rarity glow")).filter_map(|w| w.cell).collect::<Vec<_>>())
        };
        Some(a)
    }
}

/// The cells that were read without being sure of them, counted from 0.
fn hard_to_read(cells: &[usize]) -> Option<String> {
    let mut n: Vec<usize> = cells.iter().map(|c| c + 1).collect();
    n.sort_unstable();
    n.dedup();
    let list: Vec<String> = n.iter().map(usize::to_string).collect();
    match list.as_slice() {
        [] => None,
        [one] => Some(format!("Cell {one} was hard to read. Check that this fits.")),
        [first @ .., last] => Some(format!("Cells {} and {last} were hard to read. Check that this fits.", first.join(", "))),
    }
}

/// The solver's reasons in everyday words.
fn plain(why: &str) -> String {
    let inside = |start: &str| why.strip_prefix(start).and_then(|r| r.strip_suffix(").")).map(String::from);
    if why == "The playouts rate it best." {
        return "It did best in the test games.".into();
    }
    if let Some(other) = inside("The playouts rate it as good as the strategy's pick (") {
        return format!("In the test games it did as well as this: {other}.");
    }
    if let Some(other) = inside("The playouts found a better move than the strategy's pick (") {
        return format!("In the test games it did better than this: {other}.");
    }
    why.replace("The playouts can't tell it from the others.", "The others did about as well in the test games.")
        .replace("The playouts can't tell it from ", "In the test games it did about as well as ")
        .replace(" in training", " in the solver\u{2019}s practice games")
}

#[cfg(test)]
mod tests {
    use super::{hard_to_read, plain};
    use warden::board::{build_state, Model};
    use warden::solver::solve::solve;
    use warden::solver::TUNED;

    #[test]
    fn a_saved_board_gets_a_ranking() {
        let Ok(json) = std::fs::read_to_string("../../samples/tli-warden/tests/boards/manage.json") else { return };
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        let m: Model = serde_json::from_value(v.get("model").cloned().unwrap_or(v)).unwrap();
        let (state, problems) = build_state(&m, 7);
        assert!(problems.is_empty(), "{problems:?}");
        let options = solve(&state, 60, 7, &TUNED);
        assert!(options.len() > 1 && options[0].mean >= options[1].mean);
    }

    #[test]
    fn reasons_and_doubts_read_like_speech() {
        assert_eq!(plain("The playouts rate it as good as the strategy's pick (Go to cell 8)."), "In the test games it did as well as this: Go to cell 8.");
        assert_eq!(plain("The playouts can't tell it from the others."), "The others did about as well in the test games.");
        assert_eq!(plain("A new Inmate."), "A new Inmate.");
        assert_eq!(hard_to_read(&[]), None);
        assert_eq!(hard_to_read(&[5]).unwrap(), "Cell 6 was hard to read. Check that this fits.");
        assert_eq!(hard_to_read(&[12, 5, 5, 9]).unwrap(), "Cells 6, 10 and 13 were hard to read. Check that this fits.");
    }
}
