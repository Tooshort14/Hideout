//! Looking at the game's window. It only ever looks: nothing here clicks, types or touches the game.

pub mod bag;
pub mod card;
mod frame;
mod keyboard;
pub mod pretend;
#[cfg(windows)]
mod windows;

pub use frame::{thumb_diff, Frame, Rect, TextLine};
pub use keyboard::Keyboard;
#[cfg(windows)]
pub use windows::{appear, as_an_extra, button_down, hand_to, in_front, own_in_front, put, say_in_a_box, vanish, WindowsPc};

use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameWindow {
    /// Where the game's picture is on the screen, in real pixels.
    pub at: Rect,
    /// The game is the window you're using.
    pub focused: bool,
}

/// The PC, as far as Hideout needs it.
pub trait Pc: Send + Sync {
    /// Where the game writes its log, if the game can be found.
    fn find_log(&self) -> Option<PathBuf>;
    /// None while it's minimised: there's nothing to see then.
    fn window(&self) -> Option<GameWindow>;
    /// The game is open, minimised or not.
    fn open(&self) -> bool {
        self.window().is_some()
    }
    /// Whether a window there is next to what you see of the game: the game isn't covered there by another program, or
    /// it's a place beside the game, like another screen.
    fn seen(&self, _there: Rect) -> bool {
        self.window().is_some()
    }
    /// The game's picture right now.
    fn look(&self) -> Result<Frame, String>;
    /// The game's picture once things have stopped moving.
    fn look_when_still(&self) -> Result<Frame, String> {
        self.look()
    }
    /// The text in a picture that's made for reading, as it is.
    fn text(&self, picture: &Frame) -> Result<Vec<TextLine>, String>;
    /// The longest side of a picture `text` takes.
    fn most(&self) -> usize {
        usize::MAX
    }
    /// The text in part of a picture.
    fn read(&self, frame: &Frame, area: Rect) -> Result<Vec<TextLine>, String> {
        let area = area.overlap(&frame.whole()).ok_or("nothing to read there")?;
        let part = frame.crop(area);
        // The game's text is small, and reads better at twice the size, as long as that fits. A picture that is too big as
        // it is, like all of a 4K screen, is made smaller.
        let (most, long) = (self.most(), part.w.max(part.h));
        let (img, times) = if long <= most / 2 {
            (part.bigger(2), 2.0)
        } else {
            let n = long.div_ceil(most);
            (part.smaller(n), 1.0 / n as f32)
        };
        let n = |v: i32| (v as f32 / times) as i32;
        Ok(self.text(&img)?.into_iter().map(|l| TextLine { at: Rect::new(area.x + n(l.at.x), area.y + n(l.at.y), n(l.at.w), n(l.at.h)), text: l.text }).collect())
    }
    /// The mouse, inside the game's picture.
    fn pointer(&self) -> Option<(i32, i32)>;
}
