//! Prints what Hideout understands from a log: `cargo run -p hideout-core --example readlog -- UE_game.log`
use hideout_core::log::{EventKind, Reader};
fn main() {
    let path = std::env::args().nth(1).expect("a log file");
    let text = String::from_utf8_lossy(&std::fs::read(path).unwrap()).into_owned();
    let (mut r, mut out) = (Reader::new(), Vec::new());
    for l in text.lines() {
        r.feed(l, &mut out);
    }
    r.quiet(&mut out);
    let views = std::env::args().any(|a| a == "--views");
    for e in out {
        if views || !matches!(e.kind, EventKind::View { .. }) {
            println!("{} {:?}", hideout_core::log::time::write_stamp(e.at), e.kind);
        }
    }
}
