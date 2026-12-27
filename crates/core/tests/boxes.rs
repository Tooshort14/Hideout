//! Every piece of a build in the game's Pro Builds, from what Windows' own reader made of its item box on a real PC
//! (`boxes.txt`) to the piece of gear, with the lines of the game's list they need (`lines.json`).

use hideout_core::builds::Slot;
use hideout_core::gear::{from_readings, Row, Seen};
use hideout_core::lines::Catalog;

/// What a box says: its name, kind and slot, and the lines you can see without scrolling. Not what every ring or belt of
/// its kind has, like "+110 Max Life": there's nothing to craft there.
struct Says(&'static str, &'static str, &'static str, Slot, &'static [&'static str]);

const BOXES: [Says; 13] = [
    Says("helmet", "Long Night Sokcerer's Mask", "INT Helmet", Slot::Helmet, &["+5% Max Elemental Resistance", "+24% Sealed Mana Compensation", "+385 gear Energy Shield", "+75% gear Energy Shield", "+11 Support Skill Level", "+30% Fire Resistance", "+34% Lightning Resistance"]),
    Says("chest", "Vorax Limb: Chest", "Vorax Gear", Slot::Chest, &["+20% Block Ratio", "+75% Critical Strike Damage Mitigation", "+76 Dexterity", "+9% Sealed Mana Compensation", "Silent Avowal: Absolve My Sin", "Silent Avowal: Wield My Sword", "+133 Attack and Spell Critical Strike Rating"]),
    Says("necklace", "Broken Sun Ring", "Necklace", Slot::Amulet, &["+244 Max Life", "+20% Elemental Resistance", "+54% additional Shadow Damage", "Solar Ring"]),
    Says("gloves", "Demons' Touch", "STR Gloves", Slot::Gloves, &["+40% Gear Armor", "+57% damage", "+14% Attack Speed", "+15% Cast Speed", "+207 Max Life", "+27% additional Base Damage for Off-Hand Weapons", "-20% Attack Speed", "+38% Critical Strike Rating for the Main-Hand Weapon"]),
    Says("gloves p1", "Demons' Touch", "STR Gloves", Slot::Gloves, &["+207 Max Life", "+27% additional Base Damage for Off-Hand Weapons", "-20% Attack Speed", "+38% Critical Strike Rating for the Main-Hand Weapon", "Conspire", "+17% additional Base Damage for Off-Hand Weapons"]),
    Says("belt", "Eternity", "Belt", Slot::Belt, &["Caged Fury", "+195 Max Life", "+50% chance to gain 1 stack(s) of Eternal Morale on defeat. Stacks up to 129 time(s)", "+50% chance to gain 1 stack(s) of Eternal Nightmare on defeat. Stacks up to 139 time(s)"]),
    Says("boots", "Lone Walker's Boots", "DEX Boots", Slot::Boots, &["You have a Lv. 20 Precise Cruelty.", "+50% Movement Speed", "+29% Aura effect when affected by 5 or more Auras", "+2% Aura Effect per +3% Sealed Mana Compensation"]),
    Says("ring L", "Myriad Radiance Ward Ring", "Ring", Slot::Ring1, &["+1 to Max Agility Blessing Stacks", "+71 Dexterity", "+76 Intelligence", "+453 Max Energy Shield", "+30% additional damage for Main-Hand Weapons", "+34% Erosion Resistance", "+43 to Max Frostbite Rating"]),
    Says("ring R", "Myriad Radiance Ward Ring", "Ring", Slot::Ring1, &["+1 to Max Agility Blessing Stacks", "+24% Elemental and Erosion Resistance Penetration", "+76 Dexterity", "+430 Max Energy Shield", "+30% additional damage for Main-Hand Weapons", "100% chance to gain a Barrier for every 5 m you move"]),
    Says("sword M", "Shadowless Swordsman's Blade", "One-Handed Sword", Slot::Weapon, &["+6% Elemental and Erosion Resistance Penetration", "+8% Life Regain and Energy Shield Regain", "+80% Gear Physical Damage", "-20% Attack Critical Strike Rating for this gear", "+4 to Attack Skill Level"]),
    Says("sword S", "Shadowless Swordsman's Blade", "One-Handed Sword", Slot::Weapon, &["+6% Elemental and Erosion Resistance Penetration", "+8% Life Regain and Energy Shield Regain", "+80% Gear Physical Damage", "-20% Attack Critical Strike Rating for this gear", "+30% Armor DMG Mitigation Penetration"]),
    Says("sword M p1", "Shadowless Swordsman's Blade", "One-Handed Sword", Slot::Weapon, &["+8% Life Regain and Energy Shield Regain", "+80% Gear Physical Damage", "-20% Attack Critical Strike Rating for this gear", "+4 to Attack Skill Level", "+124% Melee Damage", "+130% Gear Physical Damage", "Shadow Quantity +2"]),
    Says("sword M p2", "Shadowless Swordsman's Blade", "One-Handed Sword", Slot::Weapon, &["+4 to Attack Skill Level", "+124% Melee Damage", "+130% Gear Physical Damage", "Shadow Quantity +2", "+14% additional Shadow Damage", "+62% Attack Critical Strike Rating for this gear", "+39% gear Attack Speed"]),
];

fn readings(name: &str) -> [Vec<Row>; 2] {
    let all = include_str!("boxes.txt");
    let part = all.split("== ").find_map(|p| p.strip_prefix(name)?.strip_prefix('\n')).unwrap_or_else(|| panic!("no box called {name}"));
    ["a ", "b "].map(|way| {
        let row = |l: &str| {
            let mut w = l.strip_prefix(way)?.splitn(4, ' ');
            let mut n = || w.next().unwrap().parse::<f32>().unwrap() / 1000.0;
            let (y, h, x) = (n(), n(), n());
            Some(Row { text: w.next().unwrap().to_string(), y, h, x })
        };
        part.lines().filter_map(row).collect()
    })
}

fn check(list: &Catalog) {
    let mut wrong = String::new();
    for Says(name, piece, kind, slot, lines) in &BOXES {
        for size in ["", " m"] {
            if !size.is_empty() && name.contains(" p") {
                continue;
            }
            let Seen { piece: got, slot: at, .. } = from_readings(&readings(&format!("{name}{size}")), Some(list));
            if (got.name.as_str(), got.kind.as_str(), at) != (*piece, *kind, Some(*slot)) || got.lines != *lines {
                wrong += &format!("{name}{size}: {:?} {:?} {at:?}\n  missing {:?}\n  too many {:?}\n", got.name, got.kind, lines.iter().filter(|l| !got.lines.iter().any(|g| g == *l)).collect::<Vec<_>>(), got.lines.iter().filter(|g| !lines.contains(&g.as_str())).collect::<Vec<_>>());
            }
        }
    }
    assert!(wrong.is_empty(), "\n{wrong}");
}

#[test]
fn every_piece_of_a_build() {
    check(&Catalog::parse(include_str!("lines.json")).unwrap());
}

/// The same with all 13,000 lines the game knows. They aren't part of Hideout: without them this does nothing.
#[test]
fn every_piece_of_a_build_with_the_whole_list() {
    let Ok(json) = std::fs::read_to_string("../../samples/ingame/HelpManualV2AffixData") else { return };
    check(&Catalog::parse(&json).unwrap());
}

/// What every item of a kind has comes first in a box, further to the left. Scrolled down, that's gone, while the name,
/// the kind and what it needs stay.
#[test]
fn a_box_that_was_scrolled_down() {
    for Says(name, ..) in &BOXES {
        let seen = from_readings(&readings(name), None);
        assert_eq!(seen.top, !["gloves p1", "sword M p1", "sword M p2"].contains(name), "{name}");
    }
}
