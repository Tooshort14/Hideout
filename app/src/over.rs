//! The windows over the game: when they show, where they sit, and the keys that work while you play.

use hideout_engine::{Engine, Settings};
use hideout_sight::{GameWindow, Pc, Rect};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Monitor, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// When a short message goes again.
const SAY_FOR: Duration = Duration::from_millis(3200);
/// It shows a moment after it's said: its window takes its size first.
const DRAWN: Duration = Duration::from_millis(80);
/// The last word on where a window went comes a moment after you let go of it.
const SETTLED: Duration = Duration::from_millis(300);
/// How long the mini window may lie over the app's own window, to show what you just changed about it.
const PEEK: Duration = Duration::from_secs(6);
/// The windows you can move.
const YOURS: [&str; 3] = ["bar", "craft", "helper"];
/// The windows are looked after every so many glances at who has the keyboard.
const GLANCE: Duration = Duration::from_millis(50);
const GLANCES: usize = 5;

/// A window you took hold of to move it.
#[derive(Clone, Copy)]
struct Held {
    label: &'static str,
    /// Where it has got to.
    at: Option<(i32, i32)>,
    last: Instant,
}

/// When a window shows.
#[derive(Clone, Copy, PartialEq)]
enum When {
    No,
    Yes,
    /// As long as you can see the game there.
    WithTheGame,
}

#[derive(Default)]
struct Now {
    settings: Settings,
    keys: Option<Value>,
    /// The game is running, going by its log.
    running: bool,
    craft: bool,
    /// What you asked for in the app itself: the crafting window, the mini window. It shows next to the app, with or
    /// without the game, until you're back in the game.
    craft_by_hand: bool,
    mini_by_hand: bool,
    peek: Option<Instant>,
    /// Something to point at in a minigame.
    marks: bool,
    helper: bool,
    /// When the last short message was said.
    said: Option<Instant>,
    held: Option<Held>,
    /// The windows over the game, as Windows knows them.
    #[cfg(windows)]
    ours: std::collections::HashMap<&'static str, isize>,
    #[cfg(windows)]
    keyboard: hideout_sight::Keyboard,
}

pub struct Over {
    app: AppHandle,
    engine: Arc<Engine>,
    pc: Arc<dyn Pc>,
    now: Mutex<Now>,
}

fn says(said: Option<Instant>, now: Instant) -> bool {
    said.is_some_and(|at| (DRAWN..SAY_FOR).contains(&now.saturating_duration_since(at)))
}

/// The app's own window you're using, if any: whether it's the main one.
#[cfg(windows)]
fn using(app: &AppHandle) -> Option<bool> {
    let front = hideout_sight::own_in_front()?;
    Some(app.get_webview_window("main").and_then(|w| w.hwnd().ok()).is_some_and(|h| h.0 as isize == front))
}

#[cfg(not(windows))]
fn using(app: &AppHandle) -> Option<bool> {
    app.webview_windows().iter().find(|(_, w)| w.is_focused().unwrap_or(false)).map(|(l, _)| l == "main")
}

/// Whether you still hold on to the window.
#[cfg(windows)]
fn holding(_: &Held) -> bool {
    hideout_sight::button_down()
}

/// Away from Windows, where this is only tried out, the moves of a drag all come at its end.
#[cfg(not(windows))]
fn holding(h: &Held) -> bool {
    h.last.elapsed() < Duration::from_millis(3500)
}

/// Shows a window without taking the keyboard from the game, which the window library's own way does. `through`: clicks on
/// it go to the game.
#[cfg(windows)]
fn appear(w: &WebviewWindow, through: bool) {
    let Ok(h) = w.hwnd().map(|h| h.0 as isize) else { return };
    let _ = w.run_on_main_thread(move || hideout_sight::appear(h, through));
}

#[cfg(windows)]
fn vanish(w: &WebviewWindow) {
    let Ok(h) = w.hwnd().map(|h| h.0 as isize) else { return };
    let _ = w.run_on_main_thread(move || hideout_sight::vanish(h));
}

#[cfg(not(windows))]
fn appear(w: &WebviewWindow, through: bool) {
    if !w.is_visible().unwrap_or(true) {
        let _ = w.show();
    }
    let _ = w.set_ignore_cursor_events(through);
}

#[cfg(not(windows))]
fn vanish(w: &WebviewWindow) {
    let _ = w.hide();
}

fn size(w: &WebviewWindow) -> (i32, i32) {
    let s = w.outer_size().unwrap_or_default();
    (s.width as i32, s.height as i32)
}

/// Where a window sits until you drag it somewhere else. `is`: how big it is. `area`: the game, or the screen.
fn usual(label: &str, is: (i32, i32), area: Rect) -> (i32, i32) {
    match label {
        // The mini window: the bottom left corner.
        "bar" => (area.x + area.h / 60, area.bottom() - area.h / 60 - is.1),
        "say" => (area.x + (area.w - is.0) / 2, area.y + area.h / 12),
        // The crafter shows the gear you can put in on the right, and nothing on the left.
        "craft" => (area.x + area.h / 60, area.y + area.h / 10),
        _ => (area.right() - area.w / 40 - is.0, area.y + area.h / 10),
    }
}

/// A screen without its taskbar.
fn free(m: &Monitor) -> Rect {
    let r = m.work_area();
    Rect::new(r.position.x, r.position.y, r.size.width as i32, r.size.height as i32)
}

/// The part of the game you can see. `screens`: each whole, and without its taskbar.
/// Only a game as big as the screen covers the taskbar. One with a title bar can reach down behind it.
fn in_sight(game: Rect, screens: &[(Rect, Rect)]) -> Rect {
    let most = screens.iter().filter_map(|s| Some((s.0.overlap(&game)?, s))).max_by_key(|(o, _)| i64::from(o.w) * i64::from(o.h));
    match most {
        Some((o, (whole, free))) if o != *whole => free.overlap(&game).unwrap_or(game),
        _ => game,
    }
}

/// There, or on the other side of the screen when it would lie on the app's own window while you use that.
fn beside(at: Rect, app: Option<Rect>, area: Rect) -> Rect {
    let across = Rect { x: area.x + area.right() - at.right(), ..at };
    if app.is_some_and(|a| a.overlap(&at).is_some() && a.overlap(&across).is_none()) { across } else { at }
}

/// Which edges of a window there stay put when its size changes, the right and the bottom one: those nearest to a
/// corner of the screen.
fn stays(at: (i32, i32), size: (i32, i32), screen: Rect) -> (bool, bool) {
    (2 * at.0 + size.0 > 2 * screen.x + screen.w, 2 * at.1 + size.1 > 2 * screen.y + screen.h)
}

/// The same for one you never dragged.
fn usual_stays(label: &str) -> (bool, bool) {
    match label {
        "bar" => (false, true),
        "say" | "craft" => (false, false),
        _ => (true, false),
    }
}

/// Where a window goes that you once dragged somewhere, `was` big at the time. The corner of it that was nearest to a
/// corner of the screen stays put, so at the bottom it grows upwards. It never hangs off the screen.
fn settled(at: (i32, i32), was: Option<(i32, i32)>, is: (i32, i32), screen: Rect) -> (i32, i32) {
    let was = was.unwrap_or(is);
    let (right, bottom) = stays(at, was, screen);
    let side = |at: i32, was: i32, is: i32, far: bool, from: i32, long: i32| {
        let to = if far { at + was - is } else { at };
        to.min(from + long - is).max(from)
    };
    (side(at.0, was.0, is.0, right, screen.x, screen.w), side(at.1, was.1, is.1, bottom, screen.y, screen.h))
}

/// Gives a window its size and its place in one go.
#[cfg(windows)]
fn put(w: &WebviewWindow, to: Rect) {
    let Ok(h) = w.hwnd().map(|h| h.0 as isize) else { return };
    let _ = w.run_on_main_thread(move || hideout_sight::put(h, to));
}

#[cfg(not(windows))]
fn put(w: &WebviewWindow, to: Rect) {
    let _ = w.set_size(PhysicalSize::new(to.w as u32, to.h as u32));
    place(w, (to.x, to.y));
}

/// Moves a window only when it isn't there yet: every move makes Windows draw it again.
fn place(w: &WebviewWindow, at: (i32, i32)) {
    if w.outer_position().map(|p| (p.x, p.y)).ok() != Some(at) {
        let _ = w.set_position(PhysicalPosition::new(at.0, at.1));
    }
}

impl Over {
    pub fn new(app: AppHandle, engine: Arc<Engine>, pc: Arc<dyn Pc>) -> Arc<Over> {
        Arc::new(Over { app, engine, pc, now: Mutex::default() })
    }

    pub fn start(self: &Arc<Self>) {
        if let Ok(v) = self.engine.call("settings", json!({})) {
            self.news("settings", &v);
        }
        if let Ok(v) = self.engine.call("craft", json!({})) {
            self.news("craft", &v);
        }
        // Ready before the first message: making a window takes longer than a message stays.
        self.window("say");
        let me = self.clone();
        let _ = std::thread::Builder::new().name("over".into()).spawn(move || loop {
            for _ in 0..GLANCES {
                std::thread::sleep(GLANCE);
                #[cfg(windows)]
                hideout_engine::turn(|| me.give_back());
            }
            hideout_engine::turn(|| me.arrange());
        });
    }

    /// Clicking a window over the game takes the keyboard from the game. It gets it back when you let go of the mouse.
    #[cfg(windows)]
    fn give_back(&self) {
        let front = hideout_sight::in_front();
        let back = {
            let mut now = self.now.lock();
            let ours: Vec<isize> = now.ours.values().copied().collect();
            now.keyboard.back_to(front, &ours, hideout_sight::button_down)
        };
        back.into_iter().any(hideout_sight::hand_to);
    }

    /// Something changed in the engine that these windows follow.
    pub fn news(self: &Arc<Self>, topic: &str, value: &Value) {
        match topic {
            "settings" => {
                if let Ok(s) = serde_json::from_value::<Settings>(value.clone()) {
                    let keys = json!(s.keys);
                    let fresh = {
                        let mut now = self.now.lock();
                        now.settings = s;
                        now.keys.replace(keys.clone()) != Some(keys)
                    };
                    if fresh {
                        self.keys();
                    }
                }
            }
            "status" => self.now.lock().running = value["running"].as_bool().unwrap_or(false),
            "craft" => self.now.lock().craft = value["shown"].as_bool().unwrap_or(false),
            "minigame" => {
                let mut now = self.now.lock();
                now.marks = value["marks"].as_array().is_some_and(|m| !m.is_empty());
                now.helper = value["shown"].as_bool().unwrap_or(false);
            }
            "say" => self.now.lock().said = Some(Instant::now()),
            _ => {}
        }
    }

    /// Something you did that has to show right away, also while the game is closed or the app's window is in the way: a
    /// button that seems to do nothing looks broken.
    pub fn did(&self, cmd: &str, args: &Value) {
        let mut now = self.now.lock();
        match cmd {
            "craft.show" => now.craft_by_hand = args["on"] != false,
            "settings.set" if args.get("bar").is_some() => (now.mini_by_hand, now.peek) = (true, Some(Instant::now() + PEEK)),
            _ => {}
        }
    }

    /// The main window was closed. What you had open next to it goes along, and the first few times a message says that
    /// the app goes on.
    pub fn closed(&self) {
        {
            let mut now = self.now.lock();
            (now.craft_by_hand, now.mini_by_hand, now.peek) = (false, false, None);
        }
        // Not on the windows' own thread: the engine may be waiting for that one.
        let engine = self.engine.clone();
        std::thread::spawn(move || engine.call("closed", json!({})));
    }

    /// Takes the keys you chose. The ones another program holds are told to the Setup page.
    fn keys(self: &Arc<Self>) {
        let all = self.app.global_shortcut();
        let _ = all.unregister_all();
        let names = json!(self.now.lock().settings.keys);
        let mut taken = Vec::new();
        for (name, combo) in names.as_object().into_iter().flatten() {
            let Some(combo) = combo.as_str() else { continue };
            let (engine, key) = (self.engine.clone(), name.clone());
            let ok = all.on_shortcut(combo, move |_, _, e| {
                if e.state == ShortcutState::Pressed {
                    let (engine, key) = (engine.clone(), key.clone());
                    std::thread::spawn(move || engine.key(&key));
                }
            });
            if ok.is_err() {
                taken.push(name.clone());
            }
        }
        let _ = self.app.emit("news", json!({ "topic": "keys", "value": taken }));
    }

    /// You took hold of a window to move it. Any other move isn't yours: Windows shuffles windows around when a screen
    /// changes, and that place isn't kept.
    pub fn drag(&self, label: &str) {
        let Some(label) = YOURS.into_iter().find(|l| *l == label) else { return };
        let Some(w) = self.app.get_webview_window(label) else { return };
        self.now.lock().held = Some(Held { label, at: None, last: Instant::now() });
        let _ = w.start_dragging();
    }

    fn window(self: &Arc<Self>, label: &'static str) -> Option<WebviewWindow> {
        if let Some(w) = self.app.get_webview_window(label) {
            return Some(w);
        }
        let w = WebviewWindowBuilder::new(&self.app, label, WebviewUrl::App(format!("index.html#/over/{label}").into()))
            .title("Hideout over the game")
            .inner_size(400.0, 80.0)
            // Windows makes no window lower than a title bar unless it's told to.
            .min_inner_size(1.0, 1.0)
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .focusable(false)
            .focused(false)
            .visible(false)
            .build()
            .ok()?;
        #[cfg(windows)]
        if let Ok(h) = w.hwnd().map(|h| h.0 as isize) {
            self.now.lock().ours.insert(label, h);
            let _ = w.run_on_main_thread(move || hideout_sight::as_an_extra(h));
        }
        if YOURS.contains(&label) {
            let me = Arc::downgrade(self);
            w.on_window_event(move |e| {
                if let (WindowEvent::Moved(p), Some(me)) = (e, me.upgrade()) {
                    if let Some(h) = me.now.lock().held.as_mut().filter(|h| h.label == label) {
                        (h.at, h.last) = (Some((p.x, p.y)), Instant::now());
                    }
                }
            });
        }
        Some(w)
    }

    /// A page measured what's in its window. The window takes that size, and the place that goes with it, in one go.
    /// Answers which of its edges stay put, the right and the bottom one.
    pub fn fit(&self, label: &str, width: f64, height: f64) -> Option<(bool, bool)> {
        let w = self.app.get_webview_window(label).filter(|_| label != "main")?;
        let real = |n: f64| (n * w.scale_factor().unwrap_or(1.0)).ceil() as i32;
        let is = (real(width), real(height));
        if is.0 < 1 || is.1 < 1 {
            return None;
        }
        let (set, held) = {
            let now = self.now.lock();
            (now.settings.clone(), now.held.is_some_and(|h| h.label == label))
        };
        let (at, stay) = self.spot(label, is, self.area(self.pc.window()), &set);
        // While you drag it, it's yours.
        let to = w.outer_position().ok().filter(|_| held).map_or(at, |p| (p.x, p.y));
        put(&w, Rect::new(to.0, to.1, is.0, is.1));
        Some(stay)
    }

    /// What you can see of the game, or the screen without the taskbar when there's no game to see.
    fn area(&self, game: Option<GameWindow>) -> Rect {
        let screens = || -> Vec<(Rect, Rect)> {
            let all = self.app.available_monitors().unwrap_or_default();
            all.iter().map(|m| (Rect::new(m.position().x, m.position().y, m.size().width as i32, m.size().height as i32), free(m))).collect()
        };
        game.map(|g| in_sight(g.at, &screens())).unwrap_or_else(|| {
            let screen = self.app.primary_monitor().ok().flatten();
            screen.map_or(Rect::new(0, 0, 1920, 1080), |m| free(&m))
        })
    }

    /// Where a window of this size goes, and which of its edges stay put when that changes.
    fn spot(&self, label: &str, is: (i32, i32), area: Rect, set: &Settings) -> ((i32, i32), (bool, bool)) {
        let (at, was) = match label {
            "bar" => (set.bar.at, set.bar.size),
            "craft" => (set.craft.at, set.craft.size),
            "helper" => (set.helpers.at, set.helpers.size),
            _ => (None, None),
        };
        let yours = at.and_then(|at| {
            let screen = self.screen(at, was.unwrap_or(is))?;
            Some((settled(at, was, is, screen), stays(at, was.unwrap_or(is), screen)))
        });
        yours.unwrap_or_else(|| (usual(label, is, area), usual_stays(label)))
    }

    /// The screen that shows most of a window there, if any still shows some of it.
    fn screen(&self, at: (i32, i32), size: (i32, i32)) -> Option<Rect> {
        let there = Rect::new(at.0, at.1, size.0, size.1);
        let screens = self.app.available_monitors().ok()?;
        let all = screens.iter().map(|m| Rect::new(m.position().x, m.position().y, m.size().width as i32, m.size().height as i32));
        all.filter_map(|s| Some((s.overlap(&there)?, s))).max_by_key(|(o, _)| i64::from(o.w) * i64::from(o.h)).map(|(_, s)| s)
    }

    /// Four times a second: which windows should show, and where.
    fn arrange(self: &Arc<Self>) {
        // While the keyboard changes hands there's nothing to go by.
        #[cfg(windows)]
        if hideout_sight::in_front() == 0 {
            return;
        }
        let game = self.pc.window();
        let using = using(&self.app);
        // For trying it out where there is no game.
        let always = cfg!(not(windows)) && std::env::var_os("HIDEOUT_ALWAYS").is_some();
        let (running, craft, craft_by_hand, mini_by_hand, peek, marks, helper, saying, left) = {
            let mut now = self.now.lock();
            let left = now.held.take_if(|h| h.last.elapsed() > SETTLED && !holding(h));
            if game.is_some_and(|g| g.focused) {
                (now.craft_by_hand, now.mini_by_hand, now.peek) = (false, false, None);
            }
            if left.is_some_and(|h| h.label == "bar") && now.mini_by_hand {
                now.peek = Some(Instant::now() + PEEK);
            }
            let peek = now.peek.is_some_and(|t| t > Instant::now());
            (now.running, now.craft, now.craft_by_hand, now.mini_by_hand, peek, now.marks, now.helper, says(now.said, Instant::now()), left)
        };
        if let Some(Held { label, at: Some(at), .. }) = left {
            let size = self.app.get_webview_window(label).map(|w| size(&w));
            let _ = self.engine.call("settings.set", json!({ if label == "helper" { "helpers" } else { label }: { "at": at, "size": size } }));
        }
        // Read only now: where you just left a window is in it.
        let set = self.now.lock().settings.clone();
        let playing = match game {
            _ if always => When::Yes,
            Some(g) if g.focused || using.is_some() => When::Yes,
            Some(_) => When::WithTheGame,
            // It runs, but its window can't be found: better to count along in the usual corner than not at all.
            None if running && !self.pc.open() => When::Yes,
            None => When::No,
        };
        // With the game, or because you asked for it in the app.
        let on = |wanted: bool, by_hand: bool| match playing {
            _ if !wanted => When::No,
            When::No if by_hand && using.is_some() => When::Yes,
            p => p,
        };
        // While you use the app's own window, nothing lies on top of that.
        let main = self.app.get_webview_window("main").filter(|_| using == Some(true));
        let clear = main.and_then(|w| {
            let (p, s) = (w.outer_position().ok()?, size(&w));
            Some(Rect::new(p.x, p.y, s.0, s.1))
        });
        let area = self.area(game);
        let spot = |label: &str, w: &WebviewWindow| {
            let is = size(w);
            let (at, _) = self.spot(label, is, area, &set);
            Rect::new(at.0, at.1, is.0, is.1)
        };
        self.show("bar", on(set.bar.shown, mini_by_hand), set.bar.locked, clear.filter(|_| !peek), |w| spot("bar", w));
        self.show("craft", on(craft, craft_by_hand), false, clear.filter(|_| !craft_by_hand), |w| {
            let at = spot("craft", w);
            // A place you dragged it to is where you want it.
            if set.craft.at.is_none() { beside(at, clear, area) } else { at }
        });
        self.show("helper", on(helper, false), false, clear, |w| spot("helper", w));
        self.show("marks", on(marks, false), true, clear, |w| {
            // They point at places in the game's whole picture.
            let area = game.map_or(area, |g| g.at);
            let all = PhysicalSize::new(area.w.max(1) as u32, area.h.max(1) as u32);
            if w.inner_size().ok() != Some(all) {
                let _ = w.set_size(all);
            }
            area
        });
        // It answers something you just did, so it shows wherever you are.
        self.show("say", if saying { When::Yes } else { When::No }, true, None, |w| spot("say", w));
    }

    /// Shows or hides a window. `through`: clicks on it go to the game. `clear`: a place it must not cover. `at`: where
    /// it goes.
    fn show(self: &Arc<Self>, label: &'static str, when: When, through: bool, clear: Option<Rect>, at: impl FnOnce(&WebviewWindow) -> Rect) {
        // A window you're dragging is yours for the moment.
        if self.now.lock().held.is_some_and(|h| h.label == label) {
            return;
        }
        let hide = |w: &WebviewWindow| {
            if w.is_visible().unwrap_or(false) {
                vanish(w);
            }
        };
        let there = self.app.get_webview_window(label);
        if when == When::No {
            return there.iter().for_each(hide);
        }
        let Some(w) = there.or_else(|| self.window(label)) else { return };
        let to = at(&w);
        if clear.is_some_and(|c| c.overlap(&to).is_some()) || (when == When::WithTheGame && !self.pc.seen(to)) {
            return hide(&w);
        }
        place(&w, (to.x, to.y));
        appear(&w, through);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect::new(0, 0, 3440, 1440);
    const SMALL: (i32, i32) = (490, 82);
    const BIG: (i32, i32) = (411, 479);

    #[test]
    fn the_mini_window_sits_in_the_bottom_left_corner_and_grows_upwards() {
        assert_eq!(usual("bar", SMALL, SCREEN), (24, 1440 - 24 - 82));
        assert_eq!(usual("bar", BIG, SCREEN), (24, 1440 - 24 - 479));
        // A game in a window, on a second screen.
        assert_eq!(usual("bar", SMALL, Rect::new(-1920, 200, 1600, 900)), (-1905, 200 + 900 - 15 - 82));
    }

    #[test]
    fn the_mini_window_never_sits_behind_the_taskbar() {
        let screens = [(SCREEN, Rect::new(0, 0, 3440, 1392)), (Rect::new(-1920, 0, 1920, 1080), Rect::new(-1920, 0, 1920, 1032))];
        // As big as the screen, the game covers the taskbar.
        assert_eq!(in_sight(SCREEN, &screens), SCREEN);
        // With a title bar it doesn't, and it reaches down behind it, even off the screen.
        assert_eq!(in_sight(Rect::new(0, 23, 3440, 1369), &screens), Rect::new(0, 23, 3440, 1369));
        assert_eq!(in_sight(Rect::new(0, 23, 3440, 1440), &screens), Rect::new(0, 23, 3440, 1369));
        assert_eq!(in_sight(Rect::new(-1920, 23, 1920, 1080), &screens), Rect::new(-1920, 23, 1920, 1009));
        // A small window somewhere stays what it is, and so does one that no screen shows.
        let small = Rect::new(1080, 360, 1280, 720);
        assert_eq!(in_sight(small, &screens), small);
        assert_eq!(in_sight(Rect::new(9000, 0, 1280, 720), &screens), Rect::new(9000, 0, 1280, 720));
    }

    #[test]
    fn the_crafting_window_covers_nothing_of_the_crafter() {
        // What the crafter shows: the piece you put in and its lines left of the middle, what you can add right of it, and
        // the gear you can put in on the right edge. Its left side is empty.
        const IS: (i32, i32) = (420, 650);
        for screen in [SCREEN, Rect::new(0, 0, 2560, 1440), Rect::new(0, 0, 1920, 1080)] {
            let at = usual("craft", IS, screen);
            let piece = screen.w / 2 - screen.h * 654 / 1440;
            assert!(at.0 >= 0 && at.0 + IS.0 <= piece, "{at:?} on {screen:?}, the piece starts at {piece}");
            assert_eq!(at.1, screen.h / 10);
        }
    }

    #[test]
    fn craft_it_never_covers_the_app_while_theres_room() {
        let at = Rect::new(24, 144, 420, 650);
        assert_eq!(beside(at, None, SCREEN), at, "in the game");
        assert_eq!(beside(at, Some(Rect::new(1200, 100, 1280, 900)), SCREEN), at, "nothing in the way");
        assert_eq!(beside(at, Some(Rect::new(110, 100, 1280, 900)), SCREEN), Rect::new(3440 - 24 - 420, 144, 420, 650));
        // The app is as wide as the screen.
        assert_eq!(beside(at, Some(Rect::new(0, 0, 3440, 1400)), SCREEN), at);
        // On a second screen.
        let second = Rect::new(-1920, 0, 1920, 1080);
        assert_eq!(beside(Rect::new(-1902, 108, 420, 650), Some(Rect::new(-1800, 100, 1280, 800)), second), Rect::new(-18 - 420, 108, 420, 650));
    }

    #[test]
    fn a_window_keeps_the_corner_you_put_it_in_when_its_size_changes() {
        let bottom_left = (30, 1440 - 40 - 82);
        assert_eq!(settled(bottom_left, Some(SMALL), SMALL, SCREEN), bottom_left);
        assert_eq!(settled(bottom_left, Some(SMALL), BIG, SCREEN), (30, 1440 - 40 - 479), "it grows upwards");
        let top_right = (3440 - 50 - 411, 60);
        assert_eq!(settled(top_right, Some(BIG), SMALL, SCREEN), (3440 - 50 - 490, 60), "and there downwards, to the left");
        // On a screen above and to the left of the main one.
        let above = Rect::new(-840, -1440, 5120, 1440);
        assert_eq!(settled((-800, -100), Some(SMALL), BIG, above), (-800, -100 + 82 - 479));
        // Kept by an older Hideout, without the size: the top left corner stays.
        assert_eq!(settled((2886, 143), None, BIG, SCREEN), (2886, 143));
    }

    #[test]
    fn the_page_hears_which_edges_stay() {
        // (right, bottom)
        assert_eq!(usual_stays("bar"), (false, true));
        assert_eq!(usual_stays("craft"), (false, false));
        assert_eq!(usual_stays("helper"), (true, false));
        assert_eq!(stays((30, 1318), SMALL, SCREEN), (false, true));
        assert_eq!(stays((2900, 20), SMALL, SCREEN), (true, false));
        assert_eq!(stays((2900, 1300), SMALL, SCREEN), (true, true));
        assert_eq!(stays((-800, -1400), SMALL, Rect::new(-840, -1440, 5120, 1440)), (false, false));
    }

    #[test]
    fn a_window_never_hangs_off_the_screen() {
        assert_eq!(settled((-60, 1420), Some(SMALL), SMALL, SCREEN), (0, 1440 - 82));
        assert_eq!(settled((3400, -20), Some(SMALL), SMALL, SCREEN), (3440 - 490, 0));
        // Too big for the screen: at least its top left shows.
        assert_eq!(settled((500, 500), Some(BIG), (4000, 1500), SCREEN), (0, 0));
    }

    #[test]
    fn a_message_shows_once_its_window_has_its_size_and_goes_again() {
        let at = Instant::now();
        let after = |ms| says(Some(at), at + Duration::from_millis(ms));
        assert!(!says(None, at));
        assert!(!after(0) && !after(50), "its window is still taking its size");
        assert!(after(100) && after(3000));
        assert!(!after(3300));
    }
}
