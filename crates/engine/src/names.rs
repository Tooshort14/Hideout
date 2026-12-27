//! Names for things that are newer than the list that comes with Hideout. The price site has one of everything in the
//! game, so what a new season brings gets its name by itself, as soon as they have it.

use crate::{clock, net, past, Engine, State};
use hideout_core::items::Item;
use hideout_core::store::Store;
use std::collections::HashMap;

/// When something still has no name, ask again after this long.
const AGAIN_MS: i64 = 6 * 3_600_000;
const PAGE: usize = 200;
/// There are a thousand things. More than this is a mistake of theirs.
const MOST: usize = 5_000;

type Names = HashMap<i64, Item>;

pub(crate) fn learned(store: &Store) -> Names {
    store.kept("names").unwrap_or_default()
}

impl State {
    /// You have, found or paid something without a name.
    fn nameless(&self) -> bool {
        let tonight = self.tracker.session.iter().flat_map(|s| &s.runs).flat_map(|r| r.loot.iter().chain(&r.cost)).map(|d| d.item);
        self.tracker.bag.counts().into_keys().chain(tonight).any(|i| self.items.get(i).is_none())
    }

    fn take_names(&mut self, all: Names, now: i64) {
        let new: Names = all.into_iter().filter(|(id, _)| self.items.get(*id).is_none()).collect();
        let mut names = learned(&self.store);
        names.extend(new.clone());
        let _ = self.store.keep("names", &names).and_then(|_| self.store.keep("names-asked", &now));
        for (id, item) in new {
            self.items.learn(id, item);
        }
        self.names_asked = now;
        self.prices.swaps = self.items.swaps();
        self.dirty.extend(["farm", "bag"]);
    }
}

impl Engine {
    /// Gets the names when there's a reason to. None when there was nothing to ask.
    pub(crate) fn names_step(&self) -> Option<Result<(), String>> {
        let url = format!("{}data/v1/entities/goods?lang=en&limit={PAGE}", self.config.prices_url.as_ref()?.strip_suffix("public/v1/prices")?);
        let now = clock();
        {
            let s = self.state.lock();
            if !past(s.names_asked, now, AGAIN_MS) || !s.nameless() {
                return None;
            }
        }
        let mut all = Names::new();
        for offset in (0..MOST).step_by(PAGE) {
            match net::get(&format!("{url}&offset={offset}")).and_then(|t| hideout_core::items::Items::page(&t)) {
                Ok((page, total)) => {
                    let last = page.is_empty() || offset + PAGE >= total;
                    all.extend(page);
                    if last {
                        break;
                    }
                }
                Err(e) => return Some(Err(e)),
            }
        }
        self.state.lock().take_names(all, now);
        Some(Ok(()))
    }
}
