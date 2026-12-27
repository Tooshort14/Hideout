//! How prices move over a season, day by day, and whether that says to sell something now or to hold on to it.

use crate::log::time::days;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Days since 1970, UTC.
pub type Date = i64;

const DAY_MS: i64 = 86_400_000;

/// When a season opened, or will: at two in the morning UTC, which is the evening before in America.
const OPENED: [(u16, i64); 2] = [(14, 1_792_116_000_000), (15, 1_799_978_400_000)];
/// The price site has moved on to a new season by now. If it still names the old one, the new one was put off.
const SITE_LATE_MS: i64 = 2 * DAY_MS;

/// What one thing cost, by day of the season. The first day is 1.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Curve(pub BTreeMap<i64, f64>);

/// What the past says about selling something today.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Advice {
    /// Sell it now, or else keep it for a while.
    pub sell: bool,
    /// What that rests on: how much it lost (-0.3) or gained (0.3).
    pub change: f64,
    /// Until about this day of the season. That's today when it's better sold now.
    pub day: i64,
    /// How many earlier seasons say so. None: it goes by how this season went so far.
    pub seasons: usize,
}

/// Two weeks: how far ahead it looks, and back.
const AHEAD: usize = 14;
/// It has to move this much to matter.
const LOSS: f64 = 0.85;
const GAIN: f64 = 1.15;
/// What has lost this much in two weeks of a season goes on losing: three out of four did in season 14, by a fifth.
/// Less than that said nothing about what came next, and neither did going up.
const FALLING: f64 = 0.7;

fn middle(mut v: Vec<f64>) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    (n > 0).then(|| (v[(n - 1) / 2] + v[n / 2]) / 2.0)
}

impl Curve {
    /// The price around a day: the middle of that week. One odd day says nothing, and with three days instead of a week
    /// the best of the next fourteen always looks better than it was: 34% up instead of the 23% you'd have had.
    pub fn around(&self, day: i64) -> Option<f64> {
        [(3, 3), (5, 2)].into_iter().find_map(|(r, least)| {
            let v: Vec<f64> = self.0.range(day - r..=day + r).map(|(_, p)| *p).collect();
            (v.len() >= least).then(|| middle(v)).flatten()
        })
    }

    /// The day it was worth the most, and how much that was: the middle of three days, so one odd day isn't it.
    pub fn best(&self) -> Option<(i64, f64)> {
        let three = |d: i64| self.0.range(d - 1..=d + 1).map(|(_, p)| *p).collect::<Vec<_>>();
        self.0.keys().map(|d| (*d, three(*d))).filter(|(_, v)| v.len() == 3).filter_map(|(d, v)| Some((d, middle(v)?))).reduce(|a, b| if b.1 > a.1 { b } else { a })
    }

    /// How the price went on over the two weeks from a day on: each day held against what it was. None when there's
    /// nothing about these days.
    fn went_on(&self, day: i64) -> Option<[Option<f64>; AHEAD + 1]> {
        if day < *self.0.keys().next()? {
            return None;
        }
        let was = self.around(day)?;
        let on = std::array::from_fn(|t| self.around(day + t as i64).filter(|_| t > 0).map(|p| p / was));
        (on[AHEAD / 2..].iter().flatten().count() >= 2).then_some(on)
    }

    /// The best day of its first week, when nobody wrote prices down before that and it's soon.
    fn first_best(&self, day: i64) -> Option<i64> {
        let first = *self.0.keys().next()?;
        let week = || Curve(self.0.range(first..first + 7).map(|(d, p)| (*d, *p)).collect());
        (1..=7).contains(&(first - day)).then(|| week().best()).flatten().map(|(d, _)| d)
    }
}

/// Whether to sell something today. `now`: this season so far. `before`: the seasons before it, as far as they're known.
pub fn advise(day: i64, now: &Curve, before: &[&Curve]) -> Option<Advice> {
    let all: Vec<_> = before.iter().filter_map(|c| c.went_on(day)).collect();
    if all.is_empty() {
        if let Some(best) = before.iter().filter_map(|c| c.first_best(day)).max() {
            // Whether it went up until then, nobody can tell. When it went down from there, that's when to sell.
            return advise(best, now, before).filter(|a| a.sell);
        }
        let change = now.around(day)? / now.around(day - AHEAD as i64)?;
        return (change <= FALLING).then_some(Advice { sell: true, change: change - 1.0, day, seasons: 0 });
    }
    let together = |t: usize| {
        let v: Vec<f64> = all.iter().filter_map(|on| on[t]).collect();
        (!v.is_empty()).then(|| v.iter().product::<f64>().powf(1.0 / v.len() as f64))
    };
    let seasons = all.len();
    let best = (2..=AHEAD).filter_map(|t| Some((t, together(t)?))).fold((0, 0.0), |a, b| if b.1 > a.1 + 1e-9 { b } else { a });
    if best.1 >= GAIN {
        return Some(Advice { sell: false, change: best.1 - 1.0, day: day + best.0 as i64, seasons });
    }
    let later = middle((AHEAD / 2..=AHEAD).filter_map(together).collect())?;
    (later <= LOSS).then_some(Advice { sell: true, change: later - 1.0, day, seasons })
}

/// What's known of the seasons before anyone used this: season, item, date, price. `tools/seasons.py` writes it.
pub fn built_in() -> Vec<(u16, i64, Date, f64)> {
    #[derive(Deserialize)]
    struct Season {
        first: String,
        items: BTreeMap<i64, Vec<f64>>,
    }
    #[derive(Deserialize)]
    struct File {
        seasons: BTreeMap<u16, Season>,
    }
    let file: File = serde_json::from_str(include_str!("../../../data/seasons.json")).expect("data/seasons.json");
    let mut all = Vec::new();
    for (season, s) in file.seasons {
        let first = date(&s.first).expect("a date");
        for (item, prices) in s.items {
            all.extend(prices.into_iter().enumerate().filter(|(_, p)| *p > 0.0).map(|(i, p)| (season, item, first + i as i64, p)));
        }
    }
    all
}

/// 2026-10-22
pub fn date(text: &str) -> Option<Date> {
    let mut p = text.split('-').map(|n| n.parse::<i64>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    (p.next().is_none() && y >= 1970 && (1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days(y, m, d))
}

/// The moment a season opened or opens, if that's known.
pub fn opened(season: u16) -> Option<i64> {
    OPENED.iter().find(|(s, _)| *s == season).map(|(_, at)| *at)
}

/// The day a season began: known, or else the first day it had prices.
pub fn began(season: u16, first: Option<Date>) -> Option<Date> {
    opened(season).map(|at| at / DAY_MS).or(first)
}

/// The season that's on. `site`: the one the price site named, and when it did.
pub fn on(now: i64, site: Option<(u16, i64)>) -> Option<u16> {
    let known = OPENED.iter().rev().find(|(_, at)| *at <= now);
    match (known, site) {
        (Some((season, opened)), Some((named, asked))) => Some(if named > *season || (named < *season && asked >= opened + SITE_LATE_MS) { named } else { *season }),
        (Some((season, _)), None) => Some(*season),
        (None, site) => site.map(|s| s.0),
    }
}

/// When the next season opens, as far as that's known.
pub fn next(now: i64) -> Option<i64> {
    OPENED.iter().map(|(_, at)| *at).find(|at| *at > now)
}

/// One thing's prices by day, out of the answer of `.../prices/<id>?days=120`.
pub fn history(json: &str) -> Result<Vec<(Date, f64)>, String> {
    #[derive(Deserialize)]
    struct Day {
        day: String,
        median: f64,
    }
    #[derive(Deserialize)]
    struct Answer {
        currency: String,
        history: Vec<Day>,
    }
    let a: Answer = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if a.currency != "FE" {
        return Err(format!("prices came in {}, not FE", a.currency));
    }
    Ok(a.history.into_iter().filter(|d| d.median.is_finite() && d.median > 0.0).filter_map(|d| Some((date(&d.day)?, d.median))).collect())
}

/// The season that's on, out of the answer of `.../leagues`.
pub fn season(json: &str) -> Option<u16> {
    #[derive(Deserialize)]
    struct League {
        id: String,
        season: u16,
    }
    #[derive(Deserialize)]
    struct Answer {
        default: String,
        leagues: Vec<League>,
    }
    let a: Answer = serde_json::from_str(json).ok()?;
    a.leagues.into_iter().find(|l| l.id == a.default).map(|l| l.season)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Nightmare Compass in season 14, from October 22 on: day 7.
    const NIGHTMARE: [f64; 32] = [
        0.5408, 0.5217, 0.6667, 0.6919, 0.5833, 0.5208, 0.5, 0.4975, 0.4118, 0.404, 0.3836, 0.3636, 0.4, 0.3535, 0.3434, 0.3281, 0.3679, 0.3421, 0.3936, 0.3333, 0.3223, 0.303, 0.3046, 0.3128, 0.3121, 0.3195, 0.4149, 0.3015,
        0.3197, 0.2715, 0.2561, 0.2784,
    ];
    fn nightmare() -> Curve {
        Curve(NIGHTMARE.iter().enumerate().map(|(i, p)| (i as i64 + 7, *p)).collect())
    }
    fn line(from: i64, to: i64, f: impl Fn(f64) -> f64) -> Curve {
        Curve((from..=to).map(|d| (d, f(d as f64))).collect())
    }

    /// Up until day 20, then down.
    fn hill() -> Curve {
        line(1, 90, |d| if d <= 20.0 { 1.0 + d / 10.0 } else { 3.0 - (d - 20.0) / 25.0 })
    }

    #[test]
    fn sell_before_it_falls_the_way_it_did_last_season() {
        let now = Curve([(10, 0.9)].into());
        let a = advise(10, &now, &[&nightmare()]).unwrap();
        assert!(a.sell && a.seasons == 1 && a.day == 10, "{a:?}");
        assert!((-0.45..-0.25).contains(&a.change), "it lost a third in the two weeks after: {a:?}");
        // Later on it hardly moved anymore.
        assert_eq!(advise(24, &now, &[&nightmare()]), None);
    }

    #[test]
    fn keep_it_while_its_best_day_is_still_to_come() {
        let a = advise(8, &Curve::default(), &[&hill()]).unwrap();
        assert!(!a.sell && (0.55..0.7).contains(&a.change) && (18..=21).contains(&a.day), "{a:?}");
        // One that only went up.
        let a = advise(10, &Curve::default(), &[&line(1, 90, |d| d)]).unwrap();
        assert!(!a.sell && a.day == 24 && a.seasons == 1, "{a:?}");
        // The two good days of the nightmare were over before anyone could have gone by them.
        assert!(advise(7, &Curve::default(), &[&nightmare()]).unwrap().sell);
    }

    #[test]
    fn days_nobody_wrote_down() {
        // Season 14 is only known from its seventh day on. It was worth the most on the ninth and fell from there, so on
        // day three that's when to sell it.
        let a = advise(3, &Curve::default(), &[&nightmare()]).unwrap();
        assert_eq!(Some(a), advise(9, &Curve::default(), &[&nightmare()]).map(|b| Advice { day: 9, ..b }), "{a:?}");
        assert!(a.sell && a.day == 9, "it says when: {a:?}");
        // One that fell from the first day on that's known.
        let falls = Curve(line(7, 90, |d| 10.0 / d).0);
        assert_eq!(advise(3, &Curve::default(), &[&falls]).map(|a| (a.sell, a.day)), Some((true, 8)));
        // Too far off to say anything.
        assert_eq!(advise(3, &Curve::default(), &[&line(20, 90, |d| 10.0 / d)]), None);
        // Whether it went up from day three on, nobody can tell.
        let late = Curve(hill().0.into_iter().filter(|(d, _)| *d >= 7).collect());
        assert_eq!(advise(3, &Curve::default(), &[&late]), None);
        // Unless another season knows that day.
        let a = advise(3, &Curve::default(), &[&late, &hill()]).unwrap();
        assert!(!a.sell && a.seasons == 1, "{a:?}");
        // Holes are no reason to say nothing.
        let holes = Curve(line(1, 90, |d| 1.0 / d).0.into_iter().filter(|(d, _)| d % 3 == 0).collect());
        assert!(advise(10, &Curve::default(), &[&holes]).unwrap().sell);
    }

    #[test]
    fn several_seasons_count_together() {
        let (up, down) = (line(1, 90, |d| 1.0 + d / 100.0), line(1, 90, |d| 1.0 / d));
        let a = advise(10, &Curve::default(), &[&down, &down, &up]).unwrap();
        assert!(a.sell && a.seasons == 3, "{a:?}");
        // One of them has nothing about these days.
        let a = advise(10, &Curve::default(), &[&down, &line(60, 90, |d| d)]).unwrap();
        assert!(a.sell && a.seasons == 1, "{a:?}");
    }

    #[test]
    fn without_an_earlier_season_only_a_real_fall_counts() {
        let falling = line(1, 70, |d| 100.0 * 0.97f64.powf(d));
        let a = advise(70, &falling, &[]).unwrap();
        assert!(a.sell && a.seasons == 0 && (-0.4..-0.3).contains(&a.change), "{a:?}");
        // In season 14 what had lost a fifth did no worse than the rest, and what had gone up was a coin flip.
        assert_eq!(advise(70, &line(1, 70, |d| 0.985f64.powf(d)), &[]), None);
        assert_eq!(advise(70, &line(1, 70, |d| 1.03f64.powf(d)), &[]), None);
        assert_eq!(advise(70, &Curve::default(), &[]), None);
        // The last season knows these days, and says it stays the same: then this one's fall is no reason.
        assert_eq!(advise(40, &falling, &[&line(1, 90, |_| 2.0)]), None);
        // It doesn't know these days yet: then this one counts.
        assert!(advise(70, &falling, &[&line(1, 60, |_| 2.0)]).unwrap().seasons == 0);
    }

    #[test]
    fn its_best_day() {
        // The peak anyone sees in the picture, but not a single odd day.
        assert_eq!(nightmare().best(), Some((9, 0.6667)));
        let mut odd = nightmare();
        odd.0.insert(25, 9.0);
        odd.0.insert(60, 9.0);
        assert_eq!(odd.best(), Some((9, 0.6667)));
        assert_eq!(Curve::default().best(), None);
        assert_eq!(Curve([(3, 1.0)].into()).best(), None, "one day is no best day");
    }

    #[test]
    fn a_few_odd_days_change_nothing() {
        let mut c = line(1, 90, |_| 5.0);
        c.0.extend([(20, 50.0), (21, 40.0), (12, 0.1), (40, 9.0)]);
        for day in 1..=90 {
            assert_eq!(advise(day, &c, &[&c]), None, "day {day}");
        }
    }

    #[test]
    fn season_14_comes_along() {
        let all = built_in();
        let compass: Vec<_> = all.iter().filter(|(season, item, ..)| (*season, *item) == (14, 10200)).map(|(.., d, p)| (*d, *p)).collect();
        assert!(compass.len() > 30 && compass[0].0 == 20748, "{compass:?}");
        assert!(compass.contains(&(20751, 0.6919)), "October 25");
        assert!(all.iter().map(|r| r.1).collect::<std::collections::BTreeSet<_>>().len() > 150);
        assert!(all.iter().all(|r| r.3 > 0.0));
    }

    #[test]
    fn which_season_it_is() {
        const MIN: i64 = 60_000;
        const DAY: i64 = 24 * 60 * MIN;
        let open = opened(15).unwrap();
        assert_eq!(crate::log::time::write_stamp(open), "[2027.01.15-02.00.00:000]", "six in the evening of January 14 in California");
        assert_eq!((began(14, None), began(15, None)), (date("2026-10-16"), date("2027-01-15")));
        // The evening before, and the moment it opens: the price site may need a while.
        assert_eq!(on(open - MIN, Some((14, open - 5 * MIN))), Some(14));
        assert_eq!(on(open, Some((14, open - 5 * MIN))), Some(15));
        assert_eq!(on(open + 60 * MIN, Some((14, open + 55 * MIN))), Some(15));
        assert_eq!(on(open + MIN, None), Some(15), "without internet too");
        // It opens earlier than they said.
        assert_eq!(on(open - 60 * MIN, Some((15, open - 61 * MIN))), Some(15));
        // They put it off: days later the site still has the old one.
        assert_eq!(on(open + 3 * DAY, Some((14, open + 3 * DAY - MIN))), Some(14));
        // Not asked since long before it opened isn't the same thing.
        assert_eq!(on(open + 20 * DAY, Some((14, open - 5 * DAY))), Some(15));
        // Seasons nobody told us the date of.
        assert_eq!(on(open + 100 * DAY, Some((16, open + 100 * DAY - MIN))), Some(16));
        assert_eq!(next(open - DAY), Some(open));
        assert_eq!(next(open), None);
    }

    #[test]
    fn answers_and_dates() {
        assert_eq!(date("1970-01-01"), Some(0));
        assert_eq!(date("2026-10-16"), Some(20742));
        assert_eq!(date("2028-02-29").zip(date("2028-03-01")).map(|(a, b)| b - a), Some(1));
        assert!(date("yesterday").is_none() && date("2026-13-01").is_none() && date("").is_none());
        assert_eq!(began(14, date("2026-10-22")), Some(20742), "its prices weren't followed until six days later");
        assert_eq!((began(16, date("2027-04-16")), began(16, None)), (date("2027-04-16"), None));
        let json = r#"{"currency":"FE","id":10200,"days":120,"history":[{"day":"2026-10-22","median":0.5408,"low":0.5,"high":0.625,"players":4},{"day":"2026-10-23","median":0,"low":0,"high":0,"players":3},{"day":"?","median":1}]}"#;
        assert_eq!(history(json).unwrap(), [(20748, 0.5408)]);
        assert!(history("<html>").is_err() && history(r#"{"currency":"USD","history":[]}"#).is_err());
        assert_eq!(history(r#"{"currency":"FE","history":[]}"#).unwrap(), []);
        let json = r#"{"default":"ss15","defaultHc":"ss15-hc","count":2,"leagues":[{"id":"ss15-hc","season":15,"hc":true},{"id":"ss15","season":15,"hc":false,"name":"SS15 ?"}]}"#;
        assert_eq!(season(json), Some(15));
        assert!(season("{}").is_none() && season("no").is_none());
    }
}
