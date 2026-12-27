//! Who gets the keyboard. Clicking a window over the game takes it from the game, whatever Windows is told; this says when
//! it goes back, and to which window.

/// How many windows back it remembers.
const BACK: usize = 6;

#[derive(Debug, Default)]
pub struct Keyboard {
    /// The windows that were in front, the last one first, without those over the game.
    before: Vec<isize>,
}

impl Keyboard {
    /// `front`: the window in front now, 0 when there is none for a moment. `ours`: the windows over the game. `down`:
    /// whether a mouse button is down, only asked when it matters. Answers with the windows to give the keyboard back to:
    /// the first one that's still there.
    pub fn back_to(&mut self, front: isize, ours: &[isize], down: impl FnOnce() -> bool) -> Vec<isize> {
        if ours.contains(&front) {
            // Not while the button is down: the click has to land first, and it may be a drag.
            return if self.before.is_empty() || down() { Vec::new() } else { self.before.clone() };
        }
        if front != 0 && self.before.first() != Some(&front) {
            self.before.retain(|w| *w != front);
            self.before.insert(0, front);
            self.before.truncate(BACK);
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: isize = 7;
    const MAIN: isize = 9;
    const BAR: isize = 20;
    const CRAFT: isize = 21;
    const OURS: [isize; 2] = [BAR, CRAFT];
    const NOBODY: [isize; 0] = [];

    fn up() -> bool {
        false
    }

    #[test]
    fn a_click_on_a_window_over_the_game_gives_the_keyboard_back_when_the_button_goes_up() {
        let mut k = Keyboard::default();
        assert_eq!(k.back_to(GAME, &OURS, || panic!("nobody needs to know about the mouse now")), NOBODY);
        assert_eq!(k.back_to(CRAFT, &OURS, || true), NOBODY, "not while the button is down: it may be a drag");
        assert_eq!(k.back_to(CRAFT, &OURS, up), [GAME]);
        assert_eq!(k.back_to(GAME, &OURS, up), NOBODY);
        // From one of ours to another is still the game's.
        assert_eq!(k.back_to(BAR, &OURS, || true), NOBODY);
        assert_eq!(k.back_to(CRAFT, &OURS, up), [GAME]);
    }

    #[test]
    fn it_goes_to_whatever_you_used_last_and_else_to_the_one_before() {
        let mut k = Keyboard::default();
        for front in [GAME, GAME, MAIN, MAIN] {
            assert_eq!(k.back_to(front, &OURS, up), NOBODY);
        }
        // Closing the app's own window makes Windows pick the crafting window. The game is next in line.
        assert_eq!(k.back_to(CRAFT, &OURS, up), [MAIN, GAME]);
        k.back_to(GAME, &OURS, up);
        assert_eq!(k.back_to(CRAFT, &OURS, up), [GAME, MAIN]);
    }

    #[test]
    fn it_only_goes_back_so_far() {
        let mut k = Keyboard::default();
        for front in 100..200 {
            k.back_to(front, &OURS, up);
        }
        assert_eq!(k.back_to(CRAFT, &OURS, up), [199, 198, 197, 196, 195, 194]);
    }

    #[test]
    fn no_window_in_front_changes_nothing() {
        let mut k = Keyboard::default();
        assert_eq!(k.back_to(0, &OURS, up), NOBODY);
        assert_eq!(k.back_to(CRAFT, &OURS, up), NOBODY, "nothing to give it back to yet");
        assert_eq!(k.back_to(GAME, &OURS, up), NOBODY);
        assert_eq!(k.back_to(0, &OURS, up), NOBODY);
        assert_eq!(k.back_to(CRAFT, &OURS, up), [GAME]);
    }
}
