//! The minigames. Each helper only ever says what it would do: every click is the player's.

pub mod arcana;
mod dice;
pub mod mistville;
pub mod tartarus;
pub mod voidsea;
pub mod vorax;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Game {
    Vorax,
    Tartarus,
    VoidSea,
    Arcana,
    Mistville,
}

impl Game {
    pub fn name(self) -> &'static str {
        match self {
            Game::Vorax => "Vorax",
            Game::Tartarus => "Tartarus",
            Game::VoidSea => "Void Sea",
            Game::Arcana => "Arcana",
            Game::Mistville => "Mistville",
        }
    }

    /// Whether its helper reads the board off the screen. The others are filled in by hand.
    pub fn reads_screen(self) -> bool {
        matches!(self, Game::Vorax | Game::Tartarus | Game::VoidSea)
    }

    /// The minigame a screen of the game belongs to, by the game's own name for the screen.
    pub fn on_screen(name: &str) -> Option<Game> {
        let starts = |list: &[&str]| list.iter().any(|p| name.starts_with(p));
        if starts(&["S13GamePlayMain", "S13GamePlayChoose"]) {
            Some(Game::Vorax)
        } else if starts(&["S16Board"]) {
            Some(Game::Tartarus)
        } else if starts(&["VoidBeacon", "VoidPort"]) {
            Some(Game::VoidSea)
        } else if name == "S9Taro" {
            Some(Game::Arcana)
        } else {
            None
        }
    }
}

/// What to do now, and why.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Advice {
    pub game: &'static str,
    /// "Take Anesthetic Tincture, for tank 2"
    pub headline: String,
    pub why: String,
    pub choices: Vec<Choice>,
    /// What the choices' numbers count: "score", "loot".
    pub unit: &'static str,
    /// Where to put the rings, in the game's picture.
    pub marks: Vec<Mark>,
    /// What couldn't be read, when the advice had to do without it.
    pub doubt: Option<String>,
    /// Something only the player can say, before there can be advice: "days".
    pub ask: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Choice {
    pub label: String,
    pub value: String,
    pub best: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Mark {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// Degrees it is turned, like a card in a hand.
    pub turn: f64,
}

/// What a look at the screen came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Look {
    Advice(Advice),
    /// Something is still moving: look again in a moment.
    Again,
    /// This minigame isn't on the screen.
    NotHere,
}
