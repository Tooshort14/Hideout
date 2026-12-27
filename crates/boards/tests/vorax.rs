//! Vorax on the pictures that come with its reader. They aren't part of Hideout, so without them there's nothing to do.

use hideout_boards::vorax::Vorax;
use hideout_boards::Look;
use hideout_sight::Frame;

#[test]
fn real_boards_get_advice_on_the_right_card() {
    let dir = std::path::Path::new("../../samples/vorax-solver-rs/fixtures/frames");
    let Ok(files) = std::fs::read_dir(dir) else { return };
    let (mut boards, mut marked) = (0, 0);
    for f in files.flatten() {
        let frame = Frame::from_png(&std::fs::read(f.path()).unwrap()).unwrap();
        let (w, h) = (frame.w as f64, frame.h as f64);
        let mut read = |f: &Frame| hideout_sight::pretend::tesseract(f).unwrap_or_default().into_iter().map(|l| l.text).collect::<Vec<_>>().join("\n");
        let name = f.file_name().to_string_lossy().into_owned();
        match Vorax::new(3).look(frame, None, Some(&mut read)) {
            Look::Advice(a) => {
                boards += 1;
                marked += usize::from(!a.marks.is_empty());
                eprintln!("{name}: {} | {} | {:?}", a.headline, a.why, a.choices.iter().map(|c| format!("{} {}", c.label, c.value)).collect::<Vec<_>>());
                for m in &a.marks {
                    assert!(m.x > -20.0 && m.y > -20.0 && m.x + m.w < w + 20.0 && m.y + m.h < h + 60.0, "{name} {m:?} in {w}x{h}");
                }
                assert!(a.choices.iter().filter(|c| c.best).count() <= 1);
            }
            other => eprintln!("{name}: {other:?}"),
        }
    }
    assert!(boards >= 12 && marked >= 10, "{boards} boards, {marked} marked");
}

#[test]
fn an_empty_screen_is_not_vorax() {
    let mut f = Frame::new(1920, 1080);
    f.rgba.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[60, 70, 65, 255]));
    assert_eq!(Vorax::new(1).look(f, None, None), Look::NotHere);
}
