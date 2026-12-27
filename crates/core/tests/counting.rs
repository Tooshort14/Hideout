//! Whole evenings through the reader and the tracker.

use hideout_core::fake::{FakeGame, Style};
use hideout_core::log::{Event, EventKind, Reader};
use hideout_core::track::{run_value, summary, Tracker, Worth, IDLE_MS};
use hideout_core::FE;

const BEACON: i64 = 400015;
const COMPASS: i64 = 10250;
const RESONANCE: i64 = 5028;
const ORIGIN: i64 = 5140;
const T0: i64 = 1_798_000_000_000;
const ABYSS: &str = "1091000";
const MIN: i64 = 60_000;

struct Prices;
impl Worth for Prices {
    fn sell(&self, item: i64) -> Option<f64> {
        match item {
            FE => Some(1.0),
            RESONANCE => Some(1.4),
            ORIGIN => Some(67.0),
            _ => None,
        }
    }
    fn buy(&self, item: i64) -> Option<f64> {
        match item {
            FE => Some(1.0),
            BEACON => Some(1.0),
            COMPASS => Some(0.6),
            _ => None,
        }
    }
}

fn events(text: &str) -> Vec<Event> {
    let (mut r, mut out) = (Reader::new(), Vec::new());
    for l in text.lines() {
        r.feed(l, &mut out);
    }
    r.quiet(&mut out);
    out
}

fn play(g: &mut FakeGame, t: &mut Tracker) {
    for e in events(&g.take()) {
        t.apply(&e);
    }
}

fn start(style: Style) -> (FakeGame, Tracker) {
    let mut g = FakeGame::new(T0);
    g.style = style;
    g.give(102, FE, 1200);
    g.give(103, BEACON, 20);
    g.give(103, COMPASS, 15);
    g.login("Moose");
    g.town();
    g.sort_bag();
    (g, Tracker::default())
}

fn one_map(g: &mut FakeGame, visit: &str, drops: &[(i64, i64)]) {
    g.pay(&[(BEACON, 1), (COMPASS, 1)]);
    g.wait(5_000);
    g.map(ABYSS, visit);
    g.wait(MIN);
    for d in drops {
        g.pick(&[*d]);
        g.wait(20_000);
    }
    g.town();
    g.wait(30_000);
}

#[test]
fn a_night_adds_up_whichever_way_the_game_tells_it() {
    for style in [Style::Both, Style::ItemChange, Style::BagMgr] {
        let (mut g, mut t) = start(style);
        one_map(&mut g, "a", &[(FE, 4), (RESONANCE, 3)]);
        one_map(&mut g, "b", &[(FE, 10), (FE, 2), (RESONANCE, 1)]);
        play(&mut g, &mut t);
        let s = t.session.as_ref().unwrap();
        assert_eq!(s.runs.len(), 2, "{style:?}");
        let v: Vec<_> = s.runs.iter().map(|r| run_value(r, &Prices)).collect();
        assert!((v[0].loot - 8.2).abs() < 1e-9, "{style:?} {v:?}");
        assert!((v[0].cost - 1.6).abs() < 1e-9, "{style:?} {v:?}");
        assert!((v[1].loot - 13.4).abs() < 1e-9, "{style:?} {v:?}");
        assert_eq!(v[0].best.as_ref().map(|b| (b.item, b.n)), Some((RESONANCE, 3)));
        assert_eq!(t.bag.count(FE), Some(g.has(FE)));
        assert_eq!(t.bag.count(BEACON), Some(18));
        assert_eq!(t.player_name, "Moose");
    }
}

#[test]
fn a_stack_never_seen_is_not_all_loot() {
    let mut g = FakeGame::new(T0);
    g.give(102, FE, 1200);
    g.login("Moose");
    g.town();
    // No bag sort this time.
    g.map(ABYSS, "a");
    g.pick(&[(FE, 5)]);
    g.pick(&[(FE, 7)]);
    g.pick(&[(RESONANCE, 2)]);
    let mut t = Tracker::default();
    play(&mut g, &mut t);
    let run = &t.session.as_ref().unwrap().runs[0];
    let fe: i64 = run.loot.iter().filter(|d| d.item == FE).map(|d| d.n).sum();
    assert_eq!(fe, 7, "the first pickup can't be known, the second can");
    assert_eq!(run.unsure, 1);
    assert_eq!(run.loot.iter().filter(|d| d.item == RESONANCE).map(|d| d.n).sum::<i64>(), 2, "a new stack is known");
    assert!(!t.bag.sorted());
}

#[test]
fn selling_buying_and_crafting_are_not_loot() {
    let (mut g, mut t) = start(Style::Both);
    g.map(ABYSS, "a");
    g.pick(&[(RESONANCE, 5)]);
    g.other("XchgReceive", &[(FE, 500)]);
    g.other("XchgForSale", &[(RESONANCE, -5)]);
    g.other("Push2", &[(FE, 90)]);
    g.other("ForgeEquip", &[(FE, -30)]);
    play(&mut g, &mut t);
    let run = &t.session.as_ref().unwrap().runs[0];
    assert_eq!(run.loot.len(), 1);
    assert_eq!(t.bag.count(FE), Some(1760));
}

#[test]
fn going_to_town_and_back_is_one_map() {
    let (mut g, mut t) = start(Style::Both);
    g.pay(&[(BEACON, 1)]);
    g.map(ABYSS, "a");
    g.wait(2 * MIN);
    g.town();
    g.wait(5 * MIN);
    g.map(ABYSS, "a");
    g.wait(MIN);
    g.inside("S7BossMap", "boss");
    g.wait(MIN);
    g.pick(&[(FE, 3)]);
    g.map(ABYSS, "a");
    g.town();
    play(&mut g, &mut t);
    let s = t.session.as_ref().unwrap();
    assert_eq!(s.runs.len(), 1, "{:?}", s.runs);
    let time = s.runs[0].time(g.at);
    assert!((4 * MIN..4 * MIN + 1000).contains(&time), "town doesn't count as map time: {time}");
    let elapsed = s.elapsed(g.at);
    assert!((9 * MIN..9 * MIN + 2000).contains(&elapsed), "but it does count for the hour: {elapsed}");
}

#[test]
fn an_unknown_side_area_does_not_split_the_map() {
    let (mut g, mut t) = start(Style::Both);
    g.pay(&[(BEACON, 1)]);
    g.map(ABYSS, "a");
    g.wait(MIN);
    // A season nobody has heard of yet.
    g.inside("S15SomethingNew", "x");
    g.pick(&[(FE, 3)]);
    g.map(ABYSS, "a");
    play(&mut g, &mut t);
    assert_eq!(t.session.as_ref().unwrap().runs.len(), 1);
}

#[test]
fn map_after_map_without_town() {
    let (mut g, mut t) = start(Style::Both);
    for v in ["a", "b", "c"] {
        g.pay(&[(BEACON, 1)]);
        g.map(ABYSS, v);
        g.wait(2 * MIN);
        g.pick(&[(FE, 3)]);
    }
    play(&mut g, &mut t);
    let s = t.session.as_ref().unwrap();
    assert_eq!(s.runs.len(), 3);
    assert!(s.runs.iter().all(|r| r.cost.len() == 1 && r.loot.len() == 1));
}

#[test]
fn breaks_pauses_and_new_nights() {
    let (mut g, mut t) = start(Style::Both);
    one_map(&mut g, "a", &[(FE, 4)]);
    play(&mut g, &mut t);
    let before = t.session.as_ref().unwrap().elapsed(g.at);
    // Dinner: the clock stops after a while.
    g.wait(70 * MIN);
    assert!(t.session.as_ref().unwrap().idle(g.at));
    one_map(&mut g, "b", &[(FE, 4)]);
    play(&mut g, &mut t);
    let after = t.session.as_ref().unwrap().elapsed(g.at);
    assert!(after - before <= IDLE_MS + 4 * MIN, "{}", after - before);

    // Paused: nothing counts.
    t.pause(g.at);
    let (elapsed, runs) = (t.session.as_ref().unwrap().elapsed(g.at), t.session.as_ref().unwrap().runs.len());
    one_map(&mut g, "c", &[(FE, 100)]);
    play(&mut g, &mut t);
    let s = t.session.as_ref().unwrap();
    assert_eq!((s.elapsed(g.at), s.runs.len()), (elapsed, runs));
    assert_eq!(t.bag.count(FE), Some(g.has(FE)), "the bag is still followed");

    // Unpaused in the middle of a map.
    g.map(ABYSS, "d");
    g.wait(MIN);
    play(&mut g, &mut t);
    t.resume(g.at);
    g.pick(&[(FE, 9)]);
    play(&mut g, &mut t);
    assert_eq!(t.session.as_ref().unwrap().runs.len(), runs + 1);
    assert_eq!(t.session.as_ref().unwrap().runs.last().unwrap().loot[0].n, 9);

    // The next day.
    g.town();
    g.wait(14 * 60 * MIN);
    one_map(&mut g, "e", &[(FE, 1)]);
    play(&mut g, &mut t);
    assert_eq!(t.done.len(), 1);
    assert_eq!(t.session.as_ref().unwrap().runs.len(), 1);
    assert!(t.session.as_ref().unwrap().elapsed(g.at) < 5 * MIN);
}

#[test]
fn restarting_the_game_keeps_the_night_and_reading_twice_changes_nothing() {
    let (mut g, mut t) = start(Style::Both);
    one_map(&mut g, "a", &[(FE, 4)]);
    g.map(ABYSS, "b");
    g.wait(MIN);
    g.pick(&[(FE, 5)]);
    let first = g.restart();
    for e in events(&first) {
        t.apply(&e);
    }
    // It crashed in the map, and came back six minutes later.
    g.gone(6 * MIN);
    t.new_log();
    assert!(t.talking.is_none());
    g.login("Moose");
    g.town();
    g.sort_bag();
    g.wait(MIN);
    one_map(&mut g, "c", &[(FE, 6)]);
    let second = g.take();
    for e in events(&second) {
        t.apply(&e);
    }
    let s = t.session.clone().unwrap();
    assert_eq!(s.runs.len(), 3);
    assert_eq!(s.runs.iter().flat_map(|r| &r.loot).map(|d| d.n).sum::<i64>(), 15);
    assert!(s.runs[1].time(g.at) < 2 * MIN, "the crash isn't map time: {}", s.runs[1].time(g.at));

    let mut again = Tracker::default();
    for e in events(&first) {
        again.apply(&e);
    }
    again.new_log();
    for e in events(&second) {
        again.apply(&e);
    }
    assert_eq!(again.session.unwrap(), s);
}

#[test]
fn saved_halfway_and_carried_on() {
    let (mut g, mut t) = start(Style::Both);
    g.pay(&[(BEACON, 1)]);
    play(&mut g, &mut t);
    // Hideout is closed right after paying, and opened again.
    let mut t: Tracker = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
    g.map(ABYSS, "a");
    g.pick(&[(FE, 5)]);
    play(&mut g, &mut t);
    let run = &t.session.as_ref().unwrap().runs[0];
    assert_eq!((run.cost.len(), run.loot[0].n), (1, 5));
}

#[test]
fn another_character_is_another_session() {
    let (mut g, mut t) = start(Style::Both);
    one_map(&mut g, "a", &[(FE, 4)]);
    g.player = "999".into();
    g.login("Alt");
    one_map(&mut g, "b", &[(FE, 4)]);
    play(&mut g, &mut t);
    assert_eq!(t.done.len(), 1);
    assert_eq!(t.session.as_ref().unwrap().runs.len(), 1);
}

#[test]
fn summary_numbers() {
    let (mut g, mut t) = start(Style::Both);
    for i in 0..10 {
        one_map(&mut g, &format!("m{i}"), &[(FE, 5), (RESONANCE, 2)]);
    }
    play(&mut g, &mut t);
    let s = summary(t.session.as_ref().unwrap(), Some(&t.bag), &Prices, g.at);
    assert_eq!(s.maps, 10);
    assert!((s.profit - (10.0 * 7.8 - 16.0)).abs() < 1e-6, "{}", s.profit);
    let hours = s.elapsed_ms as f64 / 3_600_000.0;
    assert!((s.per_hour.unwrap() - s.profit / hours).abs() < 1e-9);
    assert!(s.lucky.is_empty() && s.per_hour_plain.is_none());
    assert_eq!(s.low.iter().map(|l| (l.item, l.left, l.maps)).collect::<Vec<_>>(), [(COMPASS, 5, 5), (BEACON, 10, 10)]);

    // One red memory, and something nobody has a price for.
    one_map(&mut g, "lucky", &[(ORIGIN, 1), (777_777, 2)]);
    play(&mut g, &mut t);
    let s2 = summary(t.session.as_ref().unwrap(), Some(&t.bag), &Prices, g.at);
    assert_eq!(s2.lucky.len(), 1);
    assert_eq!(s2.lucky[0].item, ORIGIN);
    assert!(s2.per_hour_plain.unwrap() < s2.per_hour.unwrap());
    assert_eq!(s2.unpriced, [(777_777, 2)]);
}

#[test]
fn too_early_for_hourly_numbers() {
    let (mut g, mut t) = start(Style::Both);
    g.pay(&[(BEACON, 1)]);
    g.map(ABYSS, "a");
    g.pick(&[(FE, 40)]);
    play(&mut g, &mut t);
    let s = summary(t.session.as_ref().unwrap(), None, &Prices, g.at);
    assert!(s.per_hour.is_none());
    assert!((s.profit - 39.0).abs() < 1e-9);
}

#[test]
fn deaths_are_counted_in_their_map() {
    let (mut g, mut t) = start(Style::Both);
    g.map(ABYSS, "a");
    g.die();
    g.die();
    play(&mut g, &mut t);
    assert_eq!(t.session.unwrap().runs[0].deaths, 2);
}

/// Logs of the real game. They aren't part of Hideout: without them these tests do nothing.
fn real_logs(kind: &str) -> Vec<(String, String)> {
    let Ok(files) = std::fs::read_dir(std::path::Path::new("../../samples/logs").join(kind)) else { return Vec::new() };
    let read = |f: std::fs::DirEntry| (f.file_name().to_string_lossy().into_owned(), String::from_utf8_lossy(&std::fs::read(f.path()).unwrap()).into_owned());
    files.flatten().map(read).collect()
}

#[test]
fn real_logs_with_logging_off_say_nothing() {
    let (mut n, mut bags) = (0, 0);
    for (name, text) in real_logs("off") {
        let events = events(&text);
        // One of them ends before the game got that far.
        let far = text.contains("Log@ Begin");
        assert_eq!(events.iter().any(|e| e.kind == EventKind::Talking(false)), far, "{name}: the game says logging is off");
        bags += events.iter().filter(|e| matches!(&e.kind, EventKind::View { name, open: true } if name == "PCBag")).count();
        assert!(events.iter().all(|e| matches!(e.kind, EventKind::Talking(false) | EventKind::View { .. } | EventKind::Started { .. } | EventKind::Closing)), "{name}");
        // This PC plays in windowed fullscreen.
        assert_eq!(events.iter().filter_map(|e| if let EventKind::Started { fullscreen } = e.kind { Some(fullscreen) } else { None }).collect::<Vec<_>>(), if far { vec![false] } else { vec![] }, "{name}");
        let mut t = Tracker::default();
        events.iter().for_each(|e| t.apply(e));
        assert!(t.session.is_none() && t.talking == far.then_some(false), "{name}");
        n += 1;
    }
    assert!(n == 0 || (n == 3 && bags == 8), "{n} logs, bag opened {bags} times");
}

#[test]
fn a_real_log_with_logging_on() {
    let Some((_, text)) = real_logs("on").into_iter().find(|(n, _)| n == "not-logged-in-again.log") else { return };
    let events = events(&text);
    let mut t = Tracker::default();
    let mut fe = Vec::new();
    for e in &events {
        t.apply(e);
        let now = t.bag.count(FE);
        if fe.last() != Some(&now) {
            fe.push(now);
        }
    }
    assert_eq!((t.talking, t.whole), (Some(true), false), "it was turned on after logging in, and nobody logged in again");
    assert!(t.bag.sorted(), "the bag was sorted once");
    assert_eq!(fe, [None, Some(775), Some(2263)], "what was there, and what the sales brought in");
    assert!(t.session.is_none(), "no map was opened, and a sale isn't loot");
    assert!(events.iter().any(|e| matches!(&e.kind, EventKind::View { name, open: true } if name == "AuctionHouseV2")));
}

/// The first evenings of a season are the story: areas that are neither a town nor a map.
#[test]
fn the_story_is_one_line_of_the_night() {
    let (mut g, mut t) = start(Style::Both);
    let loot = |t: &Tracker, map: &str| t.session.iter().flat_map(|s| &s.runs).filter(|r| r.map == map).flat_map(|r| &r.loot).map(|d| (d.item, d.n)).collect::<Vec<_>>();
    // Walking through it isn't worth a line.
    g.story("110001", "a");
    g.wait(3 * MIN);
    g.town();
    play(&mut g, &mut t);
    assert!(t.session.is_none());
    g.story("110001", "b");
    g.wait(2 * MIN);
    g.pick(&[(FE, 3)]);
    g.wait(MIN);
    g.die();
    g.story("110002", "c");
    g.wait(4 * MIN);
    g.pick(&[(RESONANCE, 2)]);
    g.town();
    g.wait(5 * MIN);
    play(&mut g, &mut t);
    let s = t.session.clone().unwrap();
    assert_eq!(s.runs.len(), 1, "{:?}", s.runs);
    assert_eq!((loot(&t, "story"), s.runs[0].deaths), (vec![(FE, 3), (RESONANCE, 2)], 1));
    assert_eq!(s.runs[0].time(g.at) / MIN, 7, "without town");
    let sum = summary(&s, None, &Prices, g.at);
    assert_eq!((sum.maps, sum.avg_map_ms), (0, None), "it isn't a map");
    assert!((sum.loot - 5.8).abs() < 1e-9 && sum.per_hour.is_some());
    // Maps come after it, and going back to it is the same line again.
    one_map(&mut g, "m", &[(FE, 10)]);
    g.story("110003", "d");
    g.wait(MIN);
    g.pick(&[(FE, 1)]);
    g.wait(MIN);
    g.town();
    play(&mut g, &mut t);
    let s = t.session.clone().unwrap();
    assert_eq!(s.runs.len(), 2, "{:?}", s.runs);
    assert_eq!((loot(&t, "story"), loot(&t, ABYSS)), (vec![(FE, 3), (RESONANCE, 2), (FE, 1)], vec![(FE, 10)]));
    assert_eq!(s.runs[0].time(g.at) / MIN, 9);
    let sum = summary(&s, None, &Prices, g.at);
    assert_eq!((sum.maps, sum.avg_map_ms.map(|t| t / MIN)), (1, Some(1)));
    t.finish(g.at);
    assert!(t.done[0].runs.iter().all(|r| r.end.is_some() && r.inside.is_none()));
}

#[test]
fn a_walk_into_the_story_leaves_the_last_map_alone() {
    let (mut g, mut t) = start(Style::Both);
    g.pay(&[(BEACON, 1)]);
    g.map(ABYSS, "a");
    g.wait(MIN);
    g.town();
    g.story("110001", "x");
    g.wait(2 * MIN);
    g.pick(&[(RESONANCE, 1)]);
    g.die();
    // Through the portal, back into the same map.
    g.town();
    g.map(ABYSS, "a");
    g.wait(MIN);
    g.pick(&[(FE, 4)]);
    g.town();
    play(&mut g, &mut t);
    let s = t.session.as_ref().unwrap();
    let map: Vec<_> = s.runs.iter().filter(|r| r.map == ABYSS).collect();
    assert_eq!(map.len(), 1, "{:?}", s.runs);
    assert_eq!((map[0].deaths, map[0].time(g.at) / MIN, map[0].loot.iter().map(|d| (d.item, d.n)).collect::<Vec<_>>()), (0, 2, vec![(FE, 4)]));
    // Something inside a map that has no name is still the map.
    g.map(ABYSS, "b");
    g.story("5001", "room");
    g.pick(&[(FE, 7)]);
    g.map(ABYSS, "b");
    play(&mut g, &mut t);
    let last = t.session.as_ref().unwrap().runs.last().unwrap();
    assert_eq!((last.map.as_str(), last.loot.iter().map(|d| d.n).sum::<i64>()), (ABYSS, 7));
}

#[test]
fn a_break_in_the_story() {
    let (mut g, mut t) = start(Style::Both);
    g.story("110001", "a");
    g.wait(MIN);
    g.pick(&[(FE, 3)]);
    play(&mut g, &mut t);
    t.pause(g.at);
    g.wait(5 * MIN);
    g.pick(&[(FE, 100)]);
    play(&mut g, &mut t);
    t.resume(g.at);
    g.wait(2 * MIN);
    g.pick(&[(FE, 5)]);
    play(&mut g, &mut t);
    let run = &t.session.as_ref().unwrap().runs[0];
    assert_eq!(run.loot.iter().map(|d| d.n).collect::<Vec<_>>(), [3, 5]);
    assert_eq!(run.time(g.at) / MIN, 3);
    // The game is closed there.
    g.quit();
    play(&mut g, &mut t);
    assert_eq!(t.session.as_ref().unwrap().runs[0].inside, None);
}

/// A new character on the first day of a season: nothing in the bag, and the login says so.
#[test]
fn an_empty_bag_is_known_too() {
    let (mut g, mut t) = (FakeGame::new(T0), Tracker::default());
    g.login("Moose");
    g.tell_bag();
    g.town();
    play(&mut g, &mut t);
    assert!(t.bag.sorted());
    g.story("110001", "a");
    g.wait(MIN);
    g.pick(&[(FE, 1)]);
    g.pick(&[(FE, 2)]);
    play(&mut g, &mut t);
    let run = &t.session.as_ref().unwrap().runs[0];
    assert_eq!((run.loot.iter().map(|d| d.n).sum::<i64>(), run.unsure), (3, 0));
}

/// A night in the old season, then the new one opens an hour later.
fn into_the_new_season() -> (FakeGame, Tracker, i64) {
    let (mut g, mut t) = start(Style::Both);
    one_map(&mut g, "a", &[(FE, 30), (RESONANCE, 5)]);
    play(&mut g, &mut t);
    let opens = g.at + 60 * MIN;
    (g, t, opens)
}

#[test]
fn a_new_season_starts_with_an_empty_bag() {
    let (mut g, mut t, opens) = into_the_new_season();
    t.season_from(opens - 90 * 24 * 60 * MIN);
    assert!(t.done.is_empty() && t.bag.count(FE) == Some(1230), "the one that's on changes nothing");

    // It opens while nothing is being written.
    t.season_from(opens);
    assert_eq!((t.done.len(), t.done[0].runs.len(), t.session.is_none()), (1, 1, true), "the last night of the old one is over");
    assert!(t.done[0].end.unwrap() < opens, "and ended when you last played");
    assert!(t.bag.counts().is_empty() && !t.bag.sorted());

    // Everything in it is new, so it counts from the first pickup.
    g.wait(70 * MIN);
    g.restart();
    t.new_log();
    g.new_season();
    g.login("Moose");
    g.town();
    g.map(ABYSS, "b");
    g.wait(MIN);
    g.pick(&[(FE, 7)]);
    g.pick(&[(FE, 2), (RESONANCE, 1)]);
    play(&mut g, &mut t);
    let run = &t.session.as_ref().unwrap().runs[0];
    assert_eq!((run_value(run, &Prices).loot, run.unsure), (9.0 + 1.4, 0));
    assert_eq!(t.bag.counts().into_iter().collect::<Vec<_>>(), [(RESONANCE, 1), (FE, 9)], "nothing of the old bag is left");
    t.season_from(opens);
    assert_eq!(t.bag.counts().len(), 2, "being told again changes nothing");
}

#[test]
fn a_season_that_opened_while_nobody_was_reading() {
    // The app was closed on the last evening of the old season and opened in the new one. It reads both.
    let (mut g, mut t, opens) = into_the_new_season();
    one_map(&mut g, "b", &[(FE, 10)]);
    g.wait(opens + 5 * MIN - g.at);
    g.new_season();
    g.map(ABYSS, "c");
    g.wait(MIN);
    g.pick(&[(FE, 4)]);
    t.season_from(opens);
    play(&mut g, &mut t);
    assert_eq!(t.done.iter().map(|s| s.runs.len()).collect::<Vec<_>>(), [1, 1], "the old season's maps stay with it");
    assert_eq!(t.session.as_ref().unwrap().runs.len(), 1);
    assert_eq!(t.bag.counts().into_iter().collect::<Vec<_>>(), [(FE, 4)]);
}

#[test]
fn the_game_says_its_another_season() {
    let (mut g, mut t, _) = into_the_new_season();
    // Nobody knew the date. The same player logs in, and the game's own number for the season is another one.
    g.new_season();
    g.login("Moose");
    g.town();
    play(&mut g, &mut t);
    assert_eq!((t.done.len(), t.bag.counts().len()), (1, 0));
    g.login("Moose");
    g.map(ABYSS, "b");
    g.pick(&[(FE, 3)]);
    g.login("Moose");
    play(&mut g, &mut t);
    assert_eq!(t.bag.counts().into_iter().collect::<Vec<_>>(), [(FE, 3)], "logging in again isn't a new season");
}
