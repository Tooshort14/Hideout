//! What earlier seasons say about selling: from the price site and what was kept, to the bag and the chart.

use hideout_core::fake::FakeGame;
use hideout_core::seasons::opened;
use hideout_core::FE;
use hideout_engine::{clock, set_clock, Config, Engine};
use hideout_sight::pretend::PretendPc;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::{Arc, Once};
use std::time::Duration;

const COMPASS: i64 = 10200;
const RESONANCE: i64 = 5028;
const ELIXIR: i64 = 5011;
const DAY: i64 = 86_400_000;

/// The price site, and everything it was asked.
struct Site {
    url: String,
    asked: Arc<Mutex<Vec<String>>>,
    down: Arc<Mutex<bool>>,
}

/// In here it's day ten of season 15.
fn day_ten() {
    static SET: Once = Once::new();
    SET.call_once(|| set_clock(opened(15).unwrap() + 9 * DAY + 6 * 3_600_000));
}

fn stamp(date: i64) -> String {
    let text = hideout_core::log::time::write_stamp(date * DAY);
    text[1..11].replace('.', "-")
}

impl Site {
    /// The compass has a history, the resonance none, the elixir isn't in your bag.
    fn new() -> Site {
        day_ten();
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1/prices", server.server_addr().to_ip().unwrap());
        let (asked, down) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(false)));
        let (seen, off) = (asked.clone(), down.clone());
        std::thread::spawn(move || {
            for r in server.incoming_requests() {
                let what = r.url().to_string();
                seen.lock().push(what.clone());
                let today = clock() / DAY;
                let days = |from: i64, price: f64| (today - from..=today).map(|d| json!({ "day": stamp(d), "median": price, "players": 5 })).collect::<Vec<_>>();
                let (code, body) = match what.as_str() {
                    _ if *off.lock() => (503, json!({ "error": "later" })),
                    "/v1/leagues" => (200, json!({ "default": "ss15", "leagues": [{ "id": "ss15", "season": 15 }] })),
                    "/v1/prices" => {
                        let item = |id: i64, name: &str, price: f64| json!({ "id": id, "name": name, "price": price, "players7d": 5, "change24h": null, "change7d": null });
                        (200, json!({ "currency": "FE", "items": [item(COMPASS, "Nightmare Compass", 0.9), item(RESONANCE, "Netherrealm resonance", 1.6), item(ELIXIR, "Elixir of Oblivion", 0.2)] }))
                    }
                    "/v1/prices/10200?days=120" => (200, json!({ "currency": "FE", "history": days(9, 0.8) })),
                    "/v1/prices/5011?days=120" => (200, json!({ "currency": "FE", "history": days(2, 0.2) })),
                    _ => (404, json!({ "error": "unknown item" })),
                };
                let _ = r.respond(tiny_http::Response::from_string(body.to_string()).with_status_code(code));
            }
        });
        Site { url, asked, down }
    }
}

fn desk(dir: &tempfile::TempDir, site: &Site) -> Arc<Engine> {
    let log = dir.path().join("UE_game.log");
    if !log.exists() {
        let mut game = FakeGame::new(clock() - 60_000);
        game.give(102, FE, 1200);
        game.give(103, COMPASS, 40);
        game.give(103, RESONANCE, 10);
        game.log_state(true);
        game.town();
        game.sort_bag();
        std::fs::File::create(&log).unwrap().write_all(game.take().as_bytes()).unwrap();
    }
    let pc = PretendPc { log: Some(log), ..PretendPc::default() };
    let e = Engine::new(Config { data: dir.path().join("data"), pc: Arc::new(pc), prices_url: Some(site.url.clone()), friends_url: None, version: "test".into() }).unwrap();
    while e.step() {}
    e
}

fn row(e: &Engine, name: &str) -> Value {
    e.call("bag", json!({})).unwrap()["items"].as_array().unwrap().iter().find(|i| i["name"] == name).unwrap_or_else(|| panic!("{name} isn't in the bag")).clone()
}

#[test]
fn last_season_says_to_sell() {
    let (dir, site) = (tempfile::tempdir().unwrap(), Site::new());
    let e = desk(&dir, &site);
    e.refresh_prices().unwrap();
    // It asks for what's in the bag, then for the rest, with a pause after each.
    let mut waits = vec![e.seasons_step()];
    while waits.last().is_none_or(|w| *w < Duration::from_secs(30)) {
        waits.push(e.seasons_step());
        assert!(waits.len() < 20, "it never rests");
    }
    let asked = site.asked.lock().clone();
    assert_eq!(asked[..2], ["/v1/leagues", "/v1/prices"], "first which season its list is of");
    assert_eq!(asked[4], "/v1/prices/5011?days=120", "what's in the bag comes first: {asked:?}");
    assert_eq!(asked.len(), 5, "each once, also the one it knows nothing about");
    assert!(waits[..waits.len() - 1].iter().all(|w| *w >= Duration::from_secs(1)), "never more than one a second: {waits:?}");

    // Day 10 of season 15, and what season 14 did from there on.
    let tip = row(&e, "Nightmare Compass")["tip"].clone();
    assert_eq!((&tip["sell"], &tip["seasons"], &tip["day"]), (&json!(true), &json!(1), &json!(10)), "{tip}");
    assert!((-0.45..-0.25).contains(&tip["change"].as_f64().unwrap()), "{tip}");
    assert!(row(&e, "Flame Elementium")["tip"].is_null());
    let bag = e.call("bag", json!({})).unwrap();
    assert_eq!(bag["sell"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect::<Vec<_>>(), ["Nightmare Compass"], "36 for all of them is worth a word");
    assert_eq!(bag["season"], json!({ "day": 10, "earlier": true, "next": null }));
    let elixir = &e.call("price.find", json!({ "text": "elixir" })).unwrap()[0]["tip"];
    assert!(elixir["sell"] == false && (18..=24).contains(&elixir["day"].as_i64().unwrap()), "it went up and up: {elixir}");

    // The chart: this season and the one before it, by day of the season.
    let h = e.call("price.history", json!({ "id": COMPASS })).unwrap();
    assert_eq!((&h["name"], &h["today"], &h["tip"]), (&json!("Nightmare Compass"), &json!(10), &tip));
    let seasons = h["seasons"].as_array().unwrap();
    assert_eq!(seasons.iter().map(|s| (s["season"].as_i64().unwrap(), s["now"].as_bool().unwrap())).collect::<Vec<_>>(), [(14, false), (15, true)]);
    assert_eq!(seasons[0]["points"][0], json!([7, 0.5408]), "season 14 began on October 16, the prices six days later");
    assert_eq!(seasons[1]["points"].as_array().unwrap().len(), 10);
    assert_eq!(seasons[0]["best"], json!([9, 0.6667]));
}

#[test]
fn it_is_kept_and_asked_for_again_only_after_a_while() {
    let (dir, site) = (tempfile::tempdir().unwrap(), Site::new());
    {
        let e = desk(&dir, &site);
        e.refresh_prices().unwrap();
        while e.seasons_step() < Duration::from_secs(30) {}
        e.stop();
    }
    site.asked.lock().clear();
    let e = desk(&dir, &site);
    while e.seasons_step() < Duration::from_secs(30) {}
    assert!(site.asked.lock().is_empty());
    let h = e.call("price.history", json!({ "id": COMPASS })).unwrap();
    assert_eq!(h["seasons"][1]["points"].as_array().unwrap().len(), 10, "{h}");
    assert_eq!(h["today"], 10);
}

#[test]
fn a_site_that_is_down_is_left_alone_for_a_while() {
    let (dir, site) = (tempfile::tempdir().unwrap(), Site::new());
    let e = desk(&dir, &site);
    e.refresh_prices().unwrap();
    *site.down.lock() = true;
    assert!(e.seasons_step() >= Duration::from_secs(300));
    *site.down.lock() = false;
    assert!(e.seasons_step() < Duration::from_secs(30), "and then it goes on");
    *site.down.lock() = true;
    assert!(e.seasons_step() >= Duration::from_secs(300));
    assert!(e.call("price.history", json!({ "id": 999 })).is_err());
}

#[test]
fn offline_nothing_is_asked() {
    let dir = tempfile::tempdir().unwrap();
    let e = Engine::new(Config { data: dir.path().join("data"), pc: Arc::new(PretendPc::default()), prices_url: None, friends_url: None, version: "test".into() }).unwrap();
    assert!(e.seasons_step() >= Duration::from_secs(300));
}
