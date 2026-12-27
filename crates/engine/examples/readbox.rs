//! Reads the item boxes in a picture: `cargo run -p hideout-engine --example readbox -- picture.png [the game's list]`.
//! Started without anything, it reads every picture next to itself and writes a text file next to each: that way
//! Windows' own reader can be tried on a real picture.
use hideout_core::lines::Catalog;
use hideout_engine::read_box;
use hideout_sight::{card, Frame, Pc};
use std::path::{Path, PathBuf};

#[cfg(windows)]
fn this_pc() -> impl Pc {
    hideout_sight::WindowsPc::default()
}
#[cfg(not(windows))]
fn this_pc() -> impl Pc {
    hideout_sight::pretend::PretendPc::default()
}

fn read(pc: &dyn Pc, picture: &Path, list: Option<&Catalog>) -> String {
    let f = match std::fs::read(picture).map_err(|e| e.to_string()).and_then(|b| Frame::from_png(&b)) {
        Ok(f) => f,
        Err(e) => return e,
    };
    let mut out = format!("{} x {}\n", f.w, f.h);
    for at in card::cards(&f, None) {
        out += &match read_box(pc, &f, at, list) {
            Ok(r) => format!("\n{at:?}, worn as {:?}, more below: {}\n{}\n\n{:#?}\n", r.spot, r.cut, r.rows.map(|r| r.join("\n")).join("\n\nand without its colours\n"), r.seen),
            Err(e) => format!("\n{at:?}\n{e}\n"),
        };
    }
    // Everything on it, for pictures that aren't an item box.
    let all = pc.read(&f, f.whole()).map(|l| l.iter().map(|l| format!("{:>5} {:>5} {:>4} {:>3}  {}", l.at.x, l.at.y, l.at.w, l.at.h, l.text)).collect::<Vec<_>>().join("\n"));
    out + "\nThe whole picture\n" + &all.unwrap_or_else(|e| e)
}

fn main() {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(Into::into).collect();
    let pc = this_pc();
    if let Some(picture) = args.first() {
        let list = args.get(1).map(|p| Catalog::parse(&std::fs::read_to_string(p).unwrap()).unwrap());
        return println!("{}", read(&pc, picture, list.as_ref()));
    }
    let here = std::env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let list = std::fs::read_to_string(here.join("HelpManualV2AffixData")).ok().and_then(|t| Catalog::parse(&t).ok());
    for f in std::fs::read_dir(&here).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "png")) {
        std::fs::write(f.with_extension("txt"), read(&pc, &f, list.as_ref())).unwrap();
    }
}
