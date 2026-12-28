//! A pretend game that writes a log the way the real one does, for tests and for trying the app without the game.

use crate::log::time::write_stamp;
use crate::log::WornPiece;
use std::collections::BTreeMap;
use std::fmt::Write;

/// Which of its two ways the pretend game uses to tell about the bag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Style {
    Both,
    ItemChange,
    BagMgr,
}

pub struct FakeGame {
    pub at: i64,
    pub player: String,
    pub style: Style,
    /// What it tells you're wearing when you log in.
    pub worn: Vec<WornPiece>,
    text: String,
    bag: BTreeMap<(i32, i32), (i64, i64, u32)>,
    n: u32,
    /// The game's own number for the season.
    season: u32,
}

impl FakeGame {
    pub fn new(at: i64) -> FakeGame {
        let mut g = FakeGame { at, player: "814971".into(), style: Style::Both, worn: Vec::new(), text: String::new(), bag: BTreeMap::new(), n: 0, season: 1601 };
        let _ = writeln!(g.text, "Log file open, {}", write_stamp(at));
        let _ = writeln!(g.text, "LogInit: Build: ++UE4+Release-4.26");
        g
    }

    /// The text written since the last call.
    pub fn take(&mut self) -> String {
        std::mem::take(&mut self.text)
    }

    /// Time passes. The game always has something to say, whatever the player does.
    pub fn wait(&mut self, ms: i64) {
        let until = self.at + ms;
        while self.at + 20_000 < until {
            self.at += 20_000;
            self.engine_line();
        }
        self.at = until;
    }

    /// Time passes with the game gone.
    pub fn gone(&mut self, ms: i64) {
        self.at += ms;
    }

    pub fn quit(&mut self) {
        self.line("ACoreGameMode@OnGameWillTerminate");
    }

    /// How the game's window starts: 0 fullscreen, 1 windowed fullscreen, 2 a window.
    pub fn mode(&mut self, n: u8) {
        let _ = writeln!(self.text, "{}[  0]LogTemp: [PreInitPCResolutionSettings] Set target resolution: Res: X=3440 Y=1440, Mode: {n}", write_stamp(self.at));
    }

    pub fn log_state(&mut self, on: bool) {
        self.line(&format!("Log@ LogState {} by LogStateManuallyModified", if on { "On" } else { "Off" }));
    }

    /// A page of the game opens or closes. It says so in all these ways.
    pub fn view(&mut self, name: &str, open: bool) {
        self.n += 1;
        let n = self.n;
        if open {
            self.line(&format!("PageBase@ OpenFlow0! Switch = true {name} {n}"));
            self.line(&format!("PageBase@ OpenView -1 10 {n}"));
            self.line(&format!("PageBase@ OpenFlow5! OpenView {name}"));
        } else {
            self.line(&format!("PageBase@ BackFlow0! Switch = true {n}_{name}Ctrl {n}"));
        }
        let now = if open { "Run" } else { "Destory" };
        self.line(&format!("TipMsgShowMgr@DispatchPageRunChange PageName = {name} , PageRunState = {now} "));
        self.line(&format!("{name} {now}"));
        if open {
            self.line(&format!("PageBase@ OpenView {n}_{name}Ctrl nil {n}"));
        }
    }

    /// Closes the game and opens it again: a new log, the same bag.
    pub fn restart(&mut self) -> String {
        let old = self.take();
        let _ = writeln!(self.text, "Log file open, {}", write_stamp(self.at));
        old
    }

    pub fn line(&mut self, msg: &str) {
        self.n += 1;
        let _ = writeln!(self.text, "{}[{:3}]TLLua: Display: [Game] {msg}", write_stamp(self.at), self.n % 1000);
        self.at += 1;
    }

    /// What the log is full of when logging is off: engine lines, nothing from the game itself.
    pub fn engine_line(&mut self) {
        self.n += 1;
        let _ = writeln!(self.text, "{}[{:3}]LogStreaming: Display: FlushAsyncLoading: 1 QueuedPackages, 0 AsyncPackages", write_stamp(self.at), self.n % 1000);
        self.at += 1;
    }

    pub fn noise(&mut self, n: usize) {
        for _ in 0..n {
            self.line("UIManager@ tick");
        }
    }

    fn message(&mut self, dir: &str, action: &str, syn: u32, tree: &[String]) {
        self.line(&format!("----Socket {dir} STT----{action}----SynId = {syn}"));
        for t in tree {
            let _ = writeln!(self.text, "{t}");
        }
        self.line(&format!("----Socket {dir} End----"));
    }

    /// The next season: a new character with nothing in the bag.
    pub fn new_season(&mut self) {
        self.season += 100;
        self.bag.clear();
    }

    pub fn login(&mut self, name: &str) {
        let player = self.player.clone();
        let mut tree = vec![format!("+player+PlayerId [{player}]"), format!("|      +SeasonId [{}]", self.season), format!("|      +Name [{name}]"), "|      +Level [95]".into()];
        for (n, p) in self.worn.iter().enumerate() {
            let item = format!("+bag+wearItems+{}+Item", n + 1);
            tree.push(format!("+bag+wearItems+{}+Index [{}]", n + 1, p.place));
            tree.push(format!("{item}+BaseId [{}]", p.base));
            tree.push(format!("{item}+UniqueItmId [{}]", p.legendary));
            for (i, (id, rolled)) in p.lines.iter().enumerate() {
                tree.push(format!("{item}+Prefix+{}+Id [{id}]", i + 1));
                tree.extend(rolled.iter().enumerate().map(|(j, v)| format!("{item}+Prefix+{}+DynArgs+{} [{v:?}]", i + 1, j + 1)));
            }
        }
        self.message("RecvMessage", "GetPlayerData", 7, &tree);
    }

    fn arrive(&mut self, map: &str, visit: &str, kind: &str, town: bool) {
        self.line("SwitchBattleAreaUtil:_JoinFightSuccess()");
        let _ = writeln!(self.text, "+areaId [{visit}]\n+worldInitArgs+ownerPlayerId [{}]\n|             +seed [15]\n+mapId [{map}]", self.player);
        if !kind.is_empty() {
            let _ = writeln!(self.text, "+maptype [{kind}]");
        }
        if town {
            let _ = writeln!(self.text, "+checkType [MainCity]");
        }
        self.noise(4);
    }

    pub fn town(&mut self) {
        self.arrive("111000", "110_hideout", "MainCity", true);
    }

    pub fn map(&mut self, map: &str, visit: &str) {
        self.arrive(map, &format!("{map}_{visit}"), "S4Map", false);
    }

    /// An area of the story. The game says nothing about what kind of place that is.
    pub fn story(&mut self, map: &str, visit: &str) {
        self.arrive(map, &format!("{map}_{visit}"), "", false);
    }

    /// Something inside the map, like a boss room.
    pub fn inside(&mut self, kind: &str, visit: &str) {
        self.arrive("3001", &format!("3001_{visit}"), kind, false);
    }

    /// Puts things in the bag without a word in the log.
    pub fn give(&mut self, page: i32, item: i64, n: i64) {
        self.change(page, item, n);
    }

    fn change(&mut self, page: i32, item: i64, by: i64) -> ((i32, i32), i64, bool) {
        let slot = self.bag.iter().find(|((p, _), (i, _, _))| *p == page && *i == item).map(|(k, _)| *k);
        let key = slot.unwrap_or_else(|| (page, (0..).find(|s| !self.bag.contains_key(&(page, *s))).unwrap()));
        self.n += 1;
        let uid = self.n;
        let stack = self.bag.entry(key).or_insert((item, 0, uid));
        let new = stack.1 == 0;
        stack.1 = (stack.1 + by).max(0);
        let now = stack.1;
        if now == 0 {
            self.bag.remove(&key);
        }
        (key, now, new)
    }

    fn tell(&mut self, page: i32, item: i64, by: i64) {
        let uid = self.bag.iter().find(|((p, _), (i, _, _))| *p == page && *i == item).map(|(_, s)| s.2).unwrap_or(self.n + 1);
        let ((page, slot), now, new) = self.change(page, item, by);
        if self.style != Style::BagMgr {
            let (verb, num) = match (now, new) {
                (0, _) => ("Delete", String::new()),
                (n, true) => ("Add", format!("BagNum={n} ")),
                (n, false) => ("Update", format!("BagNum={n} ")),
            };
            self.line(&format!("ItemChange@ {verb} Id={item}_{uid:08x} {num}in PageId={page} SlotId={slot}"));
        }
        if self.style != Style::ItemChange {
            if now == 0 {
                self.line(&format!("BagMgr@:RemoveBagItem PageId = {page} SlotId = {slot}"));
            } else {
                self.line(&format!("BagMgr@:Modfy BagItem PageId = {page} SlotId = {slot} ConfigBaseId = {item} Num = {now}"));
            }
        }
    }

    /// Which page the pretend bag keeps an item on.
    fn page_of(item: i64) -> i32 {
        if item == crate::FE { 102 } else { 103 }
    }

    fn block(&mut self, proto: &str, changes: &[(i64, i64)]) {
        self.line(&format!("ItemChange@ ProtoName={proto} start"));
        for (item, by) in changes {
            self.tell(Self::page_of(*item), *item, *by);
        }
        self.line(&format!("ItemChange@ ProtoName={proto} end"));
        self.noise(2);
    }

    pub fn pick(&mut self, items: &[(i64, i64)]) {
        self.block("PickItems", items);
    }

    pub fn pay(&mut self, items: &[(i64, i64)]) {
        let paid: Vec<(i64, i64)> = items.iter().map(|(i, n)| (*i, -n)).collect();
        self.block("Spv3Open", &paid);
    }

    /// Any other bag change: selling, buying, crafting.
    pub fn other(&mut self, proto: &str, items: &[(i64, i64)]) {
        self.block(proto, items);
    }

    /// The whole bag, the way it's told when you log in with Enable Log on. Pages with nothing on them are told too.
    pub fn tell_bag(&mut self) {
        for page in 100..=103 {
            self.line(&format!("ItemChange@ Reset PageId={page}"));
            let here: Vec<(i32, i64, i64, u32)> = self.bag.iter().filter(|((p, _), _)| *p == page).map(|((_, s), (i, n, u))| (*s, *i, *n, *u)).collect();
            for (slot, item, n, uid) in here {
                self.line(&format!("ItemChange@ Add Id={item}_{uid:08x} BagNum={n} in PageId={page} SlotId={slot}"));
            }
        }
        self.noise(80);
    }

    pub fn sort_bag(&mut self) {
        let stacks: Vec<_> = self.bag.iter().map(|(k, v)| (*k, *v)).collect();
        if self.style == Style::ItemChange {
            for page in [100, 102, 103] {
                self.line(&format!("ItemChange@ Reset PageId={page}"));
                for ((p, slot), (item, n, uid)) in stacks.iter().filter(|s| s.0 .0 == page) {
                    self.line(&format!("ItemChange@ Add Id={item}_{uid:08x} BagNum={n} in PageId={p} SlotId={slot}"));
                }
            }
        } else {
            for ((page, slot), (item, n, _)) in stacks {
                self.line(&format!("BagMgr@:InitBagData PageId = {page} SlotId = {slot} ConfigBaseId = {item} Num = {n}"));
            }
        }
        self.wait(4_000);
        self.noise(1);
    }

    pub fn search(&mut self, item: i64, units: &[f64]) {
        self.n += 1;
        let syn = 10_000 + self.n;
        self.message("SendMessage", "XchgSearchPrice", syn, &[format!("+filters+1+refer [{item}]")]);
        let mut tree = vec![format!("+prices+1+unitPrices+1 [{}]", units[0])];
        tree.extend(units.iter().enumerate().skip(1).map(|(i, u)| format!("|      |            +{} [{u}]", i + 1)));
        tree.push("|      | +currency [100300]".into());
        self.message("RecvMessage", "XchgSearchPrice", syn, &tree);
    }

    pub fn die(&mut self) {
        self.line("UIMgr@ Open FightFailureView");
    }

    /// What's in a part of the bag, place by place: which thing, and how many.
    pub fn places(&self, page: i32) -> Vec<(i32, i64, i64)> {
        self.bag.iter().filter(|((p, _), _)| *p == page).map(|((_, slot), (item, n, _))| (*slot, *item, *n)).collect()
    }

    /// Two things trade places.
    pub fn trade_places(&mut self, page: i32, a: i32, b: i32) {
        let (x, y) = (self.bag.remove(&(page, a)), self.bag.remove(&(page, b)));
        self.bag.extend(x.map(|s| ((page, b), s)).into_iter().chain(y.map(|s| ((page, a), s))));
    }

    pub fn has(&self, item: i64) -> i64 {
        self.bag.values().filter(|s| s.0 == item).map(|s| s.1).sum()
    }
}
