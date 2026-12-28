//! What things are worth: the newest price check in the game first, yours or a friend's, then the shared prices from
//! tlicompanion.com.

use crate::track::Worth;
use crate::{FE, SALE_TAX};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A price check of yours or a friend's is trusted over the shared price for this long.
const OWN_FRESH_MS: i64 = 24 * 3_600_000;
/// After this long it counts for nothing, even when nobody else has a price: it may be from another season.
const OWN_OLD_MS: i64 = 14 * 24 * 3_600_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedPrice {
    pub name: String,
    pub price: f64,
    pub change_day: Option<f64>,
    pub change_week: Option<f64>,
    /// How many players' price checks it comes from.
    pub players: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Shared {
    /// When we fetched it.
    pub at: i64,
    /// The season it's of.
    #[serde(default)]
    pub season: Option<u16>,
    pub items: HashMap<i64, SharedPrice>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Own {
    pub price: f64,
    pub at: i64,
}

/// What a friend in your group saw it go for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Theirs {
    pub price: f64,
    pub at: i64,
    pub who: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PriceBook {
    pub shared: Shared,
    pub own: HashMap<i64, Own>,
    #[serde(default)]
    pub friends: HashMap<i64, Theirs>,
    /// What you said one is worth. Only counts while nobody knows a price.
    #[serde(default)]
    pub typed: HashMap<i64, f64>,
    /// When the season began. What things cost before that counts for nothing.
    #[serde(default)]
    pub since: i64,
    /// What someone in town swaps for something else: how many of what. That's what it costs you when nobody sells it.
    #[serde(skip)]
    pub swaps: HashMap<i64, (i64, f64)>,
    /// The time to judge "fresh" by.
    #[serde(skip)]
    pub now: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum From {
    /// It is the currency.
    Fe,
    Own,
    Friend,
    Shared,
    /// Your own guess.
    Typed,
}

impl Shared {
    /// Reads the answer of `https://tlicompanion.com/api/public/v1/prices`.
    pub fn parse(json: &str, at: i64) -> Result<Shared, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Row {
            id: i64,
            name: String,
            price: f64,
            #[serde(default)]
            players7d: u32,
            change24h: Option<f64>,
            change7d: Option<f64>,
        }
        #[derive(Deserialize)]
        struct Answer {
            currency: String,
            items: Vec<Row>,
        }
        let a: Answer = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if a.currency != "FE" {
            return Err(format!("prices came in {}, not FE", a.currency));
        }
        let items: HashMap<i64, SharedPrice> = a
            .items
            .into_iter()
            .filter(|r| r.price.is_finite() && r.price > 0.0)
            .map(|r| (r.id, SharedPrice { name: r.name, price: r.price, change_day: r.change24h, change_week: r.change7d, players: r.players7d }))
            .collect();
        Ok(Shared { at, season: None, items })
    }
}

impl PriceBook {
    /// The price of one, before tax, and where it's from.
    pub fn unit(&self, item: i64) -> Option<(f64, From)> {
        self.seen(item).or_else(|| Some((*self.typed.get(&item)?, From::Typed)))
    }

    /// The same, but only what somebody saw it go for.
    pub fn seen(&self, item: i64) -> Option<(f64, From)> {
        if item == FE {
            return Some((1.0, From::Fe));
        }
        let shared = self.shared.items.get(&item).map(|s| (s.price, From::Shared));
        let own = self.own.get(&item).map(|o| (o.at, o.price, From::Own));
        let friend = self.friends.get(&item).map(|f| (f.at, f.price, From::Friend));
        let newest = if friend.map(|f| f.0) > own.map(|o| o.0) { friend } else { own };
        match newest {
            Some((at, price, from)) if self.now - at <= if shared.is_none() { OWN_OLD_MS } else { OWN_FRESH_MS } => Some((price, from)),
            _ => shared,
        }
    }

    /// Another season began at `since`: everything costs something else now.
    pub fn new_season(&mut self, season: u16, since: i64) {
        if self.shared.season != Some(season) {
            self.shared = Shared { season: Some(season), ..Shared::default() };
            self.typed.clear();
        }
        self.own.retain(|_, o| o.at >= since);
        self.friends.retain(|_, f| f.at >= since);
        self.since = since;
    }

    /// Notes a price check the player did in the game.
    pub fn saw(&mut self, item: i64, units: &[f64], at: i64) -> Option<f64> {
        let price = going_rate(units).filter(|_| at >= self.since)?;
        self.own.insert(item, Own { price, at });
        Some(price)
    }
}

impl Worth for PriceBook {
    fn sell(&self, item: i64) -> Option<f64> {
        self.unit(item).map(|(p, from)| if from == From::Fe { p } else { p * (1.0 - SALE_TAX) })
    }

    fn buy(&self, item: i64) -> Option<f64> {
        let swapped = || self.swaps.get(&item).and_then(|(other, n)| Some(self.unit(*other)?.0 * n));
        self.seen(item).map(|(p, _)| p).or_else(swapped).or_else(|| self.typed.get(&item).copied())
    }
}

/// What an item goes for, from the cheapest listings: the middle of the three cheapest, once a lone typo-cheap one is
/// out.
pub fn going_rate(units: &[f64]) -> Option<f64> {
    let mut u: Vec<f64> = units.iter().copied().filter(|p| p.is_finite() && *p > 0.0).collect();
    u.sort_by(f64::total_cmp);
    if u.len() >= 3 && u[0] < u[1] * 0.5 {
        u.remove(0);
    }
    u.truncate(3);
    (!u.is_empty()).then(|| u[(u.len() - 1) / 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> PriceBook {
        let json = r#"{"currency":"FE","items":[{"id":5028,"name":"Netherrealm resonance","price":1.6,"players7d":58,"change24h":0.03,"change7d":-0.08},{"id":7,"name":"Odd","price":0,"players7d":3,"change24h":null,"change7d":null}]}"#;
        PriceBook { shared: Shared::parse(json, 1000).unwrap(), now: 2000, ..PriceBook::default() }
    }

    #[test]
    fn tax_and_currency() {
        let b = book();
        assert_eq!(b.sell(FE), Some(1.0));
        assert!((b.sell(5028).unwrap() - 1.4).abs() < 1e-9);
        assert_eq!(b.buy(5028), Some(1.6));
        assert_eq!(b.sell(7), None, "no price is not a price of 0");
        assert_eq!(b.sell(123), None);
    }

    #[test]
    fn what_you_can_swap_for_it_is_what_it_costs() {
        let mut b = book();
        assert_eq!(b.buy(400000), None);
        b.swaps.insert(400000, (5028, 3.0));
        b.swaps.insert(5028, (7, 9.0));
        assert!((b.buy(400000).unwrap() - 4.8).abs() < 1e-9);
        assert_eq!(b.sell(400000), None, "nobody buys it from you");
        assert_eq!(b.buy(5028), Some(1.6), "a price counts over that");
    }

    #[test]
    fn your_own_check_wins_while_it_is_fresh() {
        let mut b = book();
        b.saw(5028, &[2.0, 2.1, 2.2], 1500);
        assert_eq!(b.unit(5028), Some((2.1, From::Own)));
        b.now = 1500 + OWN_FRESH_MS + 1;
        assert_eq!(b.unit(5028), Some((1.6, From::Shared)));
        b.saw(123, &[9.0], 1500);
        assert_eq!(b.unit(123), Some((9.0, From::Own)), "an old one is still better than none");
        b.now = 1500 + OWN_OLD_MS + 1;
        assert_eq!(b.unit(123), None, "but not one from another season");
    }

    #[test]
    fn the_newest_check_counts_yours_or_a_friends() {
        let mut b = book();
        let check = |price: f64, at: i64| Theirs { price, at, who: "Moose".into() };
        b.friends.insert(5028, check(1.9, 1400));
        assert_eq!(b.unit(5028), Some((1.9, From::Friend)));
        b.saw(5028, &[2.0, 2.1, 2.2], 1500);
        assert_eq!(b.unit(5028), Some((2.1, From::Own)));
        b.friends.insert(5028, check(2.5, 1600));
        assert_eq!(b.unit(5028), Some((2.5, From::Friend)));
        assert!((b.sell(5028).unwrap() - 2.5 * 0.875).abs() < 1e-9, "after the tax, like any other");
        b.now = 1600 + OWN_FRESH_MS + 1;
        assert_eq!(b.unit(5028), Some((1.6, From::Shared)));
        b.friends.insert(123, check(9.0, 1600));
        assert_eq!(b.unit(123), Some((9.0, From::Friend)), "an old one is still better than none");
        b.new_season(15, 1_700);
        assert_eq!((b.unit(123), b.friends.len()), (None, 0), "but not one from another season");
    }

    #[test]
    fn your_guess_counts_when_nobody_knows() {
        let mut b = book();
        b.typed.insert(123, 40.0);
        b.typed.insert(5028, 9.0);
        assert_eq!((b.unit(123), b.unit(5028)), (Some((40.0, From::Typed)), Some((1.6, From::Shared))));
        assert_eq!((b.sell(123), b.buy(123)), (Some(35.0), Some(40.0)));
        b.swaps.insert(123, (5028, 2.0));
        assert_eq!(b.buy(123), Some(3.2), "what it costs to get counts over a guess");
        b.new_season(15, 1_700);
        assert_eq!(b.unit(123), None);
        // Said again, as at every start, it's still the same season.
        b.typed.insert(123, 40.0);
        b.new_season(15, 1_700);
        assert_eq!(b.unit(123), Some((40.0, From::Typed)));
    }

    #[test]
    fn going_rates() {
        assert_eq!(going_rate(&[10.0, 12.0, 12.5]), Some(12.0));
        assert_eq!(going_rate(&[150.0, 900.0, 950.0]), Some(900.0));
        assert_eq!(going_rate(&[1.0, 2.0, 3.0]), Some(2.0));
        assert_eq!(going_rate(&[5.0]), Some(5.0));
        assert_eq!(going_rate(&[]), None);
        assert_eq!(going_rate(&[f64::NAN, -1.0]), None);
    }

    #[test]
    fn a_broken_answer_is_an_error_not_an_empty_list() {
        assert!(Shared::parse("<html>", 0).is_err());
        assert!(Shared::parse(r#"{"currency":"USD","items":[]}"#, 0).is_err());
    }

    #[test]
    fn reads_a_real_answer() {
        let Ok(json) = std::fs::read_to_string("../../samples/api/prices.json") else { return };
        let s = Shared::parse(&json, 0).unwrap();
        assert!(s.items.len() > 150);
        assert!(s.items.values().any(|p| p.name == "Sandlord Compass"));
    }

    #[test]
    fn a_new_season_starts_without_prices() {
        let mut b = book();
        b.shared.season = Some(14);
        b.saw(10200, &[0.4, 0.4, 0.45], 1500);
        b.saw(5011, &[1.0], 2100);
        b.new_season(15, 2000);
        assert_eq!((b.unit(5028), b.unit(10200)), (None, None), "neither the list nor your own checks from before");
        assert_eq!(b.unit(5011), Some((1.0, From::Own)), "what you looked up since then does");
        assert_eq!(b.unit(FE), Some((1.0, From::Fe)));
        // Read out of the log later, but from before.
        assert_eq!(b.saw(10200, &[0.4], 1999), None);
        assert_eq!(b.unit(10200), None);
        // The new season's own list stays when the same thing is said again.
        b.shared = Shared { at: 3000, season: Some(15), ..book().shared };
        b.new_season(15, 2000);
        assert!(b.unit(5028).is_some());
    }

    #[test]
    fn a_list_without_prices_is_a_list() {
        let s = Shared::parse(r#"{"currency":"FE","count":0,"items":[]}"#, 7).unwrap();
        assert!(s.items.is_empty() && s.at == 7 && s.season.is_none());
        assert!(Shared::parse("{}", 7).is_err());
    }
}
