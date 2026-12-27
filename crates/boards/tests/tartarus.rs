//! Tartarus on real screens. The pictures aren't part of Hideout, so without them there's nothing to do.
#![cfg(not(windows))]

use hideout_boards::tartarus::{read_with_tesseract, Tartarus};
use hideout_sight::Frame;

const PICTURES: &str = "../../samples/tli-tools/apps/warden/ts/tests/fixtures";

#[test]
fn real_boards_get_advice() {
    let Ok(files) = std::fs::read_dir(PICTURES) else { return };
    read_with_tesseract();
    let only = std::env::var("ONLY").ok();
    let mut names: Vec<_> = files.flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "png")).collect();
    names.sort();
    let every = if only.is_some() { 1 } else { 8 };
    let (mut boards, mut marked, mut seen) = (0, 0, 0);
    for path in names.iter().filter(|p| only.as_ref().is_none_or(|o| p.to_string_lossy().contains(o))).step_by(every) {
        let frame = Frame::from_png(&std::fs::read(path).unwrap()).unwrap();
        let mut t = Tartarus::default();
        t.look_again();
        t.see(frame);
        t.wait();
        seen += 1;
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        eprintln!("{name} was read as {}", t.told());
        match t.advice() {
            Some(a) => {
                boards += 1;
                marked += usize::from(!a.marks.is_empty());
                eprintln!("{name}: {} | {} | {:?} | {:?} | doubt {:?}", a.headline, a.why, a.choices.iter().map(|c| format!("{}{} {}", if c.best { "*" } else { "" }, c.label, c.value)).collect::<Vec<_>>(), a.marks, a.doubt);
            }
            None => eprintln!("{name}: nothing"),
        }
    }
    assert!(boards * 10 >= seen * 6, "{boards} of {seen} read, {marked} marked");
}
