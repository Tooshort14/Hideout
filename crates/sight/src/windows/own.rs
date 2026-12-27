//! This app's own windows over the game: shown and hidden without taking the keyboard from the game. The window library
//! has no way to do that: whatever it's told, a window it shows is the one you're typing in from then on.

use crate::Rect;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongPtrW, IsIconic, IsWindowVisible, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_TOPMOST, SET_WINDOW_POS_FLAGS, SWP_FRAMECHANGED, SWP_HIDEWINDOW, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, WINDOW_EX_STYLE, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

/// Not the place, not the size, and never who has the keyboard.
const QUIETLY: SET_WINDOW_POS_FLAGS = SET_WINDOW_POS_FLAGS(SWP_NOMOVE.0 | SWP_NOSIZE.0 | SWP_NOACTIVATE.0);

fn hwnd(window: isize) -> HWND {
    HWND(window as *mut core::ffi::c_void)
}

/// Makes it another kind of window, if it isn't that kind already.
fn kind(h: HWND, with: WINDOW_EX_STYLE, without: WINDOW_EX_STYLE) {
    unsafe {
        let now = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let then = (now | with.0 as isize) & !(without.0 as isize);
        if then != now {
            SetWindowLongPtrW(h, GWL_EXSTYLE, then);
            // Windows goes by the old kind until it's told to look again.
            let _ = SetWindowPos(h, None, 0, 0, 0, 0, QUIETLY | SWP_NOZORDER | SWP_FRAMECHANGED);
        }
    }
}

/// Shows a window over the game. `through`: clicks on it go to the game.
pub fn appear(window: isize, through: bool) {
    let (h, none) = (hwnd(window), WINDOW_EX_STYLE(0));
    // Before it shows, so it never catches a click meant for the game.
    let ghost = WS_EX_TRANSPARENT | WS_EX_LAYERED;
    if through {
        kind(h, ghost, none);
    } else {
        kind(h, none, ghost);
    }
    unsafe {
        if !IsWindowVisible(h).as_bool() {
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, QUIETLY | SWP_SHOWWINDOW);
        }
    }
}

pub fn vanish(window: isize) {
    let _ = unsafe { SetWindowPos(hwnd(window), None, 0, 0, 0, 0, QUIETLY | SWP_NOZORDER | SWP_HIDEWINDOW) };
}

/// Gives a window its place and its size in one go.
pub fn put(window: isize, to: Rect) {
    let _ = unsafe { SetWindowPos(hwnd(window), None, to.x, to.y, to.w, to.h, SWP_NOZORDER | SWP_NOACTIVATE) };
}

/// Makes a window an extra to the game: it gets no button on the taskbar, and Alt + Tab passes it by.
pub fn as_an_extra(window: isize) {
    kind(hwnd(window), WS_EX_TOOLWINDOW, WS_EX_APPWINDOW);
}

/// Gives the keyboard to a window, if it's still there to take it.
pub fn hand_to(window: isize) -> bool {
    let h = hwnd(window);
    unsafe { IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() && SetForegroundWindow(h).as_bool() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{channel, Receiver};
    use std::time::{Duration, Instant};
    use windows::core::w;
    use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// The window in front belongs to the whole PC, so these tests take turns.
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

    unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        DefWindowProcW(h, m, w, l)
    }

    fn make(name: windows::core::PCWSTR, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, at: i32) -> HWND {
        let class = WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: w!("hideout-test"), ..Default::default() };
        unsafe {
            // Once is enough; asking again changes nothing.
            RegisterClassW(&class);
            CreateWindowExW(ex, w!("hideout-test"), name, style, at, at, 300, 200, None, None, None, None).expect("a window")
        }
    }

    /// A window over the game the way the library makes them: on top, never to be activated, still hidden.
    fn over() -> HWND {
        make(w!("over"), WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_APPWINDOW | WS_EX_WINDOWEDGE, WS_CAPTION | WS_SYSMENU | WS_CLIPSIBLINGS, 40)
    }

    /// The game: a window with a thread of its own, in front. It lives until the end of the test program.
    fn game() -> HWND {
        let (tx, rx): (_, Receiver<isize>) = channel();
        std::thread::spawn(move || unsafe {
            let h = make(w!("game"), WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW | WS_VISIBLE, 10);
            let _ = SetForegroundWindow(h);
            let _ = tx.send(h.0 as isize);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
        let h = hwnd(rx.recv().expect("the game's window"));
        settle();
        h
    }

    /// Lets this thread's windows handle what was sent to them.
    fn settle() {
        let until = Instant::now() + Duration::from_millis(400);
        while Instant::now() < until {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&m) };
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn front() -> HWND {
        unsafe { GetForegroundWindow() }
    }

    fn shows(h: HWND) -> bool {
        unsafe { IsWindowVisible(h) }.as_bool()
    }

    fn has(h: HWND, ex: WINDOW_EX_STYLE) -> bool {
        let now = unsafe { GetWindowLongPtrW(h, GWL_EXSTYLE) } as u32;
        now & ex.0 == ex.0
    }

    /// The window that gets a click there.
    fn under(x: i32, y: i32) -> HWND {
        unsafe { WindowFromPoint(POINT { x, y }) }
    }

    #[test]
    fn clicks_go_through_only_when_asked() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (game, over) = (game(), over());
        // The middle of both windows.
        let (x, y) = (190, 160);
        appear(over.0 as isize, false);
        settle();
        assert_eq!(under(x, y), over, "the window lies on top of the game");
        appear(over.0 as isize, true);
        settle();
        assert_eq!(under(x, y), game, "clicks go through");
        assert!(shows(over), "while it still shows");
        assert_eq!(front(), game, "and the change didn't take the keyboard");
        appear(over.0 as isize, false);
        settle();
        assert_eq!(under(x, y), over, "and not any more");
        assert_eq!(front(), game);
        vanish(over.0 as isize);
        settle();
    }

    #[test]
    fn it_gets_no_place_in_alt_tab_or_on_the_taskbar() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let over = over();
        as_an_extra(over.0 as isize);
        settle();
        // Windows goes by these two: a tool window never gets a place, one that asks for the taskbar always does.
        assert!(has(over, WS_EX_TOOLWINDOW));
        assert!(!has(over, WS_EX_APPWINDOW));
        assert!(has(over, WS_EX_TOPMOST), "the rest stays as it was");
        assert!(!shows(over));
    }

    #[test]
    fn the_keyboard_goes_back_to_the_game() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (game, over) = (game(), over());
        appear(over.0 as isize, false);
        // What a click on it does.
        let _ = unsafe { SetForegroundWindow(over) };
        settle();
        assert_eq!(front(), over);
        assert!(hand_to(game.0 as isize));
        settle();
        assert_eq!(front(), game);
        assert!(shows(over), "and the window stays");
        // A window that's gone can't take it.
        let gone = make(w!("gone"), WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW | WS_VISIBLE, 400);
        let _ = unsafe { DestroyWindow(gone) };
        let _ = unsafe { SetForegroundWindow(over) };
        settle();
        assert!(!hand_to(gone.0 as isize));
        settle();
        assert_eq!(front(), over);
        vanish(over.0 as isize);
        settle();
    }

    #[test]
    fn the_game_can_be_seen_until_a_window_covers_it() {
        use super::super::find::{on_top, Hwnd};
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (game, over) = (game(), over());
        let sees = |x, y| on_top(Hwnd::of(game), (x, y), |h| h == over);
        // Places in the game's window, which is 300 by 200 at 10, 10.
        let (left, right) = ((60, 150), (250, 150));
        appear(over.0 as isize, false);
        settle();
        assert!(sees(left.0, left.1) && sees(right.0, right.1), "our own window over it doesn't count");
        // A browser over the right half, the way Alt + Tab brings it up.
        let browser = make(w!("browser"), WS_EX_APPWINDOW, WS_OVERLAPPEDWINDOW | WS_VISIBLE, 160);
        let _ = unsafe { SetWindowPos(browser, Some(HWND_TOP), 160, 0, 600, 600, SWP_NOACTIVATE) };
        settle();
        assert!(sees(left.0, left.1), "the left half still shows");
        assert!(!sees(right.0, right.1), "the right half doesn't");
        // One that clicks go through is there to look at together with the game.
        appear(browser.0 as isize, true);
        settle();
        assert!(sees(right.0, right.1));
        appear(browser.0 as isize, false);
        let _ = unsafe { ShowWindow(browser, SW_MINIMIZE) };
        settle();
        assert!(sees(right.0, right.1), "out of the way");
        let _ = unsafe { DestroyWindow(browser) };
        vanish(over.0 as isize);
        settle();
    }

    #[test]
    fn a_window_takes_its_size_and_place_in_one_go() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (game, over) = (game(), over());
        appear(over.0 as isize, false);
        settle();
        put(over.0 as isize, Rect::new(24, 500, 490, 82));
        settle();
        let mut r = windows::Win32::Foundation::RECT::default();
        unsafe { GetWindowRect(over, &mut r) }.expect("its place");
        assert_eq!((r.left, r.top, r.right - r.left, r.bottom - r.top), (24, 500, 490, 82));
        assert_eq!(front(), game);
        assert!(shows(over));
        vanish(over.0 as isize);
        settle();
    }

    #[test]
    fn a_window_over_the_game_leaves_it_the_keyboard() {
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let (game, over) = (game(), over());
        assert_eq!(front(), game, "the game is in front to begin with");
        appear(over.0 as isize, false);
        settle();
        assert!(shows(over), "the window shows");
        assert_eq!(front(), game, "and the game still has the keyboard");
        vanish(over.0 as isize);
        settle();
        assert!(!shows(over), "the window is gone");
        assert_eq!(front(), game, "and the game still has the keyboard");
        // The second time is no different.
        appear(over.0 as isize, false);
        settle();
        assert!(shows(over));
        assert_eq!(front(), game);
    }
}
