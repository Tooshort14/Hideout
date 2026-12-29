//! A PC that isn't there: a log file and pictures you hand it, for tests and for trying the app without the game.
//! Text is read with the `tesseract` program when it's installed.

use crate::{Frame, GameWindow, Pc, Rect, TextLine};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Default)]
pub struct PretendPc {
    pub log: Option<PathBuf>,
    pub picture: Mutex<Option<Frame>>,
    pub pointer: Mutex<Option<(i32, i32)>>,
    /// Open, with nothing to see.
    pub minimised: Mutex<bool>,
    /// Reads the text in a picture instead of the `tesseract` program.
    pub reader: Mutex<Option<Reader>>,
}

type Reader = Box<dyn Fn(&Frame) -> Vec<TextLine> + Send>;

impl PretendPc {
    pub fn show(&self, frame: Option<Frame>) {
        *self.picture.lock().unwrap() = frame;
    }

    pub fn point(&self, at: Option<(i32, i32)>) {
        *self.pointer.lock().unwrap() = at;
    }

    /// Reads an item box the way Windows' own reader once did on a real PC. `rows` has a line for each row of text: `a` for
    /// the picture as it is or `b` for the one without its colours, where the row's middle is, how tall it is and where it
    /// starts, in thousandths of the box's width, and the text. Anything else than a box this `long` for its width has
    /// some other text.
    pub fn read_box_as(&self, rows: &str, long: f32) {
        let rows = ["a ", "b "].map(|way| {
            let row = |l: &str| {
                let mut w = l.strip_prefix(way)?.splitn(4, ' ');
                let mut n = || w.next()?.parse::<f32>().ok().map(|n| n / 1000.0);
                let (y, h, x) = (n()?, n()?, n()?);
                Some((w.next()?.to_string(), y, h, x))
            };
            rows.lines().filter_map(row).collect::<Vec<_>>()
        });
        *self.reader.lock().unwrap() = Some(Box::new(move |picture: &Frame| {
            let w = picture.w as f32;
            let n = |v: f32| (v * w).round() as i32;
            if (picture.h as f32 / w - long).abs() > 0.05 {
                return vec![TextLine { text: "+20 something else there".into(), at: Rect::new(20, 20, 300, 30) }];
            }
            let line = |(text, y, h, x): &(String, f32, f32, f32)| TextLine { text: text.clone(), at: Rect::new(n(*x), n(y - h / 2.0), n((text.chars().count() as f32 * 0.029).min(0.95 - x)), n(*h)) };
            rows[usize::from(picture.w > 700)].iter().map(line).collect()
        }));
    }
}

impl Pc for PretendPc {
    fn find_log(&self) -> Option<PathBuf> {
        self.log.clone()
    }

    fn window(&self) -> Option<GameWindow> {
        self.picture.lock().unwrap().as_ref().map(|f| GameWindow { at: f.whole(), focused: true })
    }

    fn open(&self) -> bool {
        self.window().is_some() || *self.minimised.lock().unwrap()
    }

    fn look(&self) -> Result<Frame, String> {
        self.picture.lock().unwrap().clone().ok_or_else(|| "The game isn't open.".into())
    }

    fn text(&self, picture: &Frame) -> Result<Vec<TextLine>, String> {
        match &*self.reader.lock().unwrap() {
            Some(read) => Ok(read(picture)),
            None => tesseract(picture),
        }
    }

    fn pointer(&self) -> Option<(i32, i32)> {
        *self.pointer.lock().unwrap()
    }
}

/// The text in a picture, read with the `tesseract` program.
pub fn tesseract(picture: &Frame) -> Result<Vec<TextLine>, String> {
    let mut run = Command::new("tesseract")
        .args(["stdin", "stdout", "--psm", "6", "-l", "eng", "tsv"])
        .env("OMP_THREAD_LIMIT", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("can't read text here: {e}"))?;
    run.stdin.take().ok_or("no way in")?.write_all(&picture.to_png()?).map_err(|e| e.to_string())?;
    let out = run.wait_with_output().map_err(|e| e.to_string())?;
    let mut lines: Vec<(String, TextLine)> = Vec::new();
    for row in String::from_utf8_lossy(&out.stdout).lines().skip(1) {
        let c: Vec<&str> = row.split('\t').collect();
        if c.len() < 12 || c[0] != "5" || c[11].trim().is_empty() {
            continue;
        }
        let n = |i: usize| c[i].parse::<i32>().unwrap_or(0);
        let at = Rect::new(n(6), n(7), n(8), n(9));
        let key = c[1..5].join("-");
        // Like Windows, words far apart in a row are lines of their own.
        match lines.last_mut().filter(|(k, l)| *k == key && at.x - l.at.right() <= l.at.h.max(at.h) * 3 / 2) {
            Some((_, l)) => {
                l.text.push(' ');
                l.text.push_str(c[11]);
                l.at = l.at.union(&at);
            }
            None => lines.push((key, TextLine { text: c[11].to_string(), at })),
        }
    }
    Ok(lines.into_iter().map(|(_, l)| l).collect())
}

/// The colour of the pretend picture on the card in this place of the bag: every place has another one.
pub fn color_of(place: i32) -> [u8; 3] {
    let n = place as u32 * 83;
    [(120 + n % 130) as u8, (30 + (n / 7) % 200) as u8, (30 + (n / 3) % 200) as u8]
}

/// The game with its bag open: `things` are places in the bag with how many there are, `down` is how many rows it was
/// scrolled, also halfway. The cards have a round picture in the colour of `color_of`.
pub fn bag(w: usize, h: usize, things: &[(i32, i64)], down: f32) -> Frame {
    const DIGITS: [[u8; 7]; 10] = [
        [14, 17, 19, 21, 25, 17, 14], [4, 12, 4, 4, 4, 4, 14], [14, 17, 1, 2, 4, 8, 31], [31, 2, 4, 2, 1, 17, 14], [2, 6, 10, 18, 31, 2, 2],
        [31, 16, 30, 1, 1, 17, 14], [6, 8, 16, 30, 17, 17, 14], [31, 1, 2, 4, 8, 8, 8], [14, 17, 17, 14, 17, 17, 14], [14, 17, 17, 15, 1, 2, 12],
    ];
    let mut f = Frame::new(w, h);
    let u = (h as f32).min(w as f32 * 9.0 / 16.0);
    let mut fill = |x0: f32, y0: f32, x1: f32, y1: f32, c: [u8; 3]| {
        for y in y0.round().max(0.0) as usize..(y1.round().max(0.0) as usize).min(h) {
            for x in x0.round().max(0.0) as usize..(x1.round().max(0.0) as usize).min(w) {
                let i = (y * w + x) * 4;
                f.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    };
    let right = w as f32;
    fill(0.0, 0.0, right, h as f32, [120, 80, 50]);
    fill(right - 0.65 * u, 0.0, right, h as f32, [22, 26, 28]);
    let (top, bottom) = (h as f32 - 0.346 * u, h as f32 - 0.06 * u);
    for (place, n) in things {
        let (row, col) = ((place / 9) as f32 - down, (place % 9) as f32);
        let (x, y) = (right - 0.0287 * u - 0.0572 * u - 0.0694 * u * (8.0 - col), top + row * 0.0971 * u);
        let (x1, y1) = (x + 0.0572 * u, y + 0.0836 * u);
        // What's scrolled out of the bag is cut off.
        let mut part = |x0: f32, y0: f32, x1: f32, y1: f32, c| if y1 > top && y0 < bottom { fill(x0, y0.max(top - 1.0), x1, y1.min(bottom), c) };
        part(x, y, x1, y1, [[79, 69, 119], [110, 70, 30], [55, 95, 98], [90, 90, 90]][*place as usize % 4]);
        let (mx, my, r) = ((x + x1) / 2.0, y + 0.0385 * u, 0.017 * u);
        for dy in -(r as i32)..=r as i32 {
            let half = (r * r - (dy * dy) as f32).max(0.0).sqrt();
            part(mx - half, my + dy as f32, mx + half, my + dy as f32 + 1.0, color_of(*place));
        }
        // Like in the game: a lock on some, and a few bright marks in the lower right corner.
        if place % 5 == 0 {
            part(x + (x1 - x) * 0.62, y, x1, y + (y1 - y) * 0.21, [205, 205, 205]);
        }
        for i in 0..3 {
            let (mx, my) = (x1 - (0.004 + 0.003 * i as f32) * u, y + (0.0585 + 0.0015 * i as f32) * u);
            part(mx - 0.0012 * u, my, mx + 0.0008 * u, my + 0.0018 * u, [200, 110, 20]);
        }
        let dot = 0.00735 * u / 6.0;
        for (i, d) in n.to_string().bytes().rev().enumerate() {
            let left = x1 - 0.0045 * u - (i as f32 + 1.0) * 0.00735 * u;
            for (gy, bits) in DIGITS[usize::from(d - b'0')].iter().enumerate() {
                for gx in (0..5).filter(|gx| bits >> (4 - gx) & 1 == 1) {
                    let (px, py) = (left + (gx as f32 + 0.5) * dot, y + 0.0836 * u * 0.80 + gy as f32 * 0.0115 * u / 7.0);
                    part(px, py, px + dot, py + 0.0115 * u / 7.0, [240, 240, 240]);
                }
            }
        }
    }
    f
}
