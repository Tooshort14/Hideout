//! Where the game is: its window, and where it writes its log.

use crate::Rect;
use std::path::{Path, PathBuf};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Registry::{RegGetValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetClientRect, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, GWL_EXSTYLE, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

/// The game's window title, and the kind of window its engine makes.
const TITLE: &str = "Torchlight: Infinite";
const CLASS: &str = "UnrealWindow";
/// Its number on Steam.
const STEAM_APP: &str = "1974050";
const LOG: [&str; 5] = ["UE_game", "TorchLight", "Saved", "Logs", "UE_game.log"];

/// A window handle that can cross threads: to Windows it's only a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hwnd(isize);

impl Hwnd {
    pub fn get(self) -> HWND {
        HWND(self.0 as *mut core::ffi::c_void)
    }
    pub(super) fn of(h: HWND) -> Hwnd {
        Hwnd(h.0 as isize)
    }
}

/// How sure it is that a window is the game's, if it may be at all. Folders, browsers and Steam have windows with much
/// the same title.
fn likely(title: &str, class: &str) -> Option<u8> {
    let (exact, unreal) = (title.trim() == TITLE, class == CLASS);
    match (exact, unreal) {
        (true, true) => Some(3),
        (_, true) if title.to_lowercase().contains("torchlight") => Some(2),
        (true, _) => Some(1),
        _ => None,
    }
}

unsafe extern "system" fn each_window(h: HWND, found: LPARAM) -> BOOL {
    let found = &mut *(found.0 as *mut Option<(u8, Hwnd)>);
    if !IsWindowVisible(h).as_bool() {
        return true.into();
    }
    // Hideout's own windows first: asking them for their title waits for the thread they live on, which may be waiting
    // for this one.
    if ours(h) {
        return true.into();
    }
    let mut buf = [0u16; 256];
    let n = GetWindowTextW(h, &mut buf);
    let title = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    let n = GetClassNameW(h, &mut buf);
    let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if let Some(sure) = likely(&title, &class) {
        if found.is_none_or(|(s, _)| sure > s) {
            *found = Some((sure, Hwnd::of(h)));
        }
        // Certain: no need to look at the rest.
        return (sure < 3).into();
    }
    true.into()
}

pub fn game_window() -> Option<Hwnd> {
    let mut found: Option<(u8, Hwnd)> = None;
    unsafe {
        let _ = EnumWindows(Some(each_window), LPARAM(&mut found as *mut _ as isize));
    }
    found.map(|(_, h)| h)
}

/// One of this app's own windows.
pub fn ours(h: HWND) -> bool {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == std::process::id()
}

/// Whether a window hides what's behind it there. Small helpers of other programs that lie over everything don't: clicks
/// go through them, or they never take the keyboard. Neither do windows that Windows itself keeps out of sight.
unsafe fn covers(h: HWND, x: i32, y: i32) -> bool {
    if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
        return false;
    }
    if GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & (WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW).0 != 0 {
        return false;
    }
    let mut hidden = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut hidden as *mut u32 as *mut _, 4);
    let mut r = RECT::default();
    hidden == 0 && GetWindowRect(h, &mut r).is_ok() && Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top).holds(x, y)
}

struct Above<'a> {
    game: Hwnd,
    there: (i32, i32),
    skip: &'a dyn Fn(HWND) -> bool,
    covered: bool,
}

/// Windows come from the one on top down.
unsafe extern "system" fn down_to_the_game(h: HWND, look: LPARAM) -> BOOL {
    let look = &mut *(look.0 as *mut Above);
    if Hwnd::of(h) == look.game {
        return false.into();
    }
    look.covered = !(look.skip)(h) && covers(h, look.there.0, look.there.1);
    (!look.covered).into()
}

/// Whether the game is what you see there, going by the windows on top of it. `skip`: windows that don't count.
pub fn on_top(game: Hwnd, there: (i32, i32), skip: impl Fn(HWND) -> bool) -> bool {
    let mut look = Above { game, there, skip: &skip, covered: false };
    unsafe {
        let _ = EnumWindows(Some(down_to_the_game), LPARAM(&mut look as *mut _ as isize));
    }
    !look.covered
}

/// The game's picture on the screen, without title bar and borders. None while it's minimised.
pub fn picture_rect(h: Hwnd) -> Option<Rect> {
    unsafe {
        if IsIconic(h.get()).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        GetClientRect(h.get(), &mut r).ok()?;
        let mut p = POINT { x: 0, y: 0 };
        if !ClientToScreen(h.get(), &mut p).as_bool() {
            return None;
        }
        let (w, hh) = (r.right - r.left, r.bottom - r.top);
        (w > 0 && hh > 0).then_some(Rect::new(p.x, p.y, w, hh))
    }
}

pub fn front() -> Hwnd {
    Hwnd::of(unsafe { GetForegroundWindow() })
}

/// The window you're using, as a number. 0 for the moment in which it changes, and while the PC is locked.
pub fn in_front() -> isize {
    front().0
}

/// The window you're using, if it's one of this app's own.
pub fn own_in_front() -> Option<isize> {
    Some(front()).filter(|h| ours(h.get())).map(|h| h.0)
}

/// Whether a mouse button is down. Only asked while one of this app's own windows has your click or your drag.
pub fn button_down() -> bool {
    [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(i32::from(k.0)) } < 0)
}

fn reg_string(root: HKEY, key: PCWSTR, value: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let err = unsafe { RegGetValueW(root, key, value, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut len)) };
    if err.is_err() {
        return None;
    }
    let n = (len as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..n]))
}

fn quoted<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    let key = format!("\"{key}\"");
    text.lines().filter_map(|l| l.trim().strip_prefix(&key)?.trim().strip_prefix('"')?.strip_suffix('"')).collect()
}

/// The log under each Steam library that has the game, or the game's own launcher. The newest one wins; without one
/// yet, the place where it will appear.
pub fn log_file() -> Option<PathBuf> {
    let mut steam: Vec<PathBuf> = [
        (HKEY_CURRENT_USER, w!("Software\\Valve\\Steam"), w!("SteamPath")),
        (HKEY_LOCAL_MACHINE, w!("SOFTWARE\\WOW6432Node\\Valve\\Steam"), w!("InstallPath")),
        (HKEY_LOCAL_MACHINE, w!("SOFTWARE\\Valve\\Steam"), w!("InstallPath")),
    ]
    .into_iter()
    .filter_map(|(root, key, value)| reg_string(root, key, value))
    .map(|p| PathBuf::from(p.replace('/', "\\")))
    .collect();
    steam.push(PathBuf::from("C:\\Program Files (x86)\\Steam"));
    let mut libraries = steam.clone();
    for s in &steam {
        if let Ok(vdf) = std::fs::read_to_string(s.join("steamapps").join("libraryfolders.vdf")) {
            libraries.extend(quoted(&vdf, "path").into_iter().map(|p| PathBuf::from(p.replace("\\\\", "\\"))));
        }
    }
    let same = |a: &Path, b: &Path| a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy());
    let mut unique: Vec<PathBuf> = Vec::new();
    for l in libraries {
        if !unique.iter().any(|u| same(u, &l)) {
            unique.push(l);
        }
    }
    let log_in = |game: PathBuf| LOG.iter().fold(game, |p, s| p.join(s));
    let mut places: Vec<PathBuf> = Vec::new();
    for lib in &unique {
        let apps = lib.join("steamapps");
        if let Ok(acf) = std::fs::read_to_string(apps.join(format!("appmanifest_{STEAM_APP}.acf"))) {
            if let Some(dir) = quoted(&acf, "installdir").first() {
                places.push(log_in(apps.join("common").join(dir)));
            }
        }
    }
    for base in ["C:\\Program Files (x86)\\Torchlight Infinite", "C:\\Program Files\\Torchlight Infinite"] {
        places.push(log_in(PathBuf::from(base).join("Game")));
        places.push(log_in(PathBuf::from(base)));
    }
    // A game under Program Files that may not write there has its log in Windows' own copy of the folder.
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        for p in places.clone() {
            let s = p.to_string_lossy().to_string();
            if s.to_lowercase().starts_with("c:\\program files") {
                places.push(PathBuf::from(&local).join("VirtualStore").join(&s[3..]));
            }
        }
    }
    let newest = places.iter().filter_map(|p| Some((p, std::fs::metadata(p).ok().filter(|m| m.is_file())?.modified().ok()?))).max_by_key(|(_, t)| *t).map(|(p, _)| p.clone());
    newest.or_else(|| places.into_iter().find(|p| p.ancestors().nth(4).is_some_and(|d| d.exists())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_window_and_not_its_namesakes() {
        assert_eq!(likely("Torchlight: Infinite  ", "UnrealWindow"), Some(3));
        assert!(likely("Torchlight: Infinite", "SDL_app") < likely("Torchlight Infinite", "UnrealWindow"));
        assert_eq!(likely("Torchlight Infinite", "CabinetWClass"), None);
        assert_eq!(likely("Torchlight: Infinite - Wiki - Google Chrome", "Chrome_WidgetWin_1"), None);
        assert_eq!(likely("Some other game", "UnrealWindow"), None);
    }

    /// By hand, to see what it finds on a PC: `cargo test -p hideout-sight -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn what_is_on_this_pc() {
        println!("log: {:?}", log_file());
        println!("window: {:?}", game_window().map(picture_rect));
    }
}
