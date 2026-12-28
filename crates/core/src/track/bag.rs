//! What is in the bag, slot by slot.

use crate::log::{Said, StackChange};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The first page of the bag itself. Below it are things like worn gear (-1) and skills (-6).
const FIRST_PAGE: i32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stack {
    pub item: i64,
    pub n: i64,
}

/// One way the game told us about the bag.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Ledger {
    pages: BTreeMap<i32, BTreeMap<i32, Stack>>,
    /// Pages seen in full since the last login.
    whole: BTreeSet<i32>,
    /// Slots seen since the last login, on pages not seen in full.
    seen: BTreeSet<(i32, i32)>,
}

/// How the counts changed.
#[derive(Debug, Default, PartialEq)]
pub struct Delta {
    pub by_item: BTreeMap<i64, i64>,
    /// Items that changed from a count we don't know.
    pub unsure: BTreeSet<i64>,
}

impl Ledger {
    fn apply(&mut self, changes: &[StackChange]) -> Delta {
        let mut delta = Delta::default();
        for c in changes.iter().filter(|c| c.page >= FIRST_PAGE) {
            let slots = self.pages.entry(c.page).or_default();
            let known = c.new || self.whole.contains(&c.page) || self.seen.contains(&(c.page, c.slot));
            // A stack the game calls new took an empty slot, whatever we last saw there.
            let before = slots.get(&c.slot).copied().filter(|b| !(c.new && !self.whole.contains(&c.page) && b.item != c.item));
            if c.now > 0 {
                slots.insert(c.slot, Stack { item: c.item, n: c.now });
            } else {
                slots.remove(&c.slot);
            }
            self.seen.insert((c.page, c.slot));
            if !known {
                let item = if c.item > 0 { c.item } else { before.map_or(0, |b| b.item) };
                if item > 0 {
                    delta.unsure.insert(item);
                }
                continue;
            }
            if let Some(b) = before {
                *delta.by_item.entry(b.item).or_default() -= b.n;
            }
            if c.now > 0 {
                *delta.by_item.entry(c.item).or_default() += c.now;
            }
        }
        delta.by_item.retain(|_, n| *n != 0);
        delta
    }

    fn page(&mut self, page: i32, stacks: &[StackChange]) {
        if page < FIRST_PAGE {
            return;
        }
        self.pages.insert(page, stacks.iter().map(|s| (s.slot, Stack { item: s.item, n: s.now })).collect());
        self.whole.insert(page);
    }

    fn doubt(&mut self) {
        self.whole.clear();
        self.seen.clear();
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Bag {
    item_change: Ledger,
    bag_mgr: Ledger,
    /// The last pickup was told the `ItemChange@` way, so that ledger is the one to look in.
    named: bool,
}

impl Bag {
    pub fn apply(&mut self, said: Said, changes: &[StackChange]) -> Delta {
        match said {
            Said::ItemChange => self.item_change.apply(changes),
            Said::BagMgr => self.bag_mgr.apply(changes),
        }
    }

    /// Bag changes are being told this way in this version of the game.
    pub fn lead(&mut self, said: Said) {
        self.named = said == Said::ItemChange;
    }

    /// The whole truth about one page.
    pub fn page(&mut self, page: i32, stacks: &[StackChange]) {
        self.item_change.page(page, stacks);
        self.bag_mgr.page(page, stacks);
    }

    /// After a login, things may have changed while nobody was looking.
    pub fn doubt(&mut self) {
        self.item_change.doubt();
        self.bag_mgr.doubt();
    }

    pub fn clear(&mut self) {
        *self = Bag::default();
    }

    fn best(&self) -> &Ledger {
        if self.named { &self.item_change } else { &self.bag_mgr }
    }

    /// The pages that were seen in full, place by place.
    pub fn pages(&self) -> BTreeMap<i32, BTreeMap<i32, Stack>> {
        let l = self.best();
        l.pages.iter().filter(|(p, _)| l.whole.contains(p)).map(|(p, s)| (*p, s.clone())).collect()
    }

    /// Whether the pages that hold currency and materials have been seen in full.
    pub fn sorted(&self) -> bool {
        [102, 103].iter().all(|p| self.best().whole.contains(p))
    }

    /// How many of each item, over the whole bag.
    pub fn counts(&self) -> BTreeMap<i64, i64> {
        let mut out = BTreeMap::new();
        for s in self.best().pages.values().flat_map(BTreeMap::values) {
            *out.entry(s.item).or_default() += s.n;
        }
        out
    }

    /// How many of an item, when that is known.
    pub fn count(&self, item: i64) -> Option<i64> {
        let ledger = self.best();
        let n: i64 = ledger.pages.values().flat_map(BTreeMap::values).filter(|s| s.item == item).map(|s| s.n).sum();
        let sure = self.sorted() || ledger.pages.iter().any(|(p, slots)| slots.iter().any(|(i, s)| s.item == item && ledger.seen.contains(&(*p, *i))));
        sure.then_some(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(item: i64, page: i32, slot: i32, now: i64) -> StackChange {
        StackChange { item, page, slot, now, new: false }
    }

    #[test]
    fn a_first_look_is_not_a_gain() {
        let mut b = Bag::default();
        b.lead(Said::ItemChange);
        let d = b.apply(Said::ItemChange, &[c(100300, 102, 0, 671)]);
        assert!(d.by_item.is_empty());
        assert!(d.unsure.contains(&100300));
        let d = b.apply(Said::ItemChange, &[c(100300, 102, 0, 675)]);
        assert_eq!(d.by_item[&100300], 4);
        assert_eq!(b.count(100300), Some(675));
    }

    #[test]
    fn after_a_full_page_new_stacks_count_whole() {
        let mut b = Bag::default();
        b.page(103, &[c(5011, 103, 0, 3)]);
        let d = b.apply(Said::ItemChange, &[c(6007, 103, 1, 2)]);
        assert_eq!(d.by_item[&6007], 2);
        assert!(d.unsure.is_empty());
    }

    #[test]
    fn a_stack_the_game_calls_new_counts_whole() {
        let mut b = Bag::default();
        let d = b.apply(Said::ItemChange, &[StackChange { new: true, ..c(6007, 103, 1, 2) }]);
        assert_eq!(d.by_item[&6007], 2);
        assert!(d.unsure.is_empty());
    }

    #[test]
    fn moving_a_stack_changes_nothing() {
        let mut b = Bag::default();
        b.page(103, &[c(5011, 103, 0, 3)]);
        let d = b.apply(Said::ItemChange, &[c(5011, 103, 0, 0), c(5011, 103, 7, 3)]);
        assert_eq!(d, Delta::default());
    }

    #[test]
    fn the_two_ways_are_never_added_up() {
        let mut b = Bag::default();
        b.lead(Said::ItemChange);
        b.page(102, &[c(100300, 102, 0, 100)]);
        assert_eq!(b.apply(Said::ItemChange, &[c(100300, 102, 0, 110)]).by_item[&100300], 10);
        b.apply(Said::BagMgr, &[c(100300, 102, 0, 110)]);
        assert_eq!(b.counts()[&100300], 110);
    }

    #[test]
    fn worn_gear_is_not_the_bag() {
        let mut b = Bag::default();
        b.apply(Said::ItemChange, &[c(41234, -1, 3, 1)]);
        assert!(b.counts().is_empty());
    }
}
