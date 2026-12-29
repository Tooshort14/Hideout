//! The real pictures of things. They belong to the game's makers, so none of them comes with Hideout: it takes them from
//! your own screen while your bag is open, and they stay on your PC.

use crate::minigames::Still;
use crate::{Engine, State};
use base64::Engine as _;
use hideout_core::store::Store;
use hideout_sight::{bag, Frame, Pc, Rect};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::time::Duration;

/// What the game calls the bag.
const BAG: &str = "PCBag";

/// How it cuts a thing out of its card. One more whenever that gets better: then older pictures are taken again.
const CUT: u32 = 2;

/// The pictures there are: how wide each is, and the colour behind it.
#[derive(Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Things(BTreeMap<i64, Kept>);

#[derive(Serialize, Deserialize)]
struct Kept {
    wide: usize,
    behind: [u8; 3],
    #[serde(default)]
    cut: u32,
}

impl Things {
    pub fn load(store: &Store) -> Things {
        store.kept("things").unwrap_or_default()
    }
}

fn file(item: i64) -> String {
    format!("thing-{item}")
}

/// Whether these are pictures of different things. The same one never comes out exactly the same.
fn other(a: &Frame, b: &Frame) -> bool {
    let apart: usize = a.rgba.iter().zip(&b.rgba).map(|(x, y)| usize::from(x.abs_diff(*y))).sum();
    a.rgba.len() != b.rgba.len() || apart > a.rgba.len() * 20
}

/// What it saw of the bag the last time.
#[derive(Default)]
pub(crate) struct Seen {
    still: Still,
    /// Something on the screen couldn't be taken: the mouse was on it, or it glittered.
    missed: bool,
}

impl State {
    /// All the pictures there are, or only one thing's.
    pub(crate) fn things_view(&self, only: Option<i64>) -> Value {
        let one = |(item, k): (&i64, &Kept)| {
            let png = base64::engine::general_purpose::STANDARD.encode(self.store.picture(&file(*item))?);
            let [r, g, b] = k.behind;
            Some((item.to_string(), json!({ "src": format!("data:image/png;base64,{png}"), "color": format!("rgb({r} {g} {b})") })))
        };
        Value::Object(self.things.0.iter().filter(|(item, _)| only.is_none_or(|o| o == **item)).filter_map(one).collect())
    }

    fn keep_things(&mut self, new: Vec<(i64, Frame, [u8; 3])>) -> Result<(), String> {
        if new.is_empty() {
            return Ok(());
        }
        for (item, picture, behind) in new {
            self.store.save_picture(&file(item), &picture.to_png()?)?;
            self.things.0.insert(item, Kept { wide: picture.w, behind, cut: CUT });
        }
        self.store.keep("things", &self.things)?;
        self.dirty.insert("things");
        Ok(())
    }
}

impl Engine {
    /// While your bag is open, takes the pictures it doesn't have yet, or has smaller. Answers how long to wait before the
    /// next look.
    pub(crate) fn things_step(&self, seen: &mut Seen) -> Duration {
        const LOOK_EVERY: Duration = Duration::from_millis(400);
        const IDLE: Duration = Duration::from_millis(500);
        let pc: &dyn Pc = self.config.pc.as_ref();
        let on = {
            let s = self.state.lock();
            s.settings.pictures && s.screens.iter().any(|n| n == BAG)
        };
        if !on {
            *seen = Seen::default();
            return IDLE;
        }
        if !pc.window().is_some_and(|w| w.focused) {
            return IDLE;
        }
        let Ok(frame) = pc.look() else { return IDLE };
        // Only the bag itself: next to it the game goes on.
        let side = (frame.h.min(frame.w * 9 / 16) as f32 * 0.65) as i32;
        let part = Rect::new(frame.w as i32 - side, frame.h as i32 / 2, side, frame.h as i32 / 2);
        if !seen.still.new_text(&frame.crop(part)) && !seen.missed {
            return LOOK_EVERY;
        }
        seen.missed = false;
        let cards = bag::cards(&frame);
        let pointer = pc.pointer();
        let mut s = self.state.lock();
        let pages = s.tracker.bag.pages();
        let numbers: BTreeMap<i32, bag::Page> = pages.iter().map(|(p, slots)| (*p, slots.iter().map(|(slot, s)| (*slot, s.n)).collect())).collect();
        let Some((page, first)) = bag::place(&cards, &numbers) else { return LOOK_EVERY };
        let mut new = Vec::new();
        for (card, sure) in cards.iter().zip(bag::sure(&cards, &numbers[&page], first)) {
            let Some(stack) = pages[&page].get(&(((first + card.row) * bag::ACROSS + card.col) as i32)) else { continue };
            // Something may lie over it, or the mouse may point at it.
            if !sure || pointer.is_some_and(|(x, y)| card.at.holds(x, y)) {
                seen.missed = true;
                continue;
            }
            let (picture, behind) = bag::picture(&frame, card);
            let better = match s.things.0.get(&stack.item) {
                None => true,
                Some(k) if k.wide == picture.w && k.cut == CUT => s.store.picture(&file(stack.item)).and_then(|p| Frame::from_png(&p).ok()).is_none_or(|p| other(&p, &picture)),
                Some(k) => k.wide < picture.w || k.wide == picture.w && k.cut != CUT,
            };
            if better {
                new.push((stack.item, picture, behind));
            }
        }
        let kept = s.keep_things(new);
        drop(s);
        if let Err(e) = kept {
            crate::note_problem(&self.config.data, &format!("pictures: {e}"));
        }
        LOOK_EVERY
    }
}
