//! What you've chosen. Unknown or missing parts fall back to what's sensible, so an older file still works.

use hideout_boards::voidsea::Goal;
use hideout_boards::Game;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The log, when you pointed at it yourself.
    pub log_file: Option<PathBuf>,
    /// Text size of the main window, 1 = normal.
    pub text: f64,
    pub bar: Overlay,
    pub craft: Craft,
    pub helpers: Helpers,
    pub keys: Keys,
    /// Take the real pictures of things from your own bag on the screen.
    pub pictures: bool,
}

/// The mini window that counts along over the game.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Overlay {
    pub shown: bool,
    /// The big one instead of the small one.
    pub big: bool,
    /// Clicks go through it to the game.
    pub locked: bool,
    /// Where you dragged it, and how big it was then: with another size it stays in the same corner.
    pub at: Option<(i32, i32)>,
    pub size: Option<(i32, i32)>,
    pub text: f64,
    /// What the small one shows. The page knows the names, so one it doesn't know is only left out.
    pub show: Vec<String>,
}

/// The window next to the crafter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Craft {
    pub at: Option<(i32, i32)>,
    pub size: Option<(i32, i32)>,
    pub text: f64,
    /// Open it by itself when the game's crafter opens.
    pub auto: bool,
    /// The game's own name for its crafting screen, when that was learned with the keys.
    pub screen: Option<String>,
}

impl Craft {
    /// Whether a screen of the game is its crafter: ForgeV2 in season 14.
    pub fn is_crafter(&self, screen: &str) -> bool {
        Craft::known(screen) || self.screen.as_deref() == Some(screen)
    }

    fn known(screen: &str) -> bool {
        screen.contains("Forge")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Helpers {
    /// Helpers that read your screen stay off until you turn them on.
    pub on: bool,
    /// Minigames you don't want help with.
    pub skip: Vec<Game>,
    /// A circle around the best pick on the game's own picture, not only words in the small window.
    pub rings: bool,
    /// Your Intern Shelley level, for Vorax.
    pub shelley: u8,
    /// What you want out of the Void Sea.
    pub sea: Goal,
    /// Where the advice sits over the game.
    pub at: Option<(i32, i32)>,
    pub size: Option<(i32, i32)>,
    pub text: f64,
    /// The game's names for screens that turned out to be a minigame.
    pub screens: BTreeMap<String, Game>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Keys {
    pub bar: String,
    pub lock: String,
    pub craft: String,
    pub save_piece: String,
    pub look: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { log_file: None, text: 1.0, bar: Overlay::default(), craft: Craft::default(), helpers: Helpers::default(), keys: Keys::default(), pictures: true }
    }
}

impl Default for Overlay {
    fn default() -> Self {
        let show = ["tonight", "hour", "map", "time"].map(String::from).into();
        Overlay { shown: true, big: false, locked: false, at: None, size: None, text: 1.0, show }
    }
}

impl Default for Craft {
    fn default() -> Self {
        Craft { at: None, size: None, text: 1.0, auto: true, screen: None }
    }
}

impl Default for Helpers {
    fn default() -> Self {
        Helpers { on: false, skip: Vec::new(), rings: true, shelley: 1, sea: Goal::Memories, at: None, size: None, text: 1.0, screens: BTreeMap::new() }
    }
}

impl Default for Keys {
    fn default() -> Self {
        let k = |c: &str| format!("Ctrl+Alt+{c}");
        Keys { bar: k("B"), lock: k("L"), craft: k("C"), save_piece: k("S"), look: k("X") }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Settings>(&t).ok()).unwrap_or_default().sane()
    }

    /// Written next to the old file first, so a crash halfway never leaves half a file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("new");
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| format!("Couldn't save your settings: {e}"))
    }

    /// Changes only what the patch mentions.
    pub fn patched(&self, patch: &Value) -> Result<Settings, String> {
        let mut all = serde_json::to_value(self).map_err(|e| e.to_string())?;
        merge(&mut all, patch);
        serde_json::from_value::<Settings>(all).map(Settings::sane).map_err(|e| format!("That setting doesn't work: {e}"))
    }

    fn sane(mut self) -> Settings {
        // The mini window is a few numbers you glance at, so it may be a lot smaller or bigger than words you read.
        for (t, least, most) in [(&mut self.text, 0.7, 2.0), (&mut self.bar.text, 0.5, 3.0), (&mut self.craft.text, 0.7, 2.0), (&mut self.helpers.text, 0.7, 2.0)] {
            *t = if t.is_finite() { t.clamp(least, most) } else { 1.0 };
        }
        // From an early version, which kept no sizes. It took a click on a window for a new place, and the windows have
        // other places of their own now.
        for (at, size) in [(&mut self.bar.at, self.bar.size), (&mut self.craft.at, self.craft.size), (&mut self.helpers.at, self.helpers.size)] {
            *at = at.filter(|_| size.is_some());
        }
        // Learned from you before everybody's app knew it by heart.
        self.craft.screen = self.craft.screen.filter(|s| !Craft::known(s));
        self.helpers.shelley = self.helpers.shelley.clamp(1, 6);
        self.helpers.skip.sort();
        self.helpers.skip.dedup();
        self
    }
}

fn merge(into: &mut Value, patch: &Value) {
    match (into, patch) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                merge(a.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (a, b) => *a = b.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn patches_and_old_files() {
        let s = Settings::default();
        let p = s.patched(&json!({"bar": {"big": true, "text": 9}, "nonsense": 1})).unwrap();
        assert!(p.bar.big && p.bar.shown);
        assert_eq!(p.bar.text, 3.0);
        assert!(s.patched(&json!({"bar": {"big": "yes"}})).is_err());
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("settings.json");
        p.save(&f).unwrap();
        assert_eq!(Settings::load(&f), p);
        std::fs::write(&f, r#"{"bar":{"locked":true},"craft":{"at":[2886,143]}}"#).unwrap();
        let old = Settings::load(&f);
        assert!(old.bar.locked && old.keys == Keys::default());
        assert_eq!(old.craft.at, None, "an early version kept a place for a click on a window too, without its size");
        let put = s.patched(&json!({"craft": {"at": [24, 300], "size": [420, 650]}, "helpers": {"at": [900, 40], "size": [400, 300]}})).unwrap();
        assert_eq!((put.craft.at, put.helpers.at), (Some((24, 300)), Some((900, 40))));
        let put = s.patched(&json!({"bar": {"at": [24, 1334], "size": [490, 82]}})).unwrap();
        assert_eq!((put.bar.at, put.bar.size), (Some((24, 1334)), Some((490, 82))));
        // It sat in another corner, and was another size, before the size was kept.
        std::fs::write(&f, r#"{"bar":{"at":[2357,13]}}"#).unwrap();
        assert_eq!(Settings::load(&f).bar.at, None);
        // What the mini window shows is yours to pick, and it can be smaller and bigger than words you read all day.
        assert_eq!(old.bar.show, ["tonight", "hour", "map", "time"]);
        assert_eq!(s.patched(&json!({"bar": {"show": ["map"]}})).unwrap().bar.show, ["map"]);
        let (tiny, huge) = (s.patched(&json!({"text": 0.1, "bar": {"text": 0.1}})).unwrap(), s.patched(&json!({"text": 9, "bar": {"text": 9}})).unwrap());
        assert_eq!((tiny.text, tiny.bar.text, huge.text, huge.bar.text), (0.7, 0.5, 2.0, 3.0));
        std::fs::write(&f, "{ broken").unwrap();
        assert_eq!(Settings::load(&f), Settings::default());
    }

    #[test]
    fn a_crafter_everybody_knows_isnt_one_you_taught_it() {
        let learned = |name: &str| Settings::default().patched(&json!({ "craft": { "screen": name } })).unwrap().craft;
        assert_eq!(learned("ForgeV2").screen, None);
        assert!(learned("ForgeV2").is_crafter("ForgeV2"));
        assert_eq!(learned("NewSmithy").screen.as_deref(), Some("NewSmithy"));
    }
}
