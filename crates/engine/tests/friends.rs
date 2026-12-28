//! The Friends page between real engines, with the real server code running on this machine (needs Node, and
//! `npm install` in server/).

use hideout_core::fake::FakeGame;
use hideout_core::FE;
use hideout_engine::{clock, Config, Engine};
use hideout_sight::pretend::PretendPc;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;

const ABYSS: &str = "1091000";
const MIN: i64 = 60_000;

struct Board {
    url: String,
    node: Child,
}
impl Board {
    fn new() -> Board {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../server/board.js");
        let mut node = Command::new("node").arg(file).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().expect("node runs the friends server");
        let mut url = String::new();
        BufReader::new(node.stdout.take().unwrap()).read_line(&mut url).unwrap();
        assert!(url.starts_with("http"), "the friends server didn't start");
        Board { url: url.trim().into(), node }
    }
}
impl Drop for Board {
    fn drop(&mut self) {
        // It stops, with its database, when nobody talks to it anymore.
        drop(self.node.stdin.take());
        let _ = self.node.wait();
    }
}

struct Player {
    dir: tempfile::TempDir,
    log: PathBuf,
    game: FakeGame,
    e: Arc<Engine>,
}
impl Player {
    fn new(url: Option<&str>) -> Player {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("UE_game.log");
        let mut game = FakeGame::new(clock() - 60 * MIN);
        game.give(102, FE, 1000);
        game.log_state(true);
        game.login("X");
        game.town();
        game.sort_bag();
        let e = Player::engine(&dir, &log, url);
        Player { dir, log, game, e }
    }
    fn engine(dir: &tempfile::TempDir, log: &std::path::Path, url: Option<&str>) -> Arc<Engine> {
        let pc = PretendPc { log: Some(log.to_path_buf()), ..PretendPc::default() };
        Engine::new(Config { data: dir.path().join("data"), pc: Arc::new(pc), prices_url: None, friends_url: url.map(String::from), version: "test".into() }).unwrap()
    }
    fn reopen(&mut self, url: Option<&str>) {
        self.e.stop();
        self.e = Player::engine(&self.dir, &self.log, url);
    }
    /// Plays one map for each amount of Flame Elementium, up to now.
    fn play(&mut self, loot: &[i64]) {
        for (i, fe) in loot.iter().enumerate() {
            self.game.map(ABYSS, &format!("v{}-{i}", self.game.at));
            self.game.wait(3 * MIN);
            self.game.pick(&[(FE, *fe)]);
            self.game.town();
        }
        self.game.at = self.game.at.max(clock() - 1000);
        self.game.map(ABYSS, "last");
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.log).unwrap();
        f.write_all(self.game.take().as_bytes()).unwrap();
        while self.e.step() {}
        self.e.step();
    }
    /// Something happens in the game right now, and the app reads it.
    fn now(&mut self, what: impl FnOnce(&mut FakeGame)) {
        self.game.at = self.game.at.max(clock() - 1000);
        what(&mut self.game);
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.log).unwrap();
        f.write_all(self.game.take().as_bytes()).unwrap();
        while self.e.step() {}
        self.e.step();
    }
    /// What the app says something costs, and who saw it.
    fn price(&self, item: &str) -> Option<(f64, String, Option<String>)> {
        let row = &self.call("price.find", json!({ "text": item })).unwrap()[0];
        Some((row["each"].as_f64()?, row["from"].as_str()?.into(), row["who"].as_str().map(Into::into)))
    }
    fn call(&self, cmd: &str, args: Value) -> Result<Value, String> {
        self.e.call(cmd, args)
    }
    fn look(&self) -> Value {
        self.e.friends_sync(None).ok();
        self.call("friends", json!({})).unwrap()
    }
}
fn row<'a>(v: &'a Value, name: &str) -> &'a Value {
    v["members"].as_array().unwrap().iter().find(|m| m["name"] == name).unwrap_or_else(|| panic!("no {name} in {v}"))
}
fn tonight(m: &Value) -> &Value {
    m["cells"].as_array().unwrap().last().unwrap()
}

#[test]
fn two_friends_from_the_first_invite_to_leaving() {
    let board = Board::new();
    let (mut moose, tay) = (Player::new(Some(&board.url)), Player::new(Some(&board.url)));
    let v = moose.call("friends", json!({})).unwrap();
    assert_eq!((v["online"].as_bool(), v["group"].is_null()), (Some(true), true));
    moose.play(&[20, 30, 10, 20, 300, 20]);

    assert_eq!(moose.call("friends.start", json!({ "group": "The Hideout", "name": " " })), Err("Pick your name.".into()));
    let v = moose.call("friends.start", json!({ "group": "The Hideout", "name": "Moose" })).unwrap();
    assert_eq!((v["group"].as_str(), row(&v, "Moose")["me"].as_bool()), (Some("The Hideout"), Some(true)));
    let invite = v["invite"].as_str().unwrap().to_string();
    assert!(tay.call("friends.join", json!({ "invite": "AAAA-BBBB-CCCC", "name": "Tay" })).unwrap_err().contains("doesn\u{2019}t work"));
    let v = tay.call("friends.join", json!({ "invite": invite.to_lowercase(), "name": "Tay" })).unwrap();

    // Moose's night, as Tay sees it.
    let m = row(&v, "Moose");
    assert_eq!((m["me"].as_bool(), m["cells"].as_array().unwrap().len()), (Some(false), 7));
    assert_eq!(tonight(m)["fe"], json!(400.0));
    assert_eq!((tonight(m)["lucky"].as_str(), tonight(m)["luckyFe"].as_f64()), (Some("300 Flame Elementium"), Some(300.0)));
    assert_eq!(m["week"], json!(400.0));
    assert_eq!(v["lucky"][0]["name"], "Moose");
    assert_eq!(v["playing"][0]["map"], "Glacial Abyss");
    assert!(v["playing"][0]["perHour"].as_f64().unwrap() > 100.0);
    assert!(row(&v, "Tay")["week"].is_null(), "someone who hasn't played yet");

    // A second try to join while already in one.
    assert!(tay.call("friends.join", json!({ "invite": invite, "name": "Tay2" })).is_err());

    // Hiding.
    let v = moose.call("friends.hide", json!({ "on": true })).unwrap();
    assert_eq!(row(&v, "Moose")["hidden"], json!(true));
    let v = tay.look();
    assert_eq!((row(&v, "Moose")["hidden"].as_bool(), row(&v, "Moose")["week"].is_null(), v["playing"].as_array().unwrap().len(), v["lucky"].as_array().unwrap().len()), (Some(true), true, 0, 0));
    moose.look();
    assert!(row(&tay.look(), "Moose")["week"].is_null(), "looking doesn't show the numbers again");
    moose.call("friends.hide", json!({ "on": false })).unwrap();
    assert_eq!(row(&tay.look(), "Moose")["week"], json!(400.0));

    // Only the one who made it looks after the group.
    assert!(tay.call("friends.invite", json!({})).is_err());
    let v = moose.call("friends.invite", json!({})).unwrap();
    assert_ne!(v["invite"], json!(invite));

    // It's all still there after a restart, and without internet.
    moose.reopen(Some("http://127.0.0.1:9"));
    let v = moose.look();
    assert_eq!((v["group"].as_str(), v["error"].as_str()), (Some("The Hideout"), Some("Couldn't get online.")));
    assert_eq!(moose.call("friends.hide", json!({ "on": true })), Err("Couldn't get online.".into()), "never says it's hidden when it isn't");
    assert_eq!(row(&moose.look(), "Moose")["hidden"], json!(false));
    moose.reopen(Some(&board.url));

    // Taken out of the group.
    let id = row(&moose.look(), "Tay")["id"].as_str().unwrap().to_string();
    let v = moose.call("friends.remove", json!({ "id": id })).unwrap();
    assert_eq!(v["members"].as_array().unwrap().len(), 1);
    let v = tay.look();
    assert_eq!((v["group"].is_null(), v["gone"].as_bool()), (true, Some(true)));

    let v = moose.call("friends.leave", json!({})).unwrap();
    assert_eq!((v["group"].is_null(), v["gone"].as_bool()), (true, Some(false)));
    moose.reopen(Some(&board.url));
    assert!(moose.look()["group"].is_null());
}

/// On the first evening of a season nobody has prices. What one of you checks, all of you have.
#[test]
fn a_price_check_counts_for_the_whole_group() {
    const RESONANCE: i64 = 5028;
    let board = Board::new();
    let (mut moose, mut tay) = (Player::new(Some(&board.url)), Player::new(Some(&board.url)));
    let v = moose.call("friends.start", json!({ "group": "G", "name": "Moose" })).unwrap();
    assert_eq!(v["checks"], json!([]));
    tay.call("friends.join", json!({ "invite": v["invite"], "name": "Tay" })).unwrap();
    tay.now(|g| g.pick(&[(RESONANCE, 100)]));
    assert_eq!(tay.price("Netherrealm res"), None);

    moose.now(|g| g.search(RESONANCE, &[0.05, 0.06, 0.07]));
    let v = moose.look();
    let said = |v: &Value| v["checks"].as_array().unwrap().iter().map(|c| (c["name"].as_str().unwrap().to_string(), c["each"].as_f64().unwrap(), c["who"].as_str().unwrap().to_string(), c["me"] == true)).collect::<Vec<_>>();
    assert_eq!(said(&v), [("Netherrealm resonance".into(), 0.06, "Moose".into(), true)]);
    let v = tay.look();
    assert_eq!(said(&v), [("Netherrealm resonance".into(), 0.06, "Moose".into(), false)]);
    assert!((clock() - v["checks"][0]["at"].as_i64().unwrap()).abs() < 60_000);
    assert_eq!(tay.price("Netherrealm res"), Some((0.06, "friend".into(), Some("Moose".into()))));
    // It counts for what's in the bag, after the tax.
    let bag = tay.call("bag", json!({})).unwrap();
    assert!((bag["total"].as_f64().unwrap() - 1005.25).abs() < 1e-6, "{bag}");

    // The newest one counts, whoever did it.
    tay.now(|g| g.search(RESONANCE, &[0.08, 0.09, 0.1]));
    assert_eq!(tay.price("Netherrealm res"), Some((0.09, "own".into(), None)));
    tay.look();
    moose.look();
    assert_eq!(moose.price("Netherrealm res"), Some((0.09, "friend".into(), Some("Tay".into()))));

    // It's still there after a restart without internet.
    moose.reopen(Some("http://127.0.0.1:9"));
    moose.look();
    assert_eq!(moose.price("Netherrealm res"), Some((0.09, "friend".into(), Some("Tay".into()))));
    moose.reopen(Some(&board.url));

    // Who hides takes their checks along, and brings them back.
    tay.call("friends.hide", json!({ "on": true })).unwrap();
    moose.look();
    assert_eq!(moose.price("Netherrealm res"), Some((0.06, "own".into(), None)));
    tay.call("friends.hide", json!({ "on": false })).unwrap();
    moose.look();
    assert_eq!(moose.price("Netherrealm res").unwrap().1, "friend");

    // Another league has another auction house: nothing goes from one to the other, not even your own.
    moose.now(|g| {
        g.new_season();
        g.login("X");
        g.town();
    });
    assert_eq!(moose.price("Netherrealm res"), None);
    assert_eq!(moose.look()["checks"], json!([]));
    moose.now(|g| g.search(RESONANCE, &[7.0, 7.0, 7.0]));
    moose.look();
    tay.look();
    assert_eq!((moose.price("Netherrealm res").unwrap().0, tay.price("Netherrealm res").unwrap().0), (7.0, 0.09));
    tay.now(|g| {
        g.new_season();
        g.login("X");
        g.town();
    });
    tay.look();
    assert_eq!(tay.price("Netherrealm res"), Some((7.0, "friend".into(), Some("Moose".into()))));

    // Out of the group, only your own are left.
    tay.call("friends.leave", json!({})).unwrap();
    assert_eq!(tay.price("Netherrealm res"), None);
}

#[test]
fn sharing_a_build() {
    let board = Board::new();
    let (moose, tay) = (Player::new(Some(&board.url)), Player::new(Some(&board.url)));
    let v = moose.call("friends.start", json!({ "group": "G", "name": "Moose" })).unwrap();
    tay.call("friends.join", json!({ "invite": v["invite"], "name": "Tay" })).unwrap();

    // Your own gear, saved piece by piece.
    assert!(moose.call("friends.share", json!({ "from": "mine", "name": "Frost Spike" })).is_err(), "no gear saved yet");
    moose.call("piece.set", json!({ "to": "mine", "slot": "Gloves", "name": "Cold Hands", "lines": "+32% Evasion\n+20% Cold Damage" })).unwrap();
    assert_eq!(moose.call("friends", json!({})).unwrap()["mine"], json!(1));
    assert!(moose.call("friends.share", json!({ "from": "mine", "name": "" })).is_err());
    let v = moose.call("friends.share", json!({ "from": "mine", "name": "Frost Spike" })).unwrap();
    assert_eq!((v["builds"][0]["name"].as_str(), v["builds"][0]["mine"].as_bool()), (Some("Frost Spike"), Some(true)));

    // One you follow yourself.
    moose.call("build.new", json!({ "name": "Erosion Magus", "author": "Rosa" })).unwrap();
    let id = moose.call("builds", json!({})).unwrap()["current"]["id"].as_str().unwrap().to_string();
    assert!(moose.call("friends.share", json!({ "from": id, "name": "Erosion Magus" })).is_err(), "an empty build helps nobody");
    moose.call("piece.set", json!({ "slot": "Belt", "name": "Rope", "lines": "+6% Movement Speed" })).unwrap();
    moose.call("friends.share", json!({ "from": id, "name": "Erosion Magus" })).unwrap();

    let v = tay.look();
    let find = |v: &Value, n: &str| v["builds"].as_array().unwrap().iter().find(|b| b["name"] == n).cloned().unwrap();
    let (own, followed) = (find(&v, "Frost Spike"), find(&v, "Erosion Magus"));
    assert_eq!((own["who"].as_str(), own["mine"].as_bool()), (Some("Moose"), Some(false)));
    tay.call("friends.copy", json!({ "id": followed["id"] })).unwrap();
    let b = tay.call("builds", json!({})).unwrap()["current"].clone();
    assert_eq!((b["name"].as_str(), b["author"].as_str()), (Some("Erosion Magus"), Some("Rosa")));
    tay.call("friends.copy", json!({ "id": own["id"] })).unwrap();
    let b = tay.call("builds", json!({})).unwrap()["current"].clone();
    assert_eq!((b["name"].as_str(), b["author"].as_str(), b["pieces"][0]["slot"].as_str(), b["all"].as_i64()), (Some("Frost Spike"), Some("Moose"), Some("Gloves"), Some(2)));

    let v = moose.call("friends.unshare", json!({ "id": own["id"] })).unwrap();
    assert_eq!(v["builds"].as_array().unwrap().len(), 1);
    assert_eq!(tay.call("friends.copy", json!({ "id": own["id"] })), Err("That build isn\u{2019}t shared anymore.".into()));
}

#[test]
fn without_a_board() {
    let p = Player::new(None);
    let v = p.call("friends", json!({})).unwrap();
    assert_eq!((v["online"].as_bool(), v["group"].is_null()), (Some(false), true));
    assert_eq!(p.call("friends.start", json!({ "group": "G", "name": "N" })), Err("The friends board isn't online yet.".into()));
}

/// Someone could change their app and send anything. It must stay harmless in the others' apps.
#[test]
fn a_shared_build_with_odd_things_in_it() {
    let board = Board::new();
    let (moose, tay) = (Player::new(Some(&board.url)), Player::new(Some(&board.url)));
    let v = moose.call("friends.start", json!({ "group": "G", "name": "Moose" })).unwrap();
    tay.call("friends.join", json!({ "invite": v["invite"], "name": "Tay" })).unwrap();
    let key = moose.e.friends_key().unwrap();
    let lines: Vec<String> = (0..500).map(|i| format!("line {i} {}", "x".repeat(300))).collect();
    let body = json!({ "name": "Trap", "data": {
        "id": "../../x", "name": "ignored", "link": "javascript:alert(1)", "made": 5, "ticks": [["Gloves", "a", true]],
        "pieces": [["Gloves", { "name": "G", "lines": lines, "picture": "p1" }], ["Belt", { "lines": ["\u{0000}+1\n+2"] }]],
    } });
    let mut r = ureq::post(format!("{}/builds", board.url)).header("authorization", format!("Bearer {key}")).send(body.to_string()).unwrap();
    let id = serde_json::from_str::<Value>(&r.body_mut().read_to_string().unwrap()).unwrap()["members"][0]["builds"][0]["id"].clone();
    tay.call("friends.copy", json!({ "id": id })).unwrap();
    let b = tay.call("builds", json!({})).unwrap()["current"].clone();
    assert_eq!((b["name"].as_str(), b["link"].as_str(), b["author"].as_str()), (Some("Trap"), Some(""), Some("Moose")));
    assert!(b["id"].as_str().unwrap().starts_with('b'));
    let gloves = b["pieces"].as_array().unwrap().iter().find(|p| p["slot"] == "Gloves").unwrap();
    assert!(gloves["picture"].is_null() && gloves["lines"].as_array().unwrap().len() <= 24);
    assert!(gloves["lines"][0]["text"].as_str().unwrap().chars().count() <= 200);
    let belt = b["pieces"].as_array().unwrap().iter().find(|p| p["slot"] == "Belt").unwrap();
    assert_eq!(belt["lines"][0]["text"], "+1 +2");
}

#[test]
fn the_maps_you_run_add_up_with_your_friends() {
    let b = Board::new();
    let (mut moose, mut tay) = (Player::new(Some(&b.url)), Player::new(Some(&b.url)));
    moose.play(&[5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5]);
    tay.play(&[3, 3, 3, 3, 3, 3, 3, 3, 3, 3]);
    let maps = |p: &Player| p.e.call("maps", json!({})).unwrap();
    assert!(maps(&moose)["all"].is_null());
    moose.e.call("friends.start", json!({ "group": "The Hideout", "name": "Moose" })).unwrap();
    let invite = moose.e.call("friends", json!({})).unwrap()["invite"].clone();
    tay.e.call("friends.join", json!({ "invite": invite, "name": "Tay" })).unwrap();
    moose.e.friends_sync(None).unwrap();
    let v = maps(&moose);
    assert_eq!((&v["mine"][0]["maps"], &v["mine"][0]["enough"]), (&json!(12), &json!(false)));
    let all = &v["all"][0];
    assert_eq!((&all["maps"], &all["enough"], &all["who"]), (&json!(22), &json!(true), &json!(["you", "Tay"])), "{v}");
    assert!((all["perMap"].as_f64().unwrap() - 90.0 / 22.0).abs() < 0.01, "{all}");
    // Hiding takes them back.
    tay.e.call("friends.hide", json!({ "on": true })).unwrap();
    moose.e.friends_sync(None).unwrap();
    assert_eq!(maps(&moose)["all"][0]["maps"], 12);
    tay.e.call("friends.hide", json!({ "on": false })).unwrap();
    moose.e.friends_sync(None).unwrap();
    assert_eq!(maps(&moose)["all"][0]["maps"], 22, "and showing gives them again");
}
