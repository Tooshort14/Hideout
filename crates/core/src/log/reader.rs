//! Log lines into what happened.
//!
//! The game tells the same bag change in two ways: `ItemChange@ ...` and `BagMgr@:...`. Either may be missing in a
//! game version, so both are read and each change says which one it came from (`Said`). The counting uses one of them,
//! never the sum.

use super::time::stamp;
use super::tree::Tree;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// The game's placeholder item, never something you own.
const PLACEHOLDER: i64 = 100200;
/// A block with no end line is over when the log has moved on this much.
const BLOCK_MS: i64 = 3_000;
/// Other lines that may sit between the lines of one list.
const GAP: u32 = 60;

/// The kind of an area the game says nothing about: a part of the story, and not a town or a map.
pub const STORY: &str = "Story";

#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// When, in ms since 1970 UTC.
    pub at: i64,
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EventKind {
    /// Whether "Enable Log" is on: the game says so itself when it starts, and its bag and trade messages prove it.
    Talking(bool),
    /// It also writes what it says to its server, like what you search in the trade house. It only does that for those
    /// who logged in with Enable Log on.
    Whole,
    /// A screen of the game opened or closed, by the game's own name for it. Told even with logging off.
    View { name: String, open: bool },
    /// The game started, and whether it has the whole screen to itself: then no other window can show over it.
    Started { fullscreen: bool },
    /// The game is closing.
    Closing,
    Login { player: String, name: String, season: String },
    /// The gear you're wearing, told when you log in.
    Worn(Vec<WornPiece>),
    /// Arrived somewhere. `area` is this visit's own id: the same map entered again keeps it.
    Area { map: String, area: String, kind: String, town: bool, owner: String },
    /// Stacks in the bag have new totals. `echo`: the same change was just told the other way too.
    Stacks { why: Why, said: Said, echo: bool, changes: Vec<StackChange> },
    /// Everything on one bag page, as after sorting the bag.
    Page { page: i32, stacks: Vec<StackChange> },
    /// The player looked up an item's price in the trade house.
    Price { item: i64, units: Vec<f64> },
    Died,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Why {
    Pickup,
    /// Paid to open or change a map.
    MapCost,
    /// The server changed something by itself.
    Push,
    /// Collected from the trade house.
    Sale,
    /// Swapped with an NPC.
    Exchange,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    ItemChange,
    BagMgr,
}

/// One stack's new total.
#[derive(Debug, Clone, PartialEq)]
pub struct StackChange {
    /// What it is; 0 when the line doesn't say (a slot was emptied).
    pub item: i64,
    pub page: i32,
    pub slot: i32,
    pub now: i64,
    /// The game says this stack is new, so there was nothing before it.
    pub new: bool,
}

/// A piece of gear you're wearing, in the game's own numbers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WornPiece {
    /// Where it's worn: 2 is the main weapon.
    pub place: i32,
    pub base: i64,
    /// Which legendary it is, or 0.
    pub legendary: i64,
    /// The number of each line, and what was rolled for it.
    pub lines: Vec<(i64, Vec<f64>)>,
}

/// A screen that opened or closed. The game has four ways to say it:
/// "Page@ OpenView PCBag" and "Page@ CloseView 3617_PCBagCtrl",
/// "PageBase@ OpenFlow5! OpenView VoidBeacon" and "PageBase@ BackFlow0! Switch = true 15414_VoidBeaconCtrl 1260244"
/// (around that come "PageBase@ OpenView -1 10 1259", which names nothing, and "PageBase@ OpenView 15414_VoidBeaconCtrl nil
/// 1259", the same screen again),
/// "TipMsgShowMgr@DispatchPageRunChange PageName = VoidPort , PageRunState = Run",
/// and "S9Taro Run", "S9Taro Hide" or, the game's own spelling, "S9Taro Destory".
fn screen_change(msg: &str) -> Option<(&str, bool)> {
    let state = |s: &str| match s {
        "Run" => Some(true),
        "Hide" | "Destory" | "Destroy" => Some(false),
        _ => None,
    };
    // "3617_PCBagCtrl"
    let closing = |w: &'_ str| -> Option<(usize, usize)> {
        let (n, name) = w.split_once('_')?;
        (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && name.len() > 4 && name.ends_with("Ctrl")).then_some((n.len() + 1, w.len() - 4))
    };
    if let Some((_, page)) = msg.split_once("PageName = ") {
        let (name, now) = page.split_once(" , PageRunState = ")?;
        return Some((name.trim(), state(now.trim())?));
    }
    if msg.starts_with("Page@ ") || msg.starts_with("PageBase@ ") {
        if let Some((_, name)) = msg.split_once("OpenView ") {
            let name = name.split_whitespace().next()?;
            let name = closing(name).map_or(name, |(a, b)| &name[a..b]);
            return name.starts_with(char::is_alphabetic).then_some((name, true));
        }
        return msg.split_whitespace().find_map(|w| closing(w).map(|(a, b)| (&w[a..b], false)));
    }
    let (name, now) = msg.trim_end().split_once(' ')?;
    name.starts_with(|c: char| c.is_ascii_uppercase()).then_some((name, state(now)?))
}

/// How the game's window starts, from "[PreInitPCResolutionSettings] Set target resolution: Res: X=3440 Y=1440, Mode: 1".
/// The numbers are the engine's own: 0 has the screen to itself, 1 is a window as big as the screen, 2 any other window.
fn display_mode(line: &str) -> Option<&str> {
    line.split_once("] Set target resolution: ")?.1.rsplit_once("Mode: ").map(|(_, m)| m.trim())
}

enum Block {
    Items { why: Why, layout: bool, at: i64, a: Vec<StackChange>, b: Vec<StackChange>, pages: BTreeMap<i32, Vec<StackChange>>, open_page: Option<i32> },
    Message { send: bool, action: String, syn: String, at: i64, lines: Vec<String> },
    Area { at: i64, lines: Vec<String>, quiet: u32 },
}

/// A list of a page's stacks printed outside any block.
struct Dump {
    at: i64,
    pages: BTreeMap<i32, Vec<StackChange>>,
    open_page: Option<i32>,
    gap: u32,
}

#[derive(Default)]
pub struct Reader {
    block: Option<Block>,
    dump: Option<Dump>,
    now: i64,
    talking: Option<bool>,
    whole: bool,
    /// Which item a price search was for, by message number.
    searches: HashMap<String, i64>,
    joined: bool,
    level: String,
}

impl Reader {
    pub fn new() -> Reader {
        Reader::default()
    }

    /// Goes on in the middle of a log, with what it had said about itself until there.
    pub fn going_on(talking: Option<bool>, whole: bool) -> Reader {
        Reader { talking, whole, ..Reader::default() }
    }

    /// The time of the last stamped line.
    pub fn now(&self) -> i64 {
        self.now
    }

    pub fn feed(&mut self, line: &str, out: &mut Vec<Event>) {
        let Some(at) = stamp(line) else {
            // A line without a time belongs to the message above it.
            match &mut self.block {
                Some(Block::Message { lines, action, .. }) if wanted(action) => lines.push(line.to_string()),
                Some(Block::Area { lines, quiet, .. }) => {
                    if is_tree(line) {
                        lines.push(line.to_string());
                        *quiet = 0;
                    }
                }
                _ => {}
            }
            return;
        };
        self.now = at;
        let late = match &self.block {
            Some(Block::Items { at: start, .. }) | Some(Block::Message { at: start, .. }) => at - start > BLOCK_MS,
            Some(Block::Area { quiet, .. }) => *quiet > 2,
            None => false,
        };
        if late {
            self.finish_block(out);
        }
        if self.dump.as_ref().is_some_and(|d| at - d.at > BLOCK_MS || d.gap > GAP) {
            self.finish_dump(out);
        }
        let Some(msg) = line.split_once("[Game]").map(|(_, m)| m.trim_start()) else {
            if let Some(mode) = display_mode(line) {
                out.push(Event { at, kind: EventKind::Started { fullscreen: mode == "0" } });
            }
            if let Some(Block::Area { quiet, .. }) = &mut self.block {
                *quiet += 1;
            }
            if let Some(d) = &mut self.dump {
                d.gap += 1;
            }
            return;
        };
        if is_tree(msg) {
            match &mut self.block {
                Some(Block::Message { lines, .. }) => lines.push(msg.to_string()),
                Some(Block::Area { lines, quiet, .. }) => {
                    lines.push(msg.to_string());
                    *quiet = 0;
                }
                _ => {}
            }
            return;
        }
        // Lines only the switched-on log has.
        let talk = ["ItemChange@", "BagMgr@", "SceneLevelMgr@", "SwitchBattleAreaUtil"].iter().any(|p| msg.starts_with(p)) || msg.contains("STT----");
        if talk {
            self.say(at, true, out);
        }
        if !self.whole && msg.contains("Socket") && msg.contains("STT----") {
            self.whole = true;
            out.push(Event { at, kind: EventKind::Whole });
        }
        if let Some(rest) = msg.strip_prefix("ItemChange@") {
            self.item_change(at, rest.trim_start(), out);
        } else if let Some(rest) = msg.strip_prefix("BagMgr@:") {
            self.bag_mgr(at, rest, out);
        } else if let Some((head, tail)) = msg.split_once("STT----") {
            self.finish_block(out);
            let action = tail.split("----").next().unwrap_or_default().trim().to_string();
            let syn = tail.rsplit('=').next().unwrap_or_default().trim().to_string();
            self.block = Some(Block::Message { send: head.contains("Send"), action, syn, at, lines: Vec::new() });
        } else if msg.contains("Message End----") || msg.contains("Msg End----") {
            self.finish_block(out);
        } else if msg.starts_with("SwitchBattleAreaUtil:_JoinFightSuccess") {
            self.finish_block(out);
            self.joined = true;
            self.block = Some(Block::Area { at, lines: Vec::new(), quiet: 0 });
        } else if let Some((_, ids)) = msg.split_once("LevelUid, LevelType, LevelId =") {
            self.level = ids.split_whitespace().next().unwrap_or_default().to_string();
        } else if let Some(state) = msg.strip_prefix("Log@ LogState ") {
            // "Log@ LogState Off by LogStateManuallyModified"
            match state.split_whitespace().next().unwrap_or_default().to_ascii_lowercase().as_str() {
                "on" => self.say(at, true, out),
                "off" => self.say(at, false, out),
                _ => {}
            }
        } else if let Some((name, open)) = screen_change(msg) {
            out.push(Event { at, kind: EventKind::View { name: name.to_string(), open } });
        } else if msg.contains("OnGameWillTerminate") {
            self.finish_block(out);
            self.finish_dump(out);
            out.push(Event { at, kind: EventKind::Closing });
        } else if let Some((_, path)) = msg.split_once("InMainLevelPath =").filter(|_| msg.contains("OpenMainWorld")) {
            // Only when the clearer message above is missing in this version of the game.
            if !self.joined {
                let path = path.trim();
                let town = is_town_path(path);
                let area = format!("{}#{at}", path.rsplit('/').next().unwrap_or(path));
                let map = std::mem::take(&mut self.level);
                out.push(Event { at, kind: EventKind::Area { map, area, kind: String::new(), town, owner: String::new() } });
            }
        } else {
            if msg.contains("FightFailureView") && msg.contains("Open") {
                out.push(Event { at, kind: EventKind::Died });
            }
            if let Some(Block::Area { quiet, .. }) = &mut self.block {
                *quiet += 1;
            }
            if let Some(d) = &mut self.dump {
                d.gap += 1;
            }
        }
    }

    /// The log has gone quiet: whatever was waiting for one more line is complete.
    pub fn quiet(&mut self, out: &mut Vec<Event>) {
        self.finish_dump(out);
        if !matches!(self.block, Some(Block::Message { .. })) {
            self.finish_block(out);
        }
    }

    fn say(&mut self, at: i64, on: bool, out: &mut Vec<Event>) {
        if self.talking != Some(on) {
            (self.talking, self.whole) = (Some(on), false);
            out.push(Event { at, kind: EventKind::Talking(on) });
        }
    }

    fn item_change(&mut self, at: i64, rest: &str, out: &mut Vec<Event>) {
        if let Some(proto) = rest.strip_prefix("ProtoName=") {
            let mut words = proto.split_whitespace();
            let (name, mark) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
            if mark.eq_ignore_ascii_case("start") {
                self.finish_block(out);
                self.finish_dump(out);
                self.block = Some(Block::Items {
                    why: why(name),
                    layout: name == "ResetItemsLayout",
                    at,
                    a: Vec::new(),
                    b: Vec::new(),
                    pages: BTreeMap::new(),
                    open_page: None,
                });
            } else if mark.eq_ignore_ascii_case("end") {
                self.finish_block(out);
            }
            return;
        }
        if let Some(page) = rest.strip_prefix("Reset").and_then(|r| number_after(r, "PageId")) {
            let page = page as i32;
            if let Some(Block::Items { pages, open_page, .. }) = &mut self.block {
                pages.insert(page, Vec::new());
                *open_page = Some(page);
            } else {
                let dump = self.dump.get_or_insert_with(|| Dump { at, pages: BTreeMap::new(), open_page: None, gap: 0 });
                dump.at = at;
                dump.gap = 0;
                dump.pages.insert(page, Vec::new());
                dump.open_page = Some(page);
            }
            return;
        }
        let Some(change) = item_line(rest) else { return };
        match (&mut self.block, &mut self.dump) {
            (Some(Block::Items { a, pages, open_page, .. }), _) => match open_page {
                Some(page) if *page == change.page => pages.entry(*page).or_default().push(change),
                _ => a.push(change),
            },
            (_, Some(dump)) if dump.open_page == Some(change.page) => {
                dump.at = at;
                dump.gap = 0;
                dump.pages.entry(change.page).or_default().push(change);
            }
            _ => out.push(Event { at, kind: EventKind::Stacks { why: Why::Other, said: Said::ItemChange, echo: false, changes: vec![change] } }),
        }
    }

    fn bag_mgr(&mut self, at: i64, rest: &str, out: &mut Vec<Event>) {
        let (Some(page), Some(slot)) = (number_after(rest, "PageId"), number_after(rest, "SlotId")) else { return };
        let item = number_after(rest, "ConfigBaseId").unwrap_or(0);
        let change = StackChange { item, page: page as i32, slot: slot as i32, now: number_after(rest, "Num").unwrap_or(0).max(0), new: false };
        if rest.starts_with("InitBagData") {
            let again = self.dump.as_ref().is_some_and(|d| d.pages.get(&change.page).is_some_and(|s| s.iter().any(|c| c.slot == change.slot)));
            if again {
                self.finish_dump(out);
            }
            let dump = self.dump.get_or_insert_with(|| Dump { at, pages: BTreeMap::new(), open_page: None, gap: 0 });
            dump.at = at;
            dump.gap = 0;
            dump.pages.entry(change.page).or_default().push(change);
            return;
        }
        if !(rest.starts_with("Modfy") || rest.starts_with("Modify") || rest.starts_with("RemoveBagItem")) {
            return;
        }
        match &mut self.block {
            Some(Block::Items { b, .. }) => b.push(change),
            _ => out.push(Event { at, kind: EventKind::Stacks { why: Why::Other, said: Said::BagMgr, echo: false, changes: vec![change] } }),
        }
    }

    fn finish_dump(&mut self, out: &mut Vec<Event>) {
        if let Some(dump) = self.dump.take() {
            push_pages(dump.at, dump.pages, out);
        }
    }

    fn finish_block(&mut self, out: &mut Vec<Event>) {
        match self.block.take() {
            None => {}
            Some(Block::Items { why, layout, at, a, b, pages, .. }) => {
                push_pages(at, pages, out);
                let why = if layout { Why::Other } else { why };
                let both = !a.is_empty();
                for (said, echo, changes) in [(Said::ItemChange, false, a), (Said::BagMgr, both, b)] {
                    if !changes.is_empty() {
                        out.push(Event { at, kind: EventKind::Stacks { why, said, echo, changes } });
                    }
                }
            }
            Some(Block::Area { at, lines, .. }) => {
                let t = Tree::parse(lines.iter().map(String::as_str));
                let get = |p: &[&str]| t.get(p).unwrap_or_default().to_string();
                let (mut kind, check) = (get(&["maptype"]), get(&["checkType"]));
                let (area, map) = (get(&["areaId"]), get(&["mapId"]));
                let town = kind == "MainCity" || check == "MainCity" || area.is_empty() || area.to_lowercase().contains("hideout");
                // Maps have numbers over a million.
                if !town && kind.is_empty() && check.is_empty() && map.len() < 7 {
                    kind = STORY.into();
                }
                out.push(Event { at, kind: EventKind::Area { map, area, kind, town, owner: get(&["worldInitArgs", "ownerPlayerId"]) } });
            }
            Some(Block::Message { send, action, syn, at, lines }) => {
                let t = Tree::parse(lines.iter().map(String::as_str));
                match (action.as_str(), send) {
                    ("XchgSearchPrice", true) => {
                        // A search with its own conditions (certain affixes, a rarity) isn't the item's plain price.
                        let plain = t.all(|p| p.len() > 3 && p[0] == "filters" && p[2] == "params").next().is_none();
                        let item = t.get(&["filters", "1", "refer"]).and_then(|v| v.parse().ok());
                        if self.searches.len() > 50 {
                            self.searches.clear();
                        }
                        match item {
                            Some(item) if plain => self.searches.insert(syn, item),
                            _ => self.searches.remove(&syn),
                        };
                    }
                    ("XchgSearchPrice", false) => {
                        let Some(item) = self.searches.remove(&syn) else { return };
                        let units: Vec<f64> = fe_prices(&t);
                        if !units.is_empty() {
                            out.push(Event { at, kind: EventKind::Price { item, units } });
                        }
                    }
                    ("GetPlayerData", false) => {
                        let get = |k: &str| t.get(&["player", k]).unwrap_or_default().to_string();
                        let player = get("playerId");
                        if !player.is_empty() {
                            out.push(Event { at, kind: EventKind::Login { player, name: get("name"), season: get("seasonId") } });
                        }
                        let worn = worn(&t);
                        if !worn.is_empty() {
                            out.push(Event { at, kind: EventKind::Worn(worn) });
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// What you wear, by place: `+bag+wearItems+1+Item+Prefix+2+Id [51440331]`.
fn worn(t: &Tree) -> Vec<WornPiece> {
    // In the order the game shows them. What every item of a kind has (BaseAttrAffix) isn't told by a line of its own.
    const GROUPS: [&str; 6] = ["fixedbaseaffix", "baseaffix", "prefix", "suffix", "enchantaffixs", "chipaffix"];
    #[derive(Default)]
    struct Piece {
        numbers: HashMap<&'static str, i64>,
        lines: BTreeMap<(usize, String, i64), (i64, BTreeMap<i64, f64>)>,
    }
    let is = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let mut pieces: BTreeMap<i64, Piece> = BTreeMap::new();
    for (path, value) in t.all(|p| p.len() > 3 && is(&p[0], "bag") && is(&p[1], "wearItems")) {
        let Ok(n) = path[2].parse() else { continue };
        let piece = pieces.entry(n).or_default();
        let of_item = is(&path[3], "Item");
        let mut number = |key: &'static str| if let Ok(v) = value.parse() { piece.numbers.insert(key, v); };
        match &path[4..] {
            [] if is(&path[3], "Index") => number("place"),
            [key] if of_item && is(key, "BaseId") => number("base"),
            [key] if of_item && is(key, "UniqueItmId") => number("legendary"),
            [group, line, key, rest @ ..] if of_item => {
                let group = group.to_lowercase();
                let Some(line) = line.parse().ok().filter(|_| group.contains("fix") && group != "baseattraffix" && !group.ends_with("slots")) else { continue };
                let order = GROUPS.iter().position(|g| *g == group).unwrap_or(GROUPS.len());
                let line = piece.lines.entry((order, group, line)).or_default();
                match rest {
                    [] if is(key, "Id") => line.0 = value.parse().unwrap_or(0),
                    [i] if is(key, "DynArgs") => {
                        if let (Ok(i), Ok(v)) = (i.parse(), value.parse()) {
                            line.1.insert(i, v);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let whole = |p: Piece| {
        let n = |k: &str| p.numbers.get(k).copied();
        let lines = p.lines.values().filter(|l| l.0 > 0).map(|(id, rolled)| (*id, rolled.values().copied().collect())).collect();
        Some(WornPiece { place: n("place").unwrap_or(0) as i32, base: n("base")?, legendary: n("legendary").unwrap_or(0), lines })
    };
    let mut out: Vec<WornPiece> = pieces.into_values().filter_map(whole).collect();
    out.sort_by_key(|p| p.place);
    out
}

/// Unit prices in FE from a price search's answer. The currency comes before the prices in some game versions and
/// after them in others; without one at all, FE is meant.
fn fe_prices(t: &Tree) -> Vec<f64> {
    let mut lists: BTreeMap<String, (Option<String>, Vec<f64>)> = BTreeMap::new();
    for (path, value) in t.all(|p| p.len() >= 3 && p[0] == "prices") {
        let list = lists.entry(path[1].clone()).or_default();
        if path[2] == "currency" {
            list.0 = Some(value.to_string());
        } else if path[2] == "unitPrices" && path.len() == 4 {
            list.1.extend(value.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0));
        }
    }
    let fe = crate::FE.to_string();
    lists.into_values().filter(|(c, _)| c.as_ref().is_none_or(|c| *c == fe)).flat_map(|(_, v)| v).collect()
}

fn push_pages(at: i64, pages: BTreeMap<i32, Vec<StackChange>>, out: &mut Vec<Event>) {
    for (page, mut stacks) in pages {
        stacks.retain(|s| s.item != PLACEHOLDER && s.item > 0 && s.now > 0);
        out.push(Event { at, kind: EventKind::Page { page, stacks } });
    }
}

fn why(proto: &str) -> Why {
    match proto {
        "PickItem" | "PickItems" => Why::Pickup,
        "Spv3Open" | "Spv3RefreshAffix" | "ClimbTowerOpen" => Why::MapCost,
        "Push2" => Why::Push,
        "XchgReceive" => Why::Sale,
        "ExchangeItem" => Why::Exchange,
        _ => Why::Other,
    }
}

/// `Update Id=100300_aa BagNum=120 in PageId=102 SlotId=3`
fn item_line(rest: &str) -> Option<StackChange> {
    let verb = rest.split_whitespace().next()?;
    if !["Add", "Update", "Delete"].contains(&verb) {
        return None;
    }
    let id = rest.split_once("Id=")?.1;
    let item: i64 = id.split(['_', ' ']).next()?.parse().ok()?;
    if item == PLACEHOLDER {
        return None;
    }
    let page = number_after(rest, "PageId")? as i32;
    let slot = number_after(rest, "SlotId")? as i32;
    let now = if verb == "Delete" { 0 } else { number_after(rest, "BagNum").unwrap_or(1).max(0) };
    Some(StackChange { item, page, slot, now, new: verb == "Add" })
}

/// The number after `key=` or `key = `.
fn number_after(text: &str, key: &str) -> Option<i64> {
    let mut from = 0;
    while let Some(i) = text[from..].find(key) {
        let start = from + i;
        let after = text[start + key.len()..].trim_start();
        let own_word = start == 0 || !text.as_bytes()[start - 1].is_ascii_alphanumeric();
        if let Some(v) = after.strip_prefix('=').filter(|_| own_word) {
            let v = v.trim_start();
            let end = v.char_indices().find(|(i, c)| !(c.is_ascii_digit() || (*i == 0 && *c == '-'))).map_or(v.len(), |(i, _)| i);
            return v[..end].parse().ok();
        }
        from = start + key.len();
    }
    None
}

fn is_tree(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with('+') || t.starts_with('|')
}

fn wanted(action: &str) -> bool {
    matches!(action, "XchgSearchPrice" | "GetPlayerData")
}

/// Hideouts, towns and menus in level paths. The names are the developers' own (pinyin).
fn is_town_path(path: &str) -> bool {
    let p = path.to_lowercase();
    ["hideout", "town", "lobby", "zhucheng", "yujinzhixibinansuo", "/ui/", "loginscene"].iter().any(|t| p.contains(t))
        || (p.contains("shengtingzhuangyuan") && !p.contains("shengtingzhuangyuan000"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Event> {
        let (mut r, mut out) = (Reader::new(), Vec::new());
        for l in text.lines() {
            r.feed(l, &mut out);
        }
        r.quiet(&mut out);
        out.retain(|e| !matches!(e.kind, EventKind::Talking(_) | EventKind::Whole));
        out
    }
    fn stack(item: i64, page: i32, slot: i32, now: i64) -> StackChange {
        StackChange { item, page, slot, now, new: false }
    }
    fn new_stack(item: i64, page: i32, slot: i32, now: i64) -> StackChange {
        StackChange { new: true, ..stack(item, page, slot, now) }
    }

    #[test]
    fn a_price_search_the_way_this_season_writes_it() {
        // The channel has another name now, and every line its own time.
        let line = |m: &str| format!("[2026.12.06-21.30.24:436][425]TLNetGame: Display: [Game] {m}\n");
        let text: String = [
            "----Socket SendMessage STT----XchgSearchPrice----SynId = 3720", "", "+filters+1+key [4]", "|       | +refer [10200]", "+typ3 [58]", "----Socket SendMessage End----",
            "----Socket RecvMessage STT----XchgSearchPrice----SynId = 3720", "", "+prices+1+currency [100300]", "|      | +unitPrices+1 [0.4]", "|      | |          +2 [0.404]", "|      | |          +3 [0.45]", "+errCode",
            "+itemGoldId [10200]", "----Socket RecvMessage End----",
        ]
        .iter()
        .map(|m| line(m))
        .collect();
        let e = read(&text);
        assert_eq!(e.iter().map(|e| e.kind.clone()).collect::<Vec<_>>(), [EventKind::Price { item: 10200, units: vec![0.4, 0.404, 0.45] }]);
    }

    #[test]
    fn the_gear_you_wear_when_you_log_in() {
        let tree = "\
[2026.12.26-23.32.42:042][942]TLNetGame: Display: [Game] ----Socket RecvMessage STT----GetPlayerData----SynId = 9
[2026.12.26-23.32.42:051][942]TLNetGame: Display: [Game] 
+seasonHandBook+infos+1+level [66]
+bag+wearItems+1+PageId [-1]
|   |         | +Index [10]
|   |         | +Item+Level [80]
|   |         | |    +Id [4009_80e8cef7-d1f7-11f1-a100-0000000000c9]
|   |         | |    +BaseAttrAffix+1+DynArgs+1 [1615.0]
|   |         | |    |             | +Version [89]
|   |         | |    |             | +Id [590009]
|   |         | |    +Suffix+1+DynArgs+1 [3.0]
|   |         | |    |      | |       +2 [2.0]
|   |         | |    |      | +Version [89]
|   |         | |    |      | +Id [51440351]
|   |         | |    +UniqueItmId [112403]
|   |         | |    +BaseId [4009]
|   |         | |    +Prefix+1+DynArgs+1 [20.0]
|   |         | |    |      | +Version [89]
|   |         | |    |      | +Id [56440321]
|   |         | |    |      +2+DynArgs+1 [50.0]
|   |         | |    |      | +Version [89]
|   |         | |    |      | +Id [51440331]
|   |         | |    +DreamAffixExclusive
|   |         | |    +AffixNum [4]
|   |         +2+PageId [-1]
|   |         | +Index [2]
|   |         | +Item+Status+1 [FORGE_PRECISE]
|   |         | |    +SuffixSlots+1+affixId [140061800]
|   |         | |    +ChipAffix+1+DynArgs+1 [25.0]
|   |         | |    |         | +Id [160504006]
|   |         | |    +UniqueItmId [0]
|   |         | |    +EnchantAffixs+1+source [13]
|   |         | |    |             | +Id [3502007]
|   |         | |    +BaseAffix+1+DynArgs+1 [8.0]
|   |         | |    |         | +Id [1500617]
|   |         | |    +BaseId [419]
|   +wareHousePageNum+1+value [2]
|   +bags+1+bagItems+1+PageId [100]
|   |    | |        | +Item+BaseId [261003]
|   |    | |        | |    +Prefix+1+Id [771005001]
+player+PlayerId [814971]
|      +SeasonId [1601]
|      +Name [Moose]
[2026.12.26-23.32.42:060][942]TLNetGame: Display: [Game] ----Socket RecvMessage End----";
        let e = read(tree);
        assert_eq!(e[0].kind, EventKind::Login { player: "814971".into(), name: "Moose".into(), season: "1601".into() });
        assert_eq!(
            e[1].kind,
            EventKind::Worn(vec![
                WornPiece { place: 2, base: 419, legendary: 0, lines: vec![(1500617, vec![8.0]), (3502007, vec![]), (160504006, vec![25.0])] },
                WornPiece { place: 10, base: 4009, legendary: 112403, lines: vec![(56440321, vec![20.0]), (51440331, vec![50.0]), (51440351, vec![3.0, 2.0])] },
            ])
        );
        assert_eq!(e.len(), 2);
        // Nothing worn, or a game that doesn't tell: nothing is said about it.
        let bare = read("[2026.12.26-23.32.42:042][942]TLNetGame: Display: [Game] ----Socket RecvMessage STT----GetPlayerData----SynId = 9\n+player+PlayerId [814971]\n[2026.12.26-23.32.42:060][942]TLNetGame: Display: [Game] ----Socket RecvMessage End----");
        assert_eq!(bare.len(), 1);
    }

    #[test]
    fn whether_it_writes_what_it_says_to_its_server_is_told_once() {
        let (mut r, mut out) = (Reader::new(), Vec::new());
        let mut feed = |r: &mut Reader, m: &str| {
            out.clear();
            r.feed(&format!("[2026.12.24-19.08.54:794][837]TLShipping: Display: [Game] {m}"), &mut out);
            r.quiet(&mut out);
            out.iter().map(|e| e.kind.clone()).collect::<Vec<_>>()
        };
        let sent = "----Socket SendMessage STT----XchgReceive----SynId = 12";
        assert_eq!(feed(&mut r, "BagMgr@:Modfy BagItem PageId = 102 SlotId = 0 ConfigBaseId = 100300 Num = 775")[0], EventKind::Talking(true));
        assert_eq!(feed(&mut r, "PageStack@ -----PageStack-----STT"), []);
        assert_eq!(feed(&mut r, sent), [EventKind::Whole]);
        assert_eq!(feed(&mut r, sent), []);
        assert_eq!(feed(&mut r, "Log@ LogState Off by LogStateManuallyModified"), [EventKind::Talking(false)]);
        assert_eq!(feed(&mut r, sent), [EventKind::Talking(true), EventKind::Whole]);
    }

    #[test]
    fn pickup_block() {
        let e = read("\
[2026.10.25-10.00.00:001][  1]TLGame: Display: [Game] ItemChange@ ProtoName=PickItems start
[2026.10.25-10.00.00:002][  1]TLGame: Display: [Game] ItemChange@ Update Id=100300_aa BagNum=120 in PageId=102 SlotId=3
[2026.10.25-10.00.00:002][  1]TLGame: Display: [Game] BagMgr@:Modfy BagItem PageId = 102 SlotId = 3 ConfigBaseId = 100300 Num = 120
[2026.10.25-10.00.00:003][  1]TLGame: Display: [Game] ItemChange@ Add Id=5011_bb BagNum=2 in PageId=103 SlotId=0
[2026.10.25-10.00.00:004][  1]TLGame: Display: [Game] ItemChange@ Add Id=100200_cc BagNum=1 in PageId=103 SlotId=1
[2026.10.25-10.00.00:005][  1]TLGame: Display: [Game] ItemChange@ ProtoName=PickItems end");
        assert_eq!(e.len(), 2, "{e:?}");
        assert_eq!(e[0].kind, EventKind::Stacks { why: Why::Pickup, said: Said::ItemChange, echo: false, changes: vec![stack(100300, 102, 3, 120), new_stack(5011, 103, 0, 2)] });
        assert_eq!(e[1].kind, EventKind::Stacks { why: Why::Pickup, said: Said::BagMgr, echo: true, changes: vec![stack(100300, 102, 3, 120)] });
    }

    #[test]
    fn category_prefix_varies() {
        for cat in ["GameLog", "TLLua", "TLShipping", "TLNetGame"] {
            let e = read(&format!("[2026.10.25-10.00.00:002][  1]{cat}: Display: [Game] BagMgr@:RemoveBagItem PageId = 103 SlotId = 39"));
            assert_eq!(e[0].kind, EventKind::Stacks { why: Why::Other, said: Said::BagMgr, echo: false, changes: vec![stack(0, 103, 39, 0)] }, "{cat}");
        }
    }

    #[test]
    fn bag_sort_snapshot_both_styles() {
        let e = read("\
[2026.10.25-10.00.00:001][1]TLLua: Display: [Game] BagMgr@:InitBagData PageId = 102 SlotId = 0 ConfigBaseId = 100300 Num = 609
[2026.10.25-10.00.00:001][1]TLLua: Display: [Game] UIManager@ tick
[2026.10.25-10.00.00:002][1]TLLua: Display: [Game] BagMgr@:InitBagData PageId = 102 SlotId = 1 ConfigBaseId = 5011 Num = 3
[2026.10.25-10.00.00:002][1]TLLua: Display: [Game] BagMgr@:InitBagData PageId = 103 SlotId = 0 ConfigBaseId = 400015 Num = 20
[2026.10.25-10.00.09:000][1]TLLua: Display: [Game] ItemChange@ Reset PageId=102
[2026.10.25-10.00.09:002][1]TLLua: Display: [Game] ItemChange@ Add Id=100300_aa BagNum=50 in PageId=102 SlotId=0
[2026.10.25-10.00.09:003][1]TLLua: Display: [Game] ItemChange@ Reset PageId=103
[2026.10.25-10.00.09:004][1]TLLua: Display: [Game] ItemChange@ Add Id=5011_bb BagNum=3 in PageId=103 SlotId=0");
        let pages: Vec<_> = e.iter().map(|e| match &e.kind { EventKind::Page { page, stacks } => (*page, stacks.len()), k => panic!("{k:?}") }).collect();
        assert_eq!(pages, [(102, 2), (103, 1), (102, 1), (103, 1)]);
    }

    #[test]
    fn sorting_twice_in_a_row_is_two_snapshots() {
        let one = "[2026.10.25-10.00.00:001][1]TLLua: Display: [Game] BagMgr@:InitBagData PageId = 102 SlotId = 0 ConfigBaseId = 100300 Num = 609\n";
        let two = "[2026.10.25-10.00.00:901][1]TLLua: Display: [Game] BagMgr@:InitBagData PageId = 102 SlotId = 0 ConfigBaseId = 100300 Num = 610\n";
        let e = read(&format!("{one}{two}"));
        assert_eq!(e.len(), 2);
        assert!(matches!(&e[1].kind, EventKind::Page { stacks, .. } if stacks.len() == 1 && stacks[0].now == 610));
    }

    #[test]
    fn area_tree() {
        let e = read("\
[2026.10.25-10.00.00:001][  1]TLGame: Display: [Game] SwitchBattleAreaUtil:_JoinFightSuccess()
+areaId [1061100_df24]
+worldInitArgs+ownerPlayerId [814971]
|             +seed [1532]
+mapId [1061100]
+maptype [S4Map]
[2026.10.25-10.00.00:002][  1]TLGame: Display: [Game] a
[2026.10.25-10.00.05:002][  1]TLGame: Display: [Game] SwitchBattleAreaUtil:_JoinFightSuccess()
+areaId [110_hideout]
+mapId [111000]
+maptype [MainCity]
+checkType [MainCity]");
        assert_eq!(e[0].kind, EventKind::Area { map: "1061100".into(), area: "1061100_df24".into(), kind: "S4Map".into(), town: false, owner: "814971".into() });
        assert!(matches!(&e[1].kind, EventKind::Area { town: true, .. }));
    }

    #[test]
    fn a_town_a_map_and_the_story() {
        // How season 14 writes them: a town says so, a map says what kind, and the story says nothing.
        let area = |id: &str, more: &str| {
            let e = read(&format!("[2026.12.27-00.02.20:478][302]TLLua: Display: [Game] SwitchBattleAreaUtil:_JoinFightSuccess()\n[2026.12.27-00.02.20:478][302]TLLua: Display: [Game] \n+areaId [440567243307221004]\n+errCode\n+mapId [{id}]\n{more}+worldInitArgs+ownerPlayerId [98]"));
            match &e[0].kind { EventKind::Area { kind, town, .. } => (kind.clone(), *town), k => panic!("{k:?}") }
        };
        assert_eq!(area("111000", "+checkType [MainCity]\n"), ("".into(), true));
        assert_eq!(area("1091101", "+maptype [Mystic]\n"), ("Mystic".into(), false));
        assert_eq!(area("110001", ""), (STORY.into(), false));
        assert_eq!(area("1091101", ""), ("".into(), false), "a map's number, whatever it doesn't say");
    }

    #[test]
    fn older_area_lines_when_the_clear_one_is_missing() {
        let e = read("\
[2026.10.25-10.00.00:001][  1]TLShipping: Display: [Game] LevelMgr@ LevelUid, LevelType, LevelId = 1091000 11 5001
[2026.10.25-10.00.00:002][  1]TLLua: Display: [Game] SceneLevelMgr@ OpenMainWorld END! InMainLevelPath = /Game/Art/Maps/02KD/KD_X/KD_X
[2026.10.25-10.04.00:002][  1]TLLua: Display: [Game] SceneLevelMgr@ OpenMainWorld END! InMainLevelPath = /Game/Art/Maps/01SD/XZ_YuJinZhiXiBiNanSuo200/XZ_YuJinZhiXiBiNanSuo200");
        assert!(matches!(&e[0].kind, EventKind::Area { town: false, map, .. } if map == "1091000"));
        assert!(matches!(&e[1].kind, EventKind::Area { town: true, .. }));
    }

    #[test]
    fn what_the_game_says_about_itself() {
        // Lines from a real log with logging off.
        let text = "\
[2026.11.11-12.18.51:158][181]TLShipping: Display: [Game] Log@ LogState off by DisableLogChannel
[2026.11.11-12.18.51:158][181]TLShipping: Display: [Game] Log@ LogState Off by LogStateManuallyModified
[2026.11.11-12.21.10:306][714]TLShipping: Display: [Game] Page@ OpenView PCBag
[2026.11.11-12.21.19:306][714]TLShipping: Display: [Game] Page@ CloseView 3617_PCBagCtrl
[2026.11.11-12.21.51:074][222]TLShipping: Display: [Game] ACoreGameMode@OnGameWillTerminate";
        let (mut r, mut out) = (Reader::new(), Vec::new());
        text.lines().for_each(|l| r.feed(l, &mut out));
        let kinds: Vec<EventKind> = out.into_iter().map(|e| e.kind).collect();
        let view = |open| EventKind::View { name: "PCBag".into(), open };
        assert_eq!(kinds, [EventKind::Talking(false), view(true), view(false), EventKind::Closing]);
    }

    #[test]
    fn the_display_mode_it_started_in() {
        let mode = |n: u8| {
            let mut out = Vec::new();
            let mut r = Reader::new();
            // The first of these is from a real log. The other names the same numbers without setting anything.
            r.feed(&format!("[2026.11.11-19.39.28:131][  0]LogTemp: [PreInitPCResolutionSettings] Set target resolution: Res: X=3440 Y=1440, Mode: {n}"), &mut out);
            r.feed("[2026.11.11-19.39.27:827][  0]LogTemp: [PreInitPCResolutionSettings] CurResolution: Res: X=3440 Y=1440, Mode: 0", &mut out);
            out.into_iter().map(|e| e.kind).collect::<Vec<_>>()
        };
        assert_eq!(mode(1), [EventKind::Started { fullscreen: false }]);
        assert_eq!(mode(2), [EventKind::Started { fullscreen: false }]);
        assert_eq!(mode(0), [EventKind::Started { fullscreen: true }]);
    }

    #[test]
    fn screens_in_all_four_ways() {
        let said = |m: &str| screen_change(m).map(|(n, o)| (n.to_string(), o));
        let is = |n: &str, o: bool| Some((n.to_string(), o));
        assert_eq!(said("Page@ OpenView PCBag"), is("PCBag", true));
        assert_eq!(said("PageBase@ OpenView 2253_ViewPlayerBDReferenceCtrl nil 45476"), is("ViewPlayerBDReference", true));
        assert_eq!(said("PageBase@ OpenView -1 10 88718"), None);
        assert_eq!(said("Page@ CloseView 3617_PCBagCtrl"), is("PCBag", false));
        assert_eq!(said("PageBase@ OpenFlow5! OpenView VoidBeacon"), is("VoidBeacon", true));
        assert_eq!(said("PageBase@ BackFlow0! Switch = true 15414_VoidBeaconCtrl 1260244"), is("VoidBeacon", false));
        assert_eq!(said("TipMsgShowMgr@DispatchPageRunChange PageName = VoidPort , PageRunState = Run "), is("VoidPort", true));
        assert_eq!(said("TipMsgShowMgr@DispatchPageRunChange PageName = VoidPort , PageRunState = Destory "), is("VoidPort", false));
        assert_eq!(said("S9Taro Run"), is("S9Taro", true));
        assert_eq!(said("S13GamePlayMain Hide"), is("S13GamePlayMain", false));
        assert_eq!(said("S9Taro HandleOrderAni Start Step=3 Type=MoveTo"), None);
        assert_eq!(said("UIManager@ tick"), None);
        assert_eq!(said("PageBase@ BackFlow0! Switch = false"), None);
    }

    const SEARCH: &str = "\
[2026.10.25-10.00.00:001][1]GameLog: Display: [Game] ----Socket SendMessage STT----XchgSearchPrice----SynId = 11942
+filters+1+refer [5011]
[2026.10.25-10.00.00:002][1]GameLog: Display: [Game] ----Socket SendMessage End----
[2026.10.25-10.00.00:003][1]GameLog: Display: [Game] ----Socket RecvMessage STT----XchgSearchPrice----SynId = 11942
+prices+1+currency [100300]
         +unitPrices+1 [10]
         |          +2 [12]
         |          +3 [12.5]
[2026.10.25-10.00.00:004][1]GameLog: Display: [Game] ----Socket RecvMessage End----";

    #[test]
    fn price_search_reply() {
        let e = read(SEARCH);
        assert_eq!(e[0].kind, EventKind::Price { item: 5011, units: vec![10.0, 12.0, 12.5] });
    }

    #[test]
    fn a_search_with_conditions_is_no_plain_price() {
        let e = read(&SEARCH.replace("+filters+1+refer [5011]", "+filters+1+refer [5011]\n|       +2+key [32]\n|       | +params+1+min [3]"));
        assert!(e.is_empty(), "{e:?}");
    }

    #[test]
    fn currency_after_the_prices() {
        let e = read(&SEARCH.replace("+prices+1+currency [100300]\n         +unitPrices+1 [10]", "+prices+1+unitPrices+1 [10]").replace("+3 [12.5]", "+3 [12.5]\n         +currency [100300]"));
        assert!(matches!(&e[0].kind, EventKind::Price { units, .. } if units.len() == 3), "{e:?}");
    }

    #[test]
    fn login_block() {
        let e = read("\
[2026.10.25-10.00.00:001][1]GameLog: Display: [Game] ----Socket RecvMessage STT----GetPlayerData----SynId = 5
+player+PlayerId [814971]
|      +SeasonId [1601]
|      +Name [Moose]
[2026.10.25-10.00.00:002][1]GameLog: Display: [Game] ----Socket RecvMessage End----");
        assert_eq!(e[0].kind, EventKind::Login { player: "814971".into(), name: "Moose".into(), season: "1601".into() });
    }

    #[test]
    fn a_block_without_an_end_still_ends() {
        let e = read("\
[2026.10.25-10.00.00:001][  1]TLGame: Display: [Game] ItemChange@ ProtoName=PickItems start
[2026.10.25-10.00.00:002][  1]TLGame: Display: [Game] ItemChange@ Update Id=100300_aa BagNum=120 in PageId=102 SlotId=3
[2026.10.25-10.00.09:002][  1]TLGame: Display: [Game] ItemChange@ Update Id=100300_aa BagNum=20 in PageId=102 SlotId=3");
        assert!(matches!(&e[0].kind, EventKind::Stacks { why: Why::Pickup, .. }));
        assert!(matches!(&e[1].kind, EventKind::Stacks { why: Why::Other, .. }));
    }
}
