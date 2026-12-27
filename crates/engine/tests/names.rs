//! Names for things that are newer than Hideout: the price site keeps a list of everything in the game.

use hideout_core::fake::FakeGame;
use hideout_core::FE;
use hideout_engine::{clock, set_clock, Config, Engine};
use hideout_sight::pretend::PretendPc;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

const NEW_BEACON: i64 = 400099;
const NEW_THING: i64 = 990101;
const NOBODY_KNOWS: i64 = 990102;
const HOUR: i64 = 3_600_000;

/// One at a time: they move the clock.
static CLOCK: Mutex<()> = Mutex::new(());

struct Site {
    url: String,
    asked: Arc<Mutex<Vec<String>>>,
    down: Arc<Mutex<bool>>,
}

impl Site {
    /// Two hundred and one things, the new ones at both ends.
    fn new() -> Site {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/public/v1/prices", server.server_addr().to_ip().unwrap());
        let (asked, down) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(false)));
        let (seen, off) = (asked.clone(), down.clone());
        std::thread::spawn(move || {
            let mut all = vec![json!({ "kind": "goods", "id": NEW_BEACON.to_string(), "name": "Rooftop Beacon (Timemark 3)", "type": "Beacon" })];
            all.extend((0..199).map(|i| json!({ "kind": "goods", "id": (700_000 + i).to_string(), "name": format!("Old thing {i}"), "type": "Item" })));
            all.push(json!({ "kind": "goods", "id": NEW_THING.to_string(), "name": "Leap of Faith", "type": "Season thing" }));
            for r in server.incoming_requests() {
                let what = r.url().to_string();
                if what.contains("goods") {
                    seen.lock().push(what.clone());
                }
                let (code, body) = match what.as_str() {
                    _ if *off.lock() => (503, json!({ "error": "later" })),
                    "/api/public/v1/leagues" => (200, json!({ "default": "it", "leagues": [{ "id": "it", "season": 14 }] })),
                    "/api/public/v1/prices" => (200, json!({ "currency": "FE", "items": [] })),
                    "/api/data/v1/entities/goods?lang=en&limit=200&offset=0" => (200, json!({ "kind": "goods", "total": 201, "offset": 0, "limit": 200, "items": all[..200] })),
                    "/api/data/v1/entities/goods?lang=en&limit=200&offset=200" => (200, json!({ "kind": "goods", "total": 201, "offset": 200, "limit": 200, "items": all[200..] })),
                    _ => (404, json!({ "error": "unknown item" })),
                };
                let _ = r.respond(tiny_http::Response::from_string(body.to_string()).with_status_code(code));
            }
        });
        Site { url, asked, down }
    }
}

fn desk(dir: &tempfile::TempDir, site: &Site, things: &[i64]) -> Arc<Engine> {
    let log = dir.path().join("UE_game.log");
    if !log.exists() {
        let mut game = FakeGame::new(clock() - 60_000);
        game.give(102, FE, 100);
        for t in things {
            game.give(103, *t, 2);
        }
        game.log_state(true);
        game.login("Moose");
        game.tell_bag();
        game.town();
        std::fs::File::create(&log).unwrap().write_all(game.take().as_bytes()).unwrap();
    }
    let pc = PretendPc { log: Some(log), ..PretendPc::default() };
    let e = Engine::new(Config { data: dir.path().join("data"), pc: Arc::new(pc), prices_url: Some(site.url.clone()), friends_url: None, version: "test".into() }).unwrap();
    while e.step() {}
    e.step();
    e
}

fn names(e: &Engine) -> Vec<String> {
    let bag: Value = e.call("bag", json!({})).unwrap();
    let mut all: Vec<_> = bag["unpriced"].as_array().unwrap().iter().map(|u| u["name"].as_str().unwrap().to_string()).collect();
    all.sort();
    all
}

#[test]
fn new_things_get_their_names_by_themselves() {
    let _turn = CLOCK.lock();
    let (dir, site) = (tempfile::tempdir().unwrap(), Site::new());
    let e = desk(&dir, &site, &[NEW_BEACON, NEW_THING, NOBODY_KNOWS]);
    assert_eq!(names(&e), ["New item 400099", "New item 990101", "New item 990102"]);
    e.seasons_step();
    assert_eq!(names(&e), ["Leap of Faith", "New item 990102", "Rooftop Beacon (Timemark 3)"]);
    assert_eq!(site.asked.lock().len(), 2, "the whole list, once");
    // One of them has no name there either. It's asked again, but not all the time.
    for _ in 0..5 {
        assert!(e.seasons_step() >= Duration::from_secs(30));
    }
    assert_eq!(site.asked.lock().len(), 2);
    e.stop();
    drop(e);
    let e = desk(&dir, &site, &[]);
    assert_eq!(names(&e), ["Leap of Faith", "New item 990102", "Rooftop Beacon (Timemark 3)"], "they're kept");
    e.seasons_step();
    assert_eq!(site.asked.lock().len(), 2);
    set_clock(clock() + 7 * HOUR);
    e.seasons_step();
    assert_eq!(site.asked.lock().len(), 4);
}

#[test]
fn a_site_that_is_down_costs_nothing() {
    let _turn = CLOCK.lock();
    let (dir, site) = (tempfile::tempdir().unwrap(), Site::new());
    *site.down.lock() = true;
    let e = desk(&dir, &site, &[NEW_THING]);
    assert!(e.seasons_step() >= Duration::from_secs(300));
    assert_eq!(names(&e), ["New item 990101"]);
    *site.down.lock() = false;
    e.seasons_step();
    assert_eq!(names(&e), ["Leap of Faith"], "and it's asked again as soon as it's back");
}

#[test]
fn when_everything_has_a_name_nobody_is_asked() {
    let _turn = CLOCK.lock();
    let (dir, site) = (tempfile::tempdir().unwrap(), Site::new());
    let e = desk(&dir, &site, &[10200]);
    e.seasons_step();
    assert!(site.asked.lock().is_empty());
}
