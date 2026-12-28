//! What it all adds up to.

use super::bag::Bag;
use super::runs::{Drop, Run, Session};
use serde::Serialize;
use std::collections::BTreeMap;

/// What things are worth in FE. None when nobody knows: that is not the same as nothing.
pub trait Worth {
    /// What one is worth to you when you pick it up: its price after the sale tax.
    fn sell(&self, item: i64) -> Option<f64>;
    /// What one costs to replace.
    fn buy(&self, item: i64) -> Option<f64>;
}

/// Maps before anything is called lucky, or any hourly number is shown.
pub(super) const MIN_MAPS: usize = 3;
const MIN_MS: i64 = 2 * 60_000;
/// A drop is lucky when it alone is worth more than this part of a normal hour...
const LUCKY_PART: f64 = 1.0 / 3.0;
/// ...and at least this much.
const LUCKY_FE: f64 = 10.0;
/// Say so when what you pay with lasts this many maps or fewer.
const LOW_MAPS: i64 = 10;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct RunValue {
    pub loot: f64,
    pub cost: f64,
    pub profit: f64,
    pub best: Option<BestDrop>,
    /// Kinds of items picked up that nobody has a price for.
    pub unpriced: usize,
    /// The same for what the map was paid with: the cost is higher than it says.
    pub cost_unknown: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BestDrop {
    pub item: i64,
    pub n: i64,
    pub worth: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Lucky {
    pub run: u64,
    pub item: i64,
    pub n: i64,
    pub at: i64,
    pub worth: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LowStock {
    pub item: i64,
    pub left: i64,
    pub maps: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Summary {
    pub loot: f64,
    pub cost: f64,
    pub profit: f64,
    pub elapsed_ms: i64,
    pub maps: usize,
    pub avg_map_ms: Option<i64>,
    /// FE a minute inside maps: without town, breaks and the story.
    pub per_minute: Option<f64>,
    /// FE an hour, town and breaks between maps included. None while there's too little to say.
    pub per_hour: Option<f64>,
    /// The same without the lucky drops; None when there were none.
    pub per_hour_plain: Option<f64>,
    pub lucky: Vec<Lucky>,
    /// All there's a price for, a kind of thing at a time, what's worth the most first.
    pub drops: Vec<BestDrop>,
    pub low: Vec<LowStock>,
    /// Items without a price, and how many of each.
    pub unpriced: Vec<(i64, i64)>,
    /// The same for what the maps were paid with.
    pub cost_unknown: Vec<(i64, i64)>,
    /// Pickups that couldn't be counted.
    pub unsure: u32,
}

impl Summary {
    /// The best lucky drop: item, how many, FE.
    pub fn luckiest(&self) -> Option<(i64, i64, f64)> {
        self.lucky.iter().max_by(|a, b| a.worth.total_cmp(&b.worth)).map(|l| (l.item, l.n, l.worth))
    }
}

pub(super) fn tally<'a>(drops: impl Iterator<Item = &'a Drop>) -> BTreeMap<i64, i64> {
    let mut out = BTreeMap::new();
    for d in drops {
        *out.entry(d.item).or_default() += d.n;
    }
    out
}

pub fn run_value(run: &Run, worth: &dyn Worth) -> RunValue {
    let mut v = RunValue::default();
    for (item, n) in tally(run.loot.iter()) {
        match worth.sell(item) {
            Some(each) => {
                let w = each * n as f64;
                v.loot += w;
                if v.best.as_ref().is_none_or(|b| w > b.worth) {
                    v.best = Some(BestDrop { item, n, worth: w });
                }
            }
            None => v.unpriced += 1,
        }
    }
    for (item, n) in tally(run.cost.iter()) {
        match worth.buy(item) {
            Some(each) => v.cost += each * n as f64,
            None => v.cost_unknown += 1,
        }
    }
    v.profit = v.loot - v.cost;
    v
}

pub fn summary(session: &Session, bag: Option<&Bag>, worth: &dyn Worth, now: i64) -> Summary {
    let mut s = Summary { elapsed_ms: session.elapsed(now), maps: session.runs.iter().filter(|r| !r.is_story()).count(), ..Summary::default() };
    let mut unpriced: BTreeMap<i64, i64> = BTreeMap::new();
    let mut cost_unknown: BTreeMap<i64, i64> = BTreeMap::new();
    let (mut in_maps, mut made) = (0, 0.0);
    for run in &session.runs {
        let v = run_value(run, worth);
        if !run.is_story() {
            in_maps += run.time(now);
            made += v.profit;
        }
        s.loot += v.loot;
        s.cost += v.cost;
        s.unsure += run.unsure;
        for (item, n) in tally(run.loot.iter()) {
            if worth.sell(item).is_none() {
                *unpriced.entry(item).or_default() += n;
            }
        }
        for (item, n) in tally(run.cost.iter()) {
            if worth.buy(item).is_none() {
                *cost_unknown.entry(item).or_default() += n;
            }
        }
    }
    s.drops = tally(session.runs.iter().flat_map(|r| r.loot.iter())).into_iter().filter_map(|(item, n)| Some(BestDrop { item, n, worth: worth.sell(item)? * n as f64 })).collect();
    s.drops.sort_by(|a, b| b.worth.total_cmp(&a.worth));
    s.profit = s.loot - s.cost;
    s.unpriced = unpriced.into_iter().collect();
    s.cost_unknown = cost_unknown.into_iter().collect();
    // The map still being played would pull the average down.
    let finished: Vec<i64> = session.runs.iter().filter(|r| !r.is_story() && (r.end.is_some() || r.inside.is_none())).map(|r| r.time(now)).filter(|t| *t > 0).collect();
    s.avg_map_ms = (!finished.is_empty()).then(|| finished.iter().sum::<i64>() / finished.len() as i64);

    s.per_minute = per_minute(made, in_maps);
    let hours = s.elapsed_ms as f64 / 3_600_000.0;
    if s.elapsed_ms >= MIN_MS {
        s.per_hour = Some(s.profit / hours);
        if s.maps >= MIN_MAPS {
            s.lucky = lucky(session.runs.iter(), worth, s.profit, hours);
            if !s.lucky.is_empty() {
                s.per_hour_plain = Some((s.profit - s.lucky.iter().map(|l| l.worth).sum::<f64>()) / hours);
            }
        }
    }
    if let Some(bag) = bag {
        s.low = low(session, bag);
    }
    s
}

/// None while there's too little of it to say anything.
pub(super) fn per_minute(fe: f64, ms: i64) -> Option<f64> {
    (ms >= MIN_MS).then(|| fe / (ms as f64 / 60_000.0))
}

pub(super) fn lucky<'a>(runs: impl Iterator<Item = &'a Run>, worth: &dyn Worth, profit: f64, hours: f64) -> Vec<Lucky> {
    let mut drops: Vec<Lucky> = runs
        .flat_map(|r| r.loot.iter().filter_map(|d| Some(Lucky { run: r.id, item: d.item, n: d.n, at: d.at, worth: worth.sell(d.item)? * d.n as f64 })))
        .collect();
    drops.sort_by(|a, b| b.worth.total_cmp(&a.worth).then(a.at.cmp(&b.at)));
    let mut rest = profit;
    let mut out = Vec::new();
    for d in drops {
        let normal_hour = (rest - d.worth) / hours;
        if d.worth < LUCKY_FE || d.worth <= normal_hour * LUCKY_PART {
            break;
        }
        rest -= d.worth;
        out.push(d);
    }
    out
}

/// What the last maps were paid with, and how long it lasts.
fn low(session: &Session, bag: &Bag) -> Vec<LowStock> {
    let recent: Vec<&Run> = session.runs.iter().rev().filter(|r| !r.is_story()).take(5).collect();
    let mut used: BTreeMap<i64, (i64, i64)> = BTreeMap::new();
    for r in &recent {
        for (item, n) in tally(r.cost.iter()) {
            let u = used.entry(item).or_default();
            *u = (u.0 + n, u.1 + 1);
        }
    }
    let mut out: Vec<LowStock> = used
        .into_iter()
        .filter(|(_, (_, maps))| *maps >= 2)
        .filter_map(|(item, (n, maps))| {
            let left = bag.count(item)?;
            Some(LowStock { item, left, maps: left * maps / n.max(1) })
        })
        .filter(|l| l.maps <= LOW_MAPS)
        .collect();
    out.sort_by_key(|l| l.maps);
    out
}
