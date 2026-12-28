//! Which maps pay best: all maps opened with the same things, taken together.

use super::runs::{Run, Session};
use super::stats::{lucky, per_minute, run_value, tally, Worth, MIN_MAPS};
use crate::items::Items;
use crate::places::place;
use crate::FE;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// With fewer maps than this, one good or bad one says more than the setup does.
pub const ENOUGH: u32 = 20;
/// Opening a map takes some of this too, more for a higher tier. The tier is told already.
const RESONANCE: i64 = 5028;

/// A map with what it was opened with besides its beacon, and what all of those made together.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Setup {
    pub name: String,
    pub tier: String,
    /// Compasses and probes: item, and how many for one map.
    pub with: Vec<(i64, i64)>,
    pub maps: u32,
    /// Time inside.
    pub ms: i64,
    pub cost: f64,
    /// What was left after costs, without the lucky drops.
    pub profit: f64,
    /// Lucky drops: how many, and their worth.
    pub lucky: u32,
    pub lucky_fe: f64,
    /// Nobody has a price for some of what they cost.
    pub unknown: bool,
}

impl Setup {
    fn same(&self, other: &Setup) -> bool {
        (&self.name, &self.tier, &self.with) == (&other.name, &other.tier, &other.with)
    }

    /// Somebody else's maps with the same setup.
    pub fn add(&mut self, o: &Setup) {
        self.maps += o.maps;
        self.ms += o.ms;
        self.cost += o.cost;
        self.profit += o.profit;
        self.lucky += o.lucky;
        self.lucky_fe += o.lucky_fe;
        self.unknown |= o.unknown;
    }

    pub fn per_map(&self) -> f64 {
        self.profit / f64::from(self.maps.max(1))
    }

    pub fn per_minute(&self) -> Option<f64> {
        per_minute(self.profit, self.ms)
    }

    pub fn enough(&self) -> bool {
        self.maps >= ENOUGH
    }
}

/// The name of the map, its tier and what it was opened with.
fn setup_of(run: &Run, items: &Items) -> (String, String, Vec<(i64, i64)>) {
    let cost = tally(run.cost.iter());
    let beacon = |id: &i64| items.get(*id).is_some_and(|i| i.kind == "beacon");
    let p = place(&run.map);
    // A map newer than our list goes by its beacon.
    let name = match cost.keys().find(|id| beacon(id)) {
        Some(id) if p.name == "Somewhere new" => items.name(*id).replace(" Beacon", ""),
        _ => p.name,
    };
    (name, p.tier, cost.into_iter().filter(|(id, _)| *id != FE && *id != RESONANCE && !beacon(id)).collect())
}

/// Every setup in these sessions, at what things are worth now. The map you're in isn't over, so it doesn't count yet.
pub fn setups<'a>(sessions: impl Iterator<Item = &'a Session>, items: &Items, worth: &dyn Worth) -> Vec<Setup> {
    let mut groups: BTreeMap<_, Vec<&Run>> = BTreeMap::new();
    for run in sessions.flat_map(|s| &s.runs).filter(|r| !r.is_story() && r.inside.is_none() && r.spent_ms > 0) {
        groups.entry(setup_of(run, items)).or_default().push(run);
    }
    let made = |((name, tier, with), runs): (_, Vec<&Run>)| {
        let mut s = Setup { name, tier, with, maps: runs.len() as u32, ..Setup::default() };
        for run in &runs {
            let v = run_value(run, worth);
            s.ms += run.spent_ms;
            s.cost += v.cost;
            s.profit += v.profit;
            s.unknown |= v.cost_unknown > 0;
        }
        if runs.len() >= MIN_MAPS {
            let found = lucky(runs.iter().copied(), worth, s.profit, s.ms as f64 / 3_600_000.0);
            s.lucky = found.len() as u32;
            s.lucky_fe = found.iter().fold(0.0, |sum, l| sum + l.worth);
            s.profit -= s.lucky_fe;
        }
        s
    };
    ranked(groups.into_iter().map(made).collect())
}

/// Those with enough maps first, then what makes the most for the time it takes. A cost nobody knows makes a setup look
/// better than it is, so those come after.
pub fn ranked(mut all: Vec<Setup>) -> Vec<Setup> {
    let by = |s: &Setup| (!s.enough(), s.unknown);
    all.sort_by(|a, b| by(a).cmp(&by(b)).then(b.per_minute().unwrap_or(f64::MIN).total_cmp(&a.per_minute().unwrap_or(f64::MIN))));
    all
}

/// Your maps and your friends', the same setups added up.
pub fn together<'a>(lists: impl Iterator<Item = &'a Setup>) -> Vec<Setup> {
    let mut out: Vec<Setup> = Vec::new();
    for s in lists {
        match out.iter_mut().find(|o| o.same(s)) {
            Some(o) => o.add(s),
            None => out.push(s.clone()),
        }
    }
    ranked(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::track::Drop;
    use std::collections::HashMap;

    struct Book(HashMap<i64, f64>);
    impl Worth for Book {
        fn sell(&self, item: i64) -> Option<f64> {
            self.0.get(&item).copied()
        }
        fn buy(&self, item: i64) -> Option<f64> {
            self.sell(item)
        }
    }
    const COMPASS: i64 = 10250;
    const BEACON: i64 = 400007;

    fn run(map: &str, cost: &[(i64, i64)], loot: &[(i64, i64)]) -> Run {
        let drops = |l: &[(i64, i64)]| l.iter().map(|(item, n)| Drop { item: *item, n: *n, at: 0 }).collect();
        Run { map: map.into(), spent_ms: 60_000, cost: drops(cost), loot: drops(loot), ..Run::default() }
    }
    fn of(runs: Vec<Run>) -> Vec<Setup> {
        let s = Session { runs, ..Session::default() };
        setups([&s].into_iter(), &Items::built_in(), &Book([(FE, 1.0), (COMPASS, 2.0), (BEACON, 1.0), (RESONANCE, 0.1), (9, 500.0)].into()))
    }

    #[test]
    fn the_same_things_make_the_same_setup() {
        let all = of(vec![
            run("1091000", &[(BEACON, 1), (RESONANCE, 60), (COMPASS, 1)], &[(FE, 20)]),
            run("1091000", &[(RESONANCE, 50), (COMPASS, 1), (BEACON, 1)], &[(FE, 10)]),
            run("1091000", &[(BEACON, 1), (COMPASS, 2)], &[(FE, 10)]),
            run("1091100", &[(BEACON, 1), (COMPASS, 1)], &[(FE, 10)]),
            run("story", &[], &[(FE, 99)]),
            Run { inside: Some(5), ..run("1091000", &[(BEACON, 1)], &[(FE, 99)]) },
        ]);
        let mut seen: Vec<_> = all.iter().map(|s| (s.name.as_str(), s.with.clone(), s.maps)).collect();
        seen.sort();
        assert_eq!(seen, [("Blistering Lava Sea", vec![(COMPASS, 1)], 1), ("Glacial Abyss", vec![(COMPASS, 1)], 2), ("Glacial Abyss", vec![(COMPASS, 2)], 1)]);
    }

    #[test]
    fn a_new_map_goes_by_its_beacon() {
        let all = of(vec![run("1501900", &[(BEACON, 1)], &[]), run("1501900", &[], &[])]);
        let mut names: Vec<_> = all.iter().map(|s| s.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["Glacial Abyss (Timemark 8)", "Somewhere new"]);
    }

    #[test]
    fn a_lucky_drop_is_told_apart() {
        let mut runs: Vec<Run> = (0..24).map(|_| run("1091000", &[(BEACON, 1)], &[(FE, 6)])).collect();
        runs[3].loot.push(Drop { item: 9, n: 1, at: 1 });
        let s = &of(runs)[0];
        assert_eq!((s.lucky, s.lucky_fe, s.maps, s.enough()), (1, 500.0, 24, true));
        assert!((s.per_map() - 5.0).abs() < 1e-9 && (s.per_minute().unwrap() - 5.0).abs() < 1e-9, "{s:?}");
    }

    #[test]
    fn what_it_cost_nobody_knows() {
        let cheap = (0..20).map(|_| run("1091000", &[(777, 1)], &[(FE, 50)]));
        let known = (0..20).map(|_| run("1091000", &[(BEACON, 1)], &[(FE, 5)]));
        let few = (0..2).map(|_| run("1091100", &[(BEACON, 1)], &[(FE, 500)]));
        let all = of(cheap.chain(known).chain(few).collect());
        assert_eq!(all.iter().map(|s| (s.unknown, s.maps)).collect::<Vec<_>>(), [(false, 20), (true, 20), (false, 2)], "what's sure comes first");
    }

    #[test]
    fn friends_maps_add_up() {
        let mine = of((0..12).map(|_| run("1091000", &[(BEACON, 1), (COMPASS, 1)], &[(FE, 9)])).collect());
        let theirs = of((0..12).map(|_| run("1091000", &[(BEACON, 1), (COMPASS, 1)], &[(FE, 5)])).collect());
        let all = together(mine.iter().chain(&theirs));
        assert_eq!((all.len(), all[0].maps, all[0].enough()), (1, 24, true));
        assert!((all[0].per_map() - 4.0).abs() < 1e-9);
    }
}
