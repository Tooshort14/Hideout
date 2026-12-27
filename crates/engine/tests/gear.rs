//! From a picture of the game to a saved piece of gear. The pictures and the game's list aren't part of Hideout: the
//! tests that need them do nothing without them.
#![cfg(not(windows))]

use hideout_core::fake::FakeGame;
use hideout_core::log::WornPiece;
use hideout_engine::{clock, Config, Engine};
use hideout_sight::pretend::PretendPc;
use hideout_sight::{Frame, Rect, TextLine};
use serde_json::{json, Value};
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const HELMET: &str = "../../samples/pictures/box-helmet-3440.png";
const LIST: &str = "../../samples/ingame/HelpManualV2AffixData";

fn desk(dir: &tempfile::TempDir) -> (Arc<Engine>, Arc<PretendPc>) {
    let game = dir.path().join("UE_game");
    let (logs, list) = (game.join("TorchLight/Saved/Logs"), game.join("Local/CommonCache"));
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::create_dir_all(&list).unwrap();
    let _ = std::fs::copy(LIST, list.join("HelpManualV2AffixData"));
    let pc = Arc::new(PretendPc { log: Some(logs.join("UE_game.log")), ..PretendPc::default() });
    let e = Engine::new(Config { data: dir.path().join("data"), pc: pc.clone(), prices_url: None, friends_url: None, version: "test".into() }).unwrap();
    e.start();
    (e, pc)
}

#[test]
fn a_piece_off_the_real_screen() {
    let (Ok(png), true) = (std::fs::read(HELMET), std::path::Path::new(LIST).exists()) else { return };
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    // The whole screen of a wide monitor, with the box where it was, and the pointer on the piece.
    pc.show(Some(Frame::from_png(&png).unwrap().on(3440, 1440, (400, 200))));
    *pc.pointer.lock().unwrap() = Some((400 + 115, 200 + 410));
    let said = e.call("piece.save", json!({})).unwrap();
    assert_eq!(said["say"], "Saved your helmet, 7 lines");
    assert_eq!((&said["name"], &said["sure"]), (&json!("Long Night Sorcerer's Mask"), &Value::Bool(true)));
    let lines = ["+5% Max Elemental Resistance", "+24% Sealed Mana Compensation", "+385 gear Energy Shield", "+75% gear Energy Shield", "+11 Support Skill Level", "+30% Fire Resistance", "+34% Lightning Resistance"];
    let mine = e.call("builds", json!({})).unwrap()["mine"].clone();
    assert_eq!(mine, json!([{ "slot": "Helmet", "name": "Long Night Sorcerer's Mask", "kind": "INT Helmet", "lines": lines }]));
    // What was read goes in the report, for when it goes wrong on somebody's PC.
    let report = |e: &Engine| e.call("report", json!({})).unwrap().as_str().unwrap().to_string();
    let r = report(&e);
    assert!(r.contains("Last item box: 280x509 at 970, 530") && r.contains("| Mask- Priceless") && r.contains("+75% gear Energy Shield"), "{r}");
    pc.show(Some(Frame::new(3440, 1440)));
    assert!(e.call("piece.save", json!({})).unwrap_err().starts_with("No item box found."));
    assert!(report(&e).contains("Last item box: none found on 3440x1440, pointer at 515, 610"), "{}", report(&e));
    assert_eq!(e.call("piece.remove", json!({ "to": "mine", "slot": "Helmet" })).unwrap()["mine"], json!([]));
}

#[test]
fn saving_their_gear_goes_on_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let saving = |e: &Engine| e.call("builds", json!({})).unwrap()["saving"].clone();
    let (e, _) = desk(&dir);
    e.call("build.new", json!({ "name": "Speedmaxxing", "author": "fried" })).unwrap();
    assert_eq!(saving(&e), true);
    e.stop();
    drop(e);
    let (e, _) = desk(&dir);
    assert_eq!(saving(&e), true, "an update or a restart in the middle changes nothing");
    e.call("build.saving", json!({ "on": false })).unwrap();
    e.stop();
    drop(e);
    let (e, _) = desk(&dir);
    assert_eq!(saving(&e), false);
}

/// What Windows' own reader made of a box on a real PC.
fn part(name: &str) -> &'static str {
    let all = include_str!("../../core/tests/boxes.txt");
    all.split("== ").find_map(|p| p.strip_prefix(name)?.strip_prefix('\n')).unwrap()
}

/// A box of the game on a real PC, with the pointer on its piece, and what Windows' own reader made of it there.
fn show(pc: &PretendPc, picture: &str, read_as: &str, (x, y): (i32, i32)) -> bool {
    let Ok(png) = std::fs::read(format!("../../samples/ingame/boxes/seen/{picture}.png")) else { return false };
    let long = match picture { "f1-helmet" => 507.0, "f3-neck" => 493.0, _ => 531.0 } / 280.0;
    pc.read_box_as(part(read_as), long);
    pc.show(Some(Frame::from_png(&png).unwrap()));
    pc.point(Some((x, y)));
    true
}

const POINT: [(&str, &str, (i32, i32)); 12] = [
    ("f1-helmet", "helmet", (490, 380)),
    ("f2-chest", "chest", (970, 380)),
    ("f3-neck", "necklace", (490, 250)),
    ("f4-gloves", "gloves", (970, 250)),
    ("f5-belt", "belt", (490, 310)),
    ("f6-boots", "boots", (970, 310)),
    ("f7-ringL", "ring L", (490, 410)),
    ("f8-ringR", "ring R", (970, 410)),
    ("f10-swordS", "sword S", (970, 410)),
    ("f9p0", "sword M p0", (820, 280)),
    ("f9p1", "sword M p1", (820, 280)),
    ("f9p2", "sword M p2", (820, 280)),
];

fn current(e: &Engine) -> Value {
    e.call("builds", json!({})).unwrap()["current"].clone()
}

fn lines(e: &Engine, slot: &str) -> Vec<String> {
    let b = current(e);
    let p = b["pieces"].as_array().unwrap().iter().find(|p| p["slot"] == slot).unwrap_or_else(|| panic!("no {slot} in {b}"));
    p["lines"].as_array().unwrap().iter().map(|l| l["text"].as_str().unwrap().to_string()).collect()
}

const SWORD: [&str; 10] = [
    "+6% Elemental and Erosion Resistance Penetration", "+8% Life Regain and Energy Shield Regain", "+80% Gear Physical Damage", "-20% Attack Critical Strike Rating for this gear", "+4 to Attack Skill Level",
    "+124% Melee Damage", "+130% Gear Physical Damage", "Shadow Quantity +2", "+14% additional Shadow Damage", "+62% Attack Critical Strike Rating for this gear",
];

#[test]
fn every_piece_of_their_build_goes_where_it_belongs() {
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    e.call("build.new", json!({ "name": "Speedmaxxing", "author": "Yazuki" })).unwrap();
    let mut said = Vec::new();
    for (picture, read_as, at) in POINT {
        if !show(&pc, picture, read_as, at) {
            return;
        }
        said.push(e.call("piece.save", json!({})).unwrap()["say"].as_str().unwrap().to_string());
    }
    assert_eq!(
        said,
        [
            "Saved their helmet, 7 lines. 1 of 10",
            "Saved their chest, 7 lines. 2 of 10",
            "Saved their amulet, 4 lines. 3 of 10",
            "Saved their gloves, 8 lines so far. There's more: click the piece, scroll down and press again",
            "Saved their belt, 4 lines so far. There's more: click the piece, scroll down and press again",
            "Saved their boots, 4 lines. 6 of 10",
            "Saved their ring 1, 7 lines. 7 of 10",
            "Saved their ring 2, 6 lines so far. There's more: click the piece, scroll down and press again",
            "Saved their off hand, 5 lines so far. There's more: click the piece, scroll down and press again",
            "Saved their weapon, 5 lines so far. There's more: click the piece, scroll down and press again",
            "Their weapon has 8 lines so far. Scroll further down and press again",
            "Their weapon is complete: 11 lines. 10 of 10",
        ]
    );
    let b = current(&e);
    let names: Vec<(&str, &str)> = b["pieces"].as_array().unwrap().iter().map(|p| (p["slot"].as_str().unwrap(), p["name"].as_str().unwrap())).collect();
    for want in [("Helmet", "Long Night Sorcerer's Mask"), ("Chest", "Vorax Limb: Chest"), ("Amulet", "Broken Sun Ring"), ("Gloves", "Demons' Touch"), ("Belt", "Eternity"), ("Boots", "Lone Walker's Boots"), ("Ring 1", "Myriad Radiance Ward Ring"), ("Ring 2", "Myriad Radiance Ward Ring"), ("Weapon", "Shadowless Swordsman's Blade"), ("Off hand", "Shadowless Swordsman's Blade")] {
        assert!(names.contains(&want), "{want:?} in {names:?}");
    }
    assert_eq!(lines(&e, "Ring 1")[1], "+71 Dexterity");
    assert_eq!(lines(&e, "Ring 2")[1], "+24% Elemental and Erosion Resistance Penetration");
    // Three looks at one long box, put together. Looking at the top again takes nothing away.
    assert_eq!(lines(&e, "Weapon")[..10], SWORD);
    assert_eq!(lines(&e, "Weapon")[10..], ["+39% gear Attack Speed"]);
    show(&pc, "f9p0", "sword M p0", (820, 280));
    assert_eq!(e.call("piece.save", json!({})).unwrap()["say"], "Their weapon was saved already: 11 lines. 10 of 10");
    assert_eq!(lines(&e, "Weapon").len(), 11);
    // One picture of all of it, not only of what fitted on the screen.
    let sword = current(&e)["pieces"].as_array().unwrap().iter().find(|p| p["slot"] == "Weapon").unwrap()["picture"].clone();
    let png = e.call("picture", json!({ "id": sword })).unwrap().as_str().unwrap().strip_prefix("data:image/png;base64,").unwrap().to_string();
    let high = Frame::from_png(&base64::Engine::decode(&base64::engine::general_purpose::STANDARD, png).unwrap()).unwrap().h;
    assert!((720..800).contains(&high), "{high}");
    let part: Vec<&str> = b["pieces"].as_array().unwrap().iter().filter(|p| p["part"] == true).map(|p| p["slot"].as_str().unwrap()).collect();
    assert_eq!(part.len(), 4, "{part:?} aren't all there yet");
    assert_eq!(e.call("builds", json!({})).unwrap()["saving"], true, "so it goes on");
}

/// A part of the box that doesn't touch what's there already would leave a hole nobody sees.
#[test]
fn scrolled_too_far_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    e.call("build.new", json!({ "name": "Speedmaxxing" })).unwrap();
    if !show(&pc, "f9p2", "sword M p2", (820, 280)) {
        return;
    }
    e.call("piece.set", json!({ "slot": "Weapon", "lines": SWORD[..3].join("\n") })).unwrap();
    e.call("piece.set", json!({ "slot": "Weapon", "name": "Shadowless Swordsman's Blade", "kind": "One-Handed Sword", "lines": SWORD[..3].join("\n") })).unwrap();
    let no = e.call("piece.save", json!({})).unwrap_err();
    assert_eq!(no, "Some lines in between are missing. Scroll back up a bit and press again.");
    assert_eq!(lines(&e, "Weapon").len(), 3, "nothing changed");
    show(&pc, "f9p0", "sword M p0", (820, 280));
    e.call("piece.save", json!({})).unwrap();
    show(&pc, "f9p1", "sword M p1", (820, 280));
    e.call("piece.save", json!({})).unwrap();
    show(&pc, "f9p2", "sword M p2", (820, 280));
    assert_eq!(e.call("piece.save", json!({})).unwrap()["say"], "Their weapon is complete: 11 lines. 1 of 10");
}

/// The end of a box can look like it starts there. What was read above it stays.
#[test]
fn a_box_scrolled_to_its_end() {
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    e.call("build.new", json!({ "name": "Speedmaxxing" })).unwrap();
    if !show(&pc, "f4p0", "gloves", (520, 400)) {
        return;
    }
    let save = || e.call("piece.save", json!({})).unwrap()["say"].as_str().unwrap().to_string();
    assert_eq!(save(), "Saved their gloves, 8 lines so far. There's more: click the piece, scroll down and press again");
    let odd = part("gloves p1").replace("\u{2022} ", "");
    show(&pc, "f4p1", "gloves p1", (520, 400));
    assert_eq!(save(), "Their gloves are complete: 10 lines. 1 of 10");
    let all = ["+40% Gear Armor", "+57% damage", "+14% Attack Speed", "+15% Cast Speed", "+207 Max Life", "+27% additional Base Damage for Off-Hand Weapons", "-20% Attack Speed", "+38% Critical Strike Rating for the Main-Hand Weapon", "Conspire", "+17% additional Base Damage for Off-Hand Weapons"];
    assert_eq!(lines(&e, "Gloves"), all);
    assert_eq!(save(), "Their gloves were saved already: 10 lines. 1 of 10");
    // Read so that its first line looks like what every pair of gloves has.
    pc.read_box_as(&odd, 531.0 / 280.0);
    assert_eq!(save(), "Their gloves were saved already: 10 lines. 1 of 10");
    assert_eq!(lines(&e, "Gloves"), all);
    // The same with the first look at them.
    e.call("piece.remove", json!({ "slot": "Gloves" })).unwrap();
    show(&pc, "f4p0", "gloves", (520, 400));
    save();
    show(&pc, "f4p1", "gloves p1", (520, 400));
    pc.read_box_as(&odd, 531.0 / 280.0);
    assert_eq!(save(), "Their gloves are complete: 10 lines. 1 of 10");
    assert_eq!(lines(&e, "Gloves"), all);
}

/// Yours changes while you craft: a line that went is gone here too, also when it was the first one.
#[test]
fn a_line_you_crafted_away() {
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    if !show(&pc, "f1-helmet", "helmet", (490, 380)) {
        return;
    }
    let save = || e.call("piece.save", json!({})).unwrap()["say"].as_str().unwrap().to_string();
    assert_eq!(save(), "Saved your helmet, 7 lines");
    let without: String = part("helmet").lines().filter(|l| !l.contains("+5% Max Elemental Resistance")).map(|l| format!("{l}\n")).collect();
    pc.read_box_as(&without, 507.0 / 280.0);
    assert_eq!(save(), "Saved your helmet, 6 lines");
    assert_eq!(mine(&e)[0].2[0], "+24% Sealed Mana Compensation");
}

/// While you craft, the crafting window follows the piece in the crafter: which of theirs it's for, and what's on it by now.
#[test]
fn the_crafting_window_follows_the_piece_in_the_crafter() {
    let Ok(png) = std::fs::read("../../samples/ingame/crafter/axe.png") else { return };
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    // Read off the real picture.
    *pc.reader.lock().unwrap() = None;
    let mut g = FakeGame::new(clock());
    g.log_state(true);
    g.login("Riley");
    g.town();
    write(&dir, &mut g);
    e.call("build.new", json!({ "name": "Speedmaxxing" })).unwrap();
    e.call("piece.set", json!({ "slot": "Helmet", "name": "Long Night Sorcerer's Mask", "lines": "+30% Fire Resistance" })).unwrap();
    e.call("piece.set", json!({ "slot": "Weapon", "name": "Shadowless Swordsman's Blade", "kind": "One-Handed Sword", "lines": "+13% Physical Damage\n+124% Melee Damage" })).unwrap();
    e.call("piece.set", json!({ "to": "mine", "slot": "Weapon", "name": "My Sword", "lines": "+124% Melee Damage" })).unwrap();
    e.call("craft.slot", json!({ "slot": "Helmet" })).unwrap();
    e.call("build.saving", json!({ "on": false })).unwrap();
    let craft = |e: &Engine| e.call("craft", json!({})).unwrap();
    let done = |c: &Value| c["piece"]["lines"].as_array().unwrap().iter().filter(|l| l["done"] == true).map(|l| l["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let crafter = Frame::from_png(&png).unwrap();
    pc.show(Some(crafter.clone()));
    g.view("ForgeV2", true);
    write(&dir, &mut g);
    until("the axe in the crafter turns it to their weapon", || craft(&e)["slot"] == "Weapon");
    let c = craft(&e);
    assert_eq!((&c["shown"], &c["piece"]["name"], done(&c)), (&json!(true), &json!("Shadowless Swordsman's Blade"), vec!["+13% Physical Damage".to_string()]), "what's on the axe counts, not what's on your sword");
    // What was read goes in the report, for when it goes wrong on somebody's PC.
    let r = e.call("report", json!({})).unwrap().as_str().unwrap().to_string();
    assert!(r.contains("Last look at the crafter: 3440x1440, a One-Handed Axe") && r.contains("| Suffix (1/2)"), "{r}");
    // Another one of theirs can be picked by hand, and stays while the same piece is in there.
    e.call("craft.slot", json!({ "slot": "Helmet" })).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(craft(&e)["slot"], "Helmet");
    e.call("craft.slot", json!({ "slot": "Weapon" })).unwrap();
    // You take it out: your own sword counts again.
    pc.show(Some(Frame::new(3440, 1440)));
    until("nothing in the crafter", || done(&craft(&e)) == ["+124% Melee Damage"]);
    pc.show(Some(crafter));
    until("and back in", || done(&craft(&e)) == ["+13% Physical Damage"]);
    // Outside the crafter it's about what you wear.
    g.view("ForgeV2", false);
    write(&dir, &mut g);
    until("the crafter is closed", || craft(&e)["shown"] == false);
    assert_eq!(done(&craft(&e)), ["+124% Melee Damage"]);
    assert_eq!(mine(&e).len(), 1, "what's in the crafter isn't something you wear");
}

/// Writes what the pretend game says to its log.
fn write(dir: &tempfile::TempDir, g: &mut FakeGame) {
    let log = dir.path().join("UE_game/TorchLight/Saved/Logs/UE_game.log");
    std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap().write_all(g.take().as_bytes()).unwrap();
}

fn until(what: &str, mut f: impl FnMut() -> bool) {
    let start = Instant::now();
    while !f() {
        assert!(start.elapsed() < Duration::from_secs(20), "{what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn hear(e: &Engine) -> Arc<Mutex<Vec<String>>> {
    let said = Arc::new(Mutex::new(Vec::new()));
    let to = said.clone();
    e.listen(move |topic, v| {
        if topic == "say" {
            to.lock().unwrap().push(v["text"].as_str().unwrap_or_default().to_string());
        }
    });
    said
}

#[test]
fn pointing_at_their_pieces_is_enough() {
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    let said = hear(&e);
    let mut g = FakeGame::new(clock());
    g.log_state(true);
    g.login("Riley");
    g.town();
    write(&dir, &mut g);
    e.call("build.new", json!({ "name": "Speedmaxxing" })).unwrap();
    if !show(&pc, "f1-helmet", "helmet", (490, 380)) {
        return;
    }
    std::thread::sleep(Duration::from_millis(2500));
    assert!(said.lock().unwrap().is_empty(), "not while no build is open in the game: {said:?}");
    g.view("BDReference", true);
    write(&dir, &mut g);
    let heard = |n: usize| { let said = said.clone(); move || said.lock().unwrap().len() >= n };
    until("the helmet saves itself", heard(1));
    show(&pc, "f7-ringL", "ring L", (490, 410));
    until("then the ring", heard(2));
    show(&pc, "f9p0", "sword M p0", (820, 280));
    until("the start of the sword", heard(3));
    show(&pc, "f9p1", "sword M p1", (820, 280));
    until("its middle", heard(4));
    show(&pc, "f9p2", "sword M p2", (820, 280));
    until("and its end", heard(5));
    // The same boxes again say nothing.
    show(&pc, "f1-helmet", "helmet", (490, 380));
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(
        *said.lock().unwrap(),
        ["Saved their helmet, 7 lines. 1 of 10", "Saved their ring 1, 7 lines. 2 of 10", "Saved their weapon, 5 lines so far. There's more: click the piece and scroll down", "Their weapon has 8 lines so far. Scroll further down", "Their weapon is complete: 11 lines. 3 of 10"]
    );
    assert_eq!(lines(&e, "Weapon").len(), 11);
    // Another build's helmet never takes the place of this one by itself.
    e.call("piece.set", json!({ "slot": "Helmet", "name": "Another Mask", "lines": "+1 Life" })).unwrap();
    show(&pc, "f3-neck", "necklace", (490, 250));
    until("a place that's still free is filled", heard(6));
    show(&pc, "f1-helmet", "helmet", (490, 380));
    until("it says why nothing is saved", heard(7));
    assert_eq!(said.lock().unwrap()[6], "This build has another helmet: Another Mask. Press Ctrl + Alt + S to put this one there");
    assert_eq!(lines(&e, "Helmet"), ["+1 Life"]);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(said.lock().unwrap().len(), 7, "once is enough");
    e.call("piece.save", json!({})).unwrap();
    assert_eq!(lines(&e, "Helmet").len(), 7, "with the keys it does");
    // Done with it: nothing saves itself anymore.
    e.call("build.saving", json!({ "on": false })).unwrap();
    let n = said.lock().unwrap().len();
    show(&pc, "f5-belt", "belt", (490, 310));
    std::thread::sleep(Duration::from_millis(2500));
    assert_eq!(said.lock().unwrap().len(), n);
}

#[test]
fn somebodys_gear_never_becomes_yours() {
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    let mut g = FakeGame::new(clock());
    g.log_state(true);
    g.login("Riley");
    g.town();
    g.view("ViewPlayerBDReference", true);
    write(&dir, &mut g);
    if !show(&pc, "f8-ringR", "ring R", (970, 410)) {
        return;
    }
    std::thread::sleep(Duration::from_millis(800));
    // No build yet: it starts one.
    assert_eq!(e.call("piece.save", json!({})).unwrap()["say"], "Saved their ring 2, 6 lines so far. There's more: click the piece, scroll down and press again");
    let all = e.call("builds", json!({})).unwrap();
    assert_eq!((&all["current"]["name"], &all["saving"], &all["mine"]), (&json!("Build from the game"), &json!(true), &json!([])));
    // One you were done with isn't written over by another one.
    e.call("piece.set", json!({ "slot": "Ring 2", "name": "Sun Ring", "lines": "+1 Life" })).unwrap();
    e.call("build.saving", json!({ "on": false })).unwrap();
    assert_eq!(e.call("piece.save", json!({})).unwrap_err(), "Another build? On the Builds page, press Copy another build first.");
    assert_eq!(lines(&e, "Ring 2"), ["+1 Life"]);
    // Back in your own bag it's yours again.
    g.view("ViewPlayerBDReference", false);
    g.view("PCBag", true);
    write(&dir, &mut g);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(e.call("piece.save", json!({})).unwrap()["say"], "Saved your ring 2, 6 lines so far. There's more: click the piece, scroll down and press again");
    assert_eq!(e.call("builds", json!({})).unwrap()["mine"][0]["slot"], "Ring 2");
    // Also when the connection is lost with their build open: nothing says that it closes.
    e.call("piece.remove", json!({ "slot": "Ring 2", "to": "mine" })).unwrap();
    g.view("PCBag", false);
    g.view("ViewPlayerBDReference", true);
    g.login("Riley");
    g.town();
    g.view("PCBag", true);
    write(&dir, &mut g);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(e.call("piece.save", json!({})).unwrap()["slot"], "Ring 2");
    assert_eq!(e.call("builds", json!({})).unwrap()["mine"][0]["slot"], "Ring 2");
}

/// Two rings of yours next to each other, whatever the crafting window shows, unless you picked one there.
#[test]
fn your_own_two_rings() {
    let dir = tempfile::tempdir().unwrap();
    let (e, pc) = desk(&dir);
    let ring = |pc: &PretendPc, name: &'static str, line: &'static str| {
        *pc.reader.lock().unwrap() = Some(Box::new(move |p: &Frame| {
            let row = |(i, t): (usize, &&str)| TextLine { text: t.to_string(), at: Rect::new(p.w as i32 / if i > 4 { 6 } else { 13 }, (0.05 + 0.1 * i as f32) as i32 + p.w as i32 * (i as i32 + 1) / 10, p.w as i32 / 2, p.w as i32 / 18) };
            [name, "Lv.90", "Ring(Finger)", "Require lv 82", "+4% Elemental Resistance", line].iter().enumerate().map(row).collect()
        }));
    };
    let Ok(png) = std::fs::read("../../samples/ingame/boxes/seen/f1-helmet.png") else { return };
    pc.show(Some(Frame::from_png(&png).unwrap()));
    pc.point(Some((490, 380)));
    let save = |name, line| {
        ring(&pc, name, line);
        e.call("piece.save", json!({})).unwrap()["slot"].as_str().unwrap().to_string()
    };
    assert_eq!(save("Sun Ring", "+71 Dexterity"), "Ring 1");
    assert_eq!(save("Moon Ring", "+50 Strength"), "Ring 2");
    assert_eq!(save("Sun Ring", "+79 Dexterity"), "Ring 1", "the same one after some crafting");
    e.call("build.new", json!({ "name": "Speedmaxxing" })).unwrap();
    e.call("piece.set", json!({ "slot": "Ring 2", "name": "Star Ring", "lines": "+1 Life" })).unwrap();
    e.call("build.saving", json!({ "on": false })).unwrap();
    e.call("craft.slot", json!({ "slot": "Ring 2" })).unwrap();
    assert_eq!(save("Star Ring", "+5 Dexterity"), "Ring 2", "the one you're crafting");
    // Something that can't be told isn't put just anywhere.
    *pc.reader.lock().unwrap() = Some(Box::new(|p: &Frame| vec![TextLine { text: "+4% Elemental Resistance".into(), at: Rect::new(p.w as i32 / 6, p.w as i32, p.w as i32 / 2, p.w as i32 / 18) }]));
    assert_eq!(e.call("piece.save", json!({})).unwrap_err(), "Couldn't read what kind of piece that is. Move the mouse off it and back on, then press again.");
}

fn mine(e: &Engine) -> Vec<(String, String, Vec<String>)> {
    let text = |v: &Value| v.as_str().unwrap().to_string();
    let all = e.call("builds", json!({})).unwrap()["mine"].clone();
    all.as_array().unwrap().iter().map(|p| (text(&p["slot"]), text(&p["name"]), p["lines"].as_array().unwrap().iter().map(text).collect())).collect()
}

#[test]
fn your_own_gear_fills_itself_in_when_you_log_in() {
    if !std::path::Path::new(LIST).exists() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let (e, _) = desk(&dir);
    // What the game told on a real PC.
    let piece = |place, base, legendary, lines: &[(i64, &[f64])]| WornPiece { place, base, legendary, lines: lines.iter().map(|(id, v)| (*id, v.to_vec())).collect() };
    let sword = |rolled: f64| piece(2, 419, 0, &[(1500617, &[8.0]), (119060100, &[4.0]), (140061800, &[2.0, rolled]), (110060000, &[41.0]), (160504006, &[25.0])]);
    let boots = piece(10, 4009, 112403, &[(56440321, &[20.0]), (51440331, &[50.0]), (51440341, &[5.0, 22.0]), (51440351, &[3.0, 2.0])]);
    let belt = piece(8, 4725, 113335, &[(660005, &[110.0]), (51521011, &[211.0]), (51521071, &[50.0, 1.0]), (3502007, &[])]);
    // One that came with a new season: Hideout doesn't know its name, but its lines say what it is.
    let new = piece(4, 3298, 0, &[(1506219, &[2.0]), (105620000, &[518.0]), (108620300, &[33.0])]);
    let ring = |place, base, line: &[(i64, &[f64])]| piece(place, base, 0, line);
    let mut g = FakeGame::new(clock());
    g.log_state(true);
    g.worn = vec![boots.clone(), sword(12.0), belt, new, ring(7, 4655, &[(109620300, &[71.0])]), ring(9, 4643, &[(108620000, &[34.0])])];
    g.login("Riley");
    g.town();
    write(&dir, &mut g);
    until("your gear is there", || mine(&e).len() == 6);
    let lines = |l: &[&str]| l.iter().map(|l| l.to_string()).collect::<Vec<_>>();
    assert_eq!(
        mine(&e),
        [
            ("Weapon".into(), "Shadowless Swordsman's Blade".into(), lines(&["+8% Life Regain and Energy Shield Regain", "+4 to Attack Skill Level", "Shadow Quantity +2", "+12% additional Shadow Damage", "+41% gear Attack Speed", "Main Skill is supported by Lv. 25 Steamroll"])),
            ("Chest".into(), "INT Chest Armor".into(), lines(&["+2 Max Fortitude Stacks", "+518 gear Energy Shield", "+33% Erosion Resistance"])),
            ("Boots".into(), "Lone Walker's Boots".into(), lines(&["You have a Lv. 20 Precise Cruelty.", "+50% Movement Speed", "+22% Aura effect when affected by 5 or more Auras", "+2% Aura Effect per +3% Sealed Mana Compensation"])),
            ("Belt".into(), "Eternity".into(), lines(&["+211 Max Life", "+50% chance to gain 1 stack(s) of Eternal Reign upon defeating an Elite, up to 10 stacks", "Frostbitten"])),
            ("Ring 1".into(), "Myriad Radiance Ward Ring".into(), lines(&["+71 Dexterity"])),
            ("Ring 2".into(), "Eternal Gloom Darkness Ring".into(), lines(&["+34% Fire Resistance"])),
        ]
    );
    // What you saved yourself since, like the sword you're crafting, stays as long as you wear the same one.
    e.call("piece.set", json!({ "to": "mine", "slot": "Weapon", "name": "My New Sword", "lines": "+1 Life" })).unwrap();
    g.worn.retain(|p| p.place != 10);
    g.login("Riley");
    write(&dir, &mut g);
    until("the boots you took off are gone", || mine(&e).len() == 5);
    assert_eq!(mine(&e)[0].1, "My New Sword");
    // Another one, or this one after some crafting, takes its place.
    g.worn[0] = sword(14.0);
    g.login("Riley");
    write(&dir, &mut g);
    until("the sword you wear now", || mine(&e)[0].2.contains(&"+14% additional Shadow Damage".to_string()));
    assert_eq!(mine(&e)[0].1, "Shadowless Swordsman's Blade");
}

/// A ring goes on either hand: yours is held against the one of theirs it's most like.
#[test]
fn rings_the_other_way_round() {
    let dir = tempfile::tempdir().unwrap();
    let (e, _) = desk(&dir);
    e.call("build.new", json!({ "name": "Speedmaxxing" })).unwrap();
    let set = |to: &str, slot: &str, lines: &str| e.call("piece.set", json!({ "to": to, "slot": slot, "name": format!("{to} {slot}"), "lines": lines })).unwrap();
    set("theirs", "Ring 1", "+71 Dexterity\n+30% Fire Resistance");
    set("theirs", "Ring 2", "+50 Strength\n+20% Cold Resistance");
    set("mine", "Ring 1", "+50 Strength\n+20% Cold Resistance");
    let held = |slot: &str| {
        let b = current(&e);
        let p = b["pieces"].as_array().unwrap().iter().find(|p| p["slot"] == slot).unwrap().clone();
        (p["done"].as_u64().unwrap(), p["mine"]["name"].clone(), p["mine"]["slot"].clone())
    };
    assert_eq!(held("Ring 2"), (2, json!("mine Ring 1"), json!("Ring 1")));
    assert_eq!(held("Ring 1"), (0, Value::Null, Value::Null));
    set("mine", "Ring 2", "+71 Dexterity");
    assert_eq!((held("Ring 1").0, held("Ring 2").0), (1, 2));
    set("mine", "Ring 1", "+71 Dexterity\n+30% Fire Resistance");
    set("mine", "Ring 2", "+50 Strength");
    assert_eq!((held("Ring 1"), held("Ring 2").0), ((2, json!("mine Ring 1"), json!("Ring 1")), 1));
}
