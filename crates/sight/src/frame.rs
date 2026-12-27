use serde::{Deserialize, Serialize};

/// A picture: RGBA, row by row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A line of text and where it is in the picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextLine {
    pub text: String,
    pub at: Rect,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> i32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub fn middle(&self) -> (i32, i32) {
        (self.x + self.w / 2, self.y + self.h / 2)
    }

    pub fn holds(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.right() && y < self.bottom()
    }

    pub fn union(&self, o: &Rect) -> Rect {
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, w: self.right().max(o.right()) - x, h: self.bottom().max(o.bottom()) - y }
    }

    pub fn overlap(&self, o: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        let (w, h) = (self.right().min(o.right()) - x, self.bottom().min(o.bottom()) - y);
        (w > 0 && h > 0).then_some(Rect { x, y, w, h })
    }
}

impl Frame {
    pub fn new(w: usize, h: usize) -> Frame {
        Frame { w, h, rgba: vec![0; w * h * 4] }
    }

    pub fn whole(&self) -> Rect {
        Rect::new(0, 0, self.w as i32, self.h as i32)
    }

    #[inline]
    pub fn px(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.w + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }

    /// How bright a pixel is, 0 to 255.
    #[inline]
    pub fn luma(&self, x: usize, y: usize) -> u8 {
        let [r, g, b] = self.px(x, y);
        ((u32::from(r) * 77 + u32::from(g) * 150 + u32::from(b) * 29) >> 8) as u8
    }

    /// The part of the picture inside `r`, as far as it is inside.
    pub fn crop(&self, r: Rect) -> Frame {
        let Some(r) = r.overlap(&self.whole()) else { return Frame::default() };
        let (x, y, w, h) = (r.x as usize, r.y as usize, r.w as usize, r.h as usize);
        let mut out = Vec::with_capacity(w * h * 4);
        for row in y..y + h {
            let i = (row * self.w + x) * 4;
            out.extend_from_slice(&self.rgba[i..i + w * 4]);
        }
        Frame { w, h, rgba: out }
    }

    /// This picture as part of a bigger, black one.
    pub fn on(&self, w: usize, h: usize, at: (usize, usize)) -> Frame {
        let mut out = Frame::new(w, h);
        for y in 0..self.h.min(h.saturating_sub(at.1)) {
            let n = self.w.min(w.saturating_sub(at.0)) * 4;
            let (from, to) = (y * self.w * 4, ((y + at.1) * w + at.0) * 4);
            out.rgba[to..to + n].copy_from_slice(&self.rgba[from..from + n]);
        }
        out
    }

    /// Twice, three times... as big, smoothly: small text reads better that way.
    pub fn bigger(&self, times: usize) -> Frame {
        if times <= 1 || self.w == 0 || self.h == 0 {
            return self.clone();
        }
        let (w, h) = (self.w * times, self.h * times);
        let mut out = Frame::new(w, h);
        let step = 1.0 / times as f32;
        for y in 0..h {
            let fy = ((y as f32 + 0.5) * step - 0.5).max(0.0);
            let (y0, ty) = (fy as usize, fy.fract());
            let y1 = (y0 + 1).min(self.h - 1);
            for x in 0..w {
                let fx = ((x as f32 + 0.5) * step - 0.5).max(0.0);
                let (x0, tx) = (fx as usize, fx.fract());
                let x1 = (x0 + 1).min(self.w - 1);
                let i = (y * w + x) * 4;
                for c in 0..3 {
                    let p = |x: usize, y: usize| f32::from(self.rgba[(y * self.w + x) * 4 + c]);
                    let top = p(x0, y0) * (1.0 - tx) + p(x1, y0) * tx;
                    let low = p(x0, y1) * (1.0 - tx) + p(x1, y1) * tx;
                    out.rgba[i + c] = (top * (1.0 - ty) + low * ty).round() as u8;
                }
                out.rgba[i + 3] = 255;
            }
        }
        out
    }

    /// Without its colours, dark on light: light text on a coloured box reads better that way.
    pub fn clear(&self) -> Frame {
        let light: Vec<u8> = (0..self.w * self.h).map(|i| self.luma(i % self.w, i / self.w)).collect();
        let mut many = [0usize; 256];
        light.iter().for_each(|l| many[usize::from(*l)] += 1);
        // Leaving out the few darkest and lightest.
        fn past(few: usize, many: &[usize; 256], mut order: impl Iterator<Item = usize>) -> i32 {
            let mut n = 0;
            let mut enough = |l: &usize| {
                n += many[*l];
                n > few
            };
            order.find(&mut enough).unwrap_or(0) as i32
        }
        let (lo, hi) = (past(light.len() / 100, &many, 0..256), past(light.len() / 200, &many, (0..256).rev()));
        let out = light.iter().flat_map(|l| {
            let v = 255 - ((i32::from(*l) - lo) * 255 / (hi - lo).max(1)).clamp(0, 255) as u8;
            [v, v, v, 255]
        });
        Frame { w: self.w, h: self.h, rgba: out.collect() }
    }

    /// This wide, bigger or smaller, and sharp: small text reads better bigger.
    pub fn wide(&self, w: usize) -> Frame {
        if self.w == 0 || self.h == 0 || w == 0 {
            return Frame::default();
        }
        let step = self.w as f32 / w as f32;
        let h = ((self.h as f32 / step).round() as usize).max(1);
        // The four pixels around each place, and how much each counts (Catmull-Rom).
        let around = |n: usize, most: usize| -> Vec<([usize; 4], [f32; 4])> {
            let one = |i: usize| {
                let at = (i as f32 + 0.5) * step - 0.5;
                let (from, t) = (at.floor() as isize, at - at.floor());
                let px = [-1, 0, 1, 2].map(|d| (from + d).clamp(0, most as isize - 1) as usize);
                let (t2, t3) = (t * t, t * t * t);
                (px, [-0.5 * t + t2 - 0.5 * t3, 1.0 - 2.5 * t2 + 1.5 * t3, 0.5 * t + 2.0 * t2 - 1.5 * t3, -0.5 * t2 + 0.5 * t3])
            };
            (0..n).map(one).collect()
        };
        let (xs, ys) = (around(w, self.w), around(h, self.h));
        // Row by row first, then the rows together.
        let mut rows = vec![0f32; w * self.h * 3];
        for y in 0..self.h {
            for (x, (px, much)) in xs.iter().enumerate() {
                for c in 0..3 {
                    rows[(y * w + x) * 3 + c] = px.iter().zip(much).map(|(p, m)| f32::from(self.rgba[(y * self.w + p) * 4 + c]) * m).sum();
                }
            }
        }
        let mut out = Frame::new(w, h);
        for (y, (py, much)) in ys.iter().enumerate() {
            for x in 0..w {
                let i = (y * w + x) * 4;
                for c in 0..3 {
                    out.rgba[i + c] = py.iter().zip(much).map(|(p, m)| rows[(p * w + x) * 3 + c] * m).sum::<f32>().round().clamp(0.0, 255.0) as u8;
                }
                out.rgba[i + 3] = 255;
            }
        }
        out
    }

    /// Only the light text in it, black on white and all of it equally dark, whatever its colour and what it's on. `line`
    /// is how tall a line of text is, `faint` how little a stroke may stand out before it's left lighter.
    pub fn ink(&self, line: f32, faint: f32) -> Frame {
        let (w, h) = (self.w, self.h);
        // How much every pixel stands out from what's around it, in the colour where that shows most.
        let reach = ((line * 0.42) as usize).max(1);
        let mut stands = vec![0u8; w * h];
        for c in 0..3 {
            let v: Vec<u8> = self.rgba.iter().skip(c).step_by(4).copied().collect();
            let behind = slide(&slide(&v, w, reach, reach, u8::min), w, reach, reach, u8::max);
            for (s, (v, b)) in stands.iter_mut().zip(v.iter().zip(&behind)) {
                *s = (*s).max(v.saturating_sub(*b));
            }
        }
        // And how much the strongest strokes close by do.
        let (rx, ry) = (((line * 0.75) as usize).max(1), ((line * 0.32) as usize).max(1));
        let strong = blur(&slide(&stands, w, rx, ry, u8::max), w, rx, ry);
        let out = stands.iter().zip(&strong).flat_map(|(s, most)| {
            let v = 255 - (f32::from(*s) * 255.0 / most.max(faint)).min(255.0) as u8;
            [v, v, v, 255]
        });
        Frame { w, h, rgba: out.collect() }
    }

    /// A half, a third... of the size: each pixel is the mean of the ones it stands for.
    pub fn smaller(&self, by: usize) -> Frame {
        if by <= 1 || self.w < by || self.h < by {
            return self.clone();
        }
        let mut out = Frame::new(self.w / by, self.h / by);
        for y in 0..out.h {
            for x in 0..out.w {
                let mut sum = [0u32; 3];
                for yy in y * by..(y + 1) * by {
                    for xx in x * by..(x + 1) * by {
                        self.px(xx, yy).iter().zip(&mut sum).for_each(|(v, s)| *s += u32::from(*v));
                    }
                }
                let i = (y * out.w + x) * 4;
                for (c, s) in sum.iter().enumerate() {
                    out.rgba[i + c] = (s / (by * by) as u32) as u8;
                }
                out.rgba[i + 3] = 255;
            }
        }
        out
    }

    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&self.rgba).map_err(|e| e.to_string())?;
        w.finish().map_err(|e| e.to_string())?;
        Ok(out)
    }

    pub fn from_png(bytes: &[u8]) -> Result<Frame, String> {
        let mut dec = png::Decoder::new(bytes);
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut r = dec.read_info().map_err(|e| e.to_string())?;
        let mut buf = vec![0; r.output_buffer_size()];
        let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
        let (w, h) = (info.width as usize, info.height as usize);
        let rgba = match info.color_type {
            png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
            png::ColorType::Rgb => buf[..w * h * 3].chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
            png::ColorType::Grayscale => buf[..w * h].iter().flat_map(|v| [*v, *v, *v, 255]).collect(),
            png::ColorType::GrayscaleAlpha => buf[..w * h * 2].chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], 255]).collect(),
            png::ColorType::Indexed => return Err("an indexed picture that didn't expand".into()),
        };
        Ok(Frame { w, h, rgba })
    }

    /// A small grey copy, to tell whether two pictures show the same thing.
    pub fn thumb(&self) -> Vec<u8> {
        const W: usize = 96;
        let h = (self.h * W / self.w.max(1)).max(1);
        let mut out = Vec::with_capacity(W * h);
        for y in 0..h {
            for x in 0..W {
                let (mut sum, mut n) = (0u32, 0u32);
                let (y0, y1) = (y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1).min(self.h));
                let (x0, x1) = (x * self.w / W, ((x + 1) * self.w / W).max(x * self.w / W + 1).min(self.w));
                for yy in (y0..y1).step_by(3) {
                    for xx in (x0..x1).step_by(3) {
                        sum += u32::from(self.luma(xx, yy));
                        n += 1;
                    }
                }
                out.push((sum / n.max(1)) as u8);
            }
        }
        out
    }
}

/// For each value the lowest or highest of those up to `rx` to the side and `ry` up or down.
fn slide(v: &[u8], w: usize, rx: usize, ry: usize, pick: fn(u8, u8) -> u8) -> Vec<u8> {
    if w == 0 {
        return Vec::new();
    }
    let mut side = v.to_vec();
    for (out, row) in side.chunks_exact_mut(w).zip(v.chunks_exact(w)) {
        for d in 1..=rx.min(w - 1) {
            out[..w - d].iter_mut().zip(&row[d..]).for_each(|(o, r)| *o = pick(*o, *r));
            out[d..].iter_mut().zip(&row[..w - d]).for_each(|(o, r)| *o = pick(*o, *r));
        }
    }
    let mut both = side.clone();
    let n = side.len();
    for d in 1..=ry.min((n / w).saturating_sub(1)) {
        both[..n - d * w].iter_mut().zip(&side[d * w..]).for_each(|(o, r)| *o = pick(*o, *r));
        both[d * w..].iter_mut().zip(&side[..n - d * w]).for_each(|(o, r)| *o = pick(*o, *r));
    }
    both
}

/// For each value the mean of those up to `rx` to the side and `ry` up or down.
fn blur(v: &[u8], w: usize, rx: usize, ry: usize) -> Vec<f32> {
    let h = v.len() / w.max(1);
    // sum[y][x]: everything above and to the left of it.
    let mut sum = vec![0u32; (w + 1) * (h + 1)];
    for y in 0..h {
        let mut row = 0;
        for x in 0..w {
            row += u32::from(v[y * w + x]);
            sum[(y + 1) * (w + 1) + x + 1] = sum[y * (w + 1) + x + 1] + row;
        }
    }
    let mut out = Vec::with_capacity(v.len());
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(ry), (y + ry + 1).min(h));
        for x in 0..w {
            let (x0, x1) = (x.saturating_sub(rx), (x + rx + 1).min(w));
            let all = sum[y1 * (w + 1) + x1] + sum[y0 * (w + 1) + x0] - sum[y0 * (w + 1) + x1] - sum[y1 * (w + 1) + x0];
            out.push(all as f32 / ((y1 - y0) * (x1 - x0)) as f32);
        }
    }
    out
}

/// How different two thumbs are: the mean difference in brightness.
pub fn thumb_diff(a: &[u8], b: &[u8]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 255.0;
    }
    a.iter().zip(b).map(|(x, y)| f32::from(x.abs_diff(*y))).sum::<f32>() / a.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_there_and_back() {
        let mut f = Frame::new(7, 5);
        for (i, b) in f.rgba.iter_mut().enumerate() {
            *b = if i % 4 == 3 { 255 } else { (i * 7) as u8 };
        }
        assert_eq!(Frame::from_png(&f.to_png().unwrap()).unwrap(), f);
        let c = f.crop(Rect::new(5, 3, 10, 10));
        assert_eq!((c.w, c.h), (2, 2));
        assert_eq!(c.px(0, 0), f.px(5, 3));
        assert_eq!(f.crop(Rect::new(50, 50, 3, 3)).w, 0);
        assert_eq!((f.bigger(3).w, f.bigger(3).h), (21, 15));
        assert_eq!((f.bigger(3).smaller(3).w, f.smaller(2).w, f.smaller(2).h, f.smaller(9).w), (7, 3, 2, 7));
        let even = Frame { w: 2, h: 2, rgba: vec![10, 20, 30, 255, 30, 20, 10, 255, 20, 20, 20, 255, 20, 20, 20, 255] };
        assert_eq!(even.smaller(2).rgba, [20, 20, 20, 255]);
    }

    #[test]
    fn clear_is_dark_text_on_white() {
        // Pink on purple, and gray on nearly black.
        let mut f = Frame::new(40, 20);
        for y in 0..20 {
            for x in 0..40 {
                let text = (4..8).contains(&(x % 20)) && (5..15).contains(&y);
                let c = match (x < 20, text) {
                    (true, true) => [240, 120, 215],
                    (true, false) => [130, 20, 120],
                    (false, true) => [150, 150, 150],
                    (false, false) => [20, 20, 24],
                };
                let i = (y * 40 + x) * 4;
                f.rgba[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        let c = f.clear();
        assert_eq!((c.w, c.h), (40, 20));
        for (text, back) in [(5, 14), (25, 34)] {
            let (t, b) = (c.px(text, 10), c.px(back, 10));
            assert!(t[0] == t[1] && t[1] == t[2], "{t:?}");
            assert!(i32::from(b[0]) - i32::from(t[0]) >= 90, "{t:?} on {b:?}");
        }
        assert!(c.px(34, 10)[0] > 245);
    }

    #[test]
    fn rects() {
        let a = Rect::new(0, 0, 10, 10);
        assert_eq!(a.overlap(&Rect::new(5, 5, 10, 10)), Some(Rect::new(5, 5, 5, 5)));
        assert_eq!(a.overlap(&Rect::new(10, 0, 5, 5)), None);
        assert_eq!(a.union(&Rect::new(-5, 2, 3, 20)), Rect::new(-5, 0, 15, 22));
        assert!(a.holds(9, 9) && !a.holds(10, 9));
    }
}
