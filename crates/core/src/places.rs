//! Map ids into names. An id reads like `1091000`: 109 is the difficulty, 10 the region.

use crate::track::THE_STORY;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub name: String,
    /// "8-0" or "Profound 8", or empty when there's nothing to tell apart.
    pub tier: String,
}

const REGIONS: [&str; 5] = ["Glacial Abyss", "Blistering Lava Sea", "Steel Forge", "Thunder Wastes", "Voidlands"];
const TIERS: [&str; 13] = ["1", "2", "3", "4", "5", "6", "7-0", "7-1", "7-2", "8-0", "8-1", "8-2", "Profound 8"];

pub fn place(map: &str) -> Place {
    let is = |name: &str, tier: &str| Place { name: name.into(), tier: tier.into() };
    match map {
        THE_STORY => return is("The story", ""),
        "2000000" | "2000001" => return is("Myriad Realms", "7-0"),
        "2000002" => return is("Myriad Realms", "8-0"),
        "2000003" => return is("Myriad Realms", "Profound 8"),
        _ => {}
    }
    let digits = map.len() >= 5 && map.bytes().all(|b| b.is_ascii_digit());
    let (Some(tier), Some(region)) = (map.get(0..3).filter(|_| digits), map.get(3..5).filter(|_| digits)) else { return is("Somewhere new", "") };
    let tier = tier.parse::<usize>().unwrap_or(0).wrapping_sub(100);
    let region = region.parse::<usize>().unwrap_or(0).wrapping_sub(10);
    if tier == 13 {
        return is("Deep Space", "");
    }
    match (TIERS.get(tier), REGIONS.get(region)) {
        (Some(t), Some(r)) => is(r, t),
        _ => is("Somewhere new", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_maps() {
        let p = |m| { let p = place(m); (p.name, p.tier) };
        assert_eq!(p("1061100"), ("Blistering Lava Sea".into(), "7-0".into()));
        assert_eq!(p("1091000"), ("Glacial Abyss".into(), "8-0".into()));
        assert_eq!(p("1121200"), ("Steel Forge".into(), "Profound 8".into()));
        assert_eq!(p("1131000"), ("Deep Space".into(), "".into()));
        assert_eq!(p("2000002"), ("Myriad Realms".into(), "8-0".into()));
        assert_eq!(p("2000003"), ("Myriad Realms".into(), "Profound 8".into()));
        assert_eq!(p("story"), ("The story".into(), "".into()));
        for odd in ["", "x", "9999999", "111000", "5001", "10é1100"] {
            assert_eq!(place(odd).name, "Somewhere new", "{odd}");
        }
    }
}
