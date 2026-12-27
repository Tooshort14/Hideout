//! The night a new season opens, through the real engine: with the game, and with a price site that needs a while.

use hideout_core::fake::FakeGame;
use hideout_core::seasons::opened;
use hideout_core::FE;
use hideout_engine::{clock, set_clock, Config, Engine};
use hideout_sight::pretend::PretendPc;
use parking_lot::{Mutex, MutexGuard};
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

const COMPASS: i64 = 10200;
const RESONANCE: i64 = 5028;
const FIRST_BEACON: i64 = 400000;
const ABYSS: &str = "1091000";
const MIN: i64 = 60_000;
const HOUR: i64 = 60 * MIN;

/// There's one clock for everything in here, so one test at a time.
static CLOCK: Mutex<()> = Mutex::new(());

/// What the price site is at, and its list: item and price.
#[derive(Clone, Default)]
struct Site {
    season: u16,
    list: Vec<(i64, f64)>,
}

struct Night {
    dir: tempfile::TempDir,
    log: PathBuf,
    game: FakeGame,
    e: Arc<Engine>,
    url: String,
    site: Arc<Mutex<Option<Site>>>,
    friends: Option<String>,
    opens: i64,
    _turn: MutexGuard<'static, ()>,
}

fn serve(answer: impl Fn(&str) -> (u16, Value) + Send + 'static) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for r in server.incoming_requests() {
            let (code, body) = answer(r.url());
            let _ = r.respond(tiny_http::Response::from_string(body.to_string()).with_status_code(code));
        }
    });
    url
}

impl Night {
    /// It's `before` milliseconds until season 15 opens. You're in season 14, with a full bag and prices for it.
    fn new(before: i64, friends: Option<String>) -> Night {
        let turn = CLOCK.lock();
        let opens = opened(15).unwrap();
        set_clock(opens - before);
        let site = Arc::new(Mutex::new(Some(Site { season: 14, list: vec![(COMPASS, 0.4), (RESONANCE, 1.6)] })));
        let s = site.clone();
        let url = serve(move |what| match (what, s.lock().clone()) {
            (_, None) => (503, json!({ "error": "later" })),
            ("/leagues", Some(s)) => (200, json!({ "default": "it", "leagues": [{ "id": "it", "season": s.season }] })),
            ("/prices", Some(s)) => {
                let items: Vec<_> = s.list.iter().map(|(id, p)| json!({ "id": id, "name": format!("Thing {id}"), "price": p, "players7d": 5, "change24h": null, "change7d": null })).collect();
                (200, json!({ "currency": "FE", "items": items }))
            }
            _ => (404, json!({ "error": "unknown item" })),
        });
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("UE_game.log");
        let mut game = FakeGame::new(clock() - 20 * MIN);
        game.give(102, FE, 1200);
        game.give(103, COMPASS, 40);
        game.log_state(true);
        game.login("Moose");
        game.tell_bag();
        game.town();
        let e = Night::engine(&dir, &log, &url, &friends);
        let mut n = Night { dir, log, game, e, url, site, friends, opens, _turn: turn };
        n.map("a", &[(COMPASS, 1)], &[(FE, 100), (RESONANCE, 10)]);
        n.read();
        n.e.refresh_prices().unwrap();
        n
    }
    fn engine(dir: &tempfile::TempDir, log: &std::path::Path, url: &str, friends: &Option<String>) -> Arc<Engine> {
        let pc = PretendPc { log: Some(log.to_path_buf()), ..PretendPc::default() };
        Engine::new(Config { data: dir.path().join("data"), pc: Arc::new(pc), prices_url: Some(format!("{url}/prices")), friends_url: friends.clone(), version: "test".into() }).unwrap()
    }
    fn reopen(&mut self) {
        self.e.stop();
        self.e = Night::engine(&self.dir, &self.log, &self.url, &self.friends);
        self.read();
    }
    fn map(&mut self, visit: &str, cost: &[(i64, i64)], loot: &[(i64, i64)]) {
        self.game.pay(cost);
        self.game.map(ABYSS, visit);
        self.game.wait(3 * MIN);
        self.game.pick(loot);
        self.game.town();
    }
    /// What the game wrote gets read.
    fn read(&mut self) {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.log).unwrap();
        f.write_all(self.game.take().as_bytes()).unwrap();
        while self.e.step() {}
        self.e.step();
    }
    /// It's that long after the season opened, and Hideout looks around.
    fn at(&mut self, after: i64) {
        set_clock(self.opens + after);
        self.game.at = clock();
        self.e.step();
    }
    /// The game was updated and started again. Your new character has nothing yet.
    fn into_the_season(&mut self) {
        let old = self.game.restart();
        std::fs::OpenOptions::new().append(true).open(&self.log).unwrap().write_all(old.as_bytes()).unwrap();
        std::fs::rename(&self.log, self.log.with_file_name("UE_game-backup.log")).unwrap();
        self.game.log_state(true);
        self.game.new_season();
        self.game.login("Moose");
        self.game.tell_bag();
        self.read();
    }
    fn get(&self, what: &str) -> Value {
        self.e.call(what, json!({})).unwrap()
    }
    fn priced(&self, id: i64) -> Option<f64> {
        self.get("bag")["items"].as_array().unwrap().iter().find(|i| i["id"] == id).map(|i| i["each"].as_f64().unwrap())
    }
}

#[test]
fn the_night_it_opens() {
    let mut n = Night::new(40 * MIN, None);
    let bag = n.get("bag");
    assert_eq!(bag["total"].as_f64().unwrap().round(), 1328.0, "1300 and what 39 compasses and 10 resonance sell for");
    assert_eq!((&bag["season"]["next"], &bag["season"]["earlier"]), (&json!(n.opens), &json!(false)));
    let farm = n.get("farm");
    let profit = farm["session"]["profit"].as_f64().unwrap();
    assert!((113.0..114.0).contains(&profit), "{profit}");

    // The minute it opens, with the game closed. Last season's night is put away the way it was.
    n.at(MIN);
    assert!(n.get("farm")["session"].is_null());
    let nights = n.get("nights");
    assert_eq!((nights.as_array().unwrap().len(), &nights[0]["profit"], &nights[0]["maps"], &nights[0]["season"]), (1, &json!(profit), &json!(1), &json!(14)));
    let bag = n.get("bag");
    assert_eq!((&bag["known"], &bag["total"], &bag["season"]), (&json!(false), &json!(0.0), &json!({ "day": 1, "earlier": true, "next": null })));
    assert_eq!((&bag["prices"]["count"], &bag["prices"]["at"]), (&json!(0), &Value::Null), "nothing from last season counts");

    // The price site is still at the old season. That's no list for this one.
    n.e.refresh_prices().unwrap();
    let p = n.get("status")["prices"].clone();
    assert_eq!((&p["count"], &p["at"].is_i64(), &p["error"]), (&json!(0), &true, &Value::Null), "{p}");
    // And when it's down, that's said.
    let list = n.site.lock().take();
    assert!(n.e.refresh_prices().is_err());
    assert!(n.get("status")["prices"]["error"].is_string());
    *n.site.lock() = list;

    // Your new character, with an empty bag. That's known, so everything counts from the first pickup.
    n.at(10 * MIN);
    n.into_the_season();
    let bag = n.get("bag");
    assert_eq!((&bag["known"], &bag["sorted"], bag["items"].as_array().unwrap().len()), (&json!(true), &json!(true), 0), "{bag}");
    n.game.story("110001", "a");
    n.game.wait(20 * MIN);
    n.game.pick(&[(FE, 3)]);
    n.game.town();
    n.game.other("BuyVendorGoods", &[(FIRST_BEACON, 1)]);
    n.map("b", &[(FIRST_BEACON, 1)], &[(FE, 12), (COMPASS, 2), (RESONANCE, 4)]);
    n.read();
    let farm = n.get("farm");
    assert_eq!((&farm["session"]["profit"], &farm["session"]["maps"]), (&json!(15.0), &json!(1)), "{farm}");
    assert_eq!(farm["unpriced"].as_array().unwrap().len(), 2);
    assert_eq!(farm["costUnknown"].as_array().unwrap().len(), 1, "nobody knows what the beacon was worth");
    assert_eq!(n.get("nights").as_array().unwrap().len(), 1, "the story and the map are one night, and not over");

    // You look one of them up in the game: that counts right away, also for the beacon you can swap it for.
    n.game.search(RESONANCE, &[9.0, 9.0, 9.5]);
    n.read();
    assert_eq!(n.priced(RESONANCE), Some(9.0));
    let farm = n.get("farm");
    assert_eq!(farm["session"]["profit"], json!(15.0 + 4.0 * 9.0 * 0.875 - 9.0));
    assert_eq!((farm["unpriced"].as_array().unwrap().len(), farm["costUnknown"].as_array().unwrap().len()), (1, 0));

    // The site moves on, first with nothing at all, then with a few prices.
    *n.site.lock() = Some(Site { season: 15, list: vec![] });
    n.e.refresh_prices().unwrap();
    assert_eq!((n.priced(RESONANCE), n.priced(COMPASS)), (Some(9.0), None));
    *n.site.lock() = Some(Site { season: 15, list: vec![(COMPASS, 30.0), (RESONANCE, 8.0)] });
    n.e.refresh_prices().unwrap();
    assert_eq!((n.priced(RESONANCE), n.priced(COMPASS)), (Some(9.0), Some(30.0)), "your own check still counts first");
    assert_eq!(n.get("status")["prices"]["count"], json!(2));
    // Once it had some, a list with nothing on it is a mistake of theirs.
    *n.site.lock() = Some(Site { season: 15, list: vec![] });
    assert!(n.e.refresh_prices().is_err());
    assert_eq!(n.priced(COMPASS), Some(30.0));

    n.e.call("farm.end", json!({})).unwrap();
    let nights = n.get("nights");
    assert_eq!(nights.as_array().unwrap().iter().map(|n| n["season"].clone()).collect::<Vec<_>>(), [Value::Null, json!(14)], "the ones of this season need no name");
    n.map("c", &[], &[(FE, 1)]);
    n.read();

    // Closed and opened again, all of it is still there. Last season's night too, at last season's prices.
    n.reopen();
    assert_eq!((n.priced(RESONANCE), n.priced(COMPASS)), (Some(9.0), Some(30.0)));
    assert_eq!(n.get("bag")["season"], json!({ "day": 1, "earlier": true, "next": null }));
    assert!(n.get("farm")["session"]["maps"] == 1, "still the same night");
    let nights = n.get("nights");
    let old = n.e.call("night", json!({ "id": nights[1]["id"] })).unwrap();
    assert_eq!((nights.as_array().unwrap().len(), &old["runs"][0]["profit"], &old["past"]["season"]), (2, &json!(profit), &json!(14)), "{old}");
}

#[test]
fn last_seasons_prices_never_end_up_in_this_ones() {
    let mut n = Night::new(5 * MIN, None);
    n.at(2 * HOUR);
    n.e.refresh_prices().unwrap();
    *n.site.lock() = Some(Site { season: 15, list: vec![(COMPASS, 30.0)] });
    n.at(3 * HOUR + MIN);
    n.e.refresh_prices().unwrap();
    let h = n.e.call("price.history", json!({ "id": COMPASS })).unwrap();
    let seasons = h["seasons"].as_array().unwrap();
    assert_eq!(seasons.last().unwrap()["points"], json!([[1, 30.0]]), "{h}");
    assert_eq!(seasons[0]["points"].as_array().unwrap().last().unwrap(), &json!([92, 0.4]), "and what it cost on the last day of the old one was noted there");
}

#[test]
fn it_opens_earlier_than_they_said() {
    let mut n = Night::new(3 * HOUR, None);
    *n.site.lock() = Some(Site { season: 15, list: vec![] });
    n.at(-2 * HOUR);
    n.e.refresh_prices().unwrap();
    assert_eq!(n.get("bag")["prices"]["count"], json!(0));
    n.into_the_season();
    n.game.pick(&[(RESONANCE, 5)]);
    n.game.search(RESONANCE, &[9.0]);
    n.read();
    assert_eq!(n.priced(RESONANCE), Some(9.0), "what you look up counts from the start");
    // When the time they said comes, nothing more happens.
    n.at(MIN);
    n.reopen();
    assert_eq!((n.priced(RESONANCE), n.get("nights").as_array().unwrap().len()), (Some(9.0), 1));
}

#[test]
fn it_opens_later_than_they_said() {
    let mut n = Night::new(HOUR, None);
    n.at(MIN);
    n.e.refresh_prices().unwrap();
    assert_eq!(n.get("bag")["prices"]["count"], json!(0));
    // Two days on the price site still has the old one, so that's what is on.
    n.at(49 * HOUR);
    n.e.refresh_prices().unwrap();
    n.game.login("Moose");
    n.game.tell_bag();
    n.read();
    assert_eq!(n.priced(COMPASS), Some(0.4));
    assert_eq!(n.get("bag")["season"]["earlier"], json!(false));
}

#[test]
fn a_season_nobody_told_it_about() {
    let mut n = Night::new(0, None);
    *n.site.lock() = Some(Site { season: 15, list: vec![(COMPASS, 30.0), (RESONANCE, 8.0)] });
    n.at(80 * 24 * HOUR);
    n.into_the_season();
    n.game.pick(&[(RESONANCE, 5)]);
    n.read();
    n.e.refresh_prices().unwrap();
    assert_eq!(n.priced(RESONANCE), Some(8.0));
    // The next one: you're in it already when the site moves on. Your bag is of this one, and stays.
    n.at(90 * 24 * HOUR);
    n.into_the_season();
    n.map("b", &[], &[(RESONANCE, 3)]);
    n.read();
    *n.site.lock() = Some(Site { season: 16, list: vec![(RESONANCE, 20.0)] });
    n.at(90 * 24 * HOUR + 10 * MIN);
    n.e.refresh_prices().unwrap();
    n.e.step();
    let bag = n.get("bag");
    assert_eq!((n.priced(RESONANCE), &bag["items"][0]["n"], &bag["season"]["day"]), (Some(20.0), &json!(3), &json!(1)), "{bag}");
    assert_eq!(n.get("farm")["session"]["maps"], json!(1), "and so does your night");
    n.reopen();
    assert_eq!(n.priced(RESONANCE), Some(20.0));
}

#[test]
fn the_friends_week_begins_anew() {
    let opens = opened(15).unwrap();
    let day = |at: i64| {
        use chrono::{Local, TimeDelta, TimeZone};
        (Local.timestamp_millis_opt(at).unwrap().naive_local() - TimeDelta::hours(6)).date().to_string()
    };
    let (before, first, now) = (day(opens - 24 * HOUR), day(opens), day(opens + 26 * HOUR));
    let tay = json!([{ "day": before, "fe": 9000.0, "lucky": "Old thing", "luckyFe": 5000.0 }, { "day": first, "fe": 70.0 }, { "day": now, "fe": 30.0 }]);
    let url = serve(move |_| {
        let me = json!({ "id": "a", "name": "Moose", "me": true, "maker": true, "hidden": false, "playing": null, "days": [], "builds": [] });
        let other = json!({ "id": "b", "name": "Tay", "me": false, "maker": false, "hidden": false, "playing": null, "days": tay, "builds": [] });
        (200, json!({ "key": "k", "group": "The Hideout", "invite": "AAAA-BBBB-CCCC", "members": [me, other] }))
    });
    let mut n = Night::new(HOUR, Some(url));
    let v = n.e.call("friends.start", json!({ "group": "The Hideout", "name": "Moose" })).unwrap();
    let week = |v: &Value, name: &str| v["members"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap()["week"].clone();
    assert!(week(&v, "Moose").as_f64().unwrap() > 100.0);
    n.at(26 * HOUR);
    n.into_the_season();
    n.map("b", &[], &[(FE, 11)]);
    n.read();
    let v = n.get("friends");
    assert_eq!((week(&v, "Moose"), week(&v, "Tay")), (json!(11.0), json!(100.0)), "last season's FE is worth nothing here: {v}");
    assert_eq!(v["lucky"], json!([]));
}
