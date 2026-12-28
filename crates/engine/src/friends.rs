//! The friends board: the FE you made each day, what you're playing, the prices you check and the builds you share, for
//! the few people who have your group's invite. Nothing goes out before you start or join a group.

use crate::{clock, net, past, Engine, State};
use chrono::{Local, NaiveDate, TimeDelta, TimeZone};
use hideout_core::builds::{link_id, Build, Piece, Slot};
use hideout_core::places::place;
use hideout_core::prices::Theirs;
use hideout_core::store::Store;
use hideout_core::track::{summary, Setup};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// While you play, your friends hear about it this often.
const TELL_EVERY_MS: i64 = 2 * 60_000;
/// About a price you checked they hear sooner.
const CHECK_EVERY_MS: i64 = 20_000;
/// As many as the board takes at a time.
const MOST_CHECKS: usize = 300;
/// The same for the maps you run. A setup you tried once or twice says nothing to anybody.
const MOST_SETUPS: usize = 40;
const WORTH_TELLING: u32 = 3;
/// Opening the page looks again, but no more often than this.
const LOOK_EVERY_MS: i64 = 20_000;
/// A night that goes on past midnight counts for the day it started: a new day begins at six.
const DAY_STARTS: TimeDelta = TimeDelta::hours(6);
const DAYS: i64 = 7;
const NOT_ONLINE: &str = "The friends board isn't online yet.";
const NO_GROUP: &str = "You're not in a group yet.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Day {
    day: String,
    fe: f64,
    lucky: Option<String>,
    lucky_fe: Option<f64>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Playing {
    map: String,
    per_hour: Option<f64>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Shared {
    id: String,
    name: String,
    hero: String,
    made: i64,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Member {
    id: String,
    name: String,
    me: bool,
    /// Looks after the group: can take people out and make a new invite.
    maker: bool,
    hidden: bool,
    playing: Option<Playing>,
    days: Vec<Day>,
    builds: Vec<Shared>,
    /// The maps they ran this season, and what those made.
    setups: Vec<Setup>,
}

/// The newest price check of an item in the group. `who`: the member's id.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Check {
    item: i64,
    price: f64,
    at: i64,
    who: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Board {
    group: String,
    invite: String,
    members: Vec<Member>,
    checks: Vec<Check>,
}

/// Your place in a group: the key only this app knows, and the board as it was last seen.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Place {
    key: String,
    board: Board,
    at: i64,
}

#[derive(Default)]
pub(crate) struct Friends {
    url: Option<String>,
    place: Option<Place>,
    tried: i64,
    error: Option<String>,
    /// You were taken out of the group, or it's gone.
    gone: bool,
    /// What the board knows about your days already, so only what's new goes out.
    told: Vec<Day>,
    told_playing: bool,
    /// The same for the maps you ran.
    told_setups: Option<Vec<Setup>>,
    /// The newest of your price checks the board knows about.
    told_checks: i64,
}

impl Friends {
    pub fn load(store: &Store, url: Option<String>) -> Friends {
        Friends { url, place: store.kept("friends"), ..Friends::default() }
    }
}

fn day_of(at: i64) -> NaiveDate {
    let here = Local.timestamp_millis_opt(at).single().unwrap_or_else(Local::now).naive_local();
    (here - DAY_STARTS).date()
}

impl State {
    /// Your last seven days, from the nights kept on this PC and the one going on.
    fn my_days(&self, clock: i64) -> Vec<Day> {
        let today = day_of(clock);
        let mut days: BTreeMap<NaiveDate, Day> = BTreeMap::new();
        let mut add = |start: i64, fe: f64, lucky: Option<(i64, i64, f64)>| {
            let date = day_of(start);
            // What you made in the last season says nothing next to this one.
            if date > today || date <= today - TimeDelta::days(DAYS) || start < self.prices.since {
                return;
            }
            let d = days.entry(date).or_insert_with(|| Day { day: date.to_string(), ..Day::default() });
            d.fe += fe;
            if let Some((item, n, worth)) = lucky.filter(|l| d.lucky_fe.is_none_or(|w| l.2 > w)) {
                let name = self.items.name(item);
                d.lucky = Some(if n > 1 { format!("{n} {name}") } else { name });
                d.lucky_fe = Some(worth.round());
            }
        };
        for p in self.store.sessions(60).unwrap_or_default().iter().filter(|p| p.maps > 0 || p.profit != 0.0) {
            add(p.start, p.profit, p.lucky);
        }
        if let Some(s) = self.tracker.session.as_ref().filter(|s| !s.runs.is_empty()) {
            let sum = summary(s, None, &self.prices, self.tracker.now(clock));
            add(s.start, sum.profit, sum.luckiest());
        }
        days.into_values().map(|d| Day { fe: (d.fe * 10.0).round() / 10.0, ..d }).collect()
    }

    /// The maps you ran, as your friends get to see them.
    fn setups_to_tell(&self) -> Vec<Setup> {
        let round = |fe: f64| (fe * 10.0).round() / 10.0;
        let mut all: Vec<Setup> = self.my_setups().into_iter().filter(|s| s.maps >= WORTH_TELLING).map(|s| Setup { cost: round(s.cost), profit: round(s.profit), lucky_fe: round(s.lucky_fe), ..s }).collect();
        all.sort_by_key(|s| std::cmp::Reverse(s.maps));
        all.truncate(MOST_SETUPS);
        all
    }

    /// The maps the others in your group ran, by who. None when you aren't in one.
    pub(crate) fn friends_setups(&self) -> Option<Vec<(String, Vec<Setup>)>> {
        let p = self.friends.place.as_ref()?;
        Some(p.board.members.iter().filter(|m| !m.me && !m.hidden && !m.setups.is_empty()).map(|m| (m.name.clone(), m.setups.clone())).collect())
    }

    fn playing(&self, clock: i64) -> Option<Playing> {
        let s = self.tracker.session.as_ref()?;
        let now = self.tracker.now(clock);
        if !self.running(clock) || s.paused || s.idle(now) {
            return None;
        }
        let sum = summary(s, None, &self.prices, now);
        let run = s.runs.iter().find(|r| r.inside.is_some()).or_else(|| s.runs.last())?;
        Some(Playing { map: place(&run.map).name, per_hour: sum.per_hour.map(f64::round) })
    }

    /// The league you're in, by the game's own number. Every league has an auction house of its own.
    fn league(&self) -> Option<u32> {
        self.tracker.season.parse().ok()
    }

    /// You logged in to another league: what things cost in the last one says nothing here.
    pub(crate) fn other_league(&mut self) {
        self.prices.own.clear();
        self.prices.typed.clear();
        self.friends.told_checks = 0;
        self.friends.told_setups = None;
        if let Some(p) = &mut self.friends.place {
            p.board.checks.clear();
        }
        self.friends_prices();
        let _ = self.store.keep("prices", &self.prices);
        self.dirty.extend(["bag", "farm", "friends"]);
    }

    /// The price checks your friends don't know about yet, the newest first: item, price and when.
    fn new_checks(&self) -> Vec<(i64, f64, i64)> {
        let mut new: Vec<_> = self.prices.own.iter().filter(|(_, o)| o.at > self.friends.told_checks).map(|(item, o)| (*item, o.price, o.at)).collect();
        new.sort_by_key(|c| std::cmp::Reverse(c.2));
        new.truncate(MOST_CHECKS);
        new
    }

    /// Takes over what your friends saw things go for.
    pub(crate) fn friends_prices(&mut self) {
        let theirs = self.friends.place.iter().flat_map(|p| {
            let who = |id: &str| p.board.members.iter().find(|m| m.id == id && !m.me && !m.hidden).map(|m| m.name.clone());
            p.board.checks.iter().filter(|c| c.price.is_finite() && c.price > 0.0 && c.at >= self.prices.since).filter_map(move |c| Some((c.item, Theirs { price: c.price, at: c.at, who: who(&c.who)? })))
        });
        let theirs = theirs.collect();
        if self.prices.friends != theirs {
            self.prices.friends = theirs;
            self.dirty.extend(["bag", "farm"]);
        }
    }

    pub(crate) fn friends_view(&self, clock: i64) -> Value {
        let f = &self.friends;
        let base = json!({ "online": f.url.is_some(), "group": null, "gone": f.gone, "error": f.error, "mine": self.my_pieces().len() });
        let Some(Place { board, at, .. }) = &f.place else { return base };
        let today = day_of(clock);
        let days: Vec<String> = (0..DAYS).rev().map(|i| (today - TimeDelta::days(i)).to_string()).collect();
        // The board still has what your friends made before the season began.
        let season = day_of(self.prices.since).to_string();
        // Your own row comes from this PC, so it's right even when the board can't be reached.
        let own = self.my_days(clock);
        let mut rows = Vec::new();
        let mut lucky = Vec::new();
        for m in &board.members {
            let known: &[Day] = if m.hidden { &[] } else if m.me { &own } else { &m.days };
            let cells: Vec<Option<&Day>> = days.iter().map(|d| known.iter().find(|x| x.day == *d && x.day >= season)).collect();
            let week = cells.iter().any(Option::is_some).then(|| cells.iter().flatten().map(|d| d.fe).sum::<f64>());
            lucky.extend(cells.iter().flatten().filter_map(|d| Some((d.lucky_fe?, json!({ "name": m.name, "me": m.me, "what": d.lucky, "day": d.day, "fe": d.lucky_fe })))));
            rows.push((m.hidden, week, json!({ "id": m.id, "name": m.name, "me": m.me, "maker": m.maker, "hidden": m.hidden, "cells": cells, "week": week })));
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.unwrap_or(f64::MIN).total_cmp(&a.1.unwrap_or(f64::MIN))));
        lucky.sort_by(|a, b| b.0.total_cmp(&a.0));
        let others = || board.members.iter().filter(|m| !m.me);
        let playing: Vec<Value> = others().filter_map(|m| m.playing.as_ref().map(|p| json!({ "name": m.name, "map": p.map, "perHour": p.per_hour }))).collect();
        let mut builds: Vec<(bool, i64, Value)> = Vec::new();
        for m in &board.members {
            builds.extend(m.builds.iter().map(|b| (m.me, -b.made, json!({ "id": b.id, "name": b.name, "hero": b.hero, "who": m.name, "mine": m.me }))));
        }
        builds.sort_by_key(|b| (b.0, b.1));
        let checks = board.checks.iter().filter(|c| c.at >= self.prices.since).filter_map(|c| {
            let m = board.members.iter().find(|m| m.id == c.who)?;
            Some(json!({ "id": c.item, "name": self.items.name(c.item), "each": c.price, "at": c.at, "who": m.name, "me": m.me }))
        });
        json!({
            "online": f.url.is_some(), "group": board.group, "invite": board.invite, "gone": false, "error": f.error, "at": at, "mine": base["mine"],
            "days": days, "members": rows.into_iter().map(|r| r.2).collect::<Vec<_>>(), "lucky": lucky.into_iter().take(3).map(|l| l.1).collect::<Vec<_>>(),
            "playing": playing, "builds": builds.into_iter().map(|b| b.2).collect::<Vec<_>>(),
            "checks": checks.take(6).collect::<Vec<_>>(),
        })
    }

    fn keep_place(&mut self) {
        let _ = match &self.friends.place {
            Some(p) => self.store.keep("friends", p),
            None => self.store.forget("friends"),
        };
        self.friends_prices();
        self.dirty.insert("friends");
    }

    fn enter(&mut self, key: String) {
        self.friends = Friends { url: self.friends.url.take(), place: Some(Place { key, ..Place::default() }), ..Friends::default() };
        self.keep_place();
    }

    fn left(&mut self, gone: bool) {
        self.friends = Friends { url: self.friends.url.take(), gone, ..Friends::default() };
        self.keep_place();
    }

    /// Where to ask, and with which key.
    fn at_board(&self) -> Result<(String, String), String> {
        let url = self.friends.url.clone().ok_or(NOT_ONLINE)?;
        Ok((url, self.friends.place.as_ref().ok_or(NO_GROUP)?.key.clone()))
    }

    /// Whether your friends don't know yet what this app knows.
    fn friends_due(&self, now: i64) -> bool {
        let f = &self.friends;
        if f.url.is_none() || f.place.is_none() {
            return false;
        }
        if past(f.tried, now, CHECK_EVERY_MS) && self.league().is_some() && !self.new_checks().is_empty() {
            return true;
        }
        // With the game open it keeps asking, for the prices the others check.
        past(f.tried, now, TELL_EVERY_MS) && (f.tried == 0 || self.running(now) || f.told_playing || self.my_days(now).iter().any(|d| !f.told.contains(d)))
    }

    fn shareable(&self, from: &str) -> Result<Build, String> {
        let b = if from == "mine" {
            Build { pieces: self.my_pieces(), ..Build::default() }
        } else {
            self.a_build(from).cloned().ok_or("That build isn't here anymore.")?
        };
        if b.pieces.iter().all(|(_, p)| p.lines.is_empty()) {
            return Err("There's no gear in that build yet.".into());
        }
        Ok(b)
    }
}

/// A build as it may come from another PC: only what a build needs, nothing too long, and no link but to the one site
/// builds come from. Pictures stay behind.
fn tidy(b: Build) -> Build {
    let cut = |s: &str, most: usize| s.split(char::is_control).collect::<Vec<_>>().join(" ").trim().chars().take(most).collect::<String>();
    let mut out = Build {
        name: cut(&b.name, 60),
        author: cut(&b.author, 60),
        link: link_id(&b.link).map(|id| format!("https://tlicompanion.com/b/{id}")).unwrap_or_default(),
        game_code: cut(&b.game_code, 80),
        hero: cut(&b.hero, 60),
        level: b.level,
        skill: cut(&b.skill, 60),
        damage: b.damage.filter(|d| d.is_finite()),
        ..Build::default()
    };
    for (slot, p) in b.pieces.into_iter().take(Slot::ALL.len()) {
        let lines = p.lines.iter().map(|l| cut(l, 200)).filter(|l| !l.is_empty()).take(24).collect();
        out.put(slot, Piece { name: cut(&p.name, 80), kind: cut(&p.kind, 60), lines, ..Piece::default() });
    }
    out
}

impl Engine {
    /// Tells your friends what's new, now and then.
    pub(crate) fn friends_step(&self) {
        let due = { self.state.lock().friends_due(clock()) };
        if due {
            let _ = self.friends_sync(None);
            self.flush_news();
        }
    }

    /// Sends what's new about you and gets the board back. `hidden` changes whether your numbers show.
    pub fn friends_sync(&self, hidden: Option<bool>) -> Result<(), String> {
        let _turn = self.asking.lock();
        let (url, key, days, playing, league, checks, setups) = {
            let mut s = self.state.lock();
            let now = clock();
            let (url, key) = s.at_board()?;
            s.friends.tried = now;
            let mut days = s.my_days(now);
            if hidden == Some(false) {
                // The board has forgotten everything.
                s.friends.told_checks = 0;
                s.friends.told_setups = None;
            } else {
                days.retain(|d| !s.friends.told.contains(d));
            }
            let league = s.league();
            let setups = league.map(|_| s.setups_to_tell()).filter(|l| s.friends.told_setups.as_ref() != Some(l));
            (url, key, days, s.playing(now), league, league.map_or_else(Vec::new, |_| s.new_checks()), setups)
        };
        let newest = checks.iter().map(|c| c.2).max();
        let checks: Vec<Value> = checks.into_iter().map(|(item, price, at)| json!({ "item": item, "price": price, "at": at })).collect();
        let body = json!({ "days": days, "playing": playing, "hidden": hidden, "season": league, "checks": checks, "setups": setups });
        self.friends_ask("POST", &format!("{url}/board"), &key, Some(&body))?;
        let mut s = self.state.lock();
        let Friends { place, told, told_playing, told_setups, told_checks, .. } = &mut s.friends;
        if place.as_ref().is_some_and(|p| p.board.members.iter().any(|m| m.me && m.hidden)) {
            // The board has erased what it knew.
            told.clear();
            *told_setups = None;
        } else {
            told.retain(|t| !days.iter().any(|d| d.day == t.day));
            told.extend(days);
            if setups.is_some() {
                *told_setups = setups;
            }
        }
        *told_playing = playing.is_some();
        *told_checks = newest.unwrap_or(*told_checks);
        Ok(())
    }

    /// Asks the board for something that answers with the board as it is now.
    fn friends_ask(&self, method: &str, url: &str, key: &str, body: Option<&Value>) -> Result<(), String> {
        let got = net::ask(method, url, Some(key), body);
        let mut s = self.state.lock();
        s.dirty.insert("friends");
        if s.friends.place.as_ref().is_none_or(|p| p.key != key) {
            // You left, or joined another group, while this was on its way.
            return Err(NO_GROUP.into());
        }
        match got.and_then(|v| serde_json::from_value::<Board>(v).map_err(|_| net::Trouble::new("The friends board gave an answer that makes no sense."))) {
            Ok(board) => {
                s.friends.error = None;
                if let Some(p) = &mut s.friends.place {
                    *p = Place { key: key.into(), board, at: clock() };
                }
                s.keep_place();
                Ok(())
            }
            Err(t) => {
                if t.gone {
                    s.left(true);
                } else if t.offline {
                    s.friends.error = Some(t.say.clone());
                }
                Err(t.say)
            }
        }
    }

    /// The key to this app's place in the group. For tests.
    #[doc(hidden)]
    pub fn friends_key(&self) -> Option<String> {
        self.state.lock().friends.place.as_ref().map(|p| p.key.clone())
    }

    pub(crate) fn friend_call(&self, cmd: &str, args: &Value) -> Result<Value, String> {
        let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_string();
        let id = || {
            let id = text("id");
            (!id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric())).then_some(id).ok_or("Pick one first.")
        };
        match cmd {
            "friends" => {}
            "friends.look" => {
                let due = {
                    let s = self.state.lock();
                    s.at_board().is_ok() && past(s.friends.tried, clock(), LOOK_EVERY_MS)
                };
                if due {
                    // What went wrong is in the view.
                    let _ = self.friends_sync(None);
                }
            }
            "friends.start" | "friends.join" => {
                let url = {
                    let s = self.state.lock();
                    if s.friends.place.is_some() {
                        return Err("You're in a group already. Leave that one first.".into());
                    }
                    s.friends.url.clone().ok_or(NOT_ONLINE)?
                };
                let path = cmd.trim_start_matches("friends.");
                let body = json!({ "group": text("group"), "invite": text("invite"), "name": text("name") });
                let got = net::ask("POST", &format!("{url}/{path}"), None, Some(&body)).map_err(|t| t.say)?;
                let key = got["key"].as_str().ok_or("The friends board gave an answer that makes no sense.")?;
                self.state.lock().enter(key.into());
                let _ = self.friends_sync(None);
            }
            "friends.hide" => self.friends_sync(Some(args.get("on").and_then(Value::as_bool).unwrap_or(true)))?,
            "friends.invite" => {
                let (url, key) = self.state.lock().at_board()?;
                self.friends_ask("POST", &format!("{url}/invite"), &key, None)?;
            }
            "friends.remove" | "friends.unshare" => {
                let (url, key) = self.state.lock().at_board()?;
                let what = if cmd == "friends.remove" { "members" } else { "builds" };
                self.friends_ask("DELETE", &format!("{url}/{what}/{}", id()?), &key, None)?;
            }
            "friends.leave" => {
                let (url, key) = self.state.lock().at_board()?;
                match net::ask("DELETE", &format!("{url}/me"), Some(&key), None) {
                    Err(t) if !t.gone => return Err(t.say),
                    _ => self.state.lock().left(false),
                }
            }
            "friends.share" => {
                let (url, key, build) = {
                    let s = self.state.lock();
                    let (url, key) = s.at_board()?;
                    (url, key, tidy(s.shareable(&text("from"))?))
                };
                let body = json!({ "name": text("name"), "hero": build.hero, "data": build });
                self.friends_ask("POST", &format!("{url}/builds"), &key, Some(&body))?;
            }
            "friends.copy" => {
                let id = id()?;
                let (url, key) = self.state.lock().at_board()?;
                let got = net::ask("GET", &format!("{url}/builds/{id}"), Some(&key), None).map_err(|t| t.say)?;
                let mut b: Build = serde_json::from_value(got["build"].clone()).map_err(|_| "That build doesn't open. Ask your friend to share it again.")?;
                b.name = got["name"].as_str().unwrap_or("A friend's build").into();
                if b.author.is_empty() {
                    b.author = got["who"].as_str().unwrap_or_default().into();
                }
                self.state.lock().add_build(tidy(b))?;
            }
            _ => return Err(format!("Hideout doesn't know \"{cmd}\".")),
        }
        Ok(self.state.lock().friends_view(clock()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_night_past_midnight_is_one_night() {
        let at = |h: u32, d: u32| Local.with_ymd_and_hms(2027, 1, d, h, 30, 0).unwrap().timestamp_millis();
        assert_eq!(day_of(at(22, 15)).to_string(), "2027-01-15");
        assert_eq!(day_of(at(2, 16)).to_string(), "2027-01-15");
        assert_eq!(day_of(at(7, 16)).to_string(), "2027-01-16");
    }
}
