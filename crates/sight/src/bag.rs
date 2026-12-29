//! The things in the bag, on the game's own screen: where each card is, how many digits its number has and how they look,
//! and the picture on it. Which thing a card is comes from the log, see `place`.

use crate::{Frame, Rect};
use std::collections::BTreeMap;

/// Cards next to each other in the bag.
pub const ACROSS: usize = 9;

/// Sizes in the bag, for a game that's one pixel tall. The bag sits against the right edge.
const EDGE: f32 = 0.0287;
const NEXT: f32 = 0.0694;
const WIDE: f32 = 0.0572;
const TALL: f32 = 0.0836;
const DIGIT: f32 = 0.00735;

/// The picture on a card, without its lock, its number and what's behind it, and the colour that was behind it.
pub fn picture(f: &Frame, card: &Card) -> (Frame, [u8; 3]) {
    let side = (card.at.w as f32 * 0.92).round() as i32;
    let (dx, dy) = ((card.at.w - side) / 2, (card.at.h as f32 * 0.17).round() as i32);
    let mut out = f.crop(Rect::new(card.at.x + dx, card.at.y + dy, side, side));
    // Along its sides there's mostly only the card itself. It's another colour lower down.
    let edge = 1 + card.at.w / 20;
    let middle = |mut v: Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    };
    let near = (side / 12).max(1);
    let along = |x: i32, y: i32| [0, 1, 2].map(|c| middle((y - near..=y + near).flat_map(|y| [f.px(x as usize, y as usize)[c], f.px(x as usize + 1, y as usize)[c]]).map(f32::from).collect()));
    let whole = |x: i32| [0, 1, 2].map(|c| middle((0..side).map(|y| f32::from(f.px(x as usize, (card.at.y + dy + y) as usize)[c])).collect()));
    let far = |a: [f32; 3], b: [f32; 3]| a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
    let (left, right) = (card.at.x + edge, card.at.right() - 2 - edge);
    let usual = [whole(left), whole(right)];
    // Where the thing itself reaches one side, the other one tells.
    let rows: Vec<[f32; 3]> = (0..side)
        .map(|y| {
            let two = [along(left, card.at.y + dy + y), along(right, card.at.y + dy + y)];
            if far(two[0], usual[0]) <= far(two[1], usual[1]) { two[0] } else { two[1] }
        })
        .collect();
    let mut sorted = [0, 1, 2].map(|c| rows.iter().map(|r| r[c]).collect::<Vec<f32>>());
    let behind = sorted.each_mut().map(|v| {
        v.sort_by(f32::total_cmp);
        v[v.len() / 2].round() as u8
    });
    // What looks like the card and can be reached from the outside is the card.
    const CARD: f32 = 46.0;
    let (w, h) = (out.w, out.h);
    // Low down it glows. How strongly differs, but it's always between the card's colour and the one at its foot.
    let foot: [f32; 3] = [0, 1, 2].map(|c| {
        let (y0, y1) = (card.at.y + card.at.h * 88 / 100, card.at.y + card.at.h * 94 / 100);
        middle((y0..=y1).flat_map(|y| (card.at.x + edge..card.at.x + card.at.w * 2 / 5).map(move |x| (x, y))).map(|(x, y)| f32::from(f.px(x as usize, y as usize)[c])).collect())
    });
    let off = |i: usize| {
        let (p, card) = ([0, 1, 2].map(|c| f32::from(out.rgba[i * 4 + c])), rows[i / w]);
        let glow = [0, 1, 2].map(|c| foot[c] - card[c]);
        let long: f32 = glow.iter().map(|g| g * g).sum();
        let part = if i / w > h / 2 && long > 0.0 { ((0..3).map(|c| (p[c] - card[c]) * glow[c]).sum::<f32>() / long).clamp(0.0, 1.3) } else { 0.0 };
        (0..3).map(|c| (p[c] - card[c] - part * glow[c]).powi(2)).sum::<f32>().sqrt()
    };
    let mut open = vec![false; w * h];
    let mut next: Vec<usize> = (0..w * h).filter(|i| i % w == 0 || i % w == w - 1 || i / w == 0 || i / w == h - 1).collect();
    let mut clear = Vec::new();
    while let Some(i) = next.pop() {
        if open[i] || off(i) >= CARD {
            continue;
        }
        open[i] = true;
        clear.push((i, ((off(i) - 20.0) / (CARD - 20.0)).clamp(0.0, 1.0)));
        let (x, y) = (i % w, i / w);
        next.extend([(x > 0).then(|| i - 1), (x + 1 < w).then(|| i + 1), (y > 0).then(|| i - w), (y + 1 < h).then(|| i + w)].into_iter().flatten());
    }
    for (i, a) in clear {
        out.rgba[i * 4 + 3] = (a * 255.0) as u8;
    }
    // The lock sits in the top right corner, the number starts below the thing.
    let lock = ((card.at.h as f32 * 0.225) as usize + 1).saturating_sub(dy as usize);
    let number = ((card.at.h as f32 * 0.79) as usize).saturating_sub(dy as usize);
    for i in 0..w * h {
        if i / w >= number || (i / w < lock && i % w > w * 9 / 20) {
            out.rgba[i * 4 + 3] = 0;
        }
    }
    clear_corner(&mut out);
    (out, behind)
}

/// Every card has a few bright marks in its lower right corner. They aren't part of the thing: they're small and alone.
fn clear_corner(p: &mut Frame) {
    let (w, h) = (p.w, p.h);
    let corner = |i: usize| (i % w) as f32 / w as f32 + (i / w) as f32 / h as f32 > 1.5;
    let near = |i: usize| {
        let (x, y) = (i % w, i / w);
        (y.saturating_sub(1)..=(y + 1).min(h - 1)).flat_map(move |y| (x.saturating_sub(1)..=(x + 1).min(w - 1)).map(move |x| y * w + x))
    };
    let solid: Vec<bool> = (0..w * h).map(|i| p.rgba[i * 4 + 3] > 70).collect();
    let mut thing = vec![false; w * h];
    let mut been = vec![false; w * h];
    for start in 0..w * h {
        if been[start] || !solid[start] {
            continue;
        }
        let (mut part, mut at) = (vec![start], 0);
        been[start] = true;
        while at < part.len() {
            for i in near(part[at]) {
                if solid[i] && !been[i] {
                    been[i] = true;
                    part.push(i);
                }
            }
            at += 1;
        }
        if part.len() * 25 > w * h || !part.iter().all(|i| corner(*i)) {
            part.iter().for_each(|i| thing[*i] = true);
        }
    }
    for i in (0..w * h).filter(|i| corner(*i)) {
        if !near(i).any(|n| thing[n]) {
            p.rgba[i * 4 + 3] = 0;
        }
    }
}

/// How big a digit is once it's cut out, to compare it with others.
const GW: usize = 6;
const GH: usize = 9;

/// A whole card on the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// Counted from the first whole row on the screen.
    pub row: usize,
    pub col: usize,
    pub at: Rect,
    /// Its number's digits, the way they look. Empty when they can't be made out.
    pub digits: Vec<Vec<u8>>,
}

/// How tall a 16:9 game this wide or tall would be: the game's windows keep that shape.
fn tall(f: &Frame) -> f32 {
    (f.h as f32).min(f.w as f32 * 9.0 / 16.0)
}

/// The whole cards in the bag, when it's open.
pub fn cards(f: &Frame) -> Vec<Card> {
    let u = tall(f);
    if u < 560.0 {
        return Vec::new();
    }
    let n = |v: f32| (v * u).round() as i32;
    let most = f.w as i32;
    // Its place is known to a pixel or two, so the best of a few is taken.
    let best = (-3..=3)
        .map(|shift| {
            let mut found: Vec<(usize, i32)> = Vec::new();
            for col in 0..ACROSS {
                let x = most + shift - n(EDGE) - n(WIDE) - (NEXT * u * (ACROSS - 1 - col) as f32).round() as i32;
                found.extend(column(f, x, n(WIDE), n(TALL)).into_iter().map(|y| (col, y)));
            }
            (found, shift)
        })
        .max_by_key(|(found, shift)| (found.len(), -shift.abs()));
    let Some((mut found, shift)) = best else { return Vec::new() };
    found.sort_by_key(|(col, y)| (*y, *col));
    let mut rows: Vec<i32> = Vec::new();
    for (_, y) in &found {
        if rows.last().is_none_or(|r| y - r > n(TALL) / 3) {
            rows.push(*y);
        }
    }
    // Rows have to be a card apart: anything else isn't the bag.
    let apart = 1.162 * TALL * u;
    if rows.windows(2).any(|r| ((r[1] - r[0]) as f32 / apart).fract().min(1.0 - ((r[1] - r[0]) as f32 / apart).fract()) > 0.08) {
        return Vec::new();
    }
    // The rows follow each other. A lone card somewhere else is something of another kind.
    let near = |y: i32| found.iter().filter(|(_, o)| ((o - y) as f32).abs() < apart * 1.3).count();
    let found: Vec<(usize, i32)> = found.iter().copied().filter(|(_, y)| near(*y) >= 3).collect();
    let Some(first) = found.iter().map(|(_, y)| *y).min() else { return Vec::new() };
    let at = |col: usize, y: i32| Rect::new(most + shift - n(EDGE) - n(WIDE) - (NEXT * u * (ACROSS - 1 - col) as f32).round() as i32, y, n(WIDE), n(TALL));
    let found: Vec<(usize, Rect)> = found.into_iter().map(|(col, y)| (col, at(col, y))).filter(|(_, at)| at.overlap(&f.whole()) == Some(*at)).collect();
    // Every number ends at the same place, only not every digit reaches it.
    let mut ends: Vec<i32> = found.iter().filter_map(|(_, at)| ends(f, *at).map(|x| at.right() - x)).collect();
    ends.sort_unstable();
    let end = ends.get(ends.len() / 4).copied().unwrap_or(0);
    found
        .into_iter()
        .map(|(col, at)| {
            let row = ((at.y - first) as f32 / apart).round() as usize;
            Card { row, col, at, digits: digits(f, at, at.right() - end, u) }
        })
        .collect()
}

/// Where whole cards start in this column. A card has a colour from its top to its bottom, along both of its sides.
fn column(f: &Frame, x: i32, wide: i32, tall: i32) -> Vec<i32> {
    // Close to the edge: dark things reach nearly that far.
    let edge = (wide / 28).max(1);
    let sides = [x + edge, x + edge * 2, x + wide - 1 - edge * 2, x + wide - 1 - edge];
    if x < 0 || x + wide > f.w as i32 {
        return Vec::new();
    }
    let lit = |y: i32| sides.iter().filter(|x| f.px(**x as usize, y as usize).into_iter().max() > Some(58)).count();
    let mut out = Vec::new();
    let mut from: Option<i32> = None;
    for y in f.h as i32 / 3..=f.h as i32 {
        // A dark thing on it may touch a side.
        let on = y < f.h as i32 && lit(y) >= 2;
        match (on, from) {
            (true, None) => from = Some(y),
            (false, Some(start)) => {
                let long = y - start;
                if (long - tall).abs() <= (tall / 25).max(2) && (start..y).filter(|y| lit(*y) == 4).count() as i32 * 10 >= long * 7 {
                    out.push(start);
                }
                from = None;
            }
            _ => {}
        }
    }
    out
}

fn white([r, g, b]: [u8; 3]) -> f32 {
    ((f32::from(r.min(g).min(b)) - 100.0) / 110.0).clamp(0.0, 1.0)
}

/// Where a card's number is, from top to bottom.
fn line(card: Rect) -> (f32, f32) {
    (card.y as f32 + card.h as f32 * 0.795, card.y as f32 + card.h as f32 * 0.945)
}

/// Whether there's a stroke of the number at this place across.
fn stroke(f: &Frame, card: Rect, x: i32) -> bool {
    let (top, bottom) = line(card);
    (top as usize..=(bottom as usize).min(f.h - 1)).any(|y| white(f.px(x as usize, y)) > 0.42)
}

/// Where the number ends.
fn ends(f: &Frame, card: Rect) -> Option<i32> {
    (card.right() - card.w / 5..card.right() - 1).rev().find(|x| stroke(f, card, *x))
}

/// The digits of a card's number, from its last to its first. `last` is where the last one's place ends.
fn digits(f: &Frame, card: Rect, last: i32, u: f32) -> Vec<Vec<u8>> {
    let Some(end) = ends(f, card) else { return Vec::new() };
    let (top, bottom) = line(card);
    let ink = |x: f32, y: f32| white(f.px((x.max(0.0) as usize).min(f.w - 1), (y as usize).min(f.h - 1)));
    let pitch = DIGIT * u;
    let mut start = end;
    let mut x = end;
    while x > card.x && start - x <= (pitch * 0.55).ceil() as i32 {
        if stroke(f, card, x) {
            start = x;
        }
        x -= 1;
    }
    // A digit is a little narrower than its place, a 1 a lot.
    let many = ((last + 1 - start) as f32 / pitch - 0.3).ceil().max(1.0) as usize;
    (0..many)
        .map(|i| {
            let right = last as f32 + 1.0 - i as f32 * pitch;
            let mut out = Vec::with_capacity(GW * GH);
            for gy in 0..GH {
                for gx in 0..GW {
                    // The mean of a few places in this part of it.
                    let mut sum = 0.0;
                    for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                        let px = right - pitch + (gx as f32 + dx) * pitch / GW as f32;
                        let py = top + (gy as f32 + dy) * (bottom - top) / GH as f32;
                        sum += ink(px, py);
                    }
                    out.push((sum * 63.75) as u8);
                }
            }
            out
        })
        .collect()
}

/// How many of something is in each place of a part of the bag, the way the log tells it.
pub type Page = BTreeMap<i32, i64>;

/// Which part of the bag this is, and which of its rows is the first whole one on the screen. The numbers on the cards
/// say so: how many digits they have, and that the same digit looks the same everywhere. None when it isn't sure.
pub fn place(cards: &[Card], pages: &BTreeMap<i32, Page>) -> Option<(i32, usize)> {
    let mut all = fits(cards, pages);
    all.sort_by(|a, b| a.2.total_cmp(&b.2));
    let best = all.first()?;
    let next = all.get(1).map_or(1.0, |n| n.2);
    (best.2 < 0.88 && next - best.2 > 0.08).then_some((best.0, best.1))
}

/// Which of these cards are certainly the things that the log puts there.
pub fn sure(cards: &[Card], places: &Page, first: usize) -> Vec<bool> {
    cards.iter().map(|c| places.get(&(((first + c.row) * ACROSS + c.col) as i32)).is_some_and(|n| n.to_string().len() == c.digits.len())).collect()
}

/// For when there are too few digits to compare.
const UNTOLD: f32 = 0.6;

/// Every place where nothing speaks against it, with how much equal digits differ there: 0 for not at all, about 1 for as
/// much as any two digits.
pub fn fits(cards: &[Card], pages: &BTreeMap<i32, Page>) -> Vec<(i32, usize, f32)> {
    let mut out = Vec::new();
    for (page, places) in pages {
        let last = places.keys().max().map_or(0, |m| *m as usize / ACROSS);
        for first in 0..=last {
            let there = |c: &Card| places.get(&(((first + c.row) * ACROSS + c.col) as i32)).map(|n| n.to_string());
            let told: Vec<(&Card, Option<String>)> = cards.iter().map(|c| (c, there(c))).collect();
            let read = told.iter().filter(|(c, _)| !c.digits.is_empty()).count();
            let same: Vec<(&Card, &String)> = told.iter().filter_map(|(c, n)| n.as_ref().map(|n| (*c, n))).filter(|(c, n)| c.digits.len() == n.len()).collect();
            // One or two may be things nobody told of.
            let strange = told.iter().filter(|(_, n)| n.is_none()).count();
            // A few alone will do when they are all there is.
            let exactly = strange <= 1 && same.len() >= 3 + strange && same.len() + strange == cards.len() && places.len() == same.len();
            if !exactly && (strange > (cards.len() / 8).max(1) || same.len() < 5 || same.len() * 5 < read * 4) {
                continue;
            }
            let looks: Vec<(char, &Vec<u8>)> = same.iter().flat_map(|(c, n)| n.chars().rev().zip(&c.digits)).collect();
            match differ(&looks) {
                Some(d) => out.push((*page, first, d)),
                None if exactly => out.push((*page, first, UNTOLD)),
                None => {}
            }
        }
    }
    out
}

fn differ(looks: &[(char, &Vec<u8>)]) -> Option<f32> {
    let apart = |of: &[&Vec<u8>]| -> f32 {
        let mean: Vec<f32> = (0..GW * GH).map(|i| of.iter().map(|g| f32::from(g[i])).sum::<f32>() / of.len() as f32).collect();
        of.iter().map(|g| g.iter().zip(&mean).map(|(v, m)| (f32::from(*v) - m).powi(2)).sum::<f32>()).sum()
    };
    let mut kinds: BTreeMap<char, Vec<&Vec<u8>>> = BTreeMap::new();
    looks.iter().for_each(|(c, g)| kinds.entry(*c).or_default().push(g));
    let all: Vec<&Vec<u8>> = looks.iter().map(|(_, g)| *g).collect();
    // A digit that's there once is always like itself: every kind takes away one thing that could differ.
    let (free, most) = (all.len() as f32 - kinds.len() as f32, all.len() as f32 - 1.0);
    if free < 4.0 {
        return None;
    }
    let total = apart(&all) / most;
    (total > 0.0).then(|| kinds.values().map(|k| apart(k)).sum::<f32>() / free / total)
}
