//! Mistville: fifteen days on a 5 by 5 board. Written from the rules players have published; how often each kind of
//! cell comes up isn't published, so beyond the three Sanatoriums and three Banks every board has, a hidden cell is
//! taken to be an ordinary one.

use crate::dice::Dice;
use crate::{Advice, Choice};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const NAME: &str = "Mistville";
pub const SIDE: usize = 5;
const CELLS: usize = SIDE * SIDE;
/// What exploring costs, by day.
const EXPLORE: [i32; 15] = [3, 4, 5, 6, 7, 8, 10, 12, 16, 20, 24, 30, 36, 42, 50];
/// What removing a stele costs, by day.
const REMOVE: [i32; 15] = [10, 10, 10, 12, 14, 16, 20, 24, 30, 36, 42, 50, 60, 80, 100];
const SANATORIUM: i32 = 20;
/// The Clock Tower is never closer than this to where you wake up.
const TOWER_FROM: usize = 4;
/// On odd days the Clock Tower is a fight: players advise to keep this much.
const FIGHT: i32 = 30;
const GAMES: u64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Spot {
    /// Where you wake up, and anything else that opens what is next to it.
    Open,
    Tower,
    Sanatorium,
    /// Opens nothing.
    Ruins,
    /// Seals what is next to it until it is removed.
    Stele,
    /// A stele that costs twice as much to remove.
    Anxiety,
    /// A stele that seals all eight cells around it.
    Blindness,
}

impl Spot {
    fn stele(self) -> bool {
        matches!(self, Spot::Stele | Spot::Anxiety | Spot::Blindness)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Day {
    pub day: usize,
    pub sanity: i32,
    pub most: i32,
    /// What exploring costs right now, when something changed it.
    pub cost: Option<i32>,
    pub start: usize,
    /// Cells you've opened, by number: rows of five from the top left.
    pub cells: BTreeMap<usize, Spot>,
}

impl Default for Day {
    fn default() -> Self {
        Day { day: 1, sanity: 120, most: 120, cost: None, start: 12, cells: BTreeMap::new() }
    }
}

fn far(a: usize, b: usize) -> usize {
    (a / SIDE).abs_diff(b / SIDE) + (a % SIDE).abs_diff(b % SIDE)
}

/// The cells next to one: up, down, left and right, or all eight.
fn next_to(c: usize, corners: bool) -> impl Iterator<Item = usize> {
    (0..CELLS).filter(move |o| *o != c && if corners { (c / SIDE).abs_diff(o / SIDE) <= 1 && (c % SIDE).abs_diff(o % SIDE) <= 1 } else { far(c, *o) == 1 })
}

pub fn cell_name(c: usize) -> String {
    format!("{}{}", (b'A' + (c / SIDE) as u8) as char, c % SIDE + 1)
}

/// A move: a cell to open, a stele to remove, or going in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "do")]
pub enum Step {
    Explore { cell: usize },
    Remove { cell: usize },
    Enter,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chance {
    pub step: Step,
    /// Boards out of all played on which the day still ends at the Clock Tower.
    pub finish: f64,
    /// How likely this very cell is the Clock Tower.
    pub tower: f64,
    /// Sanity at the start of the next day, on the boards that get there.
    pub tomorrow: f64,
}

impl Day {
    /// What exploring a cell costs today, unless something changed it.
    pub fn usual_cost(&self) -> i32 {
        EXPLORE[self.day.clamp(1, 15) - 1]
    }

    pub fn cost_now(&self) -> i32 {
        self.cost.unwrap_or(self.usual_cost())
    }

    fn removal(&self, s: Spot) -> i32 {
        REMOVE[self.day.clamp(1, 15) - 1] * if s == Spot::Anxiety { 2 } else { 1 }
    }

    /// Sanity a new day gives back.
    fn rest(&self) -> i32 {
        10 + self.most * 3 / 10
    }

    fn tomorrow(&self, sanity: i32) -> i32 {
        (sanity + self.rest()).min(self.most)
    }

    fn spots(&self) -> [Option<Spot>; CELLS] {
        let mut out = [None; CELLS];
        out[self.start.min(CELLS - 1)] = Some(Spot::Open);
        for (c, s) in self.cells.iter().filter(|(c, _)| **c < CELLS) {
            out[*c] = Some(*s);
        }
        out
    }

    /// Where the Clock Tower can still be.
    pub fn towers(&self) -> Vec<usize> {
        let spots = self.spots();
        if let Some(t) = spots.iter().position(|s| *s == Some(Spot::Tower)) {
            return vec![t];
        }
        let hidden = |least: usize| (0..CELLS).filter(|c| spots[*c].is_none() && far(*c, self.start) >= least).collect::<Vec<_>>();
        let there = hidden(TOWER_FROM);
        if there.is_empty() { hidden(0) } else { there }
    }

    /// Every step you can take, the one most likely to finish the day first.
    pub fn rank(&self, games: u64) -> Vec<Chance> {
        let spots = self.spots();
        let towers = self.towers();
        let found = spots.contains(&Some(Spot::Tower));
        let mut steps: Vec<Step> = (0..CELLS).filter(|c| can_open(&spots, *c)).map(|cell| Step::Explore { cell }).collect();
        steps.extend((0..CELLS).filter(|c| spots[*c].is_some_and(Spot::stele)).map(|cell| Step::Remove { cell }));
        if found && reachable_tower(&spots) {
            steps.push(Step::Enter);
        }
        let mut out: Vec<Chance> = steps
            .into_iter()
            .filter_map(|step| {
                let price = match step {
                    Step::Explore { .. } => self.cost_now(),
                    Step::Remove { cell } => self.removal(spots[cell].unwrap_or(Spot::Stele)),
                    Step::Enter => 0,
                };
                // At 0 Sanity the whole run ends.
                if price >= self.sanity {
                    return None;
                }
                let (mut done, mut hit, mut sum) = (0u64, 0u64, 0i64);
                for k in 0..games {
                    let mut dice = Dice::new(k + 7);
                    let mut g = self.hidden(&spots, &towers, &mut dice);
                    if step == Step::Enter {
                        done += 1;
                        sum += i64::from(self.tomorrow(self.sanity));
                        continue;
                    }
                    g.sanity -= price;
                    match step {
                        Step::Explore { cell } => {
                            hit += u64::from(g.tower == cell);
                            g.open(cell);
                        }
                        Step::Remove { cell } => g.spots[cell] = Some(Spot::Open),
                        Step::Enter => {}
                    }
                    if let Some(left) = g.search(self.cost_now(), &towers) {
                        done += 1;
                        sum += i64::from(self.tomorrow(left));
                    }
                }
                let n = games as f64;
                Some(Chance { step, finish: done as f64 / n, tower: hit as f64 / n, tomorrow: if done > 0 { sum as f64 / done as f64 } else { 0.0 } })
            })
            .collect();
        // A step that costs nothing tomorrow and doesn't risk today comes before going in: it may find something.
        let worth = |c: &Chance| (c.finish * 1000.0).round() * 1000.0 + c.tomorrow;
        out.sort_by(|a, b| worth(b).total_cmp(&worth(a)).then(b.tower.total_cmp(&a.tower)));
        out
    }

    /// A board in the head: the Clock Tower somewhere it can be, and the Sanatoriums not found yet.
    fn hidden(&self, spots: &[Option<Spot>; CELLS], towers: &[usize], dice: &mut Dice) -> Board {
        let tower = towers[dice.below(towers.len())];
        let mut truth = [Spot::Open; CELLS];
        let mut hidden: Vec<usize> = (0..CELLS).filter(|c| spots[*c].is_none() && *c != tower).collect();
        let found = spots.iter().filter(|s| **s == Some(Spot::Sanatorium)).count();
        for _ in found..3 {
            if hidden.is_empty() {
                break;
            }
            let c = hidden.swap_remove(dice.below(hidden.len()));
            truth[c] = Spot::Sanatorium;
        }
        truth[tower] = Spot::Tower;
        Board { spots: *spots, truth, tower, sanity: self.sanity, most: self.most }
    }

    pub fn advice(&self) -> Advice {
        self.advised().0
    }

    /// The advice, and the step it means.
    pub fn advised(&self) -> (Advice, Option<Step>) {
        let mut a = Advice { game: NAME, unit: "chance", ..Advice::default() };
        let spots = self.spots();
        let found = spots.contains(&Some(Spot::Tower));
        let ranked = self.rank(GAMES);
        let Some(best) = ranked.first().copied() else {
            a.headline = "Nothing left you can afford".into();
            a.why = "Every step costs more Sanity than you have. Food or the Trader may still help.".into();
            return (a, None);
        };
        let odd = self.day % 2 == 1;
        // Sanity above this is lost overnight anyway.
        let full = self.most - self.rest();
        let spare = self.sanity - full.max(if odd { FIGHT } else { 0 });
        let label = |s: Step| match s {
            Step::Explore { cell } => format!("Explore {}", cell_name(cell)),
            Step::Remove { cell } => format!("Remove the stele at {}", cell_name(cell)),
            Step::Enter => "Go to the Clock Tower".into(),
        };
        let mut pick = best;
        if found && ranked.iter().any(|c| c.step == Step::Enter) {
            pick = *ranked.iter().find(|c| c.step == Step::Enter).unwrap_or(&best);
            let free = ranked.iter().find(|c| matches!(c.step, Step::Explore { .. }));
            match free.filter(|_| spare >= self.cost_now()) {
                Some(f) => {
                    pick = *f;
                    a.why = format!("You can spend {spare} Sanity today and still start tomorrow full, so it\u{2019}s free to look around for Banks and Old Stuff.");
                }
                None => {
                    a.why = format!("You start tomorrow with {:.0} of {}.", pick.tomorrow, self.most);
                    if odd && self.sanity < FIGHT {
                        a.doubt = Some(format!("It\u{2019}s a fight on odd days, and you have less than {FIGHT} Sanity."));
                    } else if odd {
                        a.why.push_str(" It\u{2019}s a fight today.");
                    }
                }
            }
        } else if let Step::Remove { .. } = pick.step {
            a.why = "It blocks the way to where the Clock Tower can still be.".into();
        } else {
            let n = self.towers().len();
            let places = if n == 1 { "only 1 place".to_string() } else { format!("{n} places") };
            a.why = format!("The Clock Tower can be in {places}. This way finds it in {:.0}% of the boards played out.", pick.finish * 100.0);
        }
        a.headline = label(pick.step);
        a.choices = ranked.iter().take(5).map(|c| Choice { label: label(c.step), value: format!("{:.0}%", c.finish * 100.0), best: c.step == pick.step }).collect();
        if !a.choices.iter().any(|c| c.best) {
            a.choices.pop();
            a.choices.push(Choice { label: label(pick.step), value: format!("{:.0}%", pick.finish * 100.0), best: true });
        }
        (a, Some(pick.step))
    }

    /// The Clock Tower ended the day: a new board, with the Sanity a new day gives.
    pub fn next(&self) -> Day {
        Day { day: (self.day + 1).min(15), sanity: self.tomorrow(self.sanity), most: self.most, ..Day::default() }
    }
}

/// A closed cell that something open is next to, and no stele seals.
fn can_open(spots: &[Option<Spot>; CELLS], c: usize) -> bool {
    spots[c].is_none() && !sealed(spots, c) && next_to(c, false).any(|o| spots[o].is_some_and(|s| !s.stele() && s != Spot::Ruins))
}

fn sealed(spots: &[Option<Spot>; CELLS], c: usize) -> bool {
    next_to(c, true).any(|o| match spots[o] {
        Some(Spot::Blindness) => true,
        Some(s) if s.stele() => far(o, c) == 1,
        _ => false,
    })
}

fn reachable_tower(spots: &[Option<Spot>; CELLS]) -> bool {
    spots.iter().position(|s| *s == Some(Spot::Tower)).is_some_and(|t| !sealed(spots, t))
}

struct Board {
    spots: [Option<Spot>; CELLS],
    truth: [Spot; CELLS],
    tower: usize,
    sanity: i32,
    most: i32,
}

impl Board {
    fn open(&mut self, c: usize) {
        self.spots[c] = Some(self.truth[c]);
        if self.truth[c] == Spot::Sanatorium {
            self.sanity = (self.sanity + SANATORIUM).min(self.most);
        }
    }

    /// Goes on opening cells, always the one that gets closest to where the Clock Tower can still be. The Sanity left
    /// when it's found, or None when the Sanity runs out first.
    fn search(&mut self, cost: i32, towers: &[usize]) -> Option<i32> {
        for _ in 0..CELLS {
            if self.spots[self.tower] == Some(Spot::Tower) {
                return Some(self.sanity);
            }
            if self.sanity <= cost {
                return None;
            }
            let left: Vec<usize> = towers.iter().copied().filter(|t| self.spots[*t].is_none()).collect();
            let pick = (0..CELLS).filter(|c| can_open(&self.spots, *c)).min_by_key(|c| {
                let near = left.iter().map(|t| far(*c, *t)).min().unwrap_or(9);
                let sum: usize = left.iter().map(|t| far(*c, *t)).sum();
                (near, sum)
            })?;
            self.sanity -= cost;
            self.open(pick);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tower_is_never_close() {
        let d = Day::default();
        assert_eq!(d.towers(), vec![0, 4, 20, 24], "from the middle only the corners are four steps away");
        let d = Day { start: 0, ..Day::default() };
        assert!(d.towers().iter().all(|t| far(0, *t) >= 4) && d.towers().len() == 15);
        assert_eq!(cell_name(0), "A1");
        assert_eq!(cell_name(17), "D3");
    }

    #[test]
    fn a_known_tower_with_sanity_to_spare() {
        // Day 2, 82 of 120, cost 4: tomorrow starts full from 74, so one detour is free and two are.
        let mut d = Day { day: 2, sanity: 82, ..Day::default() };
        d.cells.insert(13, Spot::Open);
        d.cells.insert(14, Spot::Open);
        d.cells.insert(19, Spot::Tower);
        let a = d.advice();
        assert!(a.headline.starts_with("Explore"), "{a:?}");
        assert!(a.why.contains("8 Sanity"), "{}", a.why);
        d.sanity = 76;
        let a = d.advice();
        assert_eq!(a.headline, "Go to the Clock Tower");
        assert!(a.why.contains("120 of 120"), "{}", a.why);
    }

    #[test]
    fn the_guides_day_eight() {
        // 40 of 120, cost 12, the tower known at D5 through open C4 and C5: go in.
        let mut d = Day { day: 8, sanity: 40, ..Day::default() };
        d.cells.insert(13, Spot::Open);
        d.cells.insert(14, Spot::Open);
        d.cells.insert(19, Spot::Tower);
        let a = d.advice();
        assert_eq!(a.headline, "Go to the Clock Tower");
        assert_eq!(d.next().sanity, 86);
        assert_eq!(d.next().day, 9);
        assert!(d.next().cells.is_empty());
    }

    #[test]
    fn it_heads_for_the_corners_and_says_how_likely() {
        let d = Day { day: 9, sanity: 100, ..Day::default() };
        let r = d.rank(300);
        assert_eq!(r.len(), 4, "the four cells around the middle");
        assert!(r[0].finish > 0.2 && r[0].finish < 0.9, "{r:?}");
        assert_eq!(r[0].tower, 0.0, "next to the start it can't be");
        // Two corners done, one step from the third.
        let mut d = Day { day: 9, sanity: 60, ..Day::default() };
        for c in [11, 10, 5, 0, 15, 20, 13, 14] {
            d.cells.insert(c, Spot::Open);
        }
        let r = d.rank(300);
        let up = r.iter().find(|c| c.step == Step::Explore { cell: 9 }).unwrap();
        assert!(up.finish > 0.4, "{up:?}");
        let a = d.advice();
        assert!(a.why.contains("2 places"), "{}", a.why);
    }

    #[test]
    fn steles_seal_and_ruins_open_nothing() {
        let mut d = Day::default();
        d.cells.insert(13, Spot::Stele);
        let r = d.rank(20);
        assert!(!r.iter().any(|c| c.step == Step::Explore { cell: 14 }));
        assert!(r.iter().any(|c| c.step == Step::Remove { cell: 13 }));
        d.cells.insert(7, Spot::Blindness);
        let r = d.rank(20);
        assert!(!r.iter().any(|c| matches!(c.step, Step::Explore { cell } if [1, 2, 3, 6, 8, 11, 13].contains(&cell))), "{r:?}");
        d.cells.clear();
        d.cells.insert(13, Spot::Ruins);
        assert!(!d.rank(20).iter().any(|c| c.step == Step::Explore { cell: 14 }));
        d.sanity = 3;
        assert_eq!(d.advice().headline, "Nothing left you can afford");
    }
}
