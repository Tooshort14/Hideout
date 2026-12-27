//! The game's log (`UE_game.log`): following the file, and turning its lines into what happened.
//!
//! The line formats were worked out from public tools, mainly ArtemNA's tli-tracker (MIT, see CREDITS).

mod reader;
mod tail;
pub mod time;
pub mod tree;

pub use reader::{Event, EventKind, Reader, Said, StackChange, Why, WornPiece, STORY};
pub use tail::{Mark, Poll, Tail};
