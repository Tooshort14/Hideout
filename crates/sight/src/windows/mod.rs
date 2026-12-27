//! The real thing, on Windows: the game's window by its title, its picture with Windows Graphics Capture, and text
//! with the reader that comes with Windows.
//!
//! Adapted from vorax-solver-rs by DinoRaos (MIT, see CREDITS).

mod capture;
mod find;
mod ocr;
mod own;

pub use find::{button_down, in_front, own_in_front};
pub use own::{appear, as_an_extra, hand_to, put, vanish};

use crate::{Frame, GameWindow, Pc, Rect, TextLine};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND};

/// With no picture asked for in this long, the capture stops.
const REST_AFTER: Duration = Duration::from_millis(1500);

/// A message in a box of its own, for when there is no window to say it in.
pub fn say_in_a_box(title: &str, text: &str) {
    let (title, text) = (windows::core::HSTRING::from(title), windows::core::HSTRING::from(text));
    unsafe { MessageBoxW(None, &text, &title, MB_OK | MB_ICONERROR | MB_SETFOREGROUND) };
}

struct Ask {
    still: bool,
    answer: Sender<Result<Frame, String>>,
}

pub struct WindowsPc {
    /// The camera lives on a thread of its own: the graphics objects behind it may not move between threads.
    camera: Mutex<Sender<Ask>>,
}

impl Default for WindowsPc {
    fn default() -> Self {
        WindowsPc { camera: Mutex::new(start_camera()) }
    }
}

fn start_camera() -> Sender<Ask> {
    let (tx, rx) = channel::<Ask>();
    let _ = std::thread::Builder::new().name("camera".into()).spawn(move || {
        let mut camera: Option<capture::Camera> = None;
        loop {
            match rx.recv_timeout(REST_AFTER) {
                Ok(ask) => {
                    let _ = ask.answer.send(shoot(&mut camera, ask.still));
                }
                Err(RecvTimeoutError::Timeout) => {
                    if let Some(c) = &mut camera {
                        c.rest();
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    tx
}

fn shoot(camera: &mut Option<capture::Camera>, still: bool) -> Result<Frame, String> {
    let game = find::game_window().ok_or("The game isn't open.")?;
    let sorry = |e: windows::core::Error| format!("Windows won't show the game's picture: {}", e.message());
    if camera.is_none() {
        *camera = Some(capture::Camera::new().map_err(sorry)?);
    }
    let shot = match camera.as_mut() {
        Some(c) if still => c.when_still(game),
        Some(c) => c.now(game),
        None => Ok(None),
    };
    if shot.is_err() {
        // The graphics card may have been reset: start over next time.
        *camera = None;
    }
    shot.map_err(sorry)?.ok_or_else(|| "Windows didn't send a picture of the game.".into())
}

impl WindowsPc {
    fn shot(&self, still: bool) -> Result<Frame, String> {
        let (answer, wait) = channel();
        self.camera.lock().unwrap_or_else(|e| e.into_inner()).send(Ask { still, answer }).map_err(|_| "The camera stopped.")?;
        wait.recv_timeout(Duration::from_secs(8)).map_err(|_| "Windows took too long to show the game's picture.".to_string())?
    }
}

impl Pc for WindowsPc {
    fn find_log(&self) -> Option<PathBuf> {
        find::log_file()
    }

    fn window(&self) -> Option<GameWindow> {
        let h = find::game_window()?;
        Some(GameWindow { at: find::picture_rect(h)?, focused: find::front() == h })
    }

    fn open(&self) -> bool {
        find::game_window().is_some()
    }

    fn seen(&self, there: Rect) -> bool {
        let Some(h) = find::game_window() else { return false };
        let middle = there.middle();
        find::picture_rect(h).is_some_and(|game| !game.holds(middle.0, middle.1) || find::on_top(h, middle, find::ours))
    }

    fn look(&self) -> Result<Frame, String> {
        self.shot(false)
    }

    fn look_when_still(&self) -> Result<Frame, String> {
        self.shot(true)
    }

    fn text(&self, picture: &Frame) -> Result<Vec<TextLine>, String> {
        ocr::text(picture)
    }

    fn most(&self) -> usize {
        ocr::most()
    }

    fn pointer(&self) -> Option<(i32, i32)> {
        let r = find::picture_rect(find::game_window()?)?;
        let mut p = POINT::default();
        unsafe { GetCursorPos(&mut p) }.ok()?;
        Some((p.x - r.x, p.y - r.y)).filter(|(x, y)| *x >= 0 && *y >= 0 && *x < r.w && *y < r.h)
    }
}
