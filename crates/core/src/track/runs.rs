//! Maps and sessions.
//!
//! Every time in here comes from the log, never from the clock, so reading a log again gives the same counts, and a
//! night played before Hideout was opened still adds up.

use super::bag::{Bag, Delta};
use crate::log::{Event, EventKind, Why, STORY};
use serde::{Deserialize, Serialize};

/// With nothing happening for this long, the session's clock stops by itself.
pub const IDLE_MS: i64 = 10 * 60_000;
/// After this long without playing, the next map starts a new session.
const NEW_NIGHT_MS: i64 = 3 * 3_600_000;
/// What is paid this shortly after arriving still belongs to the map.
const COST_AFTER_MS: i64 = 2_500;
/// Something the server took this shortly before a map was its price.
const PUSH_BEFORE_MS: i64 = 1_500;
/// More than this in one go is the game sending the bag again, not a pickup.
const REFRESH_KINDS: usize = 20;
const REFRESH_COUNT: i64 = 3_000;
/// The game has stopped writing (closed or crashed) when its log is silent this long.
const SILENT_MS: i64 = 5 * 60_000;
/// Hero memories swapped inside a map are loot.
const EXCHANGE_LOOT: [i64; 4] = [5140, 5142, 5143, 5144];
/// What the line for the story is called instead of a map's number.
pub const THE_STORY: &str = "story";
/// Places inside a map that don't end it.
const INSIDE: [&str; 5] = ["S12Map", "S7BossMap", "S5NightmareMystic", "S10PillageMap", "S10CampsiteMap"];

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Drop {
    pub item: i64,
    pub n: i64,
    pub at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub id: u64,
    pub map: String,
    pub area: String,
    pub kind: String,
    pub start: i64,
    pub end: Option<i64>,
    /// Time inside, without town. While you are in the map, the part since `inside` is not in here yet.
    pub spent_ms: i64,
    pub inside: Option<i64>,
    /// When you were last inside.
    #[serde(default)]
    pub left: i64,
    pub loot: Vec<Drop>,
    pub cost: Vec<Drop>,
    pub deaths: u32,
    /// Pickups that couldn't be counted because the count before wasn't known.
    pub unsure: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Session {
    pub id: u64,
    pub start: i64,
    pub end: Option<i64>,
    /// Time counted up to `last`, town included, breaks left out.
    pub counted_ms: i64,
    pub last: i64,
    pub paused: bool,
    pub runs: Vec<Run>,
}

impl Session {
    /// How long this session has been going at `now`, breaks left out.
    pub fn elapsed(&self, now: i64) -> i64 {
        let open = if self.paused || self.end.is_some() { 0 } else { (now - self.last).clamp(0, IDLE_MS) };
        self.counted_ms + open
    }

    /// Nothing has happened for so long that the clock stopped.
    pub fn idle(&self, now: i64) -> bool {
        !self.paused && self.end.is_none() && now - self.last >= IDLE_MS
    }

    fn touch(&mut self, at: i64) {
        if !self.paused {
            self.counted_ms += (at - self.last).clamp(0, IDLE_MS);
        }
        self.last = self.last.max(at);
    }
}

impl Run {
    /// Everything you did in the story that night, on one line. It isn't a map.
    pub fn is_story(&self) -> bool {
        self.map == THE_STORY
    }

    /// Time spent in the map at `now`.
    pub fn time(&self, now: i64) -> i64 {
        self.spent_ms + self.inside.map_or(0, |i| (now - i).max(0))
    }

    fn leave(&mut self, at: i64) {
        if let Some(i) = self.inside.take() {
            self.spent_ms += (at - i).max(0);
            self.left = at;
        }
    }
}

/// The last map of a session, as long as it isn't over.
fn last_map(s: &mut Session) -> Option<&mut Run> {
    s.runs.iter_mut().rev().find(|r| !r.is_story()).filter(|r| r.end.is_none())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tracker {
    pub player: String,
    pub player_name: String,
    pub season: String,
    /// Whether "Enable Log" is on in the log being read. None until the game says.
    pub talking: Option<bool>,
    /// The log also has what the game and its server say to each other: you logged in with Enable Log on.
    #[serde(default)]
    pub whole: bool,
    pub bag: Bag,
    pub session: Option<Session>,
    /// Finished sessions not yet stored elsewhere.
    pub done: Vec<Session>,
    /// Paid already, for a map not entered yet.
    owed: Vec<Drop>,
    pushed: Vec<Drop>,
    next_id: u64,
    /// The map the player is in: its id, visit and kind. None in town.
    here: Option<(String, String, String)>,
    /// Since when the player is in an area of the story.
    #[serde(default)]
    story: Option<i64>,
    /// The last sign of life in the log.
    heard: i64,
    /// When the season began that's on now.
    #[serde(default)]
    since: i64,
}

impl Tracker {
    /// A line was written at this time, whatever it said.
    pub fn heard(&mut self, at: i64) {
        if self.heard < self.since && at >= self.since {
            self.start_over(self.heard);
        }
        if at - self.heard > SILENT_MS && self.heard > 0 {
            let quiet_since = self.heard;
            // The game was closed or hung: that wasn't time in the map.
            for run in self.session.iter_mut().flat_map(|s| &mut s.runs).filter(|r| r.inside.is_some()) {
                run.leave(quiet_since);
                run.inside = Some(at);
            }
            self.story = self.story.map(|_| at);
        }
        self.heard = self.heard.max(at);
    }

    /// The season that's on began at `since`. What was counted until then is over, and nothing of that bag is left.
    pub fn season_from(&mut self, since: i64) {
        if self.since != since && self.heard < since {
            self.start_over(self.heard);
        }
        self.since = since;
    }

    fn start_over(&mut self, at: i64) {
        self.end_session(at);
        (self.here, self.story) = (None, None);
        self.bag.clear();
    }

    /// The log's own time now, given the clock: it stands still when the game stopped writing.
    pub fn now(&self, clock: i64) -> i64 {
        clock.min(self.heard + SILENT_MS).max(self.heard)
    }

    /// The game is gone: stop the clocks.
    fn closed(&mut self, at: i64) {
        (self.here, self.story) = (None, None);
        self.leave(at);
    }

    /// Out of the map or the story, wherever that is.
    fn leave(&mut self, at: i64) {
        self.session.iter_mut().flat_map(|s| &mut s.runs).for_each(|r| r.leave(at));
    }

    /// The game was started again: a new log.
    pub fn new_log(&mut self) {
        (self.talking, self.whole) = (None, false);
        self.closed(self.heard);
        self.bag.doubt();
    }

    pub fn apply(&mut self, e: &Event) {
        let at = e.at;
        self.heard(at);
        if !matches!(e.kind, EventKind::Talking(_) | EventKind::Whole | EventKind::View { .. } | EventKind::Started { .. } | EventKind::Closing) {
            self.new_night(at);
        }
        match &e.kind {
            EventKind::Talking(on) => (self.talking, self.whole) = (Some(*on), false),
            EventKind::Whole => self.whole = true,
            EventKind::View { .. } | EventKind::Started { .. } => {}
            EventKind::Closing => self.closed(at),
            EventKind::Login { player, name, season } => {
                let other = |old: &str, new: &str| !old.is_empty() && !new.is_empty() && old != new;
                if other(&self.player, player) || other(&self.season, season) {
                    self.start_over(at);
                }
                self.player = player.clone();
                if !season.is_empty() {
                    self.season = season.clone();
                }
                if !name.is_empty() {
                    self.player_name = name.clone();
                }
                self.bag.doubt();
            }
            EventKind::Area { map, area, kind, town, .. } => self.arrive(at, map, area, kind, *town),
            EventKind::Page { page, stacks } => self.bag.page(*page, stacks),
            EventKind::Stacks { why, said, echo, changes } => {
                let delta = self.bag.apply(*said, changes);
                // Told the other way already: counted.
                if !echo {
                    if matches!(why, Why::Pickup | Why::MapCost) {
                        self.bag.lead(*said);
                    }
                    self.count(at, *why, changes.len(), delta);
                }
            }
            EventKind::Died => {
                if let Some(run) = self.this_run() {
                    run.deaths += 1;
                }
            }
            EventKind::Price { .. } | EventKind::Worn(_) => {}
        }
    }

    /// The last map, as long as you can still go back to it.
    fn open_run(&mut self) -> Option<&mut Run> {
        last_map(self.session.as_mut()?)
    }

    /// What happens now belongs to this: the story while you're in it, otherwise the last map.
    fn this_run(&mut self) -> Option<&mut Run> {
        let Some(since) = self.story else { return self.open_run() };
        if self.session.as_ref().is_some_and(|s| s.paused) {
            return None;
        }
        let session = self.session.get_or_insert_with(|| Session { id: since as u64, start: since, last: since, ..Session::default() });
        if !session.runs.iter().any(Run::is_story) {
            self.next_id += 1;
            session.runs.push(Run { id: self.next_id, map: THE_STORY.into(), kind: STORY.into(), start: since, inside: Some(since), ..Run::default() });
        }
        session.runs.iter_mut().find(|r| r.is_story())
    }

    /// After hours away, what comes next is another night.
    fn new_night(&mut self, at: i64) {
        if let Some(last) = self.session.as_ref().map(|s| s.last).filter(|last| at - last > NEW_NIGHT_MS) {
            self.end_session(last);
        }
    }

    /// The same by the clock, once all of the log is read: the game may never come back to say so.
    pub fn away(&mut self, clock: i64) {
        self.new_night(clock);
    }

    fn arrive(&mut self, at: i64, map: &str, area: &str, kind: &str, town: bool) {
        self.story = None;
        // From inside a map it's a part of that map that has no name.
        let story = kind == STORY && !self.open_run().is_some_and(|r| r.inside.is_some());
        self.here = (!town && !story).then(|| (map.to_string(), area.to_string(), kind.to_string()));
        if town || story {
            self.leave(at);
            let paused = self.session.as_ref().is_some_and(|s| s.paused);
            if let Some(s) = &mut self.session {
                s.touch(at);
            }
            if story {
                self.story = Some(at);
                // It has its line already, or gets one as soon as something happens there.
                if let Some(run) = self.session.iter_mut().flat_map(|s| &mut s.runs).find(|r| r.is_story()).filter(|_| !paused) {
                    run.inside = Some(at);
                }
            }
            return;
        }
        if self.session.as_ref().is_some_and(|s| s.paused) {
            // Counting starts again when the player says so.
            self.owed.clear();
            return;
        }
        let paid = !self.owed.is_empty();
        if let Some(s) = &mut self.session {
            s.touch(at);
            s.runs.iter_mut().filter(|r| r.is_story()).for_each(|r| r.leave(at));
            if let Some(run) = last_map(s) {
                let from_inside = run.inside.is_some();
                let part_of_it = INSIDE.contains(&kind) || (from_inside && !paid && kind != run.kind && !kind.is_empty());
                if run.area == area || part_of_it {
                    if run.inside.is_none() {
                        run.inside = Some(at);
                    }
                    return;
                }
                run.leave(at);
                run.end = Some(at);
            }
        }
        self.next_id += 1;
        let id = self.next_id;
        let mut cost = std::mem::take(&mut self.owed);
        cost.extend(std::mem::take(&mut self.pushed).into_iter().filter(|d| d.at >= at - PUSH_BEFORE_MS));
        let run = Run { id, map: map.into(), area: area.into(), kind: kind.into(), start: at, inside: Some(at), cost, ..Run::default() };
        let session = self.session.get_or_insert_with(|| {
            // The clock starts when the first map was paid for.
            let start = run.cost.iter().map(|d| d.at).min().unwrap_or(at).min(at);
            Session { id: start as u64, start, last: start, ..Session::default() }
        });
        session.touch(at);
        session.runs.push(run);
    }

    fn count(&mut self, at: i64, why: Why, lines: usize, delta: Delta) {
        let paused = self.session.as_ref().is_some_and(|s| s.paused);
        if let Some(s) = &mut self.session {
            s.touch(at);
        }
        if paused {
            return;
        }
        match why {
            Why::Pickup | Why::Exchange => {
                let total: i64 = delta.by_item.values().map(|n| n.abs()).sum();
                let refresh = lines > REFRESH_KINDS && total > REFRESH_COUNT;
                // A pickup can't make the bag smaller. If it did, our idea of the bag was out of date.
                let stale = why == Why::Pickup && delta.by_item.values().any(|n| *n < 0);
                if refresh || stale {
                    return;
                }
                let Some(run) = self.this_run() else { return };
                for (item, n) in &delta.by_item {
                    if *n > 0 && (why == Why::Pickup || EXCHANGE_LOOT.contains(item)) {
                        run.loot.push(Drop { item: *item, n: *n, at });
                    }
                }
                if why == Why::Pickup {
                    run.unsure += delta.unsure.len() as u32;
                }
            }
            Why::MapCost => {
                let mut paid: Vec<Drop> = delta.by_item.iter().filter(|(_, n)| **n < 0).map(|(item, n)| Drop { item: *item, n: -n, at }).collect();
                // The count before isn't known, but one was used.
                paid.extend(delta.unsure.iter().map(|item| Drop { item: *item, n: 1, at }));
                match self.open_run() {
                    Some(run) if run.inside.is_some() && at - run.start <= COST_AFTER_MS => run.cost.extend(paid),
                    _ => self.owed.extend(paid),
                }
            }
            Why::Push => {
                if self.open_run().is_none_or(|r| r.inside.is_none()) {
                    self.pushed.extend(delta.by_item.iter().filter(|(_, n)| **n < 0).map(|(item, n)| Drop { item: *item, n: -n, at }));
                    let keep = self.pushed.len().saturating_sub(40);
                    self.pushed.drain(..keep);
                }
            }
            Why::Sale | Why::Other => {}
        }
    }

    pub fn pause(&mut self, clock: i64) {
        let now = self.now(clock);
        if let Some(s) = &mut self.session {
            s.touch(now);
            s.paused = true;
        }
        self.leave(now);
    }

    pub fn resume(&mut self, clock: i64) {
        let now = self.now(clock);
        if let Some(s) = &mut self.session {
            if s.paused {
                s.last = s.last.max(now);
                s.paused = false;
                if let Some((map, area, kind)) = self.here.clone() {
                    self.arrive(now, &map, &area, &kind, false);
                } else if self.story.is_some() {
                    self.arrive(now, "", "", STORY, false);
                }
            }
        }
    }

    /// Closes the session. The next map starts a new one.
    pub fn end_session(&mut self, at: i64) {
        let Some(mut s) = self.session.take() else { return };
        s.touch(at.max(s.last));
        s.end = Some(s.last);
        for run in s.runs.iter_mut().filter(|r| r.end.is_none()) {
            run.leave(s.last);
            run.end = Some(s.last);
        }
        // Still in the story, but in the next session.
        self.story = self.story.map(|_| at.max(s.last));
        if !s.runs.is_empty() {
            self.done.push(s);
        }
        self.owed.clear();
        self.pushed.clear();
    }

    /// The player says the session is over, now.
    pub fn finish(&mut self, clock: i64) {
        let now = self.now(clock);
        self.end_session(now);
    }

    /// Takes a map out of the count (a boss carry, a map that went wrong).
    pub fn forget_run(&mut self, id: u64) -> bool {
        let Some(s) = &mut self.session else { return false };
        let before = s.runs.len();
        s.runs.retain(|r| r.id != id);
        s.runs.len() < before
    }
}
