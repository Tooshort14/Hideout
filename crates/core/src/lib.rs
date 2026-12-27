//! Everything Hideout knows without looking at the screen: what the game's log says, what that is worth, and the
//! builds you copy. No windows, no network, so all of it can be tested on its own.

pub mod builds;
#[cfg(any(test, feature = "fake"))]
pub mod fake;
pub mod gear;
pub mod items;
pub mod lines;
pub mod log;
pub mod places;
pub mod prices;
pub mod seasons;
pub mod store;
pub mod track;

/// The app's name, as people see it.
pub const APP_NAME: &str = "Hideout";

/// Flame Elementium, the currency every price is in.
pub const FE: i64 = 100300;

/// What the trade house keeps of a sale.
pub const SALE_TAX: f64 = 0.125;
