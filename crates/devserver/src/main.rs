//! `hideout-devserver <folder> [port]`: serves ui/dist with the real engine behind it. The game is pretended: POST a
//! list of steps to /test, like [["login","Moose"],["town"],["sort"],["map","1091000","a"],["pick",[[100300,4]]]].
//! NOW=1799978400000 starts it at that moment instead of today.

use hideout_core::fake::FakeGame;
use hideout_core::log::time::write_stamp;
use hideout_core::log::WornPiece;
use hideout_core::seasons::{began, built_in};
use hideout_engine::{clock, set_clock, Config, Engine};
use hideout_sight::pretend::PretendPc;
use hideout_sight::Frame;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

struct Desk {
    engine: Arc<Engine>,
    pc: Arc<PretendPc>,
    game: Mutex<FakeGame>,
    log: PathBuf,
    pages: Mutex<Vec<Sender<String>>>,
    ui: PathBuf,
    /// What the pretend price site answers. None: it's down.
    prices: Mutex<Option<String>>,
    /// The season it's at.
    season: Mutex<i64>,
    /// SEASON_DAY=10: it has ten days of season 15, which goes much like season 14 did.
    day: Option<i64>,
}

/// The prices of one thing in the pretend season 15 so far.
fn history(item: i64, day: i64) -> Option<Value> {
    let last: Vec<(i64, f64)> = built_in().into_iter().filter(|r| r.1 == item).filter_map(|(season, _, d, p)| Some((d - began(season, None)? + 1, p))).collect();
    let today = clock() / 86_400_000;
    let days: Vec<Value> = (1..=day)
        .filter_map(|n| {
            let (_, price) = last.iter().min_by_key(|(d, _)| (d - n).abs())?;
            let date = write_stamp((today - day + n) * 86_400_000)[1..11].replace('.', "-");
            Some(json!({ "day": date, "median": price * (1.2 + 0.05 * ((n * 7 + item) % 5 - 2) as f64), "players": 5 }))
        })
        .collect();
    (!days.is_empty()).then(|| json!({ "currency": "FE", "history": days }))
}

fn main() {
    #[cfg(not(windows))]
    hideout_boards::tartarus::read_with_tesseract();
    if let Some(now) = std::env::var("NOW").ok().and_then(|t| t.parse().ok()) {
        set_clock(now);
    }
    let mut args = std::env::args().skip(1);
    let dir = PathBuf::from(args.next().expect("a folder for the pretend game and Hideout's files"));
    let port: u16 = args.next().and_then(|p| p.parse().ok()).unwrap_or(4599);
    std::fs::create_dir_all(&dir).unwrap();
    let game = dir.join("Torchlight Infinite/UE_game");
    std::fs::create_dir_all(game.join("TorchLight/Saved/Logs")).unwrap();
    std::fs::create_dir_all(game.join("Local/CommonCache")).unwrap();
    if let Ok(list) = std::env::var("GAMELIST") {
        std::fs::copy(list, game.join("Local/CommonCache/HelpManualV2AffixData")).unwrap();
    }
    let log = game.join("TorchLight/Saved/Logs/UE_game.log");
    let pc = Arc::new(PretendPc { log: Some(log.clone()), ..PretendPc::default() });
    let engine = Engine::new(Config {
        data: dir.join("data"),
        pc: pc.clone(),
        prices_url: Some(format!("http://127.0.0.1:{port}/prices")),
        friends_url: std::env::var("FRIENDS").ok(),
        version: "0.1.0".into(),
    })
    .unwrap();
    let ui = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ui/dist");
    let prices = std::fs::read_to_string(std::env::var("PRICES").unwrap_or_default()).ok();
    let day: Option<i64> = std::env::var("SEASON_DAY").ok().and_then(|d| d.parse().ok());
    let season = Mutex::new(if day.is_some() { 15 } else { 14 });
    let desk = Arc::new(Desk { engine: engine.clone(), pc, game: Mutex::new(FakeGame::new(clock())), log, pages: Mutex::default(), ui, prices: Mutex::new(prices), season, day });
    let d = Arc::downgrade(&desk);
    engine.listen(move |topic, value| {
        if let Some(d) = d.upgrade() {
            let line = json!({ "topic": topic, "value": value }).to_string();
            d.pages.lock().unwrap().retain(|p| p.send(line.clone()).is_ok());
        }
    });
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
    engine.start();
    println!("http://127.0.0.1:{port}");
    for stream in listener.incoming().flatten() {
        let desk = desk.clone();
        std::thread::spawn(move || {
            let _ = serve(&desk, stream);
        });
    }
}

fn serve(desk: &Desk, mut stream: TcpStream) -> std::io::Result<()> {
    let mut r = BufReader::new(stream.try_clone()?);
    let mut first = String::new();
    r.read_line(&mut first)?;
    let mut parts = first.split_whitespace();
    let (method, url) = (parts.next().unwrap_or_default().to_string(), parts.next().unwrap_or("/").to_string());
    let mut length = 0;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
            length = v.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length];
    r.read_exact(&mut body)?;
    let path = url.split('?').next().unwrap_or("/");
    match (method.as_str(), path) {
        ("GET", "/api/events") => {
            let (tx, rx) = channel();
            desk.pages.lock().unwrap().push(tx);
            stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\n\r\n")?;
            for line in rx {
                stream.write_all(format!("data: {line}\n\n").as_bytes())?;
                stream.flush()?;
            }
            Ok(())
        }
        ("POST", "/api/call") => {
            let ask: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let answer = desk.engine.call(ask["cmd"].as_str().unwrap_or_default(), ask["args"].clone());
            match answer {
                Ok(v) => reply(&mut stream, 200, "application/json", json!({ "value": v }).to_string().as_bytes()),
                Err(e) => reply(&mut stream, 400, "application/json", json!({ "error": e }).to_string().as_bytes()),
            }
        }
        ("POST", "/test") => {
            let steps: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            for s in steps.as_array().into_iter().flatten() {
                act(desk, s);
            }
            let text = desk.game.lock().unwrap().take();
            std::fs::OpenOptions::new().create(true).append(true).open(&desk.log)?.write_all(text.as_bytes())?;
            reply(&mut stream, 200, "application/json", b"{}")
        }
        ("GET", "/prices") => match desk.prices.lock().unwrap().clone() {
            Some(p) => reply(&mut stream, 200, "application/json", p.as_bytes()),
            None => reply(&mut stream, 503, "text/plain", b"down"),
        },
        ("GET", "/leagues") => {
            let on = json!({ "default": "on", "leagues": [{ "id": "on", "season": *desk.season.lock().unwrap() }] });
            reply(&mut stream, 200, "application/json", on.to_string().as_bytes())
        }
        ("GET", p) if p.starts_with("/prices/") => {
            let item = p["/prices/".len()..].parse().ok();
            match item.zip(desk.day).and_then(|(item, day)| history(item, day)) {
                Some(h) => reply(&mut stream, 200, "application/json", h.to_string().as_bytes()),
                None => reply(&mut stream, 404, "application/json", b"{}"),
            }
        }
        ("GET", _) => {
            let file = desk.ui.join(if path == "/" { "index.html" } else { path.trim_start_matches('/') });
            let kind = match file.extension().and_then(|e| e.to_str()) {
                Some("html") => "text/html",
                Some("js") => "text/javascript",
                Some("css") => "text/css",
                Some("woff2") => "font/woff2",
                _ => "application/octet-stream",
            };
            match std::fs::read(file) {
                Ok(b) => reply(&mut stream, 200, kind, &b),
                Err(_) => reply(&mut stream, 404, "text/plain", b"not here"),
            }
        }
        _ => reply(&mut stream, 405, "text/plain", b"no"),
    }
}

fn reply(s: &mut TcpStream, code: u16, kind: &str, body: &[u8]) -> std::io::Result<()> {
    s.write_all(format!("HTTP/1.1 {code} X\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len()).as_bytes())?;
    s.write_all(body)
}

fn act(desk: &Desk, step: &Value) {
    let mut g = desk.game.lock().unwrap();
    let text = |i: usize| step[i].as_str().unwrap_or_default().to_string();
    let int = |i: usize| step[i].as_i64().unwrap_or(0);
    let items = |i: usize| -> Vec<(i64, i64)> { step[i].as_array().into_iter().flatten().map(|p| (p[0].as_i64().unwrap_or(0), p[1].as_i64().unwrap_or(0))).collect() };
    match step[0].as_str().unwrap_or_default() {
        "new" => {
            // A fresh game, `int` ms ago.
            *g = FakeGame::new(clock() - int(1));
            let _ = std::fs::remove_file(&desk.log);
        }
        "now" => g.at = clock(),
        // It's another time from now on.
        "clock" => {
            set_clock(int(1));
            g.at = clock();
        }
        "season" => g.new_season(),
        "wait" => g.wait(int(1)),
        "gone" => g.gone(int(1)),
        "give" => g.give(int(1) as i32, int(2), int(3)),
        "log" => g.log_state(step[1].as_bool().unwrap_or(true)),
        "mode" => g.mode(int(1) as u8),
        "login" => g.login(&text(1)),
        // What you wear, told at the next login: [place, base, legendary, [[line, [rolled, ...]], ...]] each.
        "wear" => {
            let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
            let n = |v: &Value| v.as_i64().unwrap_or(0);
            let line = |l: &Value| (n(&l[0]), list(&l[1]).iter().filter_map(Value::as_f64).collect());
            g.worn = list(&step[1]).iter().map(|p| WornPiece { place: n(&p[0]) as i32, base: n(&p[1]), legendary: n(&p[2]), lines: list(&p[3]).iter().map(line).collect() }).collect();
        }
        "town" => g.town(),
        "sort" => g.sort_bag(),
        "bag" => g.tell_bag(),
        "pay" => g.pay(&items(1)),
        "map" => g.map(&text(1), &text(2)),
        "story" => g.story(&text(1), &text(2)),
        "pick" => g.pick(&items(1)),
        "other" => g.other(&text(1), &items(2)),
        "die" => g.die(),
        "quit" => g.quit(),
        "view" => g.view(&text(1), step[2].as_bool().unwrap_or(true)),
        "search" => {
            let units: Vec<f64> = step[2].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
            g.search(int(1), &units);
        }
        "restart" => {
            let _ = std::fs::OpenOptions::new().create(true).append(true).open(&desk.log).and_then(|mut f| f.write_all(g.take().as_bytes()));
            let _ = std::fs::rename(&desk.log, desk.log.with_file_name("UE_game-backup.log"));
            g.at = clock();
            g.restart();
        }
        "key" => {
            drop(g);
            desk.engine.key(&text(1));
        }
        "news" => desk.pages.lock().unwrap().retain(|p| p.send(json!({ "topic": step[1], "value": step[2] }).to_string()).is_ok()),
        "prices" => *desk.prices.lock().unwrap() = step[1].as_str().map(String::from),
        "site" => *desk.season.lock().unwrap() = int(1),
        "picture" => desk.pc.show(std::fs::read(text(1)).ok().and_then(|b| Frame::from_png(&b).ok())),
        // Your bag is on the screen, this part of it, scrolled down so many rows, in a window this big.
        "see" => {
            let places: Vec<(i32, i64)> = g.places(int(1) as i32).iter().map(|(place, _, n)| (*place, *n)).collect();
            let (w, h) = if int(3) > 0 { (int(3) as usize, int(4) as usize) } else { (1920, 1080) };
            let bag = hideout_sight::pretend::bag(w, h, &places, step[2].as_f64().unwrap_or(0.0) as f32);
            // Into a file, for a pretend game with a window of its own.
            if let Some(file) = step[5].as_str() {
                let _ = bag.to_png().map(|png| std::fs::write(file, png));
            }
            desk.pc.show(Some(bag));
        }
        "pointer" => desk.pc.point(Some((int(1) as i32, int(2) as i32))),
        // What Windows' own reader made of an item box, by its name in crates/core/tests/boxes.txt.
        "read" => {
            let all = include_str!("../../core/tests/boxes.txt");
            let rows = all.split("== ").find_map(|p| p.strip_prefix(text(1).as_str())?.strip_prefix('\n')).unwrap_or_default();
            desk.pc.read_box_as(rows, step[2].as_f64().unwrap_or(1.9) as f32);
        }
        "tesseract" => *desk.pc.reader.lock().unwrap() = None,
        other => eprintln!("don't know how to {other}"),
    }
}
