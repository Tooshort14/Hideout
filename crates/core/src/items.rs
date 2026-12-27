//! Names for item ids. The list comes with the app. What's newer is learned from the price site.

use crate::builds::Slot;
use crate::lines::alike;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    /// "beacon", "compass", "legendary"...
    pub kind: String,
}

#[derive(Debug, Clone, Default)]
pub struct Items {
    by_id: HashMap<i64, Item>,
}

#[derive(Deserialize)]
struct Row(String, String);

impl Items {
    pub fn built_in() -> Items {
        Items::parse(include_str!("../../../data/items.json")).unwrap_or_default()
    }

    pub fn parse(json: &str) -> Result<Items, serde_json::Error> {
        let rows: HashMap<String, Row> = serde_json::from_str(json)?;
        let by_id = rows.into_iter().filter_map(|(id, Row(name, kind))| Some((id.parse().ok()?, Item { name, kind }))).collect();
        Ok(Items { by_id })
    }

    /// One page of the price site's list of everything in the game (`.../entities/goods`), and how many things there are.
    pub fn page(json: &str) -> Result<(Vec<(i64, Item)>, usize), String> {
        #[derive(Deserialize)]
        struct Row {
            id: String,
            name: String,
            #[serde(default, rename = "type")]
            kind: String,
        }
        #[derive(Deserialize)]
        struct Page {
            total: usize,
            items: Vec<Row>,
        }
        let p: Page = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let kind = |r: &Row| if r.kind.contains("Compass") { "compass" } else { kind_by_name(&r.name) };
        Ok((p.items.into_iter().filter_map(|r| Some((r.id.parse().ok()?, Item { kind: kind(&r).into(), name: r.name }))).collect(), p.total))
    }

    /// Takes in something newer than the list.
    pub fn learn(&mut self, id: i64, item: Item) {
        self.by_id.entry(id).or_insert(item);
    }

    pub fn learn_name(&mut self, id: i64, name: &str) {
        self.learn(id, Item { name: name.into(), kind: kind_by_name(name).into() });
    }

    pub fn get(&self, id: i64) -> Option<&Item> {
        self.by_id.get(&id)
    }

    /// The name, or a plain stand-in for something newer than our list.
    pub fn name(&self, id: i64) -> String {
        self.get(id).map_or_else(|| format!("New item {id}"), |i| i.name.clone())
    }

    /// What someone in town swaps Netherrealm resonance for, and how many that takes: beacons for the lower maps. Nobody
    /// sells those to other players.
    pub fn swaps(&self) -> HashMap<i64, (i64, f64)> {
        const RESONANCE: i64 = 5028;
        const FOR: [f64; 7] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0];
        let timemark = |i: &Item| i.name.split_once("(Timemark ")?.1.strip_suffix(')')?.parse::<usize>().ok();
        self.by_id.iter().filter(|(_, i)| i.kind == "beacon").filter_map(|(id, i)| Some((*id, (RESONANCE, *FOR.get(timemark(i)?.wrapping_sub(1))?)))).collect()
    }

    /// What a piece of gear is, by its number: its kind, empty for a legendary, and where it goes.
    pub fn gear(&self, id: i64) -> Option<(&'static str, Slot)> {
        if let Some(limb) = self.get(id).filter(|i| i.name.starts_with("Vorax")) {
            return Slot::for_kind(&limb.name).map(|s| ("Vorax Gear", s));
        }
        if id < 5000 {
            let kind = kind_by_number(id)?;
            return Slot::for_kind(kind).map(|s| (kind, s));
        }
        // Legendary ones.
        let slot = match id / 100 {
            1101..=1115 => Slot::Weapon,
            1121 => Slot::Chest,
            1122 => Slot::Helmet,
            1123 => Slot::Gloves,
            1124 => Slot::Boots,
            1125 => Slot::OffHand,
            1131 => Slot::Ring1,
            1132 => Slot::Amulet,
            1133 => Slot::Belt,
            _ => return None,
        };
        Some(("", slot))
    }

    /// The piece of gear with that name, also when a letter was read wrong or the spaces are gone.
    pub fn gear_named(&self, name: &str) -> Option<i64> {
        let plain = |n: &str| n.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
        let name = plain(name);
        let n = name.chars().count();
        let close = |id: &i64, item: &Item| {
            let other = plain(&item.name);
            (n.abs_diff(other.chars().count()) <= 1 + n / 8 && self.gear(*id).is_some()).then(|| alike(&name, &other))
        };
        self.by_id.iter().filter_map(|(id, item)| Some((close(id, item)?, *id))).filter(|(much, _)| *much >= 0.88).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|(_, id)| id)
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }
}

/// What it is, going by the last word: Glacial Abyss Beacon (Timemark 8).
fn kind_by_name(name: &str) -> &'static str {
    match name.split(" (").next().and_then(|n| n.split_whitespace().last()) {
        Some("Beacon") => "beacon",
        Some("Compass" | "Astrolabe") => "compass",
        Some("Probe") => "probe",
        _ => "other",
    }
}

/// The game numbers its gear by kind, a hundred for each.
fn kind_by_number(id: i64) -> Option<&'static str> {
    Some(match id / 100 {
        1 => "Claw",
        2 => "One-Handed Hammer",
        4 => "One-Handed Sword",
        5 => "One-Handed Axe",
        6 => "Dagger",
        8 => "Cane",
        10 => "Two-Handed Hammer",
        11 => "Two-Handed Axe",
        12 => "Two-Handed Sword",
        13 => "Cudgel",
        14 => "Tin Staff",
        15 => "Pistol",
        16 => "Bow",
        17 => "Crossbow",
        18 => "Fire Cannon",
        19 => "Musket",
        20 => "Wand",
        21 => "Rod",
        22 => "Scepter",
        30 => "STR Chest Armor",
        31 => "DEX Chest Armor",
        32 => "INT Chest Armor",
        33 => "STR Gloves",
        34 => "DEX Gloves",
        35 => "INT Gloves",
        36 => "STR Helmet",
        37 => "DEX Helmet",
        38 => "INT Helmet",
        39 => "STR Boots",
        40 => "DEX Boots",
        41 => "INT Boots",
        42 => "STR Shield",
        43 => "DEX Shield",
        44 => "INT Shield",
        45 => "Necklace",
        46 if (4644..=4649).contains(&id) => "Spirit Ring",
        46 => "Ring",
        47 => "Belt",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builds::Slot;

    #[test]
    fn knows_the_basics() {
        let items = Items::built_in();
        assert!(items.len() > 2900);
        assert_eq!(items.name(crate::FE), "Flame Elementium");
        assert_eq!(items.get(400015).unwrap().kind, "beacon");
        assert_eq!(items.name(99_999_999), "New item 99999999");
    }

    #[test]
    fn what_the_price_site_knows() {
        let json = r#"{"kind":"goods","total":999,"offset":0,"limit":200,"items":[
            {"kind":"goods","id":"400099","name":"Rooftop Beacon (Timemark 3)","type":"Beacon","icon":"/x.webp"},
            {"kind":"goods","id":"10330","name":"Darkiron Shackles","type":"Season Compass"},
            {"kind":"goods","id":"12050","name":"Beacon Profound Probe","type":"Probe"},
            {"kind":"goods","id":"Nether_Kings","name":"No number"},
            {"kind":"goods","id":"990101","name":"Leap of Faith"}]}"#;
        let (page, total) = Items::page(json).unwrap();
        let kinds: Vec<_> = page.iter().map(|(id, i)| (*id, i.kind.as_str())).collect();
        assert_eq!((kinds, total), (vec![(400099, "beacon"), (10330, "compass"), (12050, "probe"), (990101, "other")], 999));
        assert!(Items::page("<html>").is_err() && Items::page("{}").is_err());
        let mut items = Items::built_in();
        items.learn_name(10200, "Something else");
        items.learn_name(10999, "Rooftop Compass");
        assert_eq!((items.name(10200).as_str(), items.get(10999).unwrap().kind.as_str()), ("Nightmare Compass", "compass"), "our own list counts first");
    }

    #[test]
    fn beacons_you_can_get_in_town() {
        let s = Items::built_in().swaps();
        assert_eq!((s.get(&400000), s.get(&400012), s.get(&400032)), (Some(&(5028, 1.0)), Some(&(5028, 5.0)), Some(&(5028, 8.0))));
        assert_eq!((s.get(&400015), s.get(&400008), s.get(&10250)), (None, None, None), "not the best ones");
        assert_eq!(s.len(), 25);
    }

    #[test]
    fn what_a_piece_of_gear_is_by_its_number() {
        let items = Items::built_in();
        for (id, name, kind, slot) in [
            (3811, "Long Night Sorcerer's Mask", "INT Helmet", Slot::Helmet),
            (419, "Shadowless Swordsman's Blade", "One-Handed Sword", Slot::Weapon),
            (1409, "", "Tin Staff", Slot::Weapon),
            (4300, "Aspiration Light Shield", "DEX Shield", Slot::OffHand),
            (4644, "Budding Spirit Ring", "Spirit Ring", Slot::Ring1),
            (4655, "Myriad Radiance Ward Ring", "Ring", Slot::Ring1),
            (4725, "Wayfarer Waistguard", "Belt", Slot::Belt),
            (113251, "Broken Sun Ring", "", Slot::Amulet),
            (113335, "Eternity", "", Slot::Belt),
            (112403, "Lone Walker's Boots", "", Slot::Boots),
            (110401, "Farewell Desire", "", Slot::Weapon),
            (380004, "Vorax Limb: Chest", "Vorax Gear", Slot::Chest),
            (380010, "Vorax Aberrant Limb: Digits", "Vorax Gear", Slot::Ring1),
        ] {
            assert_eq!(items.gear(id), Some((kind, slot)), "{id}");
            assert_eq!(Items::default().gear(id).is_some(), id < 380_000, "{id}, without its name");
            assert!(name.is_empty() || items.name(id) == name, "{id}");
        }
        for id in [crate::FE, 5011, 400015, 10250, 2, 380103, 99_999_999] {
            assert_eq!(items.gear(id), None, "{id}");
        }
    }

    #[test]
    fn a_name_that_was_read_almost_right() {
        let items = Items::built_in();
        let named = |n: &str| items.gear_named(n);
        for (read, id) in [("Long Night Sokcerer's Mask", 3811), ("LongNightSorcerer's Mask", 3811), ("Long Night Sorcerer's Robe", 3211), ("Shadowless Swordsmans Blade", 419), ("Eternity", 113335), ("vorax limb: chest", 380004)] {
            assert_eq!(named(read), Some(id), "{read}");
        }
        for read in ["", "Something Else", "Flame Elementium", "Long Night Sorcerer's Candle"] {
            assert_eq!(named(read), None, "{read}");
        }
    }
}
