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
