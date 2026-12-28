//! Every price there is, the ones you type in yourself, and which maps pay best.

use crate::{clock, seasons::tip_view, State};
use hideout_core::prices::From;
use hideout_core::track::{setups, summary, together, Session, Setup, Worth};
use hideout_core::FE;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// More than anything ever cost.
const MOST_FE: f64 = 1e7;

impl State {
    /// Everything somebody knows a price of, what has none, and what you said that's worth.
    pub(crate) fn price_list(&self, now: i64) -> Value {
        let bag = self.tracker.bag.counts();
        let mut ids: Vec<i64> = self.prices.shared.items.keys().chain(self.prices.own.keys()).chain(self.prices.friends.keys()).copied().filter(|id| *id != FE).collect();
        ids.sort_unstable();
        ids.dedup();
        let items: Vec<Value> = ids
            .into_iter()
            .filter_map(|id| {
                let (each, from) = self.prices.seen(id)?;
                let who = self.prices.friends.get(&id).filter(|_| from == From::Friend).map(|f| &f.who);
                Some(json!({
                    "id": id, "name": self.drop_name(id), "kind": self.kind(id), "each": each, "sell": self.prices.sell(id), "week": self.week(id, from), "from": from, "who": who,
                    "players": self.prices.shared.items.get(&id).map(|s| s.players), "have": bag.get(&id).copied().unwrap_or(0), "tip": self.seasons.tip(id, now).map(tip_view),
                }))
            })
            .collect();
        let mut yours: Vec<(String, Value)> = self.prices.typed.iter().filter(|(id, _)| self.prices.seen(**id).is_none()).map(|(id, each)| (self.drop_name(*id), json!({ "id": id, "name": self.drop_name(*id), "kind": self.kind(*id), "each": each }))).collect();
        yours.sort_by(|a, b| a.0.cmp(&b.0));
        json!({ "items": items, "yours": yours.into_iter().map(|y| y.1).collect::<Vec<_>>(), "missing": self.missing_prices(now) })
    }

    /// What dropped, was paid or is in the bag, and has no price: gear last, there's always a lot of that.
    fn missing_prices(&self, now: i64) -> Vec<Value> {
        let mut all: BTreeMap<i64, i64> = BTreeMap::new();
        if let Some(s) = &self.tracker.session {
            let sum = summary(s, None, &self.prices, self.tracker.now(now));
            for (id, n) in sum.unpriced.into_iter().chain(sum.cost_unknown) {
                *all.entry(id).or_default() += n;
            }
        }
        for (id, n) in self.tracker.bag.counts() {
            if self.prices.unit(id).is_none() && n > 0 {
                let most = all.entry(id).or_default();
                *most = n.max(*most);
            }
        }
        let mut rows: Vec<(bool, String, Value)> = all.into_iter().map(|(id, n)| (self.items.gear(id).is_some(), self.drop_name(id), json!({ "id": id, "name": self.drop_name(id), "kind": self.kind(id), "n": n }))).collect();
        rows.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        rows.into_iter().map(|r| r.2).collect()
    }

    /// You say what one goes for, or take that back.
    pub(crate) fn type_price(&mut self, id: i64, each: &Value) -> Result<(), String> {
        if each.is_null() {
            self.prices.typed.remove(&id);
        } else {
            let each = each.as_f64().filter(|p| *p > 0.0 && *p <= MOST_FE).ok_or("Type a price in FE, like 12 or 0.5.")?;
            if self.prices.seen(id).is_some() {
                return Err(format!("{} has a price already.", self.drop_name(id)));
            }
            self.prices.typed.insert(id, each);
        }
        self.store.keep("prices", &self.prices)?;
        self.dirty.extend(["bag", "farm"]);
        Ok(())
    }

    /// The maps you ran this season, those opened with the same things taken together.
    pub(crate) fn my_setups(&self) -> Vec<Setup> {
        let kept: Vec<Session> = self.store.sessions_since(self.prices.since).unwrap_or_default();
        setups(kept.iter().chain(&self.tracker.session), &self.items, &self.prices)
    }

    pub(crate) fn maps_view(&self) -> Value {
        let mine = self.my_setups();
        let friends = self.friends_setups();
        let all = friends.map(|theirs| {
            let who = |s: &Setup| -> Vec<&str> {
                let same = |o: &Setup| (&o.name, &o.tier, &o.with) == (&s.name, &s.tier, &s.with);
                mine.iter().any(same).then_some("you").into_iter().chain(theirs.iter().filter(|(_, list)| list.iter().any(same)).map(|(name, _)| name.as_str())).collect()
            };
            together(mine.iter().chain(theirs.iter().flat_map(|(_, list)| list))).iter().map(|s| self.setup_view(s, who(s))).collect::<Vec<_>>()
        });
        json!({ "at": clock(), "mine": mine.iter().map(|s| self.setup_view(s, Vec::new())).collect::<Vec<_>>(), "all": all })
    }

    fn setup_view(&self, s: &Setup, who: Vec<&str>) -> Value {
        let maps = f64::from(s.maps.max(1));
        json!({
            "name": s.name, "tier": s.tier, "with": s.with.iter().map(|(id, n)| json!({ "id": id, "name": self.drop_name(*id), "n": n })).collect::<Vec<_>>(),
            "maps": s.maps, "time": s.ms / i64::from(s.maps.max(1)), "cost": s.cost / maps, "unknown": s.unknown, "perMap": s.per_map(), "perMinute": s.per_minute(),
            "lucky": s.lucky, "luckyFe": s.lucky_fe, "enough": s.enough(), "who": who,
        })
    }
}
