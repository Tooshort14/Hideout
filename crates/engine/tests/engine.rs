//! The engine against a pretend game writing a real file.

use hideout_core::fake::FakeGame;
use hideout_core::FE;
use hideout_engine::{clock, Config, Engine};
use hideout_sight::pretend::PretendPc;
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const BEACON: i64 = 400015;
const RESONANCE: i64 = 5028;
const ABYSS: &str = "1091000";
const MIN: i64 = 60_000;

struct Desk {
    dir: tempfile::TempDir,
    log: PathBuf,
    game: FakeGame,
}

impl Desk {
    fn new() -> Desk {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("UE_game.log");
        let mut game = FakeGame::new(clock() - 60 * MIN);
        game.give(102, FE, 1200);
        game.give(103, BEACON, 20);
        Desk { dir, log, game }
    }
    fn write(&mut self) {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.log).unwrap();
        f.write_all(self.game.take().as_bytes()).unwrap();
    }
    fn open(&self, prices: Option<String>) -> Arc<Engine> {
        let pc = PretendPc { log: Some(self.log.clone()), ..PretendPc::default() };
        Engine::new(Config { data: self.dir.path().join("data"), pc: Arc::new(pc), prices_url: prices, friends_url: None, version: "test".into() }).unwrap()
    }
    fn a_map(&mut self, visit: &str, drops: &[(i64, i64)]) {
        self.game.pay(&[(BEACON, 1)]);
        self.game.map(ABYSS, visit);
        self.game.wait(2 * MIN);
        self.game.pick(drops);
        self.game.town();
        self.game.wait(20_000);
    }
}

fn catch_up(e: &Engine) {
    while e.step() {}
    e.step();
}
fn get(e: &Engine, cmd: &str) -> Value {
    e.call(cmd, json!({})).unwrap()
}
fn price_server(body: &'static str, code: u16) -> String {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let url = format!("http://{}/prices", server.server_addr().to_ip().unwrap());
    std::thread::spawn(move || {
        for r in server.incoming_requests() {
            let _ = r.respond(tiny_http::Response::from_string(body).with_status_code(code));
        }
    });
    url
}
const PRICES: &str = r#"{"currency":"FE","items":[{"id":5028,"name":"Netherrealm resonance","price":1.6,"players7d":58,"change24h":0.03,"change7d":0.14},{"id":400015,"name":"Blistering Lava Sea Beacon (Timemark 8)","price":1.6,"players7d":8,"change24h":null,"change7d":null}]}"#;

#[test]
fn someone_who_used_an_older_one_isnt_new() {
    let mut d = Desk::new();
    let e = d.open(None);
    d.game.log_state(true);
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    d.write();
    catch_up(&e);
    e.stop();
    drop(e);
    // The older one didn't write down that it all worked, only what was in the bag.
    hideout_core::store::Store::open(&d.dir.path().join("data/hideout.db")).unwrap().forget("ready").unwrap();
    let e = d.open(None);
    assert_eq!(get(&e, "status")["ready"], true);
    // The game starts again, so there's no telling what's in the bag, and so does this.
    d.game.restart();
    std::fs::rename(&d.log, d.dir.path().join("UE_game-backup.log")).unwrap();
    d.game.log_state(false);
    d.write();
    catch_up(&e);
    e.stop();
    drop(e);
    let e = d.open(None);
    catch_up(&e);
    assert_eq!(get(&e, "status")["ready"], true, "it doesn't start at Setup again");
}

#[test]
fn from_first_start_to_a_night_in_the_drawer() {
    let mut d = Desk::new();
    let e = d.open(Some(price_server(PRICES, 200)));
    catch_up(&e);
    assert_eq!(get(&e, "status")["state"], "closed");
    assert!(get(&e, "farm")["session"].is_null());

    d.game.log_state(false);
    d.write();
    catch_up(&e);
    assert_eq!(get(&e, "status")["state"], "log-off");

    d.game.log_state(true);
    d.game.town();
    d.write();
    catch_up(&e);
    assert_eq!(get(&e, "status")["whole"], false, "turned on while playing: it doesn't see everything yet");
    d.game.login("Moose");
    d.game.town();
    d.write();
    catch_up(&e);
    assert_eq!(get(&e, "status")["whole"], true);
    assert_eq!(get(&e, "status")["state"], "sort-bag");
    assert_eq!(get(&e, "status")["ready"], false, "until all three steps are done, the app opens on those");

    d.game.sort_bag();
    d.write();
    e.refresh_prices().unwrap();
    catch_up(&e);
    assert_eq!(get(&e, "status")["state"], "ok");
    assert_eq!(get(&e, "status")["ready"], true);

    d.a_map("a", &[(FE, 4), (RESONANCE, 3)]);
    d.a_map("b", &[(FE, 2)]);
    d.write();
    catch_up(&e);
    let farm = get(&e, "farm");
    let s = &farm["session"];
    assert_eq!(s["maps"], 2);
    assert!((s["profit"].as_f64().unwrap() - (6.0 + 4.2 - 3.2)).abs() < 1e-6, "{s}");
    assert_eq!(s["runs"][0]["name"], "Glacial Abyss");
    assert_eq!(s["runs"][1]["best"]["name"], "Netherrealm resonance");
    assert_eq!(farm["last"][0]["name"], "Flame Elementium");
    // All of the night's loot, a kind of thing at a time, what's worth the most first.
    let drops = farm["session"]["drops"].as_array().unwrap();
    assert_eq!(drops.iter().map(|d| (d["id"].as_i64().unwrap(), d["n"].as_i64().unwrap())).collect::<Vec<_>>(), [(FE, 6), (RESONANCE, 3)]);
    assert!((drops[1]["worth"].as_f64().unwrap() - 4.2).abs() < 1e-6 && drops[0]["name"] == "Flame Elementium" && drops[0]["kind"] == "currency", "{farm}");

    let bag = get(&e, "bag");
    assert!((bag["total"].as_f64().unwrap() - (1206.0 + 4.2 + 18.0 * 1.4)).abs() < 1e-6, "{bag}");
    assert_eq!(bag["items"][0]["name"], "Flame Elementium");
    assert_eq!(bag["items"].as_array().unwrap().iter().map(|i| i["kind"].as_str().unwrap()).collect::<Vec<_>>(), ["currency", "beacon", "other"]);

    // Closed and opened again: nothing is counted twice, nothing is lost.
    e.stop();
    drop(e);
    d.a_map("c", &[(FE, 5)]);
    d.write();
    let e = d.open(None);
    assert_eq!(get(&e, "status")["whole"], true, "you're still logged in with the log on");
    catch_up(&e);
    assert_eq!(get(&e, "status")["whole"], true);
    let farm = get(&e, "farm");
    assert_eq!(farm["session"]["maps"], 3);
    assert!((farm["session"]["loot"].as_f64().unwrap() - 15.2).abs() < 1e-6, "prices are kept too: {farm}");

    // The game restarts with logging off, as it always does.
    let old = d.game.restart();
    assert!(old.is_empty());
    std::fs::rename(&d.log, d.dir.path().join("UE_game-backup.log")).unwrap();
    d.game.log_state(false);
    d.write();
    catch_up(&e);
    assert_eq!(get(&e, "status")["state"], "log-off");
    assert_eq!(get(&e, "farm")["session"]["maps"], 3, "the night goes on");
    assert_eq!(get(&e, "status")["ready"], true, "you know the steps by now");

    e.call("farm.end", json!({})).unwrap();
    assert!(get(&e, "farm")["session"].is_null());
    let nights = get(&e, "nights");
    assert_eq!(nights.as_array().unwrap().len(), 1);
    assert_eq!(nights[0]["maps"], 3);
    let night = e.call("night", json!({ "id": nights[0]["id"] })).unwrap();
    assert_eq!(night["runs"].as_array().unwrap().len(), 3);
    e.call("night.delete", json!({ "id": nights[0]["id"] })).unwrap();
    assert!(get(&e, "nights").as_array().unwrap().is_empty());
    assert!(e.call("night", json!({ "id": 5 })).is_err());
}

#[test]
fn a_big_log_from_before_hideout_was_opened() {
    let mut d = Desk::new();
    d.game = FakeGame::new(clock() - 5 * 60 * MIN);
    d.game.give(102, FE, 1200);
    d.game.give(103, BEACON, 200);
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    for i in 0..60 {
        d.a_map(&format!("m{i}"), &[(FE, 5)]);
        d.game.noise(2000);
    }
    d.write();
    assert!(std::fs::metadata(&d.log).unwrap().len() > 8 << 20);
    let e = d.open(None);
    let t0 = std::time::Instant::now();
    catch_up(&e);
    assert!(t0.elapsed().as_secs() < 5, "{:?}", t0.elapsed());
    let s = get(&e, "farm")["session"].clone();
    assert_eq!(s["maps"], 60);
    assert_eq!(s["loot"], 300.0);
}

/// The first evenings of a season: no maps yet, but loot all the same.
#[test]
fn a_night_in_the_story() {
    let mut d = Desk::new();
    let e = d.open(None);
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    d.a_map("a", &[(FE, 5)]);
    d.game.story("110001", "a");
    d.game.wait(60_000);
    d.game.pick(&[(FE, 3)]);
    d.game.die();
    d.write();
    catch_up(&e);
    let s = get(&e, "farm")["session"].clone();
    let run = |i: usize| { let r = &s["runs"][i]; (r["name"].as_str().unwrap().to_string(), r["now"] == true, r["story"] == true, r["loot"].as_f64().unwrap(), r["deaths"].as_u64().unwrap()) };
    assert_eq!((run(0), run(1)), (("The story".into(), true, true, 3.0, 1), ("Glacial Abyss".into(), false, false, 5.0, 0)));
    assert_eq!((&s["maps"], &s["loot"]), (&json!(1), &json!(8.0)));
    // A new map comes first again, and the story is where it began.
    d.game.town();
    d.a_map("b", &[(FE, 1)]);
    d.a_map("c", &[(FE, 1)]);
    d.game.map("1091000", "d");
    d.write();
    catch_up(&e);
    let s = get(&e, "farm")["session"].clone();
    let names: Vec<(&str, bool)> = s["runs"].as_array().unwrap().iter().map(|r| (r["name"].as_str().unwrap(), r["now"] == true)).collect();
    assert_eq!(names, [("Glacial Abyss", true), ("Glacial Abyss", false), ("Glacial Abyss", false), ("The story", false), ("Glacial Abyss", false)]);
}

/// Right after a map you can still go back in, so it's this map. An hour later it's just one you did.
#[test]
fn a_map_from_an_hour_ago_isnt_this_map() {
    let mut d = Desk::new();
    let e = d.open(None);
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    let now = |d: &mut Desk| {
        d.write();
        catch_up(&e);
        get(&e, "farm")["session"]["runs"][0]["now"] == true
    };
    d.a_map("a", &[(FE, 5)]);
    assert!(!now(&mut d), "that was an hour ago");
    d.game.map(ABYSS, "a");
    assert!(now(&mut d), "you're in it again");
    d.game.town();
    assert!(!now(&mut d));
    d.game.wait(50 * MIN);
    d.a_map("b", &[(FE, 5)]);
    assert!(now(&mut d), "the way back is still open");
    assert_eq!(get(&e, "farm")["session"]["maps"], 2);
}

/// Taken somewhere else by a friend, or out of the game, it doesn't say that its screens close.
#[test]
fn another_area_closes_the_screens() {
    let mut d = Desk::new();
    let e = d.open(None);
    e.call("build.new", json!({ "name": "Speedmaxxing" })).unwrap();
    d.game.log_state(true);
    d.game.view("SelectRole", true);
    d.game.login("Moose");
    d.game.town();
    let crafter = |d: &mut Desk| {
        d.write();
        catch_up(&e);
        get(&e, "craft")["shown"] == true
    };
    assert!(!crafter(&mut d));
    assert!(get(&e, "report").as_str().unwrap().ends_with("Screens open: "), "{}", get(&e, "report"));
    d.game.view("ForgeV2", true);
    assert!(crafter(&mut d));
    d.game.story("110001", "a");
    assert!(!crafter(&mut d), "nobody crafts there");
    // It can stop at any moment.
    d.game.town();
    d.game.view("ForgeV2", true);
    assert!(crafter(&mut d));
    d.game.restart();
    std::fs::rename(&d.log, d.dir.path().join("UE_game-backup.log")).unwrap();
    d.game.log_state(true);
    assert!(!crafter(&mut d), "a new start of the game begins with none");
}

#[test]
fn the_crafting_window_opens_with_the_crafter() {
    let mut d = Desk::new();
    let e = d.open(None);
    e.call("build.new", json!({ "name": "Speedmaxxing" })).unwrap();
    d.game.log_state(true);
    let mut see = |name: &str, open: bool| {
        d.game.view(name, open);
        d.write();
        catch_up(&e);
        get(&e, "craft")["shown"] == true
    };
    // Without having to learn it first.
    assert!(!see("PCBag", true));
    assert!(see("ForgeV2", true));
    assert!(!see("ForgeV2", false));
    // The keys open it anywhere, and that says nothing about which screen the crafter is.
    assert!(!see("Talent", true));
    e.key("craft");
    assert_eq!(get(&e, "craft")["shown"], true);
    assert_eq!(get(&e, "settings")["craft"]["screen"], Value::Null);
    e.key("craft");
    assert!(!see("Talent", false) && !see("Talent", true));
    // One with a new name is learned with the keys.
    assert!(!see("NewSmithy", true));
    e.key("craft");
    assert_eq!(get(&e, "settings")["craft"]["screen"], "NewSmithy");
    assert!(!see("NewSmithy", false));
    assert!(see("NewSmithy", true) && !see("NewSmithy", false) && see("ForgeV2", true));
    // An update in the middle: Hideout starts again while you're in the crafter.
    e.stop();
    drop(e);
    let e = d.open(None);
    catch_up(&e);
    assert_eq!(get(&e, "craft")["shown"], true);
    let mut see = |name: &str, open: bool| {
        d.game.view(name, open);
        d.write();
        catch_up(&e);
        get(&e, "craft")["shown"] == true
    };
    assert!(!see("ForgeV2", false) && see("ForgeV2", true));
    e.call("settings.set", json!({ "craft": { "auto": false } })).unwrap();
    see("ForgeV2", false);
    assert!(get(&e, "craft")["shown"] == true, "it's yours to open and close then");
}

#[test]
fn prices_offline_and_broken() {
    let mut d = Desk::new();
    d.game.login("Moose");
    d.write();
    let e = d.open(Some(price_server("nope", 500)));
    assert!(e.refresh_prices().is_err());
    let p = get(&e, "status")["prices"].clone();
    assert_eq!(p["count"], 0);
    assert!(p["error"].as_str().unwrap().contains("500"));
    let e2 = d.open(Some("http://127.0.0.1:9/none".into()));
    assert_eq!(e2.refresh_prices().unwrap_err(), "Couldn't get online.");
    // Your own check in the game still gives a price.
    d.game.search(RESONANCE, &[2.0, 2.2, 2.4]);
    d.write();
    catch_up(&e2);
    let found = e2.call("price.find", json!({ "text": "reson" })).unwrap();
    assert_eq!(found[0]["each"], 2.2);
    assert_eq!(found[0]["from"], "own");
}

#[test]
fn pages_are_told_when_something_happens() {
    let mut d = Desk::new();
    let e = d.open(None);
    let heard: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
    let h = Arc::clone(&heard);
    e.listen(move |topic, _| h.lock().unwrap().push(topic.into()));
    e.start();
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    d.game.view("PCBag", true);
    d.a_map("a", &[(FE, 5)]);
    d.write();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let topics = heard.lock().unwrap().clone();
    for t in ["status", "farm", "bag", "screens"] {
        assert!(topics.iter().any(|x| x == t), "{t} missing in {topics:?}");
    }
    e.stop();
}

#[test]
fn settings_and_the_game_folder() {
    let d = Desk::new();
    let e = d.open(None);
    e.call("settings.set", json!({ "bar": { "big": true } })).unwrap();
    assert!(e.call("settings.set", json!({ "bar": { "big": 3 } })).is_err());
    assert_eq!(d.open(None).call("settings", json!({})).unwrap()["bar"]["big"], true);

    let game = d.dir.path().join("Torchlight Infinite");
    std::fs::create_dir_all(game.join("UE_game/TorchLight/Saved/Logs")).unwrap();
    let pick = |p: &Path| e.call("game.folder", json!({ "path": p })).map(|s| s["folder"].as_str().unwrap().replace('\\', "/"));
    for p in [game.clone(), d.dir.path().to_path_buf(), game.join("UE_game/TorchLight/Saved")] {
        assert!(pick(&p).unwrap().ends_with("Torchlight Infinite/UE_game/TorchLight/Saved/Logs/UE_game.log"), "{p:?}");
    }
    assert!(pick(&d.dir.path().join("data")).is_err() || pick(&d.dir.path().join("data")).unwrap().contains("Torchlight"));
    assert!(e.call("game.folder", json!({ "path": "/nowhere" })).is_err());
    assert!(e.call("what", json!({})).is_err());
}

#[test]
fn problems_end_up_in_the_report() {
    let d = Desk::new();
    let e = d.open(None);
    let report = |e: &Engine| get(e, "report").as_str().unwrap().to_string();
    assert!(!report(&e).contains("Problems"));
    for i in 0..30 {
        hideout_engine::note_problem(&d.dir.path().join("data"), &format!("panicked at x.rs:{i}\nit broke"));
    }
    let r = report(&e);
    assert!(r.contains("x.rs:29 it broke") && r.contains("x.rs:25") && !r.contains("x.rs:24"), "{r}");
    let kept = std::fs::read_to_string(d.dir.path().join("data/problems.txt")).unwrap();
    assert_eq!(kept.lines().count(), 20);
}

#[test]
fn minimised_is_not_closed() {
    let mut d = Desk::new();
    d.game.log_state(true);
    d.game.town();
    d.write();
    // Quiet for five minutes, as a game that nobody looks at may be.
    let quiet = std::time::SystemTime::now() - std::time::Duration::from_secs(300);
    std::fs::File::options().append(true).open(&d.log).unwrap().set_modified(quiet).unwrap();
    let pc = Arc::new(PretendPc { log: Some(d.log.clone()), ..PretendPc::default() });
    let open = |name: &str| Engine::new(Config { data: d.dir.path().join(name), pc: pc.clone(), prices_url: None, friends_url: None, version: "test".into() }).unwrap();
    let e = open("closed");
    catch_up(&e);
    assert_eq!(get(&e, "status")["state"], "closed");
    *pc.minimised.lock().unwrap() = true;
    let e = open("minimised");
    catch_up(&e);
    assert_eq!(get(&e, "status")["running"], true);
}

#[test]
fn it_knows_a_game_in_fullscreen() {
    let mut d = Desk::new();
    d.game.mode(0);
    d.write();
    let e = d.open(None);
    catch_up(&e);
    assert_eq!(get(&e, "status")["fullscreen"], true);
    d.game.log_state(true);
    d.write();
    catch_up(&e);
    e.stop();
    // Hideout itself started again in the middle: the game still has the whole screen.
    let e = d.open(None);
    catch_up(&e);
    assert_eq!(get(&e, "status")["fullscreen"], true);
    d.game.wait(MIN);
    d.game.restart();
    d.game.mode(1);
    std::fs::write(&d.log, d.game.take()).unwrap();
    catch_up(&e);
    assert_eq!(get(&e, "status")["fullscreen"], false);
}

#[test]
fn closing_the_window_says_where_it_went_until_you_know() {
    let d = Desk::new();
    let said = |e: &Engine| {
        let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = n.clone();
        e.listen(move |topic, v| {
            if topic == "say" && v["text"].as_str().is_some_and(|t| t.contains("next to the clock")) {
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
        });
        n
    };
    let close = |e: &Engine| e.call("closed", json!({})).unwrap();
    let e = d.open(None);
    let n = said(&e);
    close(&e);
    close(&e);
    assert_eq!(n.load(std::sync::atomic::Ordering::Relaxed), 2, "once is easy to miss");
    e.stop();
    // Another day.
    let e = d.open(None);
    let n = said(&e);
    for _ in 0..4 {
        close(&e);
    }
    assert_eq!(n.load(std::sync::atomic::Ordering::Relaxed), 1, "three times is enough");
}

/// A night is over three hours after the last thing you did, also when the game never comes back to say so.
#[test]
fn a_night_ends_by_itself() {
    let mut d = Desk::new();
    d.game = FakeGame::new(clock() - 5 * 60 * MIN);
    d.game.give(103, BEACON, 20);
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    d.a_map("a", &[(FE, 5)]);
    d.write();
    let e = d.open(None);
    catch_up(&e);
    assert!(get(&e, "farm")["session"].is_null(), "that was hours ago: {}", get(&e, "farm"));
    let nights = get(&e, "nights");
    assert_eq!((nights.as_array().unwrap().len(), &nights[0]["maps"]), (1, &json!(1)), "it's with the other nights now");
    // Less than that is only a break.
    let mut d = Desk::new();
    d.game = FakeGame::new(clock() - 2 * 60 * MIN);
    d.game.login("Moose");
    d.game.town();
    d.a_map("a", &[(FE, 5)]);
    d.write();
    let e = d.open(None);
    catch_up(&e);
    assert_eq!(get(&e, "farm")["session"]["maps"], 1);
}

#[test]
fn fe_a_minute_leaves_town_and_the_story_out() {
    let mut d = Desk::new();
    let e = d.open(None);
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    d.game.map(ABYSS, "short");
    d.game.wait(MIN);
    d.game.pick(&[(FE, 50)]);
    d.game.town();
    d.write();
    catch_up(&e);
    assert!(get(&e, "farm")["session"]["perMinute"].is_null(), "a minute says nothing yet");
    d.game.wait(8 * MIN);
    d.game.map(ABYSS, "b");
    d.game.wait(4 * MIN);
    d.game.town();
    d.game.story("110001", "a");
    d.game.pick(&[(FE, 900)]);
    d.game.town();
    d.write();
    catch_up(&e);
    let a_minute = get(&e, "farm")["session"]["perMinute"].as_f64().unwrap();
    assert!((a_minute - 10.0).abs() < 0.1, "50 FE in 5 minutes of maps: {a_minute}");
    e.call("farm.end", json!({})).unwrap();
    assert!((get(&e, "nights")[0]["per_minute"].as_f64().unwrap() - 10.0).abs() < 0.1);
}

/// What nobody has a price for counts for what you say it's worth, until somebody knows better.
#[test]
fn your_own_price_for_what_has_none() {
    const ODD: i64 = 1112;
    let mut d = Desk::new();
    let e = d.open(Some(price_server(PRICES, 200)));
    e.refresh_prices().unwrap();
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    d.a_map("a", &[(ODD, 2)]);
    d.write();
    catch_up(&e);
    let prices = get(&e, "prices");
    assert_eq!((&prices["missing"][0]["id"], &prices["missing"][0]["n"], prices["yours"].as_array().unwrap().len()), (&json!(ODD), &json!(2), 0), "{prices}");
    let loot = |e: &Engine| get(e, "farm")["session"]["loot"].as_f64().unwrap();
    assert_eq!(loot(&e), 0.0);
    let set = |e: &Engine, id: i64, each: Value| e.call("price.set", json!({ "id": id, "each": each }));
    set(&e, ODD, json!(40)).unwrap();
    assert!((loot(&e) - 70.0).abs() < 1e-6, "after the tax, like any other price");
    let bag = get(&e, "bag");
    let row = bag["items"].as_array().unwrap().iter().find(|i| i["id"] == ODD).unwrap();
    assert_eq!((&row["from"], &row["each"]), (&json!("typed"), &json!(40.0)));
    let prices = get(&e, "prices");
    assert_eq!((&prices["yours"][0]["id"], &prices["yours"][0]["each"], prices["missing"].as_array().unwrap().len()), (&json!(ODD), &json!(40.0), 0));
    assert_eq!(prices["yours"][0]["kind"], "gear");
    // It's still there the next day, and gone when you say so.
    e.stop();
    drop(e);
    let e = d.open(None);
    catch_up(&e);
    assert!((loot(&e) - 70.0).abs() < 1e-6);
    set(&e, ODD, Value::Null).unwrap();
    assert_eq!(loot(&e), 0.0);
    // Nonsense, and what has a price already.
    for odd in [json!(0), json!(-4), json!("x"), json!(1e12)] {
        assert!(set(&e, ODD, odd).is_err());
    }
    assert!(set(&e, RESONANCE, json!(5)).unwrap_err().contains("has a price"));
    assert!(set(&e, FE, json!(5)).is_err());
    // A price check in the game counts over it.
    set(&e, ODD, json!(40)).unwrap();
    d.game.at = clock() - 1000;
    d.game.search(ODD, &[8.0, 8.0, 8.0]);
    d.write();
    catch_up(&e);
    assert!((loot(&e) - 14.0).abs() < 1e-6, "{}", loot(&e));
    assert_eq!(get(&e, "prices")["yours"].as_array().unwrap().len(), 0, "so there's nothing of yours to change");
}

#[test]
fn every_price_there_is() {
    let mut d = Desk::new();
    let e = d.open(Some(price_server(PRICES, 200)));
    e.refresh_prices().unwrap();
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    d.game.at = clock() - 1000;
    d.game.search(10250, &[0.7, 0.8, 0.9]);
    d.write();
    catch_up(&e);
    let all = get(&e, "prices");
    let rows: Vec<(i64, &str, &str, f64)> = all["items"].as_array().unwrap().iter().map(|r| (r["id"].as_i64().unwrap(), r["kind"].as_str().unwrap(), r["from"].as_str().unwrap(), r["each"].as_f64().unwrap())).collect();
    assert_eq!(rows.len(), 3, "Flame Elementium is what prices are in: {all}");
    assert!(rows.contains(&(10250, "compass", "own", 0.8)) && rows.contains(&(RESONANCE, "other", "shared", 1.6)), "{rows:?}");
    let beacon = all["items"].as_array().unwrap().iter().find(|r| r["id"] == BEACON).unwrap();
    assert_eq!((&beacon["have"], &beacon["players"]), (&json!(20), &json!(8)));
}

/// Up 35,838 percent, the site said of a compass once: the price a week before was a mistake.
#[test]
fn a_change_nobody_believes_isnt_shown() {
    let d = Desk::new();
    let e = d.open(Some(price_server(r#"{"currency":"FE","items":[{"id":10250,"name":"Sandlord Compass","price":62.5,"players7d":4,"change24h":null,"change7d":358.375},{"id":5028,"name":"Netherrealm resonance","price":1.6,"players7d":4,"change24h":null,"change7d":0.7}]}"#, 200)));
    e.refresh_prices().unwrap();
    let week = |id: i64| get(&e, "prices")["items"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap()["week"].clone();
    assert_eq!((week(10250), week(RESONANCE)), (Value::Null, json!(0.7)));
}

#[test]
fn which_maps_pay_best() {
    const COMPASS: i64 = 10250;
    let mut d = Desk::new();
    d.game.give(103, COMPASS, 90);
    d.game.give(103, BEACON, 40);
    let e = d.open(Some(price_server(PRICES, 200)));
    e.refresh_prices().unwrap();
    d.game.at = clock() - 170 * MIN;
    d.game.login("Moose");
    d.game.town();
    d.game.sort_bag();
    d.game.search(COMPASS, &[2.0, 2.0, 2.0]);
    let play = |d: &mut Desk, visit: &str, cost: &[(i64, i64)], loot: i64| {
        d.game.pay(cost);
        d.game.map(ABYSS, visit);
        d.game.wait(2 * MIN);
        d.game.pick(&[(FE, loot)]);
        d.game.town();
        d.game.wait(5000);
    };
    for i in 0..22 {
        play(&mut d, &format!("a{i}"), &[(BEACON, 1), (RESONANCE, 0), (COMPASS, 2)], 20);
    }
    d.game.wait(1000);
    d.write();
    catch_up(&e);
    e.call("farm.end", json!({})).unwrap();
    for i in 0..3 {
        play(&mut d, &format!("b{i}"), &[(BEACON, 1)], 40);
    }
    d.write();
    catch_up(&e);
    let v = get(&e, "maps");
    let rows = v["mine"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{v}");
    let r = &rows[0];
    assert_eq!((&r["name"], &r["tier"], &r["maps"], &r["enough"]), (&json!("Glacial Abyss"), &json!("8-0"), &json!(22), &json!(true)), "with enough maps it comes first, whatever the others made: {v}");
    assert_eq!(r["with"], json!([{ "id": COMPASS, "name": "Sandlord Compass", "n": 2 }]));
    let near = |v: &Value, to: f64| (v.as_f64().unwrap() - to).abs() < 0.05;
    assert!(near(&r["cost"], 5.6) && near(&r["perMap"], 14.4) && near(&r["perMinute"], 7.2), "{r}");
    assert_eq!((&rows[1]["maps"], &rows[1]["enough"], &rows[1]["with"]), (&json!(3), &json!(false), &json!([])));
    assert!(near(&rows[1]["perMap"], 38.4), "{v}");
    assert!(v["all"].is_null(), "you're not in a group");
}
