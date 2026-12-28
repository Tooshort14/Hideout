//! What the pages show, worked out here so every window says the same.

use crate::seasons::tip_view;
use crate::{clock, State};
use hideout_core::places::place;
use hideout_core::prices::{From, PriceBook};
use hideout_core::seasons::on as season_on;
use hideout_core::store::PastSession;
use hideout_core::track::{run_value, summary, Session, Summary, Worth};
use hideout_core::FE;
use serde_json::{json, Value};

/// The game's log grows all the time while it runs.
const RUNNING_MS: i64 = 60_000;
/// Nothing gets five times as much in a week. When the list says so, it had the price before that wrong.
const TOO_GOOD: f64 = 4.0;
/// How long after you left it a map is still this map: you can go back in.
const THIS_MAP_MS: i64 = 15 * 60_000;

impl State {
    pub(crate) fn running(&self, now: i64) -> bool {
        !self.closing && (self.window || self.written.is_some_and(|w| now - w < RUNNING_MS))
    }

    pub(crate) fn status(&self, now: i64) -> Value {
        let running = self.running(now);
        let talking = self.tracker.talking;
        let state = match (&self.log_path, running, talking) {
            (None, _, _) => "no-game",
            (_, false, _) => "closed",
            (_, _, Some(false)) => "log-off",
            (_, _, None) => "starting",
            _ if !self.tracker.bag.sorted() => "sort-bag",
            _ => "ok",
        };
        json!({
            "state": state,
            "folder": self.log_path.as_ref().map(|p| p.display().to_string()),
            "chosen": self.settings.log_file.is_some(),
            "running": running,
            "fullscreen": self.fullscreen,
            "talking": talking,
            "whole": self.tracker.whole,
            "sorted": self.tracker.bag.sorted(),
            "ready": self.ready,
            "prices": self.price_state(now),
            "version": self.version,
        })
    }

    fn price_state(&self, now: i64) -> Value {
        json!({ "at": (self.prices.shared.at > 0).then_some(self.prices.shared.at), "count": self.prices.shared.items.len(), "error": self.price_error, "now": now })
    }

    pub(crate) fn drop_name(&self, item: i64) -> String {
        self.items.name(item)
    }

    pub(crate) fn kind(&self, item: i64) -> &str {
        match self.items.get(item).map_or("other", |i| i.kind.as_str()) {
            "other" if self.items.gear(item).is_some() => "gear",
            kind => kind,
        }
    }

    pub(crate) fn runs(&self, s: &Session, sum: &Summary, prices: &PriceBook, now: i64) -> Vec<Value> {
        // What you're in now comes first, also when that is the story again.
        let in_story = |r: &&hideout_core::track::Run| r.is_story() && r.inside.is_some();
        let telling = s.runs.iter().any(|r| in_story(&r));
        s.runs
            .iter()
            .filter(in_story)
            .chain(s.runs.iter().rev().filter(|r| !in_story(r)))
            .map(|r| {
                let v = run_value(r, prices);
                let p = place(&r.map);
                let lucky = sum.lucky.iter().find(|l| l.run == r.id);
                // A lucky drop is the best drop, even when a pile of something small adds up to more.
                let best = lucky
                    .map(|l| json!({ "name": self.drop_name(l.item), "n": l.n, "worth": l.worth, "lucky": true }))
                    .or_else(|| v.best.as_ref().map(|b| json!({ "name": self.drop_name(b.item), "n": b.n, "worth": b.worth, "lucky": false })));
                json!({
                    "id": r.id, "name": p.name, "tier": p.tier, "start": r.start, "story": r.is_story(),
                    "now": s.end.is_none() && (r.inside.is_some() || !r.is_story() && r.end.is_none() && !telling && crate::clock() - r.left < THIS_MAP_MS),
                    "inside": r.inside.is_some() && s.end.is_none(),
                    "time": r.time(now), "cost": v.cost, "loot": v.loot, "profit": v.profit,
                    "best": best, "deaths": r.deaths, "unpriced": v.unpriced, "costUnknown": v.cost_unknown > 0, "unsure": r.unsure,
                })
            })
            .collect()
    }

    pub(crate) fn farm(&self, clock: i64) -> Value {
        let now = self.tracker.now(clock);
        let Some(s) = &self.tracker.session else { return json!({ "session": null, "at": clock }) };
        let sum = summary(s, Some(&self.tracker.bag), &self.prices, now);
        let mut drops: Vec<&hideout_core::track::Drop> = s.runs.iter().rev().take(6).flat_map(|r| r.loot.iter()).collect();
        drops.sort_by_key(|d| std::cmp::Reverse(d.at));
        let last: Vec<Value> = drops
            .iter()
            .filter(|d| self.prices.sell(d.item).is_some())
            .take(8)
            .map(|d| {
                let worth = self.prices.sell(d.item).unwrap_or_default() * d.n as f64;
                let lucky = sum.lucky.iter().any(|l| l.at == d.at && l.item == d.item);
                json!({ "name": self.drop_name(d.item), "n": d.n, "worth": worth, "lucky": lucky, "at": d.at })
            })
            .collect();
        let low: Vec<Value> = sum
            .low
            .iter()
            .map(|l| {
                json!({ "name": self.drop_name(l.item), "kind": self.kind(l.item), "left": l.left, "maps": l.maps })
            })
            .collect();
        let unpriced: Vec<Value> = sum.unpriced.iter().map(|(i, n)| json!({ "name": self.drop_name(*i), "n": n })).collect();
        let cost_unknown: Vec<Value> = sum.cost_unknown.iter().map(|(i, n)| json!({ "name": self.drop_name(*i), "n": n })).collect();
        let running = self.running(clock);
        json!({
            "at": clock,
            "session": {
                "id": s.id, "start": s.start, "paused": s.paused, "idle": s.idle(now), "counting": running && !s.paused && !s.idle(now),
                "elapsed": sum.elapsed_ms, "maps": sum.maps, "avgMap": sum.avg_map_ms,
                "profit": sum.profit, "loot": sum.loot, "cost": sum.cost,
                "perHour": sum.per_hour, "perHourPlain": sum.per_hour_plain, "perMinute": sum.per_minute,
                "lucky": sum.lucky.iter().map(|l| json!({ "name": self.drop_name(l.item), "n": l.n, "worth": l.worth })).collect::<Vec<_>>(),
                "drops": sum.drops.iter().map(|d| json!({ "id": d.item, "name": self.drop_name(d.item), "kind": self.kind(d.item), "n": d.n, "worth": d.worth })).collect::<Vec<_>>(),
                "unsure": sum.unsure,
                "runs": self.runs(s, &sum, &self.prices, now),
            },
            "last": last, "low": low, "unpriced": unpriced, "costUnknown": cost_unknown,
        })
    }

    pub(crate) fn bag(&self, now: i64) -> Value {
        let mut rows = Vec::new();
        let mut unpriced = Vec::new();
        let mut total = 0.0;
        for (item, n) in self.tracker.bag.counts() {
            let Some((each, from)) = self.prices.unit(item) else {
                unpriced.push(json!({ "name": self.drop_name(item), "n": n }));
                continue;
            };
            let worth = self.prices.sell(item).unwrap_or_default() * n as f64;
            total += worth;
            rows.push((worth, json!({ "id": item, "name": self.drop_name(item), "kind": self.kind(item), "n": n, "each": each, "worth": worth, "week": self.week(item, from), "from": from, "tip": self.seasons.tip(item, now).map(tip_view) })));
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Risers worth telling: something you have enough of for it to matter.
        let mut up: Vec<&Value> = rows.iter().filter(|(w, r)| *w >= 5.0 && r["week"].as_f64().is_some_and(|c| c >= 0.05)).map(|(_, r)| r).collect();
        up.sort_by(|a, b| b["week"].as_f64().unwrap_or(0.0).total_cmp(&a["week"].as_f64().unwrap_or(0.0)));
        let up: Vec<Value> = up.into_iter().take(3).cloned().collect();
        let season = self.seasons.view(now);
        let sell = State::sell_first(&rows, season["day"].as_i64());
        json!({
            "at": now, "total": total, "sell": sell, "season": season, "sorted": self.tracker.bag.sorted(), "known": self.tracker.bag.sorted() || !rows.is_empty() || !unpriced.is_empty(),
            "items": rows.into_iter().map(|(_, r)| r).collect::<Vec<_>>(), "up": up, "unpriced": unpriced, "prices": self.price_state(now),
        })
    }

    /// The change over a week, for shared prices only.
    pub(crate) fn week(&self, item: i64, from: From) -> Option<f64> {
        (!matches!(from, From::Fe | From::Typed)).then(|| self.prices.shared.items.get(&item).and_then(|s| s.change_week).filter(|c| *c < TOO_GOOD)).flatten()
    }

    pub(crate) fn find_price(&self, text: &str) -> Value {
        let want: Vec<String> = text.to_lowercase().split_whitespace().map(String::from).collect();
        if want.is_empty() {
            return json!([]);
        }
        let mut found: Vec<(bool, String, Value)> = Vec::new();
        let mut ids: Vec<i64> = self.prices.shared.items.keys().copied().chain(self.prices.own.keys().copied()).chain(self.prices.friends.keys().copied()).chain(self.prices.typed.keys().copied()).chain([FE]).collect();
        ids.sort_unstable();
        ids.dedup();
        for id in ids {
            let name = self.drop_name(id);
            let low = name.to_lowercase();
            if !want.iter().all(|w| low.contains(w.as_str())) {
                continue;
            }
            let Some((each, from)) = self.prices.unit(id) else { continue };
            let players = self.prices.shared.items.get(&id).map(|s| s.players);
            let tip = self.seasons.tip(id, clock()).map(tip_view);
            let who = self.prices.friends.get(&id).filter(|_| from == From::Friend).map(|f| &f.who);
            let row = json!({ "id": id, "name": name, "each": each, "sell": self.prices.sell(id), "week": self.week(id, from), "from": from, "who": who, "players": players, "tip": tip });
            found.push((!low.starts_with(&want[0]), name, row));
        }
        found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        Value::Array(found.into_iter().take(30).map(|(_, _, r)| r).collect())
    }

    /// A finished session for the list. One from before this season says which one it was.
    pub(crate) fn night(&self, p: &PastSession) -> Value {
        let mut v = json!(p);
        v["season"] = json!((p.end < self.prices.since).then(|| season_on(p.end, None)).flatten());
        v
    }

    /// A finished session as it's worth right now, or was at the end of its season, for keeping.
    pub(crate) fn past(&self, s: &Session) -> PastSession {
        let end = s.end.unwrap_or(s.last);
        let sum = summary(s, None, self.prices_of(end).as_ref(), end);
        PastSession {
            id: s.id as i64,
            start: s.start,
            end,
            elapsed_ms: sum.elapsed_ms,
            maps: sum.maps,
            profit: sum.profit,
            loot: sum.loot,
            cost: sum.cost,
            per_hour: sum.per_hour,
            per_hour_plain: sum.per_hour_plain,
            per_minute: sum.per_minute,
            lucky: sum.luckiest(),
        }
    }
}
