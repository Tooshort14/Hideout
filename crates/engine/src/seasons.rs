//! How prices went in this season and the ones before it: gets each item's history off the price site, slowly, and says
//! what in your bag is better sold now.

use crate::{clock, net, past, Engine, State};
use hideout_core::prices::PriceBook;
use hideout_core::seasons::{self, advise, began, built_in, history, opened, Advice, Curve, Date};
use hideout_core::store::Store;
use hideout_core::track::Worth;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

const DAY_MS: i64 = 86_400_000;
/// How often the prices off the list go into the history.
const NOTE_EVERY_MS: i64 = 3_600_000;
/// When to ask for an item's history again. In between it grows by the prices off the list.
const BAG_AGAIN_MS: i64 = 7 * DAY_MS;
const REST_AGAIN_MS: i64 = 14 * DAY_MS;
/// The site allows sixty questions a minute, for everything together.
const PAUSE: Duration = Duration::from_millis(1500);
const NOTHING_TO_ASK: Duration = Duration::from_secs(60);
const LATER: Duration = Duration::from_secs(600);
/// What makes something in your bag worth a word, in FE.
const WORTH_A_WORD: f64 = 5.0;

#[derive(Default)]
pub(crate) struct Seasons {
    /// The one that's on.
    now: Option<u16>,
    /// The one the price site is at, and when it said so.
    site: Option<(u16, i64)>,
    /// Season and item: what it cost by date, and whether that's out of the site's own history.
    prices: HashMap<(u16, i64), BTreeMap<Date, (f64, bool)>>,
    /// The first date each season has prices of, going by the site's own history, or when it was noticed. For seasons
    /// nobody told us the date of.
    first: BTreeMap<u16, Date>,
    /// When the site was asked for an item's history.
    asked: HashMap<(u16, i64), i64>,
    noted: i64,
}

impl Seasons {
    pub fn load(store: &Store) -> Seasons {
        let mut s = Seasons { site: store.kept("site-season"), asked: store.all_asked().unwrap_or_default(), ..Seasons::default() };
        for (season, item, date, price) in built_in() {
            s.add(season, item, date, price, true);
        }
        for (season, item, date, price, sure) in store.history().unwrap_or_default() {
            s.add(season, item, date, price, sure);
        }
        s
    }

    pub fn on(&self) -> Option<u16> {
        self.now
    }

    /// The season the price site is at.
    pub fn named(&self) -> Option<u16> {
        self.site.map(|s| s.0)
    }

    fn add(&mut self, season: u16, item: i64, date: Date, price: f64, sure: bool) {
        let days = self.prices.entry((season, item)).or_default();
        if sure || !days.get(&date).is_some_and(|(_, sure)| *sure) {
            days.insert(date, (price, sure));
        }
        if sure {
            let first = self.first.entry(season).or_insert(date);
            *first = date.min(*first);
        }
    }

    /// The day of the season a date is.
    fn day(&self, season: u16, date: Date) -> Option<i64> {
        Some(date - began(season, self.first.get(&season).copied())? + 1)
    }

    fn curve(&self, season: u16, item: i64) -> Option<Curve> {
        let days = self.prices.get(&(season, item))?;
        Some(Curve(days.iter().filter_map(|(d, (p, _))| Some((self.day(season, *d)?, *p))).filter(|(day, _)| *day > 0).collect()))
    }

    fn before(&self, season: u16, item: i64) -> Vec<Curve> {
        self.first.keys().filter(|s| **s < season).filter_map(|s| self.curve(*s, item)).collect()
    }

    /// What day of the season it is, and whether there's an earlier one to go by.
    pub fn view(&self, now: i64) -> Value {
        let day = self.now.and_then(|s| self.day(s, now / DAY_MS));
        json!({ "day": day.map(|d| d.max(1)), "earlier": self.now.is_some_and(|n| self.first.keys().any(|s| *s < n)), "next": seasons::next(now) })
    }

    pub fn tip(&self, item: i64, now: i64) -> Option<Advice> {
        let season = self.now?;
        let before = self.before(season, item);
        advise(self.day(season, now / DAY_MS)?, &self.curve(season, item).unwrap_or_default(), &before.iter().collect::<Vec<_>>())
    }
}

pub(crate) fn tip_view(t: Advice) -> Value {
    json!({ "sell": t.sell, "change": t.change, "day": t.day, "seasons": t.seasons })
}

impl State {
    /// The price site says which season it is.
    pub(crate) fn site_says(&mut self, season: u16, now: i64) {
        self.seasons.site = Some((season, now));
        let _ = self.store.keep("site-season", &self.seasons.site);
    }

    /// Moves on to the season that's on, once there's a new one. What was counted in the last one is put away, its bag is
    /// gone, and what things cost in it says nothing anymore.
    pub(crate) fn turn_season(&mut self, now: i64) {
        let Some(on) = seasons::on(now, self.seasons.site) else { return };
        if self.seasons.now == Some(on) {
            return;
        }
        self.seasons.now = Some(on);
        // From before lists had their season on them.
        if self.prices.shared.season.is_none() && self.prices.shared.at > 0 {
            self.prices.shared.season = seasons::on(self.prices.shared.at, None);
        }
        let before = self.prices.shared.season.filter(|s| *s != on);
        let known = opened(on).filter(|at| *at <= now);
        let since = match self.prices.since {
            at if at > 0 && self.prices.shared.season == Some(on) => at,
            // When nobody told us, or it came sooner than they said, it began when that was noticed.
            _ => known.unwrap_or(if before.is_some() { now } else { 0 }),
        };
        if let Some(before) = before {
            let _ = self.store.keep(&format!("prices-{before}"), &self.prices);
        }
        if known == Some(since) {
            self.tracker.season_from(since);
        } else if since > 0 {
            // What was counted is left alone: you may be playing it already, and the site is just late. The game says so
            // itself when you log in, by another number for the season.
            self.seasons.first.entry(on).or_insert(since / DAY_MS);
        }
        self.prices.new_season(on, since);
        self.file_away();
        let _ = self.store.keep("prices", &self.prices);
        self.unsaved = true;
        self.dirty.extend(["status", "farm", "bag", "nights"]);
    }

    /// The prices to go by for something that happened at that time: those of its own season.
    pub(crate) fn prices_of(&self, at: i64) -> Cow<'_, PriceBook> {
        let old = || {
            let season = seasons::on(at, None)?;
            let mut book: PriceBook = self.store.kept(&format!("prices-{season}"))?;
            book.now = at;
            book.swaps.clone_from(&self.prices.swaps);
            Some(book)
        };
        if at < self.prices.since { old().map_or(Cow::Borrowed(&self.prices), Cow::Owned) } else { Cow::Borrowed(&self.prices) }
    }

    /// The list as it is today goes into the history too, so that has no holes while Hideout is on.
    pub(crate) fn note_prices(&mut self, now: i64) {
        let Some(season) = self.seasons.now.filter(|_| past(self.seasons.noted, now, NOTE_EVERY_MS)) else { return };
        let today = now / DAY_MS;
        let all: Vec<_> = self.prices.shared.items.iter().map(|(id, p)| (*id, today, p.price)).collect();
        if self.store.add_history(season, &all, false).is_ok() {
            self.seasons.noted = now;
            for (item, date, price) in all {
                self.seasons.add(season, item, date, price, false);
            }
        }
    }

    fn learn_history(&mut self, season: u16, item: i64, days: &[(Date, f64)], now: i64) {
        let all: Vec<_> = days.iter().map(|(d, p)| (item, *d, *p)).collect();
        let _ = self.store.add_history(season, &all, true).and_then(|_| self.store.asked(season, item, now));
        self.seasons.asked.insert((season, item), now);
        for (date, price) in days {
            self.seasons.add(season, item, *date, *price, true);
        }
        self.dirty.insert("bag");
    }

    /// The next item to ask the history of: first what's in the bag, the most worth first, then everything on the list.
    fn next_history(&self, now: i64) -> Option<(u16, i64)> {
        let season = self.seasons.now?;
        let due = |item: i64, again: i64| self.seasons.asked.get(&(season, item)).is_none_or(|at| past(*at, now, again));
        let listed = &self.prices.shared.items;
        let bag = self.tracker.bag.counts();
        let worth = |item: i64| self.prices.sell(item).unwrap_or_default() * bag.get(&item).copied().unwrap_or_default() as f64;
        let mine = bag.keys().copied().filter(|i| listed.contains_key(i) && due(*i, BAG_AGAIN_MS)).max_by(|a, b| worth(*a).total_cmp(&worth(*b)));
        mine.or_else(|| listed.keys().copied().filter(|i| due(*i, REST_AGAIN_MS)).min()).map(|i| (season, i))
    }

    /// What's better sold now: first what waiting would cost you the most.
    pub(crate) fn sell_first(rows: &[(f64, Value)], today: Option<i64>) -> Vec<Value> {
        let loss = |(worth, r): &(f64, Value)| worth * r["tip"]["change"].as_f64().unwrap_or_default();
        let now = |r: &Value| r["tip"]["sell"] == true && r["tip"]["day"].as_i64() <= today;
        let mut sell: Vec<_> = rows.iter().filter(|(w, r)| *w >= WORTH_A_WORD && now(r)).collect();
        sell.sort_by(|a, b| loss(a).total_cmp(&loss(b)));
        sell.into_iter().take(4).map(|(_, r)| r.clone()).collect()
    }

    fn history_view(&self, item: i64, now: i64) -> Option<Value> {
        let mut known: Vec<u16> = self.seasons.prices.keys().filter(|(_, i)| *i == item).map(|(s, _)| *s).collect();
        known.sort_unstable();
        let seasons: Vec<Value> = known
            .into_iter()
            .filter_map(|s| {
                let c = self.seasons.curve(s, item).filter(|c| !c.0.is_empty())?;
                let points: Vec<_> = c.0.iter().map(|(d, p)| json!([d, p])).collect();
                Some(json!({ "season": s, "now": self.seasons.now == Some(s), "points": points, "best": c.best().map(|(d, p)| json!([d, p])) }))
            })
            .collect();
        let today = &self.seasons.view(now)["day"];
        (!seasons.is_empty()).then(|| json!({ "id": item, "name": self.drop_name(item), "today": today, "tip": self.seasons.tip(item, now).map(tip_view), "seasons": seasons }))
    }
}

impl Engine {
    /// One question to the price site, if there's one to ask. Says how long to wait before the next.
    pub fn seasons_step(&self) -> Duration {
        let Some(url) = &self.config.prices_url else { return LATER };
        if let Some(asked) = self.names_step() {
            return if asked.is_ok() { PAUSE } else { LATER };
        }
        let now = clock();
        let next = self.state.lock().next_history(now);
        let Some((season, item)) = next else { return NOTHING_TO_ASK };
        if self.ask_history(url, season, item).is_ok() { PAUSE } else { LATER }
    }

    fn ask_history(&self, url: &str, season: u16, item: i64) -> Result<(), String> {
        // One too few people looked up has none.
        let days = net::find(&format!("{url}/{item}?days=120"))?.and_then(|t| history(&t).ok()).unwrap_or_default();
        self.state.lock().learn_history(season, item, &days, clock());
        Ok(())
    }

    /// How an item's price went, by day of the season.
    pub(crate) fn price_history(&self, item: i64) -> Result<Value, String> {
        let unknown = {
            let s = self.state.lock();
            s.seasons.now.filter(|n| !s.seasons.asked.contains_key(&(*n, item)) && s.prices.shared.items.contains_key(&item))
        };
        if let (Some(season), Some(url)) = (unknown, &self.config.prices_url) {
            // Its turn hadn't come yet.
            let _ = self.ask_history(url, season, item);
        }
        self.state.lock().history_view(item, clock()).ok_or_else(|| "Nobody has looked up enough prices of that yet.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sites_own_history_counts_over_its_list() {
        let mut s = Seasons::default();
        s.add(99, 5, 100, 2.0, true);
        s.add(99, 5, 100, 9.0, false);
        s.add(99, 5, 101, 3.0, false);
        s.add(99, 5, 101, 4.0, false);
        assert_eq!(s.curve(99, 5).unwrap().0, [(1, 2.0), (2, 4.0)].into());
    }

    #[test]
    fn what_loses_you_the_most_is_sold_first() {
        let row = |name: &str, worth: f64, change: f64, day: i64| (worth, json!({ "name": name, "worth": worth, "tip": { "sell": change < 0.0, "change": change, "day": day } }));
        let rows = [
            row("a lot that loses little", 100.0, -0.16, 5),
            row("less that loses half", 40.0, -0.5, 5),
            row("a riser", 90.0, 0.4, 5),
            row("small change", 4.0, -0.9, 5),
            row("not before day nine", 100.0, -0.9, 9),
            (30.0, json!({ "name": "no idea", "tip": null })),
        ];
        let names: Vec<_> = State::sell_first(&rows, Some(5)).iter().map(|r| r["name"].as_str().unwrap().to_string()).collect();
        assert_eq!(names, ["less that loses half", "a lot that loses little"]);
    }
}
