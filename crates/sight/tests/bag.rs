//! Finding out which card in the bag is which.

use hideout_sight::bag::{cards, picture, place, sure, Page};
use hideout_sight::pretend::{bag, color_of};
use hideout_sight::{Frame, Rect};
use std::collections::BTreeMap;

/// The numbers of a real bag.
const MANY: [i64; 58] = [
    2263, 296, 8764, 267, 2, 1, 97, 2729, 5, 382, 209, 305, 28, 1, 1, 2, 2, 1, 3, 10, 12, 11, 10, 8, 49, 18, 873, 3, 136, 1, 210, 7, 3, 5, 5, 1, 2, 9, 2, 2, 2, 2, 2, 2, 1, 1, 4,
    31, 12, 9, 5, 11, 11, 9, 7, 10, 6, 30,
];

fn all() -> Vec<(i32, i64)> {
    MANY.iter().enumerate().map(|(i, n)| (i as i32, *n)).collect()
}

fn told(things: &[(i32, i64)]) -> BTreeMap<i32, Page> {
    [(102, things.iter().copied().collect()), (103, (0..40).map(|i| (i, i64::from(i * 7 % 60 + 1))).collect())].into()
}

/// Every card is taken for the right thing: its picture has that place's colour.
fn right(f: &Frame, things: &[(i32, i64)]) -> usize {
    let c = cards(f);
    let (page, first) = place(&c, &told(things)).expect("it's clear where this is");
    assert_eq!(page, 102);
    for c in &c {
        let (p, _) = picture(f, c);
        assert_eq!(p.px(p.w / 2, p.h / 2), color_of(((first + c.row) * 9 + c.col) as i32), "row {} col {}", c.row, c.col);
    }
    c.len()
}

#[test]
fn every_card_is_the_thing_the_log_says() {
    for (w, h) in [(1920, 1080), (3440, 1440), (1280, 720), (2560, 1440), (1920, 1200)] {
        assert_eq!(right(&bag(w, h, &all(), 0.0), &all()), 27, "{w}x{h}");
    }
}

#[test]
fn also_after_scrolling() {
    for down in [1.0, 2.0, 2.4, 3.0] {
        let n = right(&bag(1920, 1080, &all(), down), &all());
        assert!(n >= 18, "{down}: {n}");
    }
}

#[test]
fn a_number_that_just_changed_is_no_trouble() {
    let mut now = all();
    now[7].1 = 2763;
    assert_eq!(right(&bag(1920, 1080, &now, 0.0), &all()), 27);
}

/// Hideout doesn't keep track of everything: Flame Sand isn't worth anything.
#[test]
fn a_thing_it_wasnt_told_of_is_no_trouble() {
    let f = bag(1920, 1080, &all(), 0.0);
    let less: Vec<(i32, i64)> = all().into_iter().filter(|(place, _)| *place != 2).collect();
    assert_eq!(place(&cards(&f), &told(&less)), Some((102, 0)));
    let few: Vec<(i32, i64)> = all().into_iter().filter(|(place, _)| place % 3 == 0).collect();
    assert_eq!(place(&cards(&f), &told(&few)), None);
}

/// The first evening of a season.
#[test]
fn a_nearly_empty_bag_will_do_when_it_fits_exactly() {
    let few = [(0, 247), (1, 12), (2, 3)];
    let f = bag(1920, 1080, &few, 0.0);
    let pages = |other: &[(i32, i64)]| -> BTreeMap<i32, Page> { [(102, few.into_iter().collect()), (103, other.iter().copied().collect())].into() };
    assert_eq!(place(&cards(&f), &pages(&[(0, 5), (1, 60)])), Some((102, 0)));
    assert_eq!(place(&cards(&f), &pages(&[(0, 118), (1, 60), (2, 7)])), None, "the other part of the bag looks just like it");
    assert_eq!(place(&cards(&f), &pages(&[])).map(|p| p.0), Some(102));
    let one_more: BTreeMap<i32, Page> = [(102, [(0, 247), (1, 12), (2, 3), (3, 8)].into())].into();
    assert_eq!(place(&cards(&f), &one_more), None, "something should be there that isn't");
    // With Flame Sand between them, which nobody tells of, it takes one more.
    let sand = [(0, 247), (1, 320), (2, 12), (3, 3), (4, 160)];
    let told: BTreeMap<i32, Page> = [(102, [(0, 247), (2, 12), (3, 3), (4, 160)].into())].into();
    assert_eq!(place(&cards(&bag(1920, 1080, &sand, 0.0)), &told), Some((102, 0)));
    let two = bag(1920, 1080, &few[..2], 0.0);
    assert_eq!(place(&cards(&two), &[(102, few[..2].iter().copied().collect())].into()), None, "two say too little");
}

#[test]
fn a_covered_card_is_left_out() {
    let mut f = bag(1920, 1080, &all(), 0.0);
    let at = cards(&f)[4].at;
    for y in at.y + 20..at.bottom() + 40 {
        for x in at.x - 30..at.right() + 30 {
            let i = (y as usize * f.w + x as usize) * 4;
            f.rgba[i..i + 3].copy_from_slice(&[14, 14, 16]);
        }
    }
    let n = right(&f, &all());
    assert!((20..=26).contains(&n), "{n}");
}

#[test]
fn it_says_nothing_when_it_could_be_two_places() {
    // Every row has the same numbers.
    let same: Vec<(i32, i64)> = (0..45).map(|i| (i, 1)).collect();
    let c = cards(&bag(1920, 1080, &same, 0.0));
    assert_eq!(c.len(), 27);
    assert_eq!(place(&c, &told(&same)), None);
}

#[test]
fn it_says_nothing_when_the_bag_is_another() {
    let other: Vec<(i32, i64)> = MANY.iter().rev().enumerate().map(|(i, n)| (i as i32, *n)).collect();
    assert_eq!(place(&cards(&bag(1920, 1080, &other, 0.0)), &told(&all())), None);
}

#[test]
fn no_bag_no_cards() {
    assert!(cards(&bag(1920, 1080, &[], 0.0)).is_empty());
    assert!(cards(&Frame::new(1920, 1080)).is_empty());
    assert!(cards(&Frame::default()).is_empty());
    let mut bright = Frame::new(1920, 1080);
    bright.rgba.fill(200);
    assert!(cards(&bright).is_empty());
}

#[test]
fn the_picture_is_only_the_thing_itself() {
    let f = bag(1920, 1080, &all(), 0.0);
    let c = cards(&f);
    let (p, behind) = picture(&f, &c[0]);
    assert_eq!(p.w, p.h);
    assert_eq!(behind, [79, 69, 119]);
    let see = |x: usize, y: usize| p.rgba[(y * p.w + x) * 4 + 3];
    assert!((0..p.w * p.h).all(|i| p.luma(i % p.w, i / p.w) < 235 || see(i % p.w, i / p.w) == 0), "no white number in it");
    let round = p.w as f32 * 0.4;
    let stray: Vec<(usize, usize)> = (0..p.w * p.h).map(|i| (i % p.w, i / p.w)).filter(|(x, y)| see(*x, *y) > 0 && (*x as f32 - p.w as f32 / 2.0).hypot(*y as f32 - p.h as f32 / 2.0) > round).collect();
    assert!(stray.is_empty(), "the lock or the marks in the corner are still there: {stray:?}");
    assert_eq!([see(0, 0), see(p.w - 1, p.h - 1), see(p.w / 2, p.h / 2)], [0, 0, 255], "the card behind it is gone, the thing isn't");
    assert!(Rect::new(0, 0, 1920, 1080).overlap(&c[0].at).is_some());
}

/// Pictures of the real bag. They aren't part of the project.
#[test]
fn the_real_bag() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pictures/bag");
    let Ok(text) = std::fs::read_to_string(dir.join("pages.txt")) else { return };
    let mut pages: BTreeMap<i32, Page> = BTreeMap::new();
    for l in text.lines() {
        let v: Vec<i64> = l.split(' ').map(|n| n.parse().unwrap()).collect();
        pages.entry(v[0] as i32).or_default().insert(v[1] as i32, v[2]);
    }
    let gear = Frame::from_png(&std::fs::read(dir.join("29.png")).unwrap()).unwrap();
    assert_eq!(place(&cards(&gear), &pages), None, "the part with gear has no numbers");
    for (name, least) in [("30", 27), ("31", 26), ("32", 26), ("34", 27), ("35", 27)] {
        let f = Frame::from_png(&std::fs::read(dir.join(format!("{name}.png"))).unwrap()).unwrap();
        let c = cards(&f);
        assert!(c.len() >= least, "{name}: {}", c.len());
        assert_eq!(place(&c, &pages), Some((102, 0)), "{name}");
    }
}

/// The real bag again, in a big window: every whole card has its number.
#[test]
fn every_card_of_the_real_bag_is_told_apart() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/pictures/bag");
    let Ok(text) = std::fs::read_to_string(dir.join("pages.txt")) else { return };
    let mut pages: BTreeMap<i32, Page> = BTreeMap::new();
    for l in text.lines() {
        let v: Vec<i64> = l.split(' ').map(|n| n.parse().unwrap()).collect();
        pages.entry(v[0] as i32).or_default().insert(v[1] as i32, v[2]);
    }
    let mut wrong = Vec::new();
    for (name, page, first, many) in [("full-103-top", 103, 0, 27), ("full-103-middle", 103, 3, 18), ("full-103-end", 103, 5, 14), ("full-102-middle", 102, 3, 18)] {
        let f = Frame::from_png(&std::fs::read(dir.join(format!("{name}.png"))).unwrap()).unwrap();
        let c = cards(&f);
        if place(&c, &pages) != Some((page, first)) || c.len() != many {
            wrong.push(format!("{name}: {:?}, {} cards", place(&c, &pages), c.len()));
            continue;
        }
        for (card, sure) in c.iter().zip(sure(&c, &pages[&page], first)) {
            if !sure {
                wrong.push(format!("{name}: row {} col {}, {} digits", card.row, card.col, card.digits.len()));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
