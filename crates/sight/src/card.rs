//! Finding the game's item box in a picture. On a PC it's a dark box with a thin bright frame, coloured by its rarity
//! towards the top. On a phone it's a light card with dark text and a coloured strip on top.

use crate::{Frame, Rect};

/// The picture is looked at in squares of this many pixels.
const STEP: usize = 6;

/// Item boxes in a picture, the one nearest to `near` first. Each includes its coloured top.
pub fn cards(frame: &Frame, near: Option<(i32, i32)>) -> Vec<Rect> {
    let mut found = dark(frame);
    found.extend(pale(frame));
    let far = |r: &Rect| {
        near.map_or(0, |(x, y)| {
            let dx = (r.x - x).max(x - r.right()).max(0);
            let dy = (r.y - y).max(y - r.bottom()).max(0);
            dx * dx + dy * dy
        })
    };
    found.sort_by_key(|r| (far(r), -(r.w * r.h)));
    found
}

/// An upright line in a picture: the side of a box.
#[derive(Clone, Copy, Debug)]
struct Side {
    x: usize,
    top: usize,
    bottom: usize,
}

/// How far apart two colours are, going by the channel that differs most.
fn apart(a: [u8; 3], b: [u8; 3]) -> u8 {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])).max(a[2].abs_diff(b[2]))
}

/// The dark grey of a box, where the colour of its rarity has faded.
fn grey([r, g, b]: [u8; 3]) -> bool {
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    hi <= 78 && lo >= 20 && hi - lo <= 22
}

/// Looking for one kind of side: left ones have the box to their right, right ones to their left.
struct Edge<'a> {
    f: &'a Frame,
    /// Which way the box is: 1 or -1.
    inward: isize,
    /// How far in to look at its surface. Before the text starts, which is closer to the side the smaller the box is.
    close: isize,
    deep: isize,
}

impl Edge<'_> {
    fn new(f: &Frame, inward: isize) -> Edge<'_> {
        Edge { f, inward, close: (f.h / 360).clamp(2, 4) as isize, deep: (f.h / 200).clamp(4, 8) as isize }
    }

    fn px(&self, x: usize, y: usize, by: isize) -> [u8; 3] {
        self.f.px((x as isize + by * self.inward) as usize, y)
    }

    /// Whether the side of a box could be here: an edge with something smooth behind it. Towards the top the box takes
    /// the colour of the rarity, and there its thin frame is brighter than it (pink) or duller (red and orange), so what
    /// counts is that they differ.
    fn there(&self, x: usize, y: usize) -> bool {
        let inside = self.px(x, y, self.close);
        apart(inside, self.px(x, y, self.deep)) <= 12 && (apart(self.px(x, y, 0), inside) >= 12 || apart(self.px(x, y, -3), inside) >= 28)
    }

    /// The upright lines that could be the side of a box: long, and dark grey at the bottom.
    fn sides(&self) -> Vec<Side> {
        let h = self.f.h;
        let (shortest, gap) = (h / 9, h / 50);
        let mut found: Vec<Side> = Vec::new();
        let mut hits = vec![false; h + 1];
        for x in 10..self.f.w.saturating_sub(10) {
            for (y, hit) in hits.iter_mut().enumerate().take(h) {
                *hit = self.there(x, y);
            }
            let (mut top, mut last) = (None, 0usize);
            for y in 0..=h {
                if hits[y] {
                    top.get_or_insert(y);
                    last = y;
                } else if let Some(t) = top.filter(|_| y == h || y - last > gap) {
                    top = None;
                    // A few rows that happen to look like it, above or in the shadow below, aren't part of it.
                    let Some(t) = (t..last.saturating_sub(shortest)).find(|y| (*y..*y + 12).filter(|y| hits[*y]).count() >= 9) else { continue };
                    let is_grey = |y: &usize| hits[*y] && grey(self.px(x, *y, self.deep));
                    let Some(end) = (t + shortest..=last).rev().find(|y| (y - 11..=*y).filter(is_grey).count() >= 9) else { continue };
                    let n = (t..=end).filter(|y| hits[*y]).count();
                    if n * 100 >= (end - t + 1) * 60 && (t..=end).filter(is_grey).count() * 100 >= n * 25 {
                        found.push(Side { x, top: t, bottom: end + 1 });
                    }
                }
            }
        }
        // The line is a few pixels wide: the outermost one counts.
        let mut one: Vec<(Side, usize)> = Vec::new();
        for s in found {
            match one.last_mut().filter(|(o, x)| s.x - x <= 2 && s.top.abs_diff(o.top) <= h / 40 && s.bottom.abs_diff(o.bottom) <= h / 40) {
                Some((o, x)) => {
                    *x = s.x;
                    if self.inward < 0 {
                        *o = s;
                    }
                }
                None => one.push((s, s.x)),
            }
        }
        one.into_iter().map(|(s, _)| s).collect()
    }

    /// In how many of these rows the side is there, 0 to 1. The line is a few pixels wide.
    fn along(&self, x: usize, rows: std::ops::Range<usize>) -> f32 {
        let all = rows.len().max(1);
        rows.filter(|y| (x - 1..=x + 1).any(|x| self.there(x, *y))).count() as f32 / all as f32
    }

    /// The same for the top, where a glow can make the surface behind the line anything but smooth.
    fn glows(&self, x: usize, rows: std::ops::Range<usize>) -> f32 {
        let all = rows.len().max(1);
        let line = |y: &usize| (x - 1..=x + 1).any(|x| [0, -3].iter().any(|by| apart(self.px(x, *y, *by), self.px(x, *y, self.close)) >= 14));
        rows.filter(line).count() as f32 / all as f32
    }
}

/// How much of a row between two sides is an edge: 1 for the top of a box, all the way across.
fn across(f: &Frame, l: usize, r: usize, y: usize) -> f32 {
    if y < 2 || y + 2 >= f.h || r < l + 24 {
        return 0.0;
    }
    let xs = (l + 8..r - 8).step_by(2);
    let all = xs.len();
    xs.filter(|x| apart(f.px(*x, y - 2), f.px(*x, y + 2)) >= 12).count() as f32 / all as f32
}

/// The box between two sides, from its top edge to its bottom edge, and how sure it is.
fn between(left: &Edge, l: &Side, right: &Edge, r: &Side) -> Option<(f32, Rect)> {
    let (f, wide) = (left.f, r.x - l.x);
    let (top, bottom) = (l.top.min(r.top), l.bottom.max(r.bottom));
    // Its top edge is close to where its sides start. Something behind the box can have an edge there too.
    let edges = |rows: std::ops::Range<usize>| rows.map(|y| (across(f, l.x, r.x, y), y)).filter(|(much, _)| *much >= 0.85);
    let sides_start = top;
    let near = edges(top.saturating_sub(wide / 10)..top + wide * 3 / 10).map(|(much, y)| (much - y.abs_diff(sides_start) as f32 / wide as f32, y));
    let mut top = near.max_by(|a, b| a.0.total_cmp(&b.0)).map_or(top, |(_, y)| y);
    // Unless both go on above it. One of them may be the side of a button up there.
    for (_, y) in edges(bottom.saturating_sub(wide * 5 / 2)..top.saturating_sub(4)).collect::<Vec<_>>().into_iter().rev() {
        let (a, b) = (left.glows(l.x, y..top), right.glows(r.x, y..top));
        if a.max(b) >= 0.85 && a.min(b) >= 0.6 {
            top = y;
        }
    }
    if across(f, l.x, r.x, top) < 0.85 {
        return None;
    }
    let edge = (bottom.saturating_sub(wide / 30)..=bottom + wide / 30).find(|y| across(f, l.x, r.x, *y) >= 0.9);
    let bottom = edge.map_or(bottom, |y| y + 1);
    if bottom < top + wide / 2 {
        return None;
    }
    let (a, b) = (left.along(l.x, top..bottom), right.along(r.x, top..bottom));
    let sure = a + b + if edge.is_some() { 1.0 } else { 0.0 };
    (a.max(b) >= 0.8 && a.min(b) >= 0.5).then(|| (sure, Rect::new(l.x as i32, top as i32, wide as i32 + 1, (bottom - top) as i32)))
}

/// The dark boxes of the game on a PC.
fn dark(f: &Frame) -> Vec<Rect> {
    if f.w < 200 || f.h < 200 {
        return Vec::new();
    }
    let (left, right) = (Edge::new(f, 1), Edge::new(f, -1));
    let (ls, rs) = (left.sides(), right.sides());
    let mut found: Vec<(f32, Rect)> = Vec::new();
    for l in &ls {
        for r in rs.iter().filter(|r| r.x > l.x && (0.12..0.45).contains(&((r.x - l.x) as f32 / f.h as f32))) {
            let shared = r.bottom.min(l.bottom).saturating_sub(r.top.max(l.top));
            if shared * 2 >= (r.bottom - r.top).max(l.bottom - l.top) {
                found.extend(between(&left, l, &right, r));
            }
        }
    }
    // Where they overlap, the surest one.
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut out: Vec<Rect> = Vec::new();
    for (_, r) in found {
        if !out.iter().any(|o| o.overlap(&r).is_some_and(|c| c.w * c.h * 2 > (r.w * r.h).min(o.w * o.h))) {
            out.push(r);
        }
    }
    out
}

/// The light cards.
fn pale(frame: &Frame) -> Vec<Rect> {
    let (w, h) = (frame.w / STEP, frame.h / STEP);
    if w < 20 || h < 20 {
        return Vec::new();
    }
    // Light and nearly grey: the paper of the card. Text covers part of a square, so the brightest pixels count.
    let mut paper = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut light = 0;
            for yy in 0..3 {
                for xx in 0..3 {
                    let [r, g, b] = frame.px(x * STEP + xx * 2, y * STEP + yy * 2);
                    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
                    light += usize::from(hi >= 196 && hi - lo <= 34);
                }
            }
            paper[y * w + x] = light >= 4;
        }
    }
    // Lines of text make holes in the paper: close the small ones.
    let filled = |x: usize, y: usize| -> bool {
        let get = |x: isize, y: isize| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && paper[y as usize * w + x as usize];
        let (x, y) = (x as isize, y as isize);
        let side = |dx: isize, dy: isize| (1..=5).any(|d| get(x + dx * d, y + dy * d));
        get(x, y) || (side(1, 0) && side(-1, 0)) || (side(0, 1) && side(0, -1))
    };
    let mut open: Vec<bool> = (0..w * h).map(|i| filled(i % w, i / w)).collect();
    let mut found = Vec::new();
    for start in 0..w * h {
        if !open[start] {
            continue;
        }
        open[start] = false;
        let mut todo = vec![start];
        let (mut x0, mut y0, mut x1, mut y1, mut n) = (w, h, 0, 0, 0usize);
        // How far each row and column of the piece reaches, to find its straight edges.
        let mut rows = vec![0usize; h];
        let mut cols = vec![0usize; w];
        while let Some(i) = todo.pop() {
            let (x, y) = (i % w, i / w);
            (x0, y0, x1, y1, n) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y), n + 1);
            rows[y] += 1;
            cols[x] += 1;
            for (dx, dy) in [(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x as isize + dx, y as isize + dy);
                if nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && open[ny as usize * w + nx as usize] {
                    open[ny as usize * w + nx as usize] = false;
                    todo.push(ny as usize * w + nx as usize);
                }
            }
        }
        // Leave off thin bits sticking out, like a glow or an icon touching the card.
        let trim = |counts: &[usize], lo: usize, hi: usize, need: usize| -> (usize, usize) {
            let a = (lo..=hi).find(|i| counts[*i] >= need).unwrap_or(lo);
            let b = (a..=hi).rev().find(|i| counts[*i] >= need).unwrap_or(hi);
            (a, b)
        };
        let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
        let (y0, y1) = trim(&rows, y0, y1, cw * 2 / 5);
        let (x0, x1) = trim(&cols, x0, x1, ch / 4);
        let (cw, ch) = (x1 - x0 + 1, y1 - y0 + 1);
        // A card is an eighth to half the picture wide, not flat, and mostly paper.
        if cw * 9 < w || cw * 2 > w + 4 || ch * 8 < h || ch * 4 < cw || n * 100 < cw * ch * 55 {
            continue;
        }
        // Its coloured top is above the paper: about a sixth of the width.
        let top = (cw * STEP / 5) as i32;
        let r = Rect::new((x0 * STEP) as i32 - 4, (y0 * STEP) as i32 - top, (cw * STEP) as i32 + 8, (ch * STEP) as i32 + top + 4);
        found.extend(r.overlap(&frame.whole()));
    }
    found
}

/// The strongest colour in a pixel.
fn light([r, g, b]: [u8; 3]) -> u8 {
    r.max(g).max(b)
}

/// Whether the text there is in the gold of an item's story, and not one of its lines.
pub fn is_story(f: &Frame, text: Rect) -> bool {
    let Some(at) = text.overlap(&f.whole()) else { return false };
    let mut px: Vec<[u8; 3]> = (at.y..at.bottom()).flat_map(|y| (at.x..at.right()).map(move |x| (x, y))).map(|(x, y)| f.px(x as usize, y as usize)).collect();
    // The letters are the lightest of it.
    px.sort_by_key(|p| std::cmp::Reverse(light(*p)));
    px.truncate((px.len() / 12).max(1));
    let mean = |c: usize| px.iter().map(|p| f32::from(p[c])).sum::<f32>() / px.len().max(1) as f32;
    let [r, g, b] = [0, 1, 2].map(mean);
    r > 90.0 && (0.78..0.96).contains(&(g / r)) && (0.45..0.76).contains(&(b / r))
}

/// Whether text runs into the bottom of a box, or into the bar down there: then there's more of it, and it scrolls.
/// `bottom` is where the lines end.
pub fn is_cut(f: &Frame, card: Rect, bottom: i32) -> bool {
    let w = card.w as f32;
    let band = Rect::new(card.x + (w * 0.15) as i32, bottom - (w * 0.05) as i32, (w * 0.8) as i32, (w * 0.035) as i32);
    let Some(band) = band.overlap(&f.whole()) else { return false };
    let mut px: Vec<u8> = (band.y..band.bottom()).flat_map(|y| (band.x..band.right()).map(move |x| (x, y))).map(|(x, y)| light(f.px(x as usize, y as usize))).collect();
    px.sort_unstable();
    let surface = px[px.len() / 2];
    px.iter().rev().take_while(|l| **l > surface.saturating_add(60)).count() >= 6
}

/// Two pictures of one long box, the second one further down, as one picture. None when they don't fit together.
pub fn join(a: &Frame, b: &Frame) -> Option<Frame> {
    let (w, long) = (a.w, a.h.min(b.h));
    if w < 40 || b.w != w || long < 40 {
        return None;
    }
    // Only the text counts: what's behind it stays where it is.
    let text = |f: &Frame| -> Vec<Vec<bool>> { (0..f.h).map(|y| (0..w).map(|x| light(f.px(x, y)) > 110).collect()).collect() };
    let (ta, tb) = (text(a), text(b));
    let ink = |row: &[bool]| row.iter().filter(|t| **t).count();
    let apart = |x: &[bool], y: &[bool]| x.iter().zip(y).filter(|(x, y)| x != y).count();
    // The name and the bar at the bottom are the same on both.
    let differs = |x: &[bool], y: &[bool]| apart(x, y) * 3 > (ink(x) + ink(y)).max(12);
    let top = (0..long).find(|y| differs(&ta[*y], &tb[*y]))?;
    let end = (0..long).find(|y| differs(&ta[a.h - 1 - y], &tb[b.h - 1 - y]))?;
    let (last_a, last_b) = (a.h - end, b.h - end);
    // Two lines of text at least.
    let least = w / 5;
    if top + least > last_a || top + least > last_b {
        return None;
    }
    // Where in the first one the second one starts.
    let fit = |from: usize| {
        let n = (last_a - from).min(last_b - top);
        let (mut wrong, mut all) = (0, 0);
        for i in 0..n {
            wrong += apart(&ta[from + i], &tb[top + i]);
            all += ink(&ta[from + i]) + ink(&tb[top + i]);
        }
        (wrong as f32 / all.max(1) as f32, all)
    };
    let fits: Vec<(usize, f32)> = (top + 1..last_a - least).map(|y| (y, fit(y))).filter(|(_, (_, all))| *all > w * 2).map(|(y, (wrong, _))| (y, wrong)).collect();
    let best = fits.iter().map(|f| f.1).min_by(f32::total_cmp).filter(|b| *b < 0.25)?;
    // Of the places that fit about as well, the one where they share the most.
    let from = fits.iter().find(|f| f.1 < best + 0.03)?.0;
    if from + (last_b - top) <= last_a {
        return Some(a.clone());
    }
    let mut out = a.crop(Rect::new(0, 0, w as i32, from as i32));
    out.rgba.extend_from_slice(&b.rgba[top * w * 4..]);
    out.h = from + b.h - top;
    Some(out)
}

/// The letter in the bar at the bottom of a box: L and R tell two rings apart, M and S the main weapon and the second one.
pub fn letter(f: &Frame, card: Rect) -> Option<char> {
    let w = card.w as f32;
    let area = Rect::new(card.x + (w * 0.03) as i32, card.bottom() - (w * 0.1) as i32, (w * 0.1) as i32, (w * 0.085) as i32).overlap(&f.whole())?;
    // The letter is grey. The bullet of a line right above the bar isn't.
    let at = |x: i32, y: i32| f.px((area.x + x) as usize, (area.y + y) as usize).into_iter().min().unwrap_or(0);
    let all = || (0..area.h).flat_map(|y| (0..area.w).map(move |x| (x, y)));
    let (low, high) = all().fold((255, 0), |(l, h), (x, y)| (l.min(at(x, y)), h.max(at(x, y))));
    if high - low < 60 {
        return None;
    }
    let ink = |x: i32, y: i32| i32::from(at(x, y)) * 2 > i32::from(low) + i32::from(high);
    let (x0, x1) = all().filter(|(x, y)| ink(*x, *y)).fold((i32::MAX, -1), |(a, b), (x, _)| (a.min(x), b.max(x)));
    let (y0, y1) = all().filter(|(x, y)| ink(*x, *y)).fold((i32::MAX, -1), |(a, b), (_, y)| (a.min(y), b.max(y)));
    let (wide, tall) = ((x1 - x0 + 1) as f32, (y1 - y0 + 1) as f32);
    if !(0.03..0.065).contains(&(tall / w)) || !(0.35..1.2).contains(&(wide / tall)) {
        return None;
    }
    // How much of a part of the letter, given in shares of it, has ink in each row.
    let rows = |xs: (f32, f32), ys: (f32, f32)| {
        let part = |from: f32, to: f32, start: i32, long: f32| (start + (from * long).round() as i32)..(start + (to * long).round() as i32).max(start + (from * long).round() as i32 + 1);
        let ys = part(ys.0, ys.1, y0, tall);
        let n = ys.len() as f32;
        ys.filter(|y| part(xs.0, xs.1, x0, wide).any(|x| ink(x, *y))).count() as f32 / n
    };
    Some(if rows((0.55, 1.0), (0.0, 0.6)) < 0.2 {
        'L'
    } else if rows((0.0, 0.3), (0.5, 0.8)) < 0.5 {
        'S'
    } else if wide / tall >= 0.77 {
        'M'
    } else {
        'R'
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paint(f: &mut Frame, r: Rect, c: [u8; 3]) {
        for y in r.y..r.bottom() {
            for x in r.x..r.right() {
                let i = (y as usize * f.w + x as usize) * 4;
                f.rgba[i..i + 3].copy_from_slice(&c);
            }
        }
    }

    #[test]
    fn two_cards_the_nearest_first() {
        let mut f = Frame::new(1920, 1080);
        paint(&mut f, Rect::new(0, 0, 1920, 1080), [40, 44, 48]);
        for x in [300, 900] {
            paint(&mut f, Rect::new(x, 200, 400, 70), [140, 40, 170]);
            paint(&mut f, Rect::new(x, 270, 400, 480), [238, 238, 240]);
            for line in 0..12 {
                paint(&mut f, Rect::new(x + 60, 300 + line * 36, 260, 14), [10, 10, 10]);
            }
        }
        // A white button and a bright bar are no cards.
        paint(&mut f, Rect::new(1500, 900, 200, 60), [250, 250, 250]);
        paint(&mut f, Rect::new(0, 1060, 1920, 20), [250, 250, 250]);
        let c = cards(&f, Some((1320, 500)));
        assert_eq!(c.len(), 2, "{c:?}");
        assert!((c[0].x - 896).abs() <= 8 && (c[0].y - 190).abs() <= 12 && (c[0].w - 408).abs() <= 14, "{c:?}");
        assert!(cards(&f, Some((200, 500)))[0].x < 400);
        assert!(cards(&Frame::new(1920, 1080), None).is_empty());
    }

    /// The box as the game draws it on a PC: a thin bright frame around a dark card that takes the colour of the rarity
    /// towards the top.
    fn dark_card(f: &mut Frame, r: Rect, tint: [f32; 3]) {
        for y in 0..r.h {
            let up = (1.0 - y as f32 / (r.h as f32 * 0.6)).max(0.0);
            let mix = |i: usize, base: f32| (base + (tint[i] - base) * up * 0.55) as u8;
            paint(f, Rect::new(r.x, r.y + y, r.w, 1), [mix(0, 44.0), mix(1, 41.0), mix(2, 45.0)]);
            let line = [0, 1, 2].map(|i| (66.0 + (tint[i] - 66.0) * up.sqrt()).clamp(60.0, 255.0) as u8);
            for x in [r.x, r.right() - 2] {
                paint(f, Rect::new(x, r.y + y, 2, 1), line);
            }
        }
        for l in 0..(r.h - 60) / 30 {
            paint(f, Rect::new(r.x + 22, r.y + 24 + l * 30, r.w * 2 / 3, 13), [215, 215, 215]);
        }
    }

    #[test]
    fn the_dark_boxes_of_the_game_on_a_pc() {
        for (w, h) in [(3440, 1440), (1920, 1080), (2560, 1440), (3840, 2160)] {
            for tint in [[250.0, 80.0, 190.0], [250.0, 150.0, 40.0], [90.0, 150.0, 250.0], [200.0, 200.0, 200.0]] {
                let u = h as f32 / 1440.0;
                let at = |x: f32, y: f32, ww: f32, hh: f32| Rect::new((x * u) as i32, (y * u) as i32, (ww * u) as i32, (hh * u) as i32);
                let mut f = Frame::new(w, h);
                // The game behind it: blue, with black panels that have straight edges too.
                paint(&mut f, Rect::new(0, 0, w as i32, h as i32), [45, 80, 112]);
                paint(&mut f, at(370.0, 300.0, 500.0, 560.0), [6, 6, 6]);
                paint(&mut f, at(900.0, 300.0, 300.0, 300.0), [6, 6, 6]);
                paint(&mut f, at(395.0, 390.0, 90.0, 90.0), [153, 153, 153]);
                let (his, mine) = (at(572.0, 333.0, 281.0, 506.0), at(1000.0, 200.0, 281.0, 640.0));
                dark_card(&mut f, his, tint);
                dark_card(&mut f, mine, [250.0, 150.0, 40.0]);
                let c = cards(&f, Some((at(500.0, 0.0, 0.0, 0.0).x, his.y + 50)));
                assert_eq!(c.len(), 2, "{w}x{h} {tint:?}: {c:?}");
                for (got, want) in c.iter().zip([his, mine]) {
                    let off = [got.x - want.x, got.y - want.y, got.right() - want.right(), got.bottom() - want.bottom()];
                    assert!(off.iter().all(|o| o.abs() <= 8), "{w}x{h} {tint:?}: {got:?} for {want:?}");
                }
            }
        }
    }

    /// A red box: up there its thin frame is duller than the box itself, and it throws a shadow on what's below it.
    fn red_card(f: &mut Frame, r: Rect) {
        for y in 0..r.h {
            let up = (1.0 - y as f32 / (r.h as f32 * 0.6)).max(0.0);
            let mix = |top: [f32; 3], low: [f32; 3]| [0, 1, 2].map(|i| (low[i] + (top[i] - low[i]) * up) as u8);
            paint(f, Rect::new(r.x, r.y + y, r.w, 1), mix([133.0, 52.0, 46.0], [42.0, 42.0, 42.0]));
            for x in [r.x, r.right() - 2] {
                paint(f, Rect::new(x, r.y + y, 2, 1), mix([75.0, 36.0, 32.0], [62.0, 56.0, 56.0]));
            }
        }
        for y in 0..r.w / 11 {
            for x in r.x..r.right() {
                let i = ((r.bottom() + y) as usize * f.w + x as usize) * 4;
                for c in &mut f.rgba[i..i + 3] {
                    *c = (f32::from(*c) * (0.4 + 0.6 * y as f32 * 11.0 / r.w as f32)) as u8;
                }
            }
        }
        for l in 0..(r.h - 60) / 30 {
            paint(f, Rect::new(r.x + r.w / 13, r.y + 24 + l * 30, r.w * 2 / 3, 9), [215, 215, 215]);
        }
    }

    #[test]
    fn a_red_box_with_its_top_and_without_its_shadow() {
        for (w, h) in [(3440, 1440), (1920, 1080), (2560, 1440), (3840, 2160), (1280, 720)] {
            let u = h as f32 / 1440.0;
            let at = |x: f32, y: f32, ww: f32, hh: f32| Rect::new((x * u) as i32, (y * u) as i32, (ww * u) as i32, (hh * u) as i32);
            let mut f = Frame::new(w, h);
            paint(&mut f, Rect::new(0, 0, w as i32, h as i32), [75, 125, 200]);
            // Next to its top a red picture ends right where the box starts, and further down there's a black panel.
            paint(&mut f, at(440.0, 240.0, 130.0, 130.0), [86, 14, 22]);
            paint(&mut f, at(600.0, 560.0, 700.0, 250.0), [6, 6, 6]);
            let his = at(572.0, 300.0, 281.0, 532.0);
            red_card(&mut f, his);
            let c = cards(&f, Some((at(500.0, 0.0, 0.0, 0.0).x, his.y + 20)));
            let off = c.first().map(|got| [got.x - his.x, got.y - his.y, got.right() - his.right(), got.bottom() - his.bottom()]);
            assert!(off.is_some_and(|o| o.iter().all(|o| o.abs() <= 6)), "{w}x{h}: {c:?} for {his:?}");
        }
    }

    /// Every piece of a build in the game's Pro Builds, at two sizes: left, top, right and bottom of its box.
    #[test]
    fn every_box_of_a_build() {
        const BOXES: [(&str, [i32; 4]); 23] = [
            ("f1-helmet", [525, 346, 805, 853]),
            ("f2-chest", [660, 350, 940, 880]),
            ("f3-neck", [526, 218, 806, 711]),
            ("f4-gloves", [660, 218, 940, 749]),
            ("f5-belt", [526, 278, 806, 808]),
            ("f6-boots", [660, 278, 940, 808]),
            ("f7-ringL", [525, 381, 805, 912]),
            ("f8-ringR", [660, 381, 940, 912]),
            ("f9-swordM", [525, 381, 805, 912]),
            ("f10-swordS", [660, 381, 940, 912]),
            ("f9p0", [852, 245, 1132, 776]),
            ("f9p1", [852, 245, 1132, 776]),
            ("f9p2", [852, 245, 1132, 776]),
            ("s1-helmet", [382, 251, 522, 496]),
            ("s2-chest", [448, 251, 588, 518]),
            ("s3-neck", [382, 317, 522, 546]),
            ("s4-gloves", [448, 317, 588, 583]),
            ("s5-belt", [382, 383, 522, 649]),
            ("s6-boots", [448, 383, 588, 650]),
            ("s7-ringL", [382, 435, 522, 703]),
            ("s8-ringR", [448, 435, 588, 703]),
            ("s9-swordM", [382, 435, 522, 703]),
            ("s10-swordS", [448, 435, 588, 703]),
        ];
        for (name, want) in BOXES {
            let Ok(png) = std::fs::read(format!("../../samples/ingame/boxes/seen/{name}.png")) else { return };
            let c = cards(&Frame::from_png(&png).unwrap(), Some((want[0] - 30, want[1] + 30)));
            // Something behind it can look like a box too, but this one is among the first.
            let good = |r: &Rect| [r.x, r.y, r.right(), r.bottom()].iter().zip(want).all(|(a, b)| (a - b).abs() <= if name == "s7-ringL" { 14 } else { 6 });
            assert!(c.iter().take(3).any(good), "{name}: {c:?} for {want:?}");
        }
    }

    #[test]
    fn the_bar_at_the_bottom() {
        // Drawn like the game's: 9 rows, thin.
        const LETTERS: [(char, [&str; 9]); 4] = [
            ('L', ["X....", "X....", "X....", "X....", "X....", "X....", "X....", "X....", "XXXXX"]),
            ('R', ["XXXX..", "X...X.", "X...X.", "X...X.", "XXXX..", "X.X...", "X..X..", "X...X.", "X...XX"]),
            ('M', ["X......X", "XX....XX", "XX....XX", "X.X..X.X", "X.X..X.X", "X..XX..X", "X..XX..X", "X......X", "X......X"]),
            ('S', [".XXXX.", "X....X", "X.....", ".X....", "..XX..", "....X.", ".....X", "X....X", ".XXXX."]),
        ];
        for (letter, drawn) in LETTERS {
            for size in [1, 2, 3] {
                let mut f = Frame::new(260 * size, 400 * size);
                let (whole, n) = (f.whole(), size as i32);
                paint(&mut f, whole, [42, 42, 42]);
                paint(&mut f, Rect::new(0, 376 * n, 260 * n, n), [60, 60, 62]);
                paint(&mut f, Rect::new(0, 377 * n, 260 * n, 23 * n), [30, 30, 30]);
                assert_eq!(super::letter(&f, whole), None, "nothing in the bar");
                for (y, row) in drawn.iter().enumerate() {
                    for (x, _) in row.char_indices().filter(|(_, c)| *c == 'X') {
                        paint(&mut f, Rect::new((20 + x as i32) * n, (384 + y as i32) * n, n, n), [205, 205, 205]);
                    }
                }
                assert_eq!(super::letter(&f, whole), Some(letter), "{letter} {size} times");
            }
        }
    }

    #[test]
    fn what_the_real_boxes_end_with() {
        for (name, at, letter, cut) in [
            ("f1-helmet", [525, 346, 805, 853], None, false),
            ("f3-neck", [526, 218, 806, 711], None, false),
            ("f4-gloves", [660, 218, 940, 749], None, true),
            ("f7-ringL", [525, 381, 805, 912], Some('L'), false),
            ("f8-ringR", [660, 381, 940, 912], Some('R'), true),
            ("f9-swordM", [525, 381, 805, 912], Some('M'), true),
            ("f10-swordS", [660, 381, 940, 912], Some('S'), true),
            ("f9p0", [852, 245, 1132, 776], Some('M'), true),
            ("f9p2", [852, 245, 1132, 776], Some('M'), false),
            ("s8-ringR", [448, 435, 588, 703], Some('R'), true),
            ("s9-swordM", [382, 435, 522, 703], Some('M'), false),
            ("s10-swordS", [448, 435, 588, 703], Some('S'), false),
        ] {
            let Ok(png) = std::fs::read(format!("../../samples/ingame/boxes/seen/{name}.png")) else { return };
            let f = Frame::from_png(&png).unwrap();
            // The box as it's found, a few pixels off.
            let near = Some((at[0] - 30, at[1] + 30));
            let c = cards(&f, near).into_iter().find(|r| (r.x - at[0]).abs() <= 8 && (r.y - at[1]).abs() <= 14).unwrap();
            if letter.is_some() {
                assert_eq!(super::letter(&f, c), letter, "{name}");
            }
            let bottom = c.bottom() - if letter.is_some() { (c.w as f32 * 0.095) as i32 } else { 0 };
            assert_eq!(is_cut(&f, c, bottom), cut, "{name}");
        }
    }

    /// A long item: how it would look if its box were long enough, and how it looks scrolled down by `y`.
    fn long_box(y: Option<i32>) -> Frame {
        let [wide, top, all, seen, bar]: [i32; 5] = [200, 90, 500, 220, 20];
        let body = if y.is_some() { seen } else { all };
        let mut f = Frame::new(wide as usize, (top + body + bar) as usize);
        for row in 0..f.h as i32 {
            // Red at the top, and grey further down, wherever the lines are.
            let red = (60 - row / 3).clamp(0, 60) as u8;
            paint(&mut f, Rect::new(0, row, wide, 1), [42 + red, 42, 42]);
        }
        // Bits of letters: every row of the text looks different.
        let mut ink = |x: i32, row: i32, n: i32, c: [u8; 3]| {
            let h = (n as u32).wrapping_mul(374_761_393).wrapping_add((x as u32).wrapping_mul(668_265_263));
            let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
            if (h ^ (h >> 16)) % 8 < 3 {
                paint(&mut f, Rect::new(x, row, 2, 1), c);
            }
        };
        for x in (10..180).step_by(2) {
            (12..30).chain(50..62).for_each(|row| ink(x, row, row + 1000, [230, 120, 110]));
            for n in (0..all).filter(|n| n % 24 < 12) {
                let row = top + n - y.unwrap_or(0);
                if (top..top + body).contains(&row) {
                    ink(x, row, n, if n % 48 < 24 { [228, 228, 226] } else { [139, 122, 217] });
                }
            }
            (top + body + 5..top + body + 14).for_each(|row| ink(x, row, row - body + 2000, [200, 200, 200]));
        }
        f
    }

    #[test]
    fn a_long_box_in_one_picture() {
        let text = |f: &Frame| (0..f.w * f.h).map(|i| light(f.px(i % f.w, i / f.w)) > 110).collect::<Vec<_>>();
        let [top, middle, end] = [0, 130, 280].map(|y| long_box(Some(y)));
        let whole = long_box(None);
        let two = join(&top, &middle).unwrap();
        assert_eq!(two.h, top.h + 130);
        let all = join(&two, &end).unwrap();
        assert_eq!((all.w, all.h), (whole.w, whole.h));
        assert!(text(&all) == text(&whole), "every row of it once");
        // Nothing new in it: the same picture. And one from further down only fits the other way round.
        assert!(join(&all, &middle).unwrap() == all);
        assert!(join(&middle, &top).is_none());
        assert!(join(&top, &end).is_none(), "there's something between them");
        assert!(join(&top, &Frame::new(200, 330)).is_none());
        assert!(join(&top, &Frame::default()).is_none());
    }

    #[test]
    fn a_real_long_box_in_one_picture() {
        let at = Rect::new(854, 243, 276, 533);
        let part = |n: u8| Some(Frame::from_png(&std::fs::read(format!("../../samples/ingame/boxes/seen/f9p{n}.png")).ok()?).unwrap().crop(at));
        let (Some(a), Some(b), Some(c)) = (part(0), part(1), part(2)) else { return };
        let two = join(&a, &b).unwrap();
        let all = join(&two, &c).unwrap();
        assert!((720..800).contains(&all.h), "{} high", all.h);
    }

    #[test]
    fn an_items_story_is_in_gold() {
        let mut f = Frame::new(200, 60);
        let whole = f.whole();
        for (letters, story) in [([200, 172, 114], true), ([192, 169, 118], true), ([230, 229, 227], false), ([139, 122, 217], false), ([90, 205, 213], false), ([240, 215, 60], false)] {
            paint(&mut f, whole, [42, 42, 42]);
            for x in 0..20 {
                paint(&mut f, Rect::new(5 + x * 9, 20, 2, 12), letters.map(|c| c as u8));
            }
            assert_eq!(is_story(&f, Rect::new(4, 18, 184, 16)), story, "{letters:?}");
        }
    }

    #[test]
    fn a_real_box_on_a_wide_screen() {
        let Ok(png) = std::fs::read("../../samples/pictures/box-helmet-3440.png") else { return };
        let part = Frame::from_png(&png).unwrap();
        let f = part.on(3440, 1440, (400, 200));
        let c = cards(&f, Some((400 + 115, 200 + 410)));
        assert_eq!(c.len(), 1, "{c:?}");
        let off = [c[0].x - 400 - 571, c[0].y - 200 - 332, c[0].right() - 400 - 853, c[0].bottom() - 200 - 840];
        assert!(off.iter().all(|o| o.abs() <= 14), "{:?} is off by {off:?}", c[0]);
    }

    #[test]
    fn a_real_item_box() {
        let Ok(png) = std::fs::read("../../samples/pictures/graft.png") else { return };
        let f = Frame::from_png(&png).unwrap();
        let c = cards(&f, None);
        assert_eq!(c.len(), 1, "{c:?}");
        let want = Rect::new(168, 88, 379, 549);
        let o = c[0].overlap(&want).unwrap();
        assert!(o.w * o.h * 100 > want.w * want.h * 90, "{:?}", c[0]);
    }
}
