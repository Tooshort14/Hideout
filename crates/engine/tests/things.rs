//! The real pictures of things, off your own bag on the screen.

use hideout_core::fake::FakeGame;
use hideout_core::FE;
use hideout_engine::{clock, Config, Engine};
use hideout_sight::pretend::{bag, color_of, PretendPc};
use hideout_sight::Frame;
use serde_json::{json, Value};
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What's in the bag, after Flame Sand: Hideout leaves that out, but it has a place like everything.
const BAG: [(i64, i64); 11] = [(FE, 2263), (5028, 2729), (5011, 97), (200029, 209), (200028, 305), (5140, 136), (5201, 873), (5210, 49), (5220, 18), (5144, 10), (5311, 3)];

struct Desk {
    dir: tempfile::TempDir,
    game: FakeGame,
    pc: Arc<PretendPc>,
}

impl Desk {
    fn new() -> Desk {
        let dir = tempfile::tempdir().unwrap();
        let mut game = FakeGame::new(clock() - 60_000);
        game.give(102, 100200, 8764);
        BAG.iter().for_each(|(item, n)| game.give(102, *item, *n));
        game.log_state(true);
        game.login("Riley");
        game.town();
        game.sort_bag();
        let pc = Arc::new(PretendPc { log: Some(dir.path().join("UE_game.log")), ..PretendPc::default() });
        Desk { dir, game, pc }
    }

    fn open(&self) -> Arc<Engine> {
        let e = Engine::new(Config { data: self.dir.path().join("data"), pc: self.pc.clone(), prices_url: None, friends_url: None, version: "test".into() }).unwrap();
        e.start();
        e
    }

    fn write(&mut self) {
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.path().join("UE_game.log")).unwrap();
        f.write_all(self.game.take().as_bytes()).unwrap();
    }

    fn the_bag(&self, w: usize, h: usize) -> Frame {
        let places: Vec<(i32, i64)> = self.game.places(102).iter().map(|(slot, _, n)| (*slot, *n)).collect();
        bag(w, h, &places, 0.0)
    }

    fn place_of(&self, item: i64) -> i32 {
        self.game.places(102).iter().find(|p| p.1 == item).unwrap().0
    }
}

fn things(e: &Engine) -> Value {
    e.call("things", json!({})).unwrap()
}

fn within(secs: u64, test: impl Fn() -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < until {
        if test() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn picture(v: &Value) -> Frame {
    use base64::Engine as _;
    let text = v["src"].as_str().unwrap().strip_prefix("data:image/png;base64,").unwrap();
    Frame::from_png(&base64::engine::general_purpose::STANDARD.decode(text).unwrap()).unwrap()
}

#[test]
fn opening_the_bag_brings_the_real_pictures() {
    let mut d = Desk::new();
    d.pc.show(Some(d.the_bag(1920, 1080)));
    d.write();
    let e = d.open();
    // The bag is on the screen, but the game doesn't say that it's open.
    std::thread::sleep(Duration::from_millis(1800));
    assert_eq!(things(&e), json!({}));
    d.game.view("PCBag", true);
    d.write();
    assert!(within(10, || things(&e).as_object().unwrap().len() == BAG.len()), "{:?}", things(&e).as_object().unwrap().keys());
    let all = things(&e);
    for (item, _) in BAG {
        let p = picture(&all[item.to_string()]);
        assert_eq!(p.px(p.w / 2, p.h / 2), color_of(d.place_of(item)), "{item}");
        assert!(all[item.to_string()]["color"].as_str().unwrap().starts_with("rgb("));
    }
    // One alone, for the windows over the game.
    let one = e.call("things", json!({ "id": FE })).unwrap();
    assert_eq!(one.as_object().unwrap().keys().collect::<Vec<_>>(), [&FE.to_string()]);
    // They're still there the next time, also without the game.
    e.stop();
    drop(e);
    d.pc.show(None);
    assert_eq!(things(&d.open()), all);
}

#[test]
fn a_bigger_picture_takes_the_place_of_a_smaller_one() {
    let mut d = Desk::new();
    d.pc.show(Some(d.the_bag(1280, 720)));
    d.game.view("PCBag", true);
    d.write();
    let e = d.open();
    let wide = || things(&e).get(FE.to_string()).map_or(0, |v| picture(v).w);
    assert!(within(10, || wide() > 0));
    let small = wide();
    d.pc.show(Some(d.the_bag(2560, 1440)));
    assert!(within(10, || wide() > small + 10), "{small}, {}", wide());
    let big = wide();
    d.pc.show(Some(d.the_bag(1280, 720)));
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(wide(), big, "and never the other way around");
}

#[test]
fn the_thing_under_the_mouse_waits() {
    let mut d = Desk::new();
    let f = d.the_bag(1920, 1080);
    let at = hideout_sight::bag::cards(&f).iter().find(|c| c.row == 0 && c.col == 1).unwrap().at.middle();
    let first = d.game.places(102).iter().find(|p| p.0 == 1).unwrap().1.to_string();
    d.pc.point(Some(at));
    d.pc.show(Some(f));
    d.game.view("PCBag", true);
    d.write();
    let e = d.open();
    assert!(within(10, || things(&e).as_object().unwrap().len() == BAG.len() - 1));
    assert!(things(&e).get(&first).is_none());
    // Nothing else changes when the mouse goes away.
    d.pc.point(None);
    assert!(within(5, || things(&e).get(&first).is_some()));
}

#[test]
fn switched_off_it_doesnt_look() {
    let mut d = Desk::new();
    d.write();
    let e = d.open();
    assert_eq!(e.call("settings", json!({})).unwrap()["pictures"], true);
    e.call("settings.set", json!({ "pictures": false })).unwrap();
    d.pc.show(Some(d.the_bag(1920, 1080)));
    d.game.view("PCBag", true);
    d.write();
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(things(&e), json!({}));
    e.call("settings.set", json!({ "pictures": true })).unwrap();
    assert!(within(10, || !things(&e).as_object().unwrap().is_empty()));
}

#[test]
fn a_bag_it_doesnt_know_gives_no_pictures() {
    let mut d = Desk::new();
    // On the screen are other numbers than the log told of.
    let other: Vec<(i32, i64)> = (0..12).map(|i| (i, [1, 22, 333, 4444][i as usize % 4])).collect();
    d.pc.show(Some(bag(1920, 1080, &other, 0.0)));
    d.game.view("PCBag", true);
    d.write();
    let e = d.open();
    std::thread::sleep(Duration::from_millis(3000));
    assert_eq!(things(&e), json!({}));
}

#[test]
fn a_wrong_picture_doesnt_stay() {
    let mut d = Desk::new();
    let f = d.the_bag(1920, 1080);
    d.pc.show(Some(f.clone()));
    // The log puts these two the other way around than the screen does. Their numbers are as long.
    let (a, b) = (d.place_of(200029), d.place_of(200028));
    d.game.trade_places(102, a, b);
    d.game.sort_bag();
    d.game.view("PCBag", true);
    d.write();
    let e = d.open();
    let color = || things(&e).get("200029").map(|v| { let p = picture(v); p.px(p.w / 2, p.h / 2) });
    assert!(within(10, || color() == Some(color_of(b))));
    d.game.trade_places(102, a, b);
    d.game.sort_bag();
    d.write();
    d.pc.show(None);
    std::thread::sleep(Duration::from_millis(1200));
    d.game.view("PCBag", false);
    d.write();
    std::thread::sleep(Duration::from_millis(1200));
    d.pc.show(Some(f));
    d.game.view("PCBag", true);
    d.write();
    assert!(within(10, || color() == Some(color_of(a))), "{:?}", color());
}

/// 0.4.1 left a few bright marks of the card next to some things.
#[test]
fn pictures_of_an_older_version_are_taken_again() {
    let mut d = Desk::new();
    d.pc.show(Some(d.the_bag(1920, 1080)));
    d.game.view("PCBag", true);
    d.write();
    let e = d.open();
    assert!(within(10, || things(&e).as_object().unwrap().len() == BAG.len()));
    e.stop();
    drop(e);
    let mut p = picture(&things(&d.open())[FE.to_string()]);
    let (wide, spot) = (p.w, (p.w * p.h - 3) * 4);
    p.rgba[spot..spot + 4].copy_from_slice(&[200, 110, 20, 255]);
    let store = hideout_core::store::Store::open(&d.dir.path().join("data/hideout.db")).unwrap();
    store.save_picture(&format!("thing-{FE}"), &p.to_png().unwrap()).unwrap();
    store.keep("things", &json!({ FE.to_string(): { "wide": wide, "behind": [1, 2, 3] } })).unwrap();
    drop(store);
    let e = d.open();
    assert!(within(10, || picture(&things(&e)[FE.to_string()]).rgba[spot + 3] == 0));
}
