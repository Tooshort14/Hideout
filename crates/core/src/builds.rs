//! Builds you copy: their gear line by line, next to what you have.

use crate::lines::shape;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::io::Read as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Slot {
    Weapon,
    #[serde(rename = "Off hand")]
    OffHand,
    Helmet,
    Chest,
    Gloves,
    Boots,
    Belt,
    Amulet,
    #[serde(rename = "Ring 1")]
    Ring1,
    #[serde(rename = "Ring 2")]
    Ring2,
}

impl Slot {
    pub const ALL: [Slot; 10] = [Slot::Weapon, Slot::OffHand, Slot::Helmet, Slot::Chest, Slot::Gloves, Slot::Boots, Slot::Belt, Slot::Amulet, Slot::Ring1, Slot::Ring2];

    pub fn name(self) -> &'static str {
        match self {
            Slot::Weapon => "Weapon",
            Slot::OffHand => "Off hand",
            Slot::Helmet => "Helmet",
            Slot::Chest => "Chest",
            Slot::Gloves => "Gloves",
            Slot::Boots => "Boots",
            Slot::Belt => "Belt",
            Slot::Amulet => "Amulet",
            Slot::Ring1 => "Ring 1",
            Slot::Ring2 => "Ring 2",
        }
    }

    pub fn from_name(name: &str) -> Option<Slot> {
        let n = name.trim().to_lowercase();
        Slot::ALL.into_iter().find(|s| s.name().to_lowercase() == n).or(match n.as_str() {
            "main hand" => Some(Slot::Weapon),
            "necklace" => Some(Slot::Amulet),
            "chest armor" => Some(Slot::Chest),
            _ => None,
        })
    }

    /// The place for a kind of item, as the game calls it: "STR Helmet", "Vorax Limb: Waist", "Two-Handed Axe".
    pub fn for_kind(kind: &str) -> Option<Slot> {
        let k = kind.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| k.contains(w));
        Some(if has(&["helmet", ": head"]) {
            Slot::Helmet
        } else if has(&["chest"]) {
            Slot::Chest
        } else if has(&["gloves", ": hands"]) {
            Slot::Gloves
        } else if has(&["boots", ": legs"]) {
            Slot::Boots
        } else if has(&["belt", "waist"]) {
            Slot::Belt
        } else if has(&["necklace", "amulet", ": neck"]) {
            Slot::Amulet
        } else if has(&["ring", ": digits"]) {
            Slot::Ring1
        } else if has(&["shield"]) {
            Slot::OffHand
        } else if has(&["sword", "axe", "hammer", "claw", "dagger", "bow", "musket", "cannon", "wand", "rod", "cane", "staff", "cudgel", "scepter", "pistol", "sickle"]) {
            Slot::Weapon
        } else {
            return None;
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub name: String,
    /// "STR Gloves", or empty when unknown.
    pub kind: String,
    pub lines: Vec<String>,
    /// The id of its picture, when it was saved from the screen.
    pub picture: Option<String>,
    /// Its box was too long to see all of it at once, and the end hasn't been seen yet.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub part: bool,
}

/// Whether a kind of weapon takes both hands.
pub fn two_hands(kind: &str) -> bool {
    let k = kind.to_lowercase();
    ["two-handed", "bow", "musket", "cannon", "staff", "cudgel"].iter().any(|w| k.contains(w))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Build {
    pub id: String,
    pub name: String,
    pub author: String,
    /// Where it came from, for telling people: a link, or empty.
    pub link: String,
    /// The code to paste in the game, when you want to keep it here.
    pub game_code: String,
    pub hero: String,
    pub level: Option<u32>,
    pub skill: String,
    pub damage: Option<f64>,
    pub made: i64,
    pub pieces: Vec<(Slot, Piece)>,
    /// Lines you ticked or unticked by hand: slot, the line's shape, ticked.
    pub ticks: Vec<(Slot, String, bool)>,
}

impl Build {
    pub fn piece(&self, slot: Slot) -> Option<&Piece> {
        self.pieces.iter().find(|(s, _)| *s == slot).map(|(_, p)| p)
    }

    pub fn put(&mut self, slot: Slot, piece: Piece) {
        self.pieces.retain(|(s, _)| *s != slot);
        self.pieces.push((slot, piece));
        self.pieces.sort_by_key(|(s, _)| *s);
    }

    /// How many pieces make it whole: nothing goes next to a weapon for two hands.
    pub fn whole(&self) -> usize {
        Slot::ALL.len() - usize::from(self.piece(Slot::OffHand).is_none() && self.piece(Slot::Weapon).is_some_and(|w| two_hands(&w.kind)))
    }

    /// Every piece is there, with all of its lines.
    pub fn finished(&self) -> bool {
        self.pieces.len() >= self.whole() && !self.pieces.iter().any(|(_, p)| p.part)
    }

    /// Ticks a line by hand, whatever your own piece says.
    pub fn tick(&mut self, slot: Slot, line: &str, on: bool) {
        let key = shape(line).key;
        self.ticks.retain(|(s, k, _)| !(*s == slot && *k == key));
        self.ticks.push((slot, key, on));
    }
}

/// A line of the piece you copy, and whether yours has it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineState {
    pub text: String,
    pub done: bool,
    /// You have the line, but with a lower number: this is yours.
    pub yours: Option<String>,
}

/// Yours counts when its numbers get to this much of theirs.
const CLOSE: f64 = 0.9;

pub fn compare(build: &Build, slot: Slot, mine: Option<&Piece>) -> Vec<LineState> {
    let Some(theirs) = build.piece(slot) else { return Vec::new() };
    let have: Vec<(String, Vec<f64>, &str)> = mine.into_iter().flat_map(|p| &p.lines).map(|l| { let s = shape(l); (s.key, s.values, l.as_str()) }).collect();
    let want: Vec<_> = theirs.lines.iter().map(|l| shape(l)).collect();
    // How much of their numbers yours reach, by the number that falls shortest.
    let reach = |w: &[f64], h: &[f64]| w.iter().zip(h).map(|(w, h)| if *w == 0.0 { 1.0 } else { h / w }).fold(f64::INFINITY, f64::min).min(1e9);
    // Each of your lines stands for one of theirs at most: first the ones that are good enough, then the rest.
    let mut used = vec![false; have.len()];
    let mut given: Vec<Option<usize>> = vec![None; want.len()];
    for enough in [true, false] {
        let mut order: Vec<usize> = (0..want.len()).filter(|i| given[*i].is_none()).collect();
        order.sort_by(|a, b| want[*b].values.iter().sum::<f64>().total_cmp(&want[*a].values.iter().sum::<f64>()));
        for i in order {
            let w = &want[i];
            let pick = (0..have.len())
                .filter(|j| !used[*j] && have[*j].0 == w.key && have[*j].1.len() == w.values.len())
                .map(|j| (j, reach(&w.values, &have[j].1)))
                .filter(|(_, r)| !enough || *r >= CLOSE)
                .min_by(|a, b| if enough { a.1.total_cmp(&b.1) } else { b.1.total_cmp(&a.1) });
            if let Some((j, _)) = pick {
                used[j] = true;
                given[i] = Some(j);
            }
        }
    }
    theirs
        .lines
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let yours = given[i].map(|j| &have[j]);
            let enough = yours.is_some_and(|h| reach(&want[i].values, &h.1) >= CLOSE);
            let ticked = build.ticks.iter().find(|(s, k, _)| *s == slot && *k == want[i].key).map(|(_, _, on)| *on);
            let done = ticked.unwrap_or(enough);
            LineState { text: text.clone(), done, yours: yours.filter(|_| !done && !enough).map(|h| h.2.to_string()) }
        })
        .collect()
}

/// What every weapon of that kind has, like "178 - 178 Physical Damage" or "1.5 Attack Speed": nothing to craft.
fn comes_with_it(line: &str) -> bool {
    [" Physical Damage", " Critical Strike Rating", " Attack Speed"]
        .iter()
        .filter_map(|end| line.strip_suffix(end))
        .any(|n| n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ' ' | '-' | '\u{2013}')))
}

/// The lines of a piece without what every one of its kind has, which come first: "+1615 gear Evasion", or a ring's
/// "+4% Elemental Resistance".
fn crafted(lines: Vec<String>, slot: Slot, craft: &serde_json::Value) -> Vec<String> {
    let text = |k: &str| craft[k].as_str().unwrap_or_default();
    let all = lines.len();
    let mut lines: Vec<String> = lines.into_iter().filter(|l| !comes_with_it(l)).collect();
    if text("kind") == "vorax" {
        return lines;
    }
    // Before the first line that was rolled for it, when the code says which that is.
    let rolled = craft.pointer("/base_affixes/0/text").and_then(|t| t.as_str()).map(|t| shape(t.lines().next().unwrap_or_default()).key);
    // Weapons have theirs in front, and all others exactly one, which can be the same kind of line.
    let from = usize::from(all == lines.len());
    if let Some(i) = rolled.and_then(|key| lines.iter().skip(from).position(|l| shape(l).key == key)) {
        return lines.split_off(from + i);
    }
    let first = lines.first().map(|l| shape(l).key).unwrap_or_default();
    let one = match slot {
        Slot::Amulet | Slot::Belt | Slot::Ring1 | Slot::Ring2 => first.starts_with("+#"),
        // Wands and staffs, which have no damage of their own.
        Slot::Weapon | Slot::OffHand if all - lines.len() == 2 => first.starts_with("+#%") && first.ends_with(" damage"),
        Slot::Weapon => false,
        _ => ["+# gear evasion", "+# gear energy shield", "+# gear armor"].contains(&first.as_str()),
    };
    if one && lines.len() > 1 {
        lines.remove(0);
    }
    lines
}

const MOST_CODE: usize = 262_144;
const MOST_JSON: u64 = 8 << 20;

/// Reads a build code from the TorchOfBuilding planner or tlicompanion.com (`TOB1:...`).
pub fn from_tob1(code: &str) -> Result<Build, String> {
    let bad = "That code doesn't work. Copy all of it, from TOB1: to the end.";
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let body = code.strip_prefix("TOB1:").ok_or(bad)?;
    if body.len() > MOST_CODE {
        return Err("That code is too long to be a build.".into());
    }
    let body = body.replace('-', "+").replace('_', "/");
    let engine = base64::engine::GeneralPurpose::new(&base64::alphabet::STANDARD, base64::engine::GeneralPurposeConfig::new().with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent));
    let bytes = engine.decode(body).map_err(|_| bad)?;
    if bytes.len() < 6 {
        return Err(bad.into());
    }
    let says = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let mut json = String::new();
    flate2::read::ZlibDecoder::new(&bytes[4..]).take(MOST_JSON).read_to_string(&mut json).map_err(|_| bad)?;
    if json.len() != says as usize {
        return Err(bad.into());
    }
    let v: serde_json::Value = serde_json::from_str(&json).map_err(|_| bad)?;
    let text = |p: &str| v.pointer(p).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    let hero = text("/hero");
    let hero = hero.rsplit('|').next().unwrap_or_default().to_string();
    let active = v.pointer("/reported/active").and_then(|a| a.as_u64()).unwrap_or(0);
    let loadout = v.pointer(&format!("/reported/loadouts/{active}"));
    let skill = loadout.and_then(|l| l["main_skill"].as_str()).map(String::from).unwrap_or_else(|| text("/skills/active/0/name"));
    let damage = loadout.and_then(|l| l["main_skill_dps"].as_f64().or(l["dps"].as_f64())).filter(|d| *d > 0.0);
    let level = v.pointer("/character_level").and_then(|l| l.as_u64()).map(|l| l as u32);
    let mut build = Build { hero, skill, damage, level, ..Build::default() };
    build.name = [build.hero.as_str(), build.skill.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
    let worn = v.get("equipped").and_then(|e| e.as_object());
    for item in v.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
        // What is worn counts, not the spares kept with the build.
        let place = worn.and_then(|w| w.iter().find(|(_, id)| **id == item["id"]).map(|(s, _)| s.as_str())).or_else(|| if worn.is_none() { item["slot"].as_str() } else { None });
        let Some(slot) = place.and_then(Slot::from_name) else { continue };
        let lines: Vec<String> = item["lines"].as_array().into_iter().flatten().filter_map(|l| l.as_str()).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        let lines = crafted(lines, slot, &item["craft"]);
        let kind = item.pointer("/craft/type").and_then(|t| t.as_str()).unwrap_or_default().to_string();
        build.put(slot, Piece { name: item["name"].as_str().unwrap_or_default().to_string(), kind, lines, ..Piece::default() });
    }
    if build.pieces.is_empty() {
        return Err("There's no gear in that build.".into());
    }
    Ok(build)
}

/// The id in a pasted tlicompanion.com build link, or a bare one.
pub fn link_id(text: &str) -> Option<String> {
    let t = text.trim();
    let t = t.split(['?', '#']).next()?.trim_end_matches('/');
    let t = t.strip_suffix(".tob1").unwrap_or(t);
    let id = match t.rsplit_once("/b/") {
        Some((site, id)) => {
            let host = site.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
            (host == "tlicompanion.com").then_some(id)?
        }
        None => t,
    };
    (id.len() == 8 && id.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str) -> Option<String> {
        std::fs::read_to_string(format!("../../samples/api/{name}.tob1")).ok()
    }

    #[test]
    fn reads_real_build_codes() {
        let Some(code) = sample("rosa") else { return };
        let b = from_tob1(&code).unwrap();
        assert_eq!((b.hero.as_str(), b.skill.as_str(), b.level), ("Rosa", "Frost Spike", Some(98)));
        assert_eq!(b.pieces.len(), 10);
        let belt = b.piece(Slot::Belt).unwrap();
        assert_eq!(belt.name, "Pantheon's Elegy");
        assert_eq!(belt.lines[0], "+6% Movement Speed");
        assert_eq!(b.piece(Slot::Weapon).unwrap().kind, "Claw");
        assert_eq!(b.piece(Slot::Weapon).unwrap().lines.len(), 10, "what comes with any claw isn't in the list");
        let y = from_tob1(&sample("youga").unwrap()).unwrap();
        assert_eq!(y.hero, "Youga");
        // Neither is what every belt, ring, wand or pair of boots of that kind has: there's nothing to craft there.
        for (b, slot, first) in [
            (&b, Slot::Amulet, "+130 Max Mana"),
            (&b, Slot::Helmet, "+7% Sealed Mana Compensation"),
            (&b, Slot::Chest, "+20% Block Ratio"),
            (&b, Slot::Gloves, "+279 gear Energy Shield"),
            (&b, Slot::Boots, "You have a Lv. 26 Precise Cruelty."),
            (&b, Slot::OffHand, "+419 Max Mana"),
            (&b, Slot::Ring1, "+7% Erosion Resistance"),
            (&b, Slot::Weapon, "Main Skill is supported by Lv. 10 Quick Decision"),
            (&y, Slot::Amulet, "+88 Max Energy Shield"),
            (&y, Slot::Belt, "+52 Intelligence"),
            (&y, Slot::Chest, "+20% Block Ratio"),
            (&y, Slot::Helmet, "+272 gear Energy Shield"),
            (&y, Slot::Ring2, "+7% Attack and Cast Speed"),
            (&y, Slot::Weapon, "+8% Life Regain and Energy Shield Regain"),
            (&y, Slot::OffHand, "+6% Armor DMG Mitigation Penetration"),
        ] {
            assert_eq!(b.piece(slot).unwrap().lines[0], first, "{} {}", b.hero, slot.name());
        }
        // Cut short, padded with line breaks, or something else.
        assert!(from_tob1(&code[..code.len() - 40]).is_err());
        assert!(from_tob1(&code.as_bytes().chunks(76).map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join("\r\n")).is_ok());
        for bad in ["", "TOB1:", "TOB1:AAAA", "CWDBocyGEfGHWAAAAAAAZg=="] {
            assert!(from_tob1(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn what_comes_with_a_weapon() {
        for l in ["178 - 178 Physical Damage", "500 Critical Strike Rating", "1.5 Attack Speed"] {
            assert!(comes_with_it(l), "{l}");
        }
        for l in ["+10% Attack Speed", "Adds 42 - 58 Physical Damage", "+55 Spell Critical Strike Rating", "24% of damage is taken from Mana before life", "+60% Gear Attack Speed"] {
            assert!(!comes_with_it(l), "{l}");
        }
    }

    #[test]
    fn links() {
        for good in ["https://tlicompanion.com/b/2N66Ppo7", "tlicompanion.com/b/2N66Ppo7/", "https://www.tlicompanion.com/b/2N66Ppo7.tob1?x=1#y", " 2N66Ppo7 "] {
            assert_eq!(link_id(good).as_deref(), Some("2N66Ppo7"), "{good}");
        }
        for bad in ["https://evil.com/b/2N66Ppo7", "https://tlicompanion.com/b/2N66", "hello", "https://tlicompanion.com.evil.com/b/2N66Ppo7"] {
            assert_eq!(link_id(bad), None, "{bad}");
        }
    }

    #[test]
    fn slots_for_kinds() {
        for (k, s) in [("STR Helmet", Slot::Helmet), ("Vorax Limb: Hands", Slot::Gloves), ("Vorax Limb: Digits", Slot::Ring1), ("Two-Handed Axe", Slot::Weapon), ("Spirit Ring", Slot::Ring1), ("INT Shield", Slot::OffHand), ("Necklace", Slot::Amulet), ("Vorax Aberrant Limb: Waist", Slot::Belt), ("Crossbow", Slot::Weapon)] {
            assert_eq!(Slot::for_kind(k), Some(s), "{k}");
        }
        assert_eq!(Slot::for_kind("Flame Elementium"), None);
    }

    #[test]
    fn how_many_pieces_there_are() {
        let mut b = Build::default();
        assert_eq!((b.whole(), b.finished()), (10, false));
        let p = |kind: &str| Piece { kind: kind.into(), lines: vec!["+1 Life".into()], ..Piece::default() };
        Slot::ALL.into_iter().filter(|s| *s != Slot::OffHand).for_each(|s| b.put(s, p("Ring")));
        b.put(Slot::Weapon, p("One-Handed Sword"));
        assert_eq!((b.whole(), b.finished()), (10, false));
        // Nothing goes next to a weapon for two hands.
        for kind in ["Two-Handed Axe", "Bow", "Crossbow", "Musket", "Fire Cannon", "Tin Staff", "Cudgel"] {
            b.put(Slot::Weapon, p(kind));
            assert_eq!((b.whole(), b.finished()), (9, true), "{kind}");
        }
        b.put(Slot::Belt, Piece { part: true, ..p("Belt") });
        assert!(!b.finished(), "one of them isn't all there yet");
    }

    #[test]
    fn what_you_still_need() {
        let p = |l: &[&str]| Piece { lines: l.iter().map(|s| s.to_string()).collect(), ..Piece::default() };
        let mut b = Build::default();
        b.put(Slot::Weapon, p(&["+38% Critical Strike Damage", "+126% gear Physical Damage", "+1 Attack Skill Level", "Adds 42 - 58 Cold Damage", "+20% Movement Speed", "+10% Movement Speed"]));
        let mine = p(&["+20% critical strike damage", "+120% gear Physical Damage", "+2 Attack Skill Level", "+10% Movement Speed"]);
        let got: Vec<_> = compare(&b, Slot::Weapon, Some(&mine)).into_iter().map(|l| (l.done, l.yours)).collect();
        assert_eq!(got[0], (false, Some("+20% critical strike damage".into())));
        assert_eq!(got[1], (true, None), "close enough");
        assert_eq!(got[2], (true, None));
        assert_eq!(got[3], (false, None));
        assert_eq!(got[4], (false, None), "one of yours can't count twice");
        assert_eq!(got[5], (true, None), "and goes where it fits");
        b.tick(Slot::Weapon, "Adds 42 - 58 Cold Damage", true);
        assert!(compare(&b, Slot::Weapon, Some(&mine))[3].done);
        b.tick(Slot::Weapon, "Adds 42 - 58 Cold Damage", false);
        assert!(!compare(&b, Slot::Weapon, None)[3].done);
        assert!(compare(&b, Slot::Belt, None).is_empty());
    }
}
