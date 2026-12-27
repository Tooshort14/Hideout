//! The minigame helpers from the game's log and a picture to the advice the windows get. The pictures aren't part of
//! Hideout: the tests that need them do nothing without them.
#![cfg(not(windows))]

use hideout_core::fake::FakeGame;
use hideout_engine::{clock, Config, Engine};
use hideout_sight::pretend::PretendPc;
use hideout_sight::Frame;
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const VORAX: &str = "../../samples/vorax-solver-rs/fixtures/frames/board-1080p.png";
const TARTARUS: &str = "../../samples/tli-tools/apps/warden/ts/tests/fixtures/s16-replace-or-end-day11-1440p.png";

struct Desk {
    dir: tempfile::TempDir,
    log: PathBuf,
    game: FakeGame,
    pc: Arc<PretendPc>,
    e: Arc<Engine>,
}

impl Desk {
    fn new() -> Desk {
        hideout_boards::tartarus::read_with_tesseract();
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("UE_game.log");
        let pc = Arc::new(PretendPc { log: Some(log.clone()), ..PretendPc::default() });
        let e = Desk::engine(&dir, &pc);
        let mut game = FakeGame::new(clock());
        game.log_state(true);
        Desk { dir, log, game, pc, e }
    }
    fn engine(dir: &tempfile::TempDir, pc: &Arc<PretendPc>) -> Arc<Engine> {
        let e = Engine::new(Config { data: dir.path().join("data"), pc: pc.clone(), prices_url: None, friends_url: None, version: "test".into() }).unwrap();
        e.start();
        e
    }
    fn on(&self) {
        self.e.call("settings.set", json!({ "helpers": { "on": true } })).unwrap();
    }
    fn write(&mut self) {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.log).unwrap();
        f.write_all(self.game.take().as_bytes()).unwrap();
    }
    fn show(&self, picture: &str) -> bool {
        let Ok(b) = std::fs::read(picture) else { return false };
        self.pc.show(Some(Frame::from_png(&b).unwrap()));
        true
    }
    fn blank(&self) {
        let mut f = Frame::new(1280, 720);
        f.rgba.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[60, 70, 65, 255]));
        self.pc.show(Some(f));
    }
    fn helper(&self) -> Value {
        self.e.call("minigame", json!({})).unwrap()
    }
    fn wait(&self, what: &str, ok: impl Fn(&Value) -> bool) -> Value {
        let start = Instant::now();
        loop {
            let v = self.helper();
            if ok(&v) {
                return v;
            }
            assert!(start.elapsed() < Duration::from_secs(60), "{what} never came: {v}");
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[test]
fn nothing_is_looked_at_until_its_turned_on() {
    let mut d = Desk::new();
    if !d.show(TARTARUS) {
        return;
    }
    d.game.view("S16BoardMain", true);
    d.write();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(d.helper()["shown"], false);
    d.e.key("look");
    assert_eq!(d.helper()["shown"], false, "the key does nothing either");

    d.on();
    let v = d.wait("Tartarus", |v| v["advice"]["marks"][0].is_object());
    assert_eq!(v["game"], "tartarus");
    assert_eq!(v["advice"]["headline"], "Replace the Normal Berserk Lion in 06");
    assert_eq!(v["size"], json!([2560, 1440]));
    let m = &v["marks"][0];
    // The Replace button is left of the middle, under the board.
    let (x, y) = (m["x"].as_f64().unwrap() + m["w"].as_f64().unwrap() / 2.0, m["y"].as_f64().unwrap() + m["h"].as_f64().unwrap() / 2.0);
    assert!((x - 1049.0).abs() < 30.0 && (y - 1110.0).abs() < 60.0, "{x} {y}");

    // Rings can be turned off without losing the words, and one minigame without the others.
    d.e.call("settings.set", json!({ "helpers": { "rings": false } })).unwrap();
    d.wait("no rings", |v| v["marks"] == json!([]) && v["advice"]["headline"].is_string());
    d.e.call("settings.set", json!({ "helpers": { "skip": ["tartarus"] } })).unwrap();
    d.wait("skipped", |v| v["shown"] == false);
    d.e.call("settings.set", json!({ "helpers": { "skip": [], "rings": true } })).unwrap();
    d.wait("back", |v| v["shown"] == true);
    d.game.view("S16BoardMain", false);
    d.write();
    d.wait("closed", |v| v["shown"] == false);
}

#[test]
fn vorax_goes_by_the_log() {
    let mut d = Desk::new();
    if !d.show(VORAX) {
        return;
    }
    d.on();
    d.game.line("S13GamePlayMain Run");
    d.game.line("UIButton@ normal-click SelectBtn");
    d.write();
    let v = d.wait("Vorax", |v| v["advice"]["headline"].is_string());
    assert_eq!(v["game"], "vorax");
    assert_eq!(v["advice"]["headline"], "Take Contracted Claws");
    assert!(v["marks"].as_array().unwrap().len() == 1);
    // Closed by hand it stays closed, and comes back with the next game.
    d.e.call("minigame.close", json!({})).unwrap();
    assert_eq!(d.helper()["shown"], false);
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(d.helper()["shown"], false);
    d.game.line("S13GamePlayMain Hide");
    d.write();
    std::thread::sleep(Duration::from_millis(900));
    d.game.line("S13GamePlayMain Run");
    d.write();
    d.wait("again", |v| v["shown"] == true);
}

#[test]
fn the_key_finds_it_when_the_log_says_nothing() {
    let mut d = Desk::new();
    if !d.show(VORAX) {
        return;
    }
    d.on();
    d.game.log_state(false);
    d.game.view("SomeNewBoard", true);
    d.write();
    std::thread::sleep(Duration::from_millis(700));
    d.e.key("look");
    let v = d.wait("Vorax", |v| v["advice"]["headline"].is_string());
    assert_eq!(v["game"], "vorax");
    let set = d.e.call("settings", json!({})).unwrap();
    assert_eq!(set["helpers"]["screens"]["SomeNewBoard"], "vorax", "learned for next time");
    // The board leaves the screen: the helper follows, a little later.
    d.blank();
    d.game.view("SomeNewBoard", false);
    d.write();
    d.wait("gone", |v| v["shown"] == false);
    assert!(d.e.call("minigame.look", json!({})).unwrap_err().contains("no minigame"));
    // Next time its name is known.
    d.show(VORAX);
    d.game.view("SomeNewBoard", true);
    d.write();
    d.wait("by itself", |v| v["shown"] == true && v["game"] == "vorax");
}

#[test]
fn arcana_and_mistville_are_filled_in_and_kept() {
    let d = Desk::new();
    // These don't read the screen, so they work without turning anything on.
    let v = d.e.call("minigame.open", json!({ "game": "arcana" })).unwrap();
    assert_eq!((v["shown"].clone(), v["game"].clone()), (json!(true), json!("arcana")));
    assert_eq!(v["path"]["advice"]["ask"], "die");
    assert_eq!(v["path"]["rows"].as_array().unwrap().len(), 5);
    assert_eq!(v["path"]["rows"][4][3]["n"], 1, "you start at the bottom right");
    assert_eq!(v["path"]["rows"][3][0]["n"], 5, "the next row runs back the other way");
    let call = |c: &str, a: Value| d.e.call(c, a).unwrap();
    call("arcana.cell", json!({ "n": 4, "cell": { "kind": "chest", "rarity": "gold" } }));
    let v = call("arcana.set", json!({ "die": 3 }));
    assert_eq!(v["path"]["plays"][0], json!({ "do": "die" }));
    assert!(v["path"]["advice"]["headline"].as_str().unwrap().contains("a gold chest"), "{v}");
    let to: Vec<i64> = v["path"]["rows"].as_array().unwrap().iter().flat_map(|r| r.as_array().unwrap()).filter(|c| c["to"] == true).map(|c| c["n"].as_i64().unwrap()).collect();
    assert_eq!(to, [4]);
    let v = call("arcana.did", json!({ "play": v["path"]["plays"][0] }));
    assert_eq!((v["path"]["at"].clone(), v["path"]["chests"].clone(), v["path"]["die"].clone()), (json!(4), json!(["gold"]), json!(0)));
    assert!(d.e.call("arcana.cell", json!({ "n": 81, "cell": null })).is_err());
    assert!(d.e.call("arcana.cell", json!({ "n": 8, "cell": { "kind": "dragon" } })).is_err());

    let v = call("minigame.open", json!({ "game": "mistville" }));
    assert_eq!(v["day"]["sanity"], 120);
    let v = call("mistville.cell", json!({ "cell": 13, "spot": "sanatorium", "paid": true }));
    assert_eq!(v["day"]["sanity"], 120, "3 paid, 20 back, never over the most");
    let v = call("mistville.set", json!({ "sanity": 50, "day": 4 }));
    assert_eq!((v["day"]["sanity"].clone(), v["day"]["usual"].clone()), (json!(50), json!(6)));
    let v = call("mistville.next", json!({}));
    assert_eq!((v["day"]["day"].clone(), v["day"]["sanity"].clone()), (json!(5), json!(96)));

    // Closed and opened again: both boards are where they were.
    d.e.stop();
    let again = Desk::engine(&d.dir, &d.pc);
    let v = again.call("minigame.open", json!({ "game": "arcana" })).unwrap();
    assert_eq!((v["path"]["at"].clone(), v["path"]["chests"].clone()), (json!(4), json!(["gold"])));
    let v = again.call("minigame.open", json!({ "game": "mistville" })).unwrap();
    assert_eq!(v["day"]["day"], 5);
    // A picture for later learning.
    d.blank();
    let k = again.call("minigame.keep", json!({ "game": "arcana" })).unwrap();
    assert!(std::path::Path::new(k["file"].as_str().unwrap()).exists());
    assert_eq!(k["many"], 1);
}
