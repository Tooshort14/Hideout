//! Where the item boxes in a picture are: `cargo run -p hideout-sight --example cards -- picture.png ...`.
use hideout_sight::{card, Frame};

fn main() {
    for p in std::env::args().skip(1) {
        let f = Frame::from_png(&std::fs::read(&p).unwrap()).unwrap();
        let t = std::time::Instant::now();
        println!("{} {:?} in {:?}", p.rsplit('/').next().unwrap_or(&p), card::cards(&f, None), t.elapsed());
    }
}
