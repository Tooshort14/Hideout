//! Reads a pack of pictures in a few ways, to see which one Windows' own reader does best with: started on a PC, it reads
//! `pictures.pack` next to itself (a name and a PNG each time, both after their length) in every way `ways.txt` has a line
//! for, and writes `pictures.txt`.
#![cfg_attr(windows, windows_subsystem = "windows")]

use hideout_sight::{Frame, Pc};

#[cfg(windows)]
fn this_pc() -> impl Pc {
    hideout_sight::WindowsPc::default()
}
#[cfg(not(windows))]
fn this_pc() -> impl Pc {
    hideout_sight::pretend::PretendPc::default()
}

/// "colour 0", "clear 840", "ink 840 30 28": how it's prepared, how wide (0: twice as big), a line of text on a box 280
/// wide, and how faint a stroke may be.
fn prepare(f: &Frame, way: &str) -> Frame {
    let mut w = way.split_whitespace();
    let how = w.next().unwrap_or_default();
    let mut n = |or: f32| w.next().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (wide, line, faint) = (n(0.0) as usize, n(30.0), n(28.0));
    let ready = match how {
        "clear" => f.clear(),
        "ink" => f.ink(line * f.w as f32 / 280.0, faint),
        _ => f.clone(),
    };
    if wide == 0 { ready.bigger(2) } else { ready.wide(wide) }
}

fn main() {
    let here = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let pack = std::fs::read(here.join("pictures.pack")).unwrap();
    let ways = std::fs::read_to_string(here.join("ways.txt")).unwrap();
    let mut rest = &pack[..];
    let mut next = || {
        let (n, more) = rest.split_first_chunk::<4>()?;
        let (part, more) = more.split_at(u32::from_le_bytes(*n) as usize);
        rest = more;
        Some(part)
    };
    let pc = this_pc();
    let mut out = String::new();
    while let (Some(name), Some(png)) = (next(), next()) {
        let picture = Frame::from_png(png).unwrap();
        for way in ways.lines().map(str::trim).filter(|w| !w.is_empty()) {
            let t = std::time::Instant::now();
            let ready = prepare(&picture, way);
            let made = t.elapsed().as_millis();
            let read = pc.text(&ready);
            out += &format!("== {}|{way}|{}x{}|{made}+{} ms\n", String::from_utf8_lossy(name), ready.w, ready.h, t.elapsed().as_millis() - made);
            match read {
                Ok(lines) => lines.iter().for_each(|l| out += &format!("{} {} {} {} {}\n", l.at.x, l.at.y, l.at.w, l.at.h, l.text)),
                Err(e) => out += &format!("!! {e}\n"),
            }
        }
    }
    out += "== end\n";
    std::fs::write(here.join("pictures.txt"), out).unwrap();
}
