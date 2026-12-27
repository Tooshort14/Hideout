//! Builds you copy, your own gear next to them, and the crafting window.

use crate::minigames::Still;
use crate::{clock, net, Engine, State};
use base64::Engine as _;
use hideout_boards::Game;
use hideout_core::builds::{compare, from_tob1, link_id, two_hands, Build, Piece, Slot};
use hideout_core::gear::{self, Again};
use hideout_core::lines::{alike, catalog_path, shape, Catalog};
use hideout_core::log::WornPiece;
use hideout_sight::{card, Frame, Pc, Rect};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

#[derive(Default)]
pub(crate) struct Builds {
    all: Vec<Build>,
    current: Option<String>,
    mine: BTreeMap<Slot, Piece>,
    /// The slot the crafting window shows, and whether you picked it there yourself.
    slot: Option<Slot>,
    picked: Option<Slot>,
    /// The save key is for their gear now, not yours.
    saving: bool,
    pub shown: bool,
    /// The piece in the game's crafter right now, and which of theirs it's for.
    bench: Option<(Slot, Piece)>,
    /// The game's own list of lines, read when first needed.
    catalog: Option<Arc<Catalog>>,
    /// What the last item box read like, and the crafter.
    pub read: Option<String>,
    pub crafter: Option<String>,
}

/// An item box, as it was read.
pub struct Reading {
    pub seen: gear::Seen,
    /// Row by row, once for each way it was read.
    pub rows: [Vec<String>; 2],
    /// Which of two it is, by the letter in the bar at the bottom: the left ring or the right one, the main weapon or the
    /// second.
    pub spot: Option<Slot>,
    /// It's too long to show all of it: there's more below.
    pub cut: bool,
}

/// Reads the item box there. Light pink on purple reads best without its colours and other text with them, so it's read both
/// ways, and for each line the one that makes the most sense counts.
pub fn read_box(pc: &dyn Pc, frame: &Frame, at: Rect, list: Option<&Catalog>) -> Result<Reading, String> {
    let part = frame.crop(at);
    // The sizes Windows' own reader does best with.
    let mut read = Vec::new();
    for picture in [part.wide(560), part.clear().wide(840)] {
        let w = picture.w.max(1) as f32;
        let n = |v: i32| v as f32 / w;
        let there = |v: i32| (n(v) * at.w as f32) as i32;
        let row = |l: hideout_sight::TextLine| {
            let on_screen = Rect::new(at.x + there(l.at.x), at.y + there(l.at.y), there(l.at.w), there(l.at.h));
            (gear::Row { text: l.text, y: n(l.at.y) + n(l.at.h) / 2.0, h: n(l.at.h), x: n(l.at.x) }, on_screen)
        };
        read.push(pc.text(&picture)?.into_iter().map(row).collect::<Vec<_>>());
    }
    // Worn pieces have a bar at the bottom that says so.
    let long = at.h as f32 / at.w.max(1) as f32;
    let bar = read.iter().flatten().any(|(r, _)| r.y > long - 0.12 && alike(&r.text.to_lowercase(), "equipped") >= 0.7);
    let bottom = at.bottom() - if bar { at.w * 95 / 1000 } else { 0 };
    let last = read[0].iter().map(|(_, r)| *r).filter(|r| r.middle().1 < bottom).max_by_key(|r| r.y);
    let cut = card::is_cut(frame, at, bottom) && !last.is_some_and(|r| card::is_story(frame, r));
    let spot = Some(at).filter(|_| bar).and_then(|at| card::letter(frame, at)).map(|l| match l {
        'L' => Slot::Ring1,
        'R' => Slot::Ring2,
        'M' => Slot::Weapon,
        _ => Slot::OffHand,
    });
    let rows: Vec<Vec<gear::Row>> = read.into_iter().map(|r| r.into_iter().map(|(r, _)| r).collect()).collect();
    let texts = [0, 1].map(|n| rows[n].iter().map(|r: &gear::Row| r.text.clone()).collect());
    Ok(Reading { seen: gear::from_readings(&rows, list), rows: texts, spot, cut })
}

/// Reads the piece in the game's crafter, left of the middle of its page: its name and kind on a coloured bar, and its lines
/// below that. None when there isn't one. With it goes what it all read like.
pub fn read_crafter(pc: &dyn Pc, frame: &Frame, list: Option<&Catalog>) -> Result<(Option<gear::Seen>, String), String> {
    let mut text = String::new();
    let mut read = |at: Rect, wide: usize| -> Result<Vec<Vec<gear::Row>>, String> {
        let part = frame.crop(at);
        let mut ways = Vec::new();
        for picture in [part.wide(wide), part.clear().wide(wide)] {
            let w = picture.w.max(1) as f32;
            let row = |l: hideout_sight::TextLine| gear::Row { text: l.text, y: (l.at.y as f32 + l.at.h as f32 / 2.0) / w, h: l.at.h as f32 / w, x: l.at.x as f32 / w };
            let rows: Vec<gear::Row> = pc.text(&picture)?.into_iter().map(row).collect();
            text += &format!("\n  {}", rows.iter().map(|r| format!("| {}", r.text)).collect::<Vec<_>>().join(" "));
            ways.push(rows);
        }
        Ok(ways)
    };
    let mut seen = None;
    for [head, body] in benches(frame) {
        let head = read(head, 1100)?;
        // Without a piece in it there's nothing to read below.
        if gear::from_crafter(&head, &[], None).is_some() {
            seen = gear::from_crafter(&head, &read(body, 760)?, list);
            break;
        }
    }
    let kind = seen.as_ref().map_or("nothing in it".to_string(), |s| format!("a {}", s.piece.kind));
    Ok((seen, format!("{}x{}, {kind}{text}", frame.w, frame.h)))
}

/// Where the crafter's page has the bar with the name of a piece, and its lines. It's as big as the screen is high, around the
/// middle. On a screen that isn't wide enough for that it's smaller, and at the top or in the middle.
fn benches(frame: &Frame) -> Vec<[Rect; 2]> {
    let (w, h) = (frame.w as i32, frame.h as i32);
    let high = h.min(w * 9 / 16);
    let at = |top: i32| {
        let part = |from: i32, to: i32| Rect::new(w / 2 - high * 47 / 100, top + high * from / 1000, high * 44 / 100, high * (to - from) / 1000);
        [part(214, 262), part(262, 850)]
    };
    if high == h { vec![at(0)] } else { vec![at(0), at((h - high) / 2)] }
}

/// The game's screens with somebody's build on them: BDReferenceEntry, BDReference, ViewPlayerBDReference.
fn somebodys(screen: &str) -> bool {
    screen.contains("BDReference")
}

/// What you were pointing at the last time it looked.
#[derive(Default)]
pub(crate) struct Pointing {
    still: Still,
    boxes: Vec<Rect>,
}

/// Whether a screen of the game is one of the everyday ones: certainly no crafter and no minigame.
pub(crate) fn everyday(screen: &str) -> bool {
    const WORDS: [&str; 18] = ["bag", "fight", "auction", "loading", "selectrole", "login", "dialogue", "confirm", "reward", "notice", "map", "chat", "setting", "tip", "popup", "msg", "toast", "hover"];
    let name = screen.to_lowercase();
    WORDS.iter().any(|w| name.contains(w))
}

impl Builds {
    pub fn load(store: &hideout_core::store::Store) -> Builds {
        Builds { all: store.builds().unwrap_or_default(), current: store.kept("build"), mine: store.kept("mine").unwrap_or_default(), saving: store.kept("saving").unwrap_or(false), ..Builds::default() }
    }
}

/// Whether a piece can go there: a ring on either hand, and a weapon for one hand too.
fn goes(slot: Slot, piece: &Piece, there: Slot) -> bool {
    slot == there || (slot == Slot::Ring1 && there == Slot::Ring2) || (slot == Slot::Weapon && there == Slot::OffHand && !two_hands(&piece.kind))
}

fn short(line: &str) -> String {
    let words: String = shape(line).key.chars().map(|c| if c.is_alphabetic() || c == '\'' || c == '-' { c } else { ' ' }).collect();
    let words: Vec<&str> = words.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).collect();
    if words.len() > 6 { format!("{}\u{2026}", words[..5].join(" ")) } else { words.join(" ") }
}

impl State {
    fn build(&self) -> Option<&Build> {
        let id = self.builds.current.as_ref()?;
        self.builds.all.iter().find(|b| b.id == *id)
    }

    pub(crate) fn a_build(&self, id: &str) -> Option<&Build> {
        self.builds.all.iter().find(|b| b.id == id)
    }

    /// Your own gear, as far as it's been saved.
    pub(crate) fn my_pieces(&self) -> Vec<(Slot, Piece)> {
        self.builds.mine.iter().map(|(s, p)| (*s, p.clone())).collect()
    }

    fn change_build<T>(&mut self, id: Option<&str>, f: impl FnOnce(&mut Build) -> T) -> Result<T, String> {
        let id = id.map(String::from).or_else(|| self.builds.current.clone()).ok_or("Pick a build first.")?;
        let b = self.builds.all.iter_mut().find(|b| b.id == id).ok_or("That build isn't here anymore.")?;
        let out = f(b);
        self.store.save_build(&b.id, b.made, b)?;
        self.dirty.extend(["builds", "craft"]);
        Ok(out)
    }

    /// Which of yours goes next to a piece of theirs. A ring can be worn on either hand, so each is held against the one it's
    /// most like.
    fn held_against(&self, b: &Build, slot: Slot) -> Slot {
        let other = match slot {
            Slot::Ring1 => Slot::Ring2,
            Slot::Ring2 => Slot::Ring1,
            _ => return slot,
        };
        let done = |theirs: Slot, yours: Slot| compare(b, theirs, self.builds.mine.get(&yours)).iter().filter(|l| l.done).count();
        if done(slot, other) + done(other, slot) > done(slot, slot) + done(other, other) { other } else { slot }
    }

    /// `bench`: whether the piece in the crafter counts, if it's one for there, instead of the one you wear.
    fn piece_view(&self, b: &Build, slot: Slot, bench: bool) -> Value {
        let theirs = b.piece(slot);
        let at = self.held_against(b, slot);
        let there = self.builds.bench.as_ref().filter(|(s, p)| bench && goes(*s, p, slot)).map(|(_, p)| p);
        let mine = there.or_else(|| self.builds.mine.get(&at));
        let lines = compare(b, slot, mine);
        let missing: Vec<String> = lines.iter().filter(|l| !l.done).map(|l| short(&l.text)).collect();
        json!({
            "slot": slot, "name": theirs.map(|p| p.name.as_str()).filter(|n| !n.is_empty()), "kind": theirs.map(|p| p.kind.as_str()),
            "done": lines.iter().filter(|l| l.done).count(), "all": lines.len(), "missing": missing, "lines": lines,
            "picture": theirs.and_then(|p| p.picture.as_ref()), "part": theirs.is_some_and(|p| p.part), "mine": mine.map(|p| json!({ "slot": at, "name": p.name, "lines": p.lines })),
        })
    }

    pub(crate) fn builds_view(&self) -> Value {
        let list: Vec<Value> = self.builds.all.iter().map(|b| json!({ "id": b.id, "name": b.name, "author": b.author, "hero": b.hero, "skill": b.skill, "pieces": b.pieces.len(), "made": b.made })).collect();
        let current = self.build().map(|b| {
            let mut pieces: Vec<Value> = b.pieces.iter().map(|(s, _)| self.piece_view(b, *s, false)).collect();
            // What needs the most work first.
            pieces.sort_by(|x, y| {
                let part = |p: &Value| p["done"].as_f64().unwrap_or(0.0) / p["all"].as_f64().unwrap_or(1.0).max(1.0);
                part(x).total_cmp(&part(y))
            });
            let sum = |k: &str| pieces.iter().filter_map(|p| p[k].as_u64()).sum::<u64>();
            json!({
                "id": b.id, "name": b.name, "author": b.author, "hero": b.hero, "level": b.level, "skill": b.skill, "damage": b.damage, "link": b.link, "gameCode": b.game_code,
                "have": sum("done"), "all": sum("all"), "pieces": pieces, "whole": b.whole(),
                "empty": Slot::ALL.iter().filter(|s| b.piece(**s).is_none()).collect::<Vec<_>>(),
            })
        });
        let mine: Vec<Value> = self.builds.mine.iter().map(|(s, p)| json!({ "slot": s, "name": p.name, "kind": p.kind, "lines": p.lines })).collect();
        let known = self.builds.catalog.is_some() || self.log_path.as_deref().and_then(catalog_path).is_some_and(|p| p.exists());
        json!({ "list": list, "current": current, "saving": self.builds.saving, "mine": mine, "known": known })
    }

    pub(crate) fn craft_view(&self) -> Value {
        let Some(b) = self.build() else { return json!({ "build": null, "shown": self.builds.shown }) };
        let slot = self.builds.slot.filter(|s| b.piece(*s).is_some()).or_else(|| b.pieces.first().map(|(s, _)| *s)).unwrap_or(Slot::Weapon);
        json!({
            "build": { "id": b.id, "name": b.name, "author": b.author }, "shown": self.builds.shown, "saving": self.builds.saving,
            "slot": slot, "slots": Slot::ALL.iter().map(|s| json!({ "slot": s, "there": b.piece(*s).is_some() })).collect::<Vec<_>>(),
            "piece": self.piece_view(b, slot, true),
        })
    }

    pub(crate) fn add_build(&mut self, mut b: Build) -> Result<(), String> {
        let now = clock();
        b.id = format!("b{now}");
        b.made = now;
        self.store.save_build(&b.id, b.made, &b)?;
        self.store.keep("build", &b.id)?;
        self.builds.current = Some(b.id.clone());
        (self.builds.slot, self.builds.picked) = (None, None);
        self.builds.all.insert(0, b);
        self.dirty.extend(["builds", "craft"]);
        Ok(())
    }

    /// Whether the save key is for their gear. Kept, so an update in the middle doesn't make it yours.
    fn saving_theirs(&mut self, on: bool) -> Result<(), String> {
        self.builds.saving = on;
        self.store.keep("saving", &on)
    }

    fn has(&self, slot: Slot, theirs: bool) -> Option<&Piece> {
        if theirs { self.build()?.piece(slot) } else { self.builds.mine.get(&slot) }
    }

    /// Where a piece goes: where its box says it's worn, where it is already, or else a place that's still free. None when
    /// the box couldn't be read well enough to tell.
    fn place(&self, r: &Reading, theirs: bool) -> Option<Slot> {
        let now = &r.seen.piece;
        let two: [Slot; 2] = match (r.seen.slot, r.spot) {
            (None | Some(Slot::Ring1), Some(s @ (Slot::Ring1 | Slot::Ring2))) | (None | Some(Slot::Weapon | Slot::OffHand), Some(s @ (Slot::Weapon | Slot::OffHand))) => return Some(s),
            (Some(Slot::Ring1), _) => [Slot::Ring1, Slot::Ring2],
            (Some(Slot::Weapon), _) if !two_hands(&now.kind) => [Slot::Weapon, Slot::OffHand],
            (one, _) => return one,
        };
        // Yours is most likely for the piece you're crafting.
        if let Some(s) = self.builds.picked.filter(|s| !theirs && two.contains(s)) {
            return Some(s);
        }
        let find = |f: &dyn Fn(Option<&Piece>) -> bool| two.into_iter().find(|s| f(self.has(*s, theirs)));
        find(&|p| p.is_some_and(|p| gear::again(p, now) != Again::Other)).or_else(|| find(&|p| p.is_none())).or_else(|| find(&|p| p.is_some_and(|p| gear::alike_pieces(p, now)))).or(Some(two[0]))
    }

    /// `more`: it's the same piece with more lines, so what you ticked by hand stays.
    fn put_piece(&mut self, theirs: bool, slot: Slot, piece: Piece, more: bool) -> Result<(), String> {
        if theirs {
            self.change_build(None, |b| {
                b.ticks.retain(|(s, _, _)| more || *s != slot);
                b.put(slot, piece);
            })?;
        } else {
            self.builds.mine.insert(slot, piece);
            self.store.keep("mine", &self.builds.mine)?;
            // What you ticked by hand was about the piece you had before.
            if self.build().is_some() && !more {
                self.change_build(None, |b| b.ticks.retain(|(s, _, _)| *s != slot))?;
            }
            self.dirty.extend(["builds", "craft"]);
        }
        Ok(())
    }

    fn list_of_lines(&mut self) -> Option<Arc<Catalog>> {
        if self.builds.catalog.is_none() {
            let path = self.log_path.as_deref().and_then(catalog_path)?;
            self.builds.catalog = std::fs::read_to_string(path).ok().and_then(|t| Catalog::parse(&t).ok()).map(Arc::new);
        }
        self.builds.catalog.clone()
    }

    /// You logged in, and the game told what you're wearing: that's your own gear, line by line. What you saved yourself
    /// since the last time, like something you're still crafting, stays as long as you wear the same as then.
    pub(crate) fn wear(&mut self, worn: &[WornPiece]) {
        const MAIN: i32 = 2;
        let Some(list) = self.list_of_lines() else { return };
        let kind = |p: &WornPiece| {
            let of_lines = || list.kind(&p.lines.iter().map(|l| l.0).collect::<Vec<_>>()).and_then(|k| Some((k, Slot::for_kind(k)?)));
            self.items.gear(p.base).or_else(of_lines)
        };
        let mut worn: Vec<&WornPiece> = worn.iter().collect();
        worn.sort_by_key(|p| (p.place != MAIN, p.place));
        let mut now: BTreeMap<Slot, WornPiece> = BTreeMap::new();
        for p in worn {
            let slot = match kind(p) {
                Some((_, Slot::Ring1)) if now.contains_key(&Slot::Ring1) => Slot::Ring2,
                Some((_, Slot::Weapon)) if now.contains_key(&Slot::Weapon) => Slot::OffHand,
                Some((_, slot)) => slot,
                None => continue,
            };
            now.insert(slot, p.clone());
        }
        let piece = |p: &WornPiece| {
            let kind = kind(p).map_or("", |k| k.0);
            let name = self.items.get(if p.legendary > 0 { p.legendary } else { p.base }).map_or(kind, |i| &i.name);
            Piece { name: name.to_string(), kind: kind.to_string(), lines: p.lines.iter().flat_map(|(id, rolled)| list.says(*id, rolled)).collect(), ..Piece::default() }
        };
        let before: BTreeMap<Slot, WornPiece> = self.store.kept("worn").unwrap_or_default();
        let mut mine = self.builds.mine.clone();
        for slot in Slot::ALL {
            match (before.get(&slot), now.get(&slot)) {
                (a, b) if a == b => {}
                (_, Some(p)) => {
                    let p = piece(p);
                    if !p.lines.is_empty() {
                        mine.insert(slot, p);
                    }
                }
                // Taken off, unless it's something you saved yourself.
                (Some(p), None) if mine.get(&slot).is_some_and(|m| m.lines == piece(p).lines) => {
                    mine.remove(&slot);
                }
                _ => {}
            }
        }
        let new: Vec<Slot> = Slot::ALL.into_iter().filter(|s| mine.get(s) != self.builds.mine.get(s)).collect();
        if new.is_empty() && before == now {
            return;
        }
        self.builds.mine = mine;
        let kept = self.store.keep("mine", &self.builds.mine).and_then(|_| self.store.keep("worn", &now));
        // What you ticked by hand was about the pieces you had before.
        if kept.is_ok() && self.build().is_some() {
            let _ = self.change_build(None, |b| b.ticks.retain(|(s, _, _)| !new.contains(s)));
        }
        self.dirty.extend(["builds", "craft"]);
    }

    /// What's in the crafter now. A piece that wasn't there before turns the crafting window to the one of theirs it's for.
    fn put_on_bench(&mut self, seen: Option<gear::Seen>) {
        let now = seen.and_then(|s| Some((s.slot?, s.piece)));
        if now == self.builds.bench {
            return;
        }
        if let Some((slot, p)) = &now {
            let same = self.builds.bench.as_ref().is_some_and(|(_, b)| gear::alike_pieces(b, p));
            let there = |s: &Slot| self.build().is_some_and(|b| b.piece(*s).is_some());
            let fits: Vec<Slot> = Slot::ALL.into_iter().filter(|s| goes(*slot, p, *s) && there(s)).collect();
            if !same && !self.builds.slot.is_some_and(|s| fits.contains(&s)) {
                self.builds.slot = fits.first().copied().or(self.builds.slot);
            }
        }
        self.builds.bench = now;
        self.dirty.insert("craft");
    }

    /// A screen of the game opened or closed.
    pub(crate) fn screen(&mut self, name: &str, open: bool) {
        if !open && self.builds.bench.is_some() && self.settings.craft.is_crafter(name) {
            self.put_on_bench(None);
        }
        if self.settings.craft.auto && self.settings.craft.is_crafter(name) && self.build().is_some() {
            self.builds.shown = open;
            self.dirty.insert("craft");
        }
    }
}

impl Engine {
    pub(crate) fn build_call(&self, cmd: &str, args: &Value) -> Result<Value, String> {
        let text = |k: &str| args.get(k).and_then(Value::as_str).unwrap_or_default().trim().to_string();
        let slot = || Slot::from_name(&text("slot")).ok_or_else(|| "Pick a slot.".to_string());
        let theirs = || text("to") != "mine";
        let on = args.get("on").and_then(Value::as_bool).unwrap_or(true);
        match cmd {
            "build.import" => {
                let t = text("text");
                let (mut b, link) = if t.starts_with("TOB1:") {
                    (from_tob1(&t)?, String::new())
                } else if let Some(id) = link_id(&t) {
                    let link = format!("https://tlicompanion.com/b/{id}");
                    (from_tob1(&net::get(&format!("{link}.tob1"))?)?, link)
                } else if t.len() >= 20 && t.ends_with('=') {
                    return Err("That's a code for inside the game. It only works there, so save their gear from the screen instead.".into());
                } else {
                    return Err("Paste a tlicompanion.com build link, or a code that starts with TOB1:".into());
                };
                b.link = link;
                self.state.lock().add_build(b)?;
            }
            "build.new" => {
                let name = Some(text("name")).filter(|n| !n.is_empty()).ok_or("Give the build a name.")?;
                let mut s = self.state.lock();
                s.add_build(Build { name, author: text("author"), game_code: text("code"), ..Build::default() })?;
                s.saving_theirs(true)?;
            }
            "build.pick" => {
                let mut s = self.state.lock();
                let id = text("id");
                if !s.builds.all.iter().any(|b| b.id == id) {
                    return Err("That build isn't here anymore.".into());
                }
                s.store.keep("build", &id)?;
                s.builds.current = Some(id);
                (s.builds.slot, s.builds.picked) = (None, None);
                s.saving_theirs(false)?;
            }
            "build.change" => self.state.lock().change_build(Some(&text("id")), |b| {
                let set = |to: &mut String, k: &str| {
                    if let Some(v) = args.get(k).and_then(Value::as_str) {
                        *to = v.trim().chars().take(80).collect();
                    }
                };
                if !text("name").is_empty() {
                    set(&mut b.name, "name");
                }
                set(&mut b.author, "author");
                set(&mut b.game_code, "code");
            })?,
            "build.delete" => {
                let mut s = self.state.lock();
                let id = text("id");
                s.store.delete_build(&id)?;
                if let Some(i) = s.builds.all.iter().position(|b| b.id == id) {
                    for (_, p) in s.builds.all.remove(i).pieces {
                        if let Some(pic) = p.picture {
                            let _ = s.store.delete_picture(&pic);
                        }
                    }
                }
                if s.builds.current.as_deref() == Some(id.as_str()) {
                    s.builds.current = s.builds.all.first().map(|b| b.id.clone());
                    let current = s.builds.current.clone();
                    s.store.keep("build", &current)?;
                    s.saving_theirs(false)?;
                }
            }
            "build.saving" => self.state.lock().saving_theirs(on)?,
            "craft.slot" => {
                let slot = slot()?;
                let mut s = self.state.lock();
                (s.builds.slot, s.builds.picked) = (Some(slot), Some(slot));
            }
            "craft.show" => {
                let mut s = self.state.lock();
                if on && s.build().is_none() {
                    return Err("Pick a build to copy first.".into());
                }
                s.builds.shown = on;
            }
            "piece.set" => {
                let slot = slot()?;
                let lines: Vec<String> = text("lines").lines().map(|l| l.trim().chars().take(200).collect::<String>()).filter(|l| !l.is_empty()).take(24).collect();
                if lines.is_empty() {
                    return Err("Type at least one line, like: +38% critical strike damage".into());
                }
                let mut s = self.state.lock();
                let old = s.has(slot, theirs()).cloned().unwrap_or_default();
                let or = |k: &str, old: &str| Some(text(k)).filter(|n| !n.is_empty()).unwrap_or_else(|| old.to_string());
                let (name, kind) = (or("name", &old.name), or("kind", &old.kind));
                s.put_piece(theirs(), slot, Piece { name, kind, lines, ..old }, false)?;
                s.builds.slot = Some(slot);
            }
            "piece.remove" => {
                let slot = slot()?;
                let mut s = self.state.lock();
                if theirs() {
                    s.change_build(None, |b| b.pieces.retain(|(x, _)| *x != slot))?;
                } else {
                    s.builds.mine.remove(&slot);
                    let mine = s.builds.mine.clone();
                    s.store.keep("mine", &mine)?;
                }
            }
            "piece.move" => {
                let to = slot()?;
                let from = Slot::from_name(&text("from")).ok_or("Pick a slot.")?;
                self.state.lock().change_build(None, |b| {
                    let (a, z) = (b.piece(from).cloned(), b.piece(to).cloned());
                    b.pieces.retain(|(s, _)| *s != from && *s != to);
                    b.ticks.retain(|(s, _, _)| *s != from && *s != to);
                    a.into_iter().for_each(|p| b.put(to, p));
                    z.into_iter().for_each(|p| b.put(from, p));
                })?;
            }
            "piece.save" => return self.save_piece(),
            "line.tick" => {
                let slot = slot()?;
                self.state.lock().change_build(None, |b| b.tick(slot, &text("text"), on))?;
            }
            "picture" => {
                let png = self.state.lock().store.picture(&text("id")).ok_or("That picture isn't here anymore.")?;
                return Ok(json!(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))));
            }
            "builds" => return Ok(self.state.lock().builds_view()),
            "craft" => return Ok(self.state.lock().craft_view()),
            _ => return Err(format!("Hideout doesn't know \"{cmd}\".")),
        }
        let mut s = self.state.lock();
        s.dirty.extend(["builds", "craft"]);
        Ok(s.builds_view())
    }

    /// Saves the piece whose item box is on the screen: their gear while you're saving a build or looking at one, otherwise
    /// yours.
    pub fn save_piece(&self) -> Result<Value, String> {
        let pc: &dyn Pc = self.config.pc.as_ref();
        let frame = pc.look()?;
        let boxes = card::cards(&frame, pc.pointer());
        let (at, r) = self.read_boxes(&frame, &boxes)?.ok_or("No item box found. Point at a piece so its box shows, then press the keys again.")?;
        Ok(self.keep_piece(&frame, at, &r, true)?.unwrap_or(Value::Null))
    }

    /// The one of these boxes that's an item, or might be one.
    fn read_boxes(&self, frame: &Frame, boxes: &[Rect]) -> Result<Option<(Rect, Reading)>, String> {
        let pc: &dyn Pc = self.config.pc.as_ref();
        let list = self.state.lock().list_of_lines();
        // For the report, should it go wrong.
        let mut note = format!("none found on {}x{}{}", frame.w, frame.h, pc.pointer().map_or(String::new(), |(x, y)| format!(", pointer at {x}, {y}")));
        let mut found: Option<(Rect, Reading)> = None;
        for at in boxes.iter().take(3) {
            let mut r = read_box(pc, frame, *at, list.as_deref())?;
            r.seen.settle(&self.state.lock().items);
            let (sure, empty) = (r.seen.slot.is_some(), r.seen.piece.lines.is_empty());
            if found.is_some() && (empty || !sure) {
                continue;
            }
            let worn = r.spot.map_or(String::new(), |s| format!(", worn as {}", s.name().to_lowercase()));
            note = format!("{}x{} at {}, {}{}{worn}\n  | {}", at.w, at.h, at.x, at.y, if r.cut { ", more below" } else { "" }, r.rows.clone().map(|r| r.join("\n  | ")).join("\n  and without its colours\n  | "));
            if empty {
                continue;
            }
            found = Some((*at, r));
            if sure {
                break;
            }
        }
        self.state.lock().builds.read = Some(note);
        Ok(found)
    }

    /// Puts a piece away that was read off the screen. `asked`: you pressed the keys. Otherwise it's saved because you point
    /// at it, and then it never takes the place of another piece.
    fn keep_piece(&self, frame: &Frame, at: Rect, r: &Reading, asked: bool) -> Result<Option<Value>, String> {
        let mut s = self.state.lock();
        // On a screen with somebody's build it's never your own.
        let saving = s.builds.saving && s.build().is_some();
        let theirs = saving || s.screens.iter().any(|n| somebodys(n));
        let Some(slot) = s.place(r, theirs) else {
            return if asked { Err("Couldn't read what kind of piece that is. Move the mouse off it and back on, then press again.".into()) } else { Ok(None) };
        };
        let now = &r.seen.piece;
        let there = s.has(slot, theirs).cloned();
        let before = there.as_ref().filter(|p| gear::alike_pieces(p, now));
        if let Some(other) = there.as_ref().filter(|_| before.is_none()) {
            if !asked {
                let (another, this) = if matches!(slot, Slot::Gloves | Slot::Boots) { ("other", "these") } else { ("another", "this one") };
                let name = if other.name.is_empty() { " already".to_string() } else { format!(": {}", other.name) };
                let say = format!("This build has {another} {}{name}. Press {} to put {this} there", slot.name().to_lowercase(), s.settings.keys.save_piece.replace('+', " + "));
                return Ok(Some(json!({ "slot": slot, "saved": false, "say": say })));
            }
            if theirs && !saving {
                return Err("Another build? On the Builds page, press Copy another build first.".into());
            }
        }
        // A long box shows a part at a time. All of it at once, or another piece of that name, replaces what was there.
        let (mut lines, mut part, mut more) = (now.lines.clone(), r.cut, false);
        if let Some(b) = before {
            let again = gear::again(b, now);
            if !r.seen.top && again == Again::Other {
                return Err(format!("Some lines in between are missing. Scroll back up a bit{}.", if asked { " and press again" } else { "" }));
            }
            // Theirs doesn't change, so further down in it is more of it. Yours may have lost its first line in the crafter.
            let on = again == Again::Further && (theirs || b.part);
            if !r.seen.top || on || (r.cut && again != Again::Other) {
                lines = gear::together(&b.lines, &now.lines);
                // Unless the end was there already.
                (part, more) = (r.cut && (b.part || lines.last() != b.lines.last()), true);
            }
        }
        let new = before.is_none_or(|b| b.lines != lines || b.part != part);
        if !new && !asked {
            return Ok(None);
        }
        if theirs && s.build().is_none() {
            s.add_build(Build { name: "Build from the game".into(), ..Build::default() })?;
        }
        let mut piece = Piece { lines, part, picture: None, ..now.clone() };
        if theirs {
            let old = there.as_ref().and_then(|p| p.picture.as_ref());
            let seen = frame.crop(at);
            // The parts of a long box go together in one picture. When they don't fit, the first one stays.
            let new = match old.filter(|_| more).and_then(|id| s.store.picture(id)).and_then(|png| Frame::from_png(&png).ok()) {
                Some(old) => card::join(&old, &seen).or_else(|| card::join(&seen, &old)).filter(|j| j.h != old.h),
                None => Some(seen),
            };
            piece.picture = old.cloned();
            if let Some(new) = new {
                let id = format!("p{}", clock());
                s.store.save_picture(&id, &new.to_png()?)?;
                if let Some(old) = old {
                    let _ = s.store.delete_picture(old);
                }
                piece.picture = Some(id);
            }
        }
        let n = piece.lines.len();
        s.put_piece(theirs, slot, piece, more)?;
        s.builds.picked = s.builds.picked.filter(|p| *p == slot);
        s.builds.slot = Some(slot);
        let mut all = String::new();
        if theirs {
            let b = s.build().ok_or("That build isn't here anymore.")?;
            all = format!(". {} of {}", b.pieces.len(), b.whole());
            let on = !b.finished();
            if on != saving {
                s.saving_theirs(on)?;
            }
        }
        let was = before.is_some_and(|b| b.part);
        let (whose, piece) = (if theirs { "Their" } else { "Your" }, slot.name().to_lowercase());
        let one = |a: &'static str, many: &'static str| if matches!(slot, Slot::Gloves | Slot::Boots) { many } else { a };
        let lines = format!("{n} {}", if n == 1 { "line" } else { "lines" });
        let say = match (part, more) {
            (true, true) => format!("{whose} {piece} {} {lines} so far. Scroll further down{}", one("has", "have"), if asked { " and press again" } else { "" }),
            (true, false) => format!("Saved {} {piece}, {lines} so far. There's more: click the piece{}", whose.to_lowercase(), if asked { ", scroll down and press again" } else { " and scroll down" }),
            (false, true) if was => format!("{whose} {piece} {} complete: {lines}{all}", one("is", "are")),
            (false, _) if !new => format!("{whose} {piece} {} saved already: {lines}{all}", one("was", "were")),
            _ => format!("Saved {} {piece}, {lines}{all}", whose.to_lowercase()),
        };
        Ok(Some(json!({ "slot": slot, "name": now.name, "lines": n, "sure": r.seen.sure, "part": part, "say": say })))
    }

    /// While you're saving their gear and their build is open in the game, pointing at a piece is enough. Answers how long to
    /// wait before the next look.
    pub(crate) fn gear_step(&self, p: &mut Pointing) -> Duration {
        const LOOK_EVERY: Duration = Duration::from_millis(350);
        const IDLE: Duration = Duration::from_millis(500);
        let pc: &dyn Pc = self.config.pc.as_ref();
        let on = {
            let s = self.state.lock();
            s.builds.saving && s.build().is_some() && s.screens.iter().any(|n| somebodys(n))
        };
        if !on || !pc.window().is_some_and(|w| w.focused) {
            *p = Pointing::default();
            return IDLE;
        }
        let (Ok(frame), Some((x, y))) = (pc.look(), pc.pointer()) else { return IDLE };
        // The box of a piece shows up right next to the pointer.
        let reach = frame.h as i32 * 2 / 5;
        let Some(area) = Rect::new(x - reach, 0, reach * 2, frame.h as i32).overlap(&frame.whole()) else { return IDLE };
        let near = frame.crop(area);
        let mut boxes = card::cards(&near, Some((x - area.x, y)));
        boxes.truncate(3);
        if boxes.is_empty() {
            return LOOK_EVERY;
        }
        // Two pieces that are alike have their boxes in different places.
        let place: Vec<Rect> = boxes.iter().map(|b| Rect::new((b.x + area.x) / 24, b.y / 24, 0, 0)).collect();
        if p.boxes != place {
            *p = Pointing { boxes: place, ..Pointing::default() };
        }
        if p.still.new_thumb(boxes.iter().flat_map(|b| near.crop(*b).thumb()).collect()) {
            let kept = self.read_boxes(&near, &boxes).and_then(|r| r.map_or(Ok(None), |(at, r)| self.keep_piece(&near, at, &r, false)));
            match kept {
                Ok(Some(v)) => self.tell("say", &json!({ "text": v["say"], "good": v["saved"] != false })),
                Ok(None) => {}
                Err(e) => self.tell("say", &json!({ "text": e, "good": false })),
            }
            self.flush_news();
        }
        LOOK_EVERY
    }

    /// While the crafting window shows in the crafter it follows the piece you put in: which kind it is, and what's on it by
    /// now. Answers how long to wait before the next look.
    pub(crate) fn bench_step(&self, still: &mut Still) -> Duration {
        const LOOK_EVERY: Duration = Duration::from_millis(400);
        const IDLE: Duration = Duration::from_millis(500);
        let pc: &dyn Pc = self.config.pc.as_ref();
        let on = {
            let s = self.state.lock();
            s.builds.shown && s.build().is_some() && s.screens.iter().any(|n| s.settings.craft.is_crafter(n))
        };
        if !on {
            *still = Still::default();
            return IDLE;
        }
        if !pc.window().is_some_and(|w| w.focused) {
            return IDLE;
        }
        let Ok(frame) = pc.look() else { return IDLE };
        let seen = benches(&frame).iter().map(|[head, body]| head.union(body)).reduce(|a, b| a.union(&b)).unwrap_or_default();
        if still.new_text(&frame.crop(seen)) {
            let list = self.state.lock().list_of_lines();
            if let Ok((seen, text)) = read_crafter(pc, &frame, list.as_deref()) {
                let mut s = self.state.lock();
                s.builds.crafter = Some(text);
                // It may have been closed in the meantime.
                if s.screens.iter().any(|n| s.settings.craft.is_crafter(n)) {
                    s.put_on_bench(seen);
                }
            }
            self.flush_news();
        }
        LOOK_EVERY
    }

    /// The crafting window's keys: shows or hides it, and learns which of the game's screens is the crafter.
    pub fn craft_key(&self) -> Result<(), String> {
        let mut s = self.state.lock();
        if s.build().is_none() {
            return Err("Pick a build to copy first, on the Builds page.".into());
        }
        s.builds.shown = !s.builds.shown;
        if s.builds.shown && !s.screens.iter().any(|n| s.settings.craft.is_crafter(n)) {
            // The game may call it something else one day.
            const LIKELY: [&str; 6] = ["craft", "smith", "forg", "refine", "enchant", "equip"];
            let likely = |n: &String| LIKELY.iter().any(|w| n.to_lowercase().contains(w)) && !everyday(n) && Game::on_screen(n).is_none();
            if let Some(name) = s.screens.iter().rev().find(|n| likely(n)).cloned() {
                s.settings.craft.screen = Some(name);
                s.settings.save(&self.config.data.join("settings.json"))?;
                s.dirty.insert("settings");
            }
        }
        s.dirty.insert("craft");
        Ok(())
    }
}
