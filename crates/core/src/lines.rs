//! Lines on gear, like "+38% Critical Strike Damage": telling whether two of them are the same kind, and making sense
//! of ones read off the screen by matching them to the game's own list.
//!
//! The list is the one the game keeps on every PC for its Help Manual (`CommonCache/HelpManualV2AffixData`). Nothing
//! of it comes with Hideout.

use crate::gear::kind_named;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A line with its numbers pulled out: "+38% Critical Strike Damage" is `+#% critical strike damage` and 38.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shape {
    pub key: String,
    pub values: Vec<f64>,
}

pub fn shape(text: &str) -> Shape {
    let mut key = String::with_capacity(text.len());
    let mut values = Vec::new();
    let chars: Vec<char> = text
        .chars()
        .map(|c| match c {
            '\u{2212}' | '\u{2013}' | '\u{2014}' => '-',
            '\u{2019}' | '\u{2018}' | '`' => '\'',
            c if c.is_whitespace() => ' ',
            c => c,
        })
        .collect();
    let number = |i: usize| -> Option<(f64, usize)> {
        let mut j = i;
        let mut s = String::new();
        while j < chars.len() {
            let c = chars[j];
            let next_digit = chars.get(j + 1).is_some_and(char::is_ascii_digit);
            match c {
                '0'..='9' => s.push(c),
                ',' if next_digit => {}
                '.' if next_digit && !s.contains('.') => s.push('.'),
                _ => break,
            }
            j += 1;
        }
        s.parse().ok().map(|v| (v, j))
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        // A range like (54-74): the line's number is somewhere in it.
        if c == '(' {
            if let Some((lo, j)) = chars.get(i + 1).filter(|c| c.is_ascii_digit()).and_then(|_| number(i + 1)) {
                let mut j = j;
                while chars.get(j) == Some(&' ') {
                    j += 1;
                }
                if chars.get(j) == Some(&'-') {
                    let mut k = j + 1;
                    while chars.get(k) == Some(&' ') {
                        k += 1;
                    }
                    if let Some((hi, end)) = number(k) {
                        if chars.get(end) == Some(&')') {
                            values.push((lo + hi) / 2.0);
                            key.push('#');
                            i = end + 1;
                            continue;
                        }
                    }
                }
            }
        }
        // Digits inside a word (like a name) are not a number of the line.
        let inside_word = i > 0 && chars[i - 1].is_alphabetic();
        if c.is_ascii_digit() && !inside_word {
            if let Some((v, j)) = number(i) {
                values.push(v);
                key.push('#');
                i = j;
                continue;
            }
        }
        if c == ' ' {
            if !key.ends_with(' ') && !key.is_empty() {
                key.push(' ');
            }
        } else {
            key.extend(c.to_lowercase());
        }
        i += 1;
    }
    let trimmed = key.trim_end_matches([' ', '.', ',', ';']).len();
    key.truncate(trimmed);
    Shape { key, values }
}

/// How alike two texts are, 0 to 1.
pub fn alike(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let most = a.len().max(b.len());
    if most == 0 {
        return 1.0;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let cost = if x == y { corner } else { corner + 1 };
            corner = row[j + 1];
            row[j + 1] = cost.min(row[j] + 1).min(corner + 1);
        }
    }
    1.0 - row[b.len()] as f64 / most as f64
}

#[derive(Debug, Clone, PartialEq)]
pub struct Known {
    /// As the game writes it, with # for each number.
    pub text: String,
    pub key: String,
    /// What each number can be.
    pub ranges: Vec<(f64, f64)>,
    /// "Advanced Pre-fix", "Legendary affix"...
    pub kind: String,
    /// What it comes on: "STR Gloves", or a legendary's name.
    pub on: String,
}

/// The game's list of lines.
#[derive(Debug, Default)]
pub struct Catalog {
    known: Vec<Known>,
    /// What the numbers of a line can be on anything that has it.
    anywhere: HashMap<String, Vec<(f64, f64)>>,
    /// For each three letters in a row, the lines that have them.
    by_three: HashMap<[u8; 3], Vec<u32>>,
    /// The names of legendary items.
    legendary: Vec<String>,
    /// Each line by its number, as the list has it, and the kind of gear it comes on, if it's not a legendary's.
    by_id: HashMap<i64, (Box<str>, Option<&'static str>)>,
}

/// A number of a line, as the list has it: "+(15-30)", "-5", "2", "(-20--16)" or "(-24-+24)".
struct Number {
    sign: &'static str,
    lo: f64,
    hi: f64,
}

impl Number {
    fn parse(text: &str) -> Option<Number> {
        let t = text.trim();
        let (sign, rest) = [("+", t.strip_prefix('+')), ("-", t.strip_prefix('-'))].into_iter().find_map(|(s, r)| Some((s, r?))).unwrap_or(("", t));
        let Some(both) = rest.strip_prefix('(').and_then(|r| r.strip_suffix(')')) else {
            let v = rest.parse().ok()?;
            return Some(Number { sign, lo: v, hi: v });
        };
        // The dash between the two comes right after a digit. Another one is a minus.
        let (at, dash) = both.char_indices().find(|(i, c)| matches!(c, '-' | '\u{2013}') && both[..*i].ends_with(|c: char| c.is_ascii_digit()))?;
        let (a, b) = (both[..at].parse::<f64>().ok()?, both[at + dash.len_utf8()..].trim_start_matches('+').parse::<f64>().ok()?);
        Some(match (a < 0.0, b <= 0.0) {
            (true, true) => Number { sign: "-", lo: -b, hi: -a },
            (true, false) => Number { sign: "+", lo: 0.0, hi: b.max(-a) },
            _ => Number { sign, lo: a, hi: b },
        })
    }

    /// How far off a value is, for how big it can be.
    fn off(&self, v: f64) -> f64 {
        let v = v.abs();
        (self.lo - v).max(v - self.hi).max(0.0) / self.hi.max(1.0)
    }
}

/// A line of the list in parts: its text without the markup, and its numbers.
enum Part {
    Text(String),
    Number(Number),
}

fn parts(line: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some((before, (number, after))) = rest.split_once("<p>").and_then(|(b, r)| Some((b, r.split_once("</p>")?))) {
        out.push(Part::Text(bare(before)));
        out.push(Number::parse(number).map_or_else(|| Part::Text(bare(number)), Part::Number));
        rest = after;
    }
    out.push(Part::Text(bare(rest)));
    out
}

/// What a text turned out to be.
struct Sense<'a> {
    known: &'a Known,
    like: f64,
    /// A Vorax limb says which legendary a line is from: "Silent Avowal:Absolve My Sin".
    from: Option<&'a str>,
}

/// A line read off the screen, made sense of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Read {
    pub text: String,
    /// It matched a line the game knows.
    pub sure: bool,
}

/// Where the game keeps the list, next to its log.
pub fn catalog_path(log: &Path) -> Option<PathBuf> {
    // .../UE_game/TorchLight/Saved/Logs/UE_game.log -> .../UE_game/Local/CommonCache/HelpManualV2AffixData
    Some(log.ancestors().nth(4)?.join("Local").join("CommonCache").join("HelpManualV2AffixData"))
}

/// Without the game's own markup: `<p>+(54-74)</p> Max Life`.
fn bare(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut inside = false;
    for c in text.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

fn ranges(text: &str) -> (String, Vec<(f64, f64)>) {
    // The same walk as `shape`, keeping the capitals and both ends of each range.
    let mut out = String::new();
    let mut found = Vec::new();
    let b: Vec<char> = text.chars().collect();
    let num = |mut i: usize| {
        let s0 = i;
        while i < b.len() && (b[i].is_ascii_digit() || (matches!(b[i], '.' | ',') && b.get(i + 1).is_some_and(char::is_ascii_digit))) {
            i += 1;
        }
        let s: String = b[s0..i].iter().filter(|c| **c != ',').collect();
        s.parse::<f64>().ok().map(|v| (v, i))
    };
    let mut i = 0;
    while i < b.len() {
        if b[i] == '(' {
            if let Some((lo, j)) = num(i + 1) {
                if matches!(b.get(j), Some('-' | '\u{2013}')) {
                    if let Some((hi, k)) = num(j + 1) {
                        if b.get(k) == Some(&')') {
                            found.push((lo.min(hi), lo.max(hi)));
                            out.push('#');
                            i = k + 1;
                            continue;
                        }
                    }
                }
            }
        }
        if b[i].is_ascii_digit() && !(i > 0 && b[i - 1].is_alphabetic()) {
            if let Some((v, j)) = num(i) {
                found.push((v, v));
                out.push('#');
                i = j;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    (out, found)
}

impl Catalog {
    pub fn parse(json: &str) -> Result<Catalog, String> {
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Row {
            #[serde(default)]
            affix_id: i64,
            #[serde(default)]
            affix_type_desc: String,
            #[serde(default)]
            affix_desc: String,
            #[serde(default)]
            affix_source_desc: String,
        }
        #[derive(Deserialize)]
        #[serde(rename_all = "PascalCase")]
        struct Page {
            #[serde(default)]
            affixs_data: serde_json::Value,
        }
        let pages: HashMap<String, Page> = serde_json::from_str(json.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        let mut c = Catalog::default();
        let mut have: HashMap<(String, String), usize> = HashMap::new();
        let mut pages: Vec<_> = pages.into_iter().collect();
        pages.sort_by(|a, b| a.0.cmp(&b.0));
        for (_, page) in pages {
            // An empty page is {} instead of [].
            let Ok(rows) = serde_json::from_value::<Vec<Row>>(page.affixs_data) else { continue };
            for r in rows {
                let text = |p: &Part| match p {
                    Part::Text(t) => t.clone(),
                    Part::Number(n) if n.lo == n.hi => format!("{}{}", n.sign, short(n.lo)),
                    Part::Number(n) => format!("{}({}-{})", n.sign, short(n.lo), short(n.hi)),
                };
                let whole: String = parts(&r.affix_desc).iter().map(text).collect();
                c.by_id.entry(r.affix_id).or_insert_with(|| (r.affix_desc.clone().into(), kind_named(&r.affix_source_desc)));
                for text in whole.lines().map(str::trim).filter(|t| !t.is_empty()) {
                    let (template, ranges) = ranges(text);
                    let key = shape(text).key;
                    if key.chars().filter(|c| c.is_alphabetic()).count() < 3 {
                        continue;
                    }
                    let id = (key.clone(), r.affix_source_desc.clone());
                    if let Some(&at) = have.get(&id) {
                        // The same line in another tier: it can roll that too.
                        for (a, b) in c.known[at].ranges.iter_mut().zip(&ranges) {
                            *a = (a.0.min(b.0), a.1.max(b.1));
                        }
                        continue;
                    }
                    have.insert(id, c.known.len());
                    c.known.push(Known { text: template, key, ranges, kind: r.affix_type_desc.clone(), on: r.affix_source_desc.clone() });
                }
            }
        }
        if c.known.is_empty() {
            return Err("the game's list is empty".into());
        }
        c.legendary = c.known.iter().filter(|k| k.kind == "Legendary affix").map(|k| k.on.clone()).collect();
        c.legendary.sort();
        c.legendary.dedup();
        for (i, k) in c.known.iter().enumerate() {
            let wide = c.anywhere.entry(k.key.clone()).or_insert_with(|| k.ranges.clone());
            for (a, b) in wide.iter_mut().zip(&k.ranges) {
                *a = (a.0.min(b.0), a.1.max(b.1));
            }
            for t in threes(&k.key) {
                let list = c.by_three.entry(t).or_default();
                if list.last() != Some(&(i as u32)) {
                    list.push(i as u32);
                }
            }
        }
        Ok(c)
    }

    /// A line by its number, and whether it's of this very tier. None when it isn't in the list, or could be one of two.
    fn by_number(&self, id: i64) -> Option<(&(Box<str>, Option<&'static str>), bool)> {
        if let Some(line) = self.by_id.get(&id) {
            return Some((line, true));
        }
        // The last digit of the long ones is the tier, and the list doesn't have all of them.
        let mut tiers = (0..10).filter(|_| id >= 10_000_000).filter_map(|n| self.by_id.get(&(id / 10 * 10 + n)));
        let one = tiers.next()?;
        let key = |t: &str| parts(t).iter().map(|p| match p { Part::Text(t) => shape(t).key, Part::Number(_) => "#".into() }).collect::<String>();
        let same = key(&one.0);
        tiers.all(|t| key(&t.0) == same).then_some((one, false))
    }

    /// What a line says, by its number and what the game rolled for it. Nothing when nobody knows.
    pub fn says(&self, id: i64, rolled: &[f64]) -> Vec<String> {
        let Some(((line, _), exact)) = self.by_number(id) else { return Vec::new() };
        // A talent is only a number here, and that has a line of its own: "Ambition: On hit, ...".
        if let Some((_, talent)) = line.split_once("<ed id=talent>") {
            let Some((id, rest)) = talent.split_once("<p>").and_then(|(_, t)| t.split_once("</p>")) else { return Vec::new() };
            let name = id.trim().parse().ok().and_then(|id: i64| self.by_id.get(&id)).map(|t| bare(&t.0).split(':').next().unwrap_or_default().trim().to_string());
            let more = rest.split_once("</ed>").map_or("", |r| r.1);
            return name.into_iter().filter(|n| !n.is_empty()).chain(say(more, rolled, exact)).collect();
        }
        say(line, rolled, exact)
    }

    /// The kind of gear that has these lines, going by most of them.
    pub fn kind(&self, lines: &[i64]) -> Option<&'static str> {
        let mut many: HashMap<&'static str, usize> = HashMap::new();
        lines.iter().filter_map(|id| self.by_number(*id)?.0 .1).for_each(|k| *many.entry(k).or_default() += 1);
        many.into_iter().max_by_key(|(k, n)| (*n, std::cmp::Reverse(*k))).map(|(k, _)| k)
    }

    pub fn len(&self) -> usize {
        self.known.len()
    }

    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }

    /// The known line most like this one, and how alike they are.
    pub fn best(&self, text: &str) -> Option<(&Known, f64)> {
        let key = shape(text).key;
        let mut hits: HashMap<u32, u32> = HashMap::new();
        let mine = threes(&key);
        for t in &mine {
            for i in self.by_three.get(t).into_iter().flatten() {
                *hits.entry(*i).or_default() += 1;
            }
        }
        let len = key.len() as f64;
        let mut near: Vec<(f64, u32)> = hits
            .into_iter()
            .map(|(i, n)| {
                let other = self.known[i as usize].key.len() as f64;
                (2.0 * f64::from(n) / (len + other), i)
            })
            .collect();
        near.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        near.truncate(24);
        near.into_iter()
            .map(|(_, i)| (&self.known[i as usize], alike(&key, &self.known[i as usize].key)))
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.on.cmp(&a.0.on)))
    }

    /// The legendary item whose name is most like this, and how alike they are.
    pub fn legendary(&self, name: &str) -> Option<(f64, String)> {
        let low = name.to_lowercase();
        let best = self.legendary.iter().map(|l| (alike(&low, &l.to_lowercase()), l)).max_by(|a, b| a.0.total_cmp(&b.0))?;
        (best.0 >= 0.84).then(|| (best.0, best.1.clone()))
    }

    /// The line a text is, if it's like one.
    fn sense(&self, text: &str) -> Option<Sense<'_>> {
        const GOOD: f64 = 0.74;
        // A line with a number in it isn't one without.
        let number = text.chars().any(|c| c.is_ascii_digit());
        let good = |(k, like): (&Known, f64)| like >= GOOD && (number || k.ranges.is_empty());
        let plain = self.best(text).filter(|b| good(*b)).map(|(known, like)| Sense { known, like, from: None });
        let from = text.split_once(':').and_then(|(on, line)| {
            let (known, like) = self.best(line).filter(|b| good(*b))?;
            let on = on.trim().to_lowercase();
            let source = self.known.iter().filter(|k| k.key == known.key).map(|k| (alike(&on, &k.on.to_lowercase()), k.on.as_str())).max_by(|a, b| a.0.total_cmp(&b.0))?;
            (source.0 >= 0.7).then_some(Sense { known, like, from: Some(source.1) })
        });
        match (plain, from) {
            (Some(p), Some(f)) => Some(if p.like > f.like + 0.1 { p } else { f }),
            (p, f) => f.or(p),
        }
    }

    /// Text off an item, row by row, into the lines the game would print. A long one is wrapped over several rows on
    /// screen, so rows are tried together too. What matches nothing is left out. Each row can be read in more than one way:
    /// the one that makes the most sense counts, and what they agree on.
    pub fn sort_out(&self, rows: &[Vec<String>]) -> Vec<Read> {
        const MOST: usize = 5;
        let n = rows.len();
        let ways = rows.iter().map(Vec::len).max().unwrap_or(0);
        // best[i]: the most convincing way to read rows[i..], as (score, rows taken, line)
        let mut best: Vec<(f64, usize, Option<Read>)> = vec![(0.0, 0, None); n + 1];
        for i in (0..n).rev() {
            best[i] = (best[i + 1].0, 1, None);
            let mut joined = vec![String::new(); ways];
            for take in 1..=MOST.min(n - i) {
                for (j, row) in joined.iter_mut().zip(&rows[i + take - 1]) {
                    // The percent sign is small, and now and then it's read as 0/0.
                    let row = row.trim().replace("0/0", "%");
                    if !j.is_empty() && !row.is_empty() {
                        j.push(' ');
                    }
                    j.push_str(&row);
                }
                let mut made: Option<(f64, Sense)> = None;
                for (w, j) in joined.iter().enumerate() {
                    if joined[..w].contains(j) {
                        continue;
                    }
                    let Some(s) = self.sense(j) else { continue };
                    // Longer matches say more than short ones, so letters count, not rows.
                    let score = s.like * s.like * j.chars().filter(|c| c.is_alphanumeric()).count() as f64;
                    if made.as_ref().is_none_or(|(m, _)| score > *m + 1e-9) {
                        made = Some((score, s));
                    }
                }
                let Some((score, s)) = made else { continue };
                let score = score + best[i + take].0;
                if score > best[i].0 + 1e-9 {
                    let said: Vec<Vec<Option<f64>>> = joined.iter().map(|j| numbers(&s.known.key, s.from.and_then(|_| j.split_once(':')).map_or(j, |(_, l)| l), &self.anywhere[&s.known.key])).collect();
                    let line = fill(&s.known.text, &self.anywhere[&s.known.key], &said);
                    best[i] = (score, take, Some(Read { text: s.from.map_or(line.clone(), |on| format!("{on}: {line}")), sure: true }));
                }
            }
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < n {
            let (_, take, read) = &best[i];
            out.extend(read.clone());
            i += (*take).max(1);
        }
        out
    }
}

/// The numbers in a text that go in the places of a line: none where the text has something else.
fn numbers(key: &str, text: &str, ranges: &[(f64, f64)]) -> Vec<Option<f64>> {
    let said = shape(text);
    let (a, b): (Vec<char>, Vec<char>) = (key.chars().collect(), said.key.chars().collect());
    // Line up the two texts with the fewest changes. A number goes with a number.
    let cost = |x: char, y: char| if x == y { 0 } else if x == '#' || y == '#' { 3 } else { 2 };
    let w = b.len() + 1;
    let mut far = vec![0usize; (a.len() + 1) * w];
    for i in 0..=a.len() {
        for j in 0..=b.len() {
            far[i * w + j] = match (i, j) {
                (0, _) => j * 2,
                (_, 0) => i * 2,
                _ => (far[(i - 1) * w + j - 1] + cost(a[i - 1], b[j - 1])).min(far[(i - 1) * w + j] + 2).min(far[i * w + j - 1] + 2),
            };
        }
    }
    let mut goes_with = vec![None; a.len()];
    let (mut i, mut j) = (a.len(), b.len());
    while i > 0 && j > 0 {
        let here = far[i * w + j];
        if here == far[(i - 1) * w + j - 1] + cost(a[i - 1], b[j - 1]) {
            (i, j) = (i - 1, j - 1);
            goes_with[i] = Some(j);
        } else if here == far[(i - 1) * w + j] + 2 {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    let nth = |chars: &[char], at: usize| chars[..at].iter().filter(|c| **c == '#').count();
    let places = (0..a.len()).filter(|i| a[*i] == '#');
    places
        .enumerate()
        .map(|(n, i)| {
            let j = goes_with[i]?;
            let v = if b[j] == '#' { said.values.get(nth(&b, j)).copied()? } else { return if matches!(b[j], 'i' | 'l' | '|') { Some(1.0) } else { None } };
            // A plus can be read as a 4: "454%" for "+54%".
            let lost_its_plus = i > 0 && a[i - 1] == '+' && (j == 0 || b[j - 1] != '+');
            let without = lost_its_plus.then(|| short(v).strip_prefix('4').and_then(|r| r.parse::<f64>().ok())).flatten();
            Some(without.filter(|r| off(*r, ranges[n]) < off(v, ranges[n])).unwrap_or(v))
        })
        .collect()
}

/// How far a number is from what it can be on a line: 0 is right in there, 3 can't be. Gear goes past the list now and
/// then: corroded lines, or a legendary from an older season.
fn off(v: f64, (lo, hi): (f64, f64)) -> u8 {
    match v {
        v if v >= lo * 0.9 && v <= hi * 1.1 => 0,
        v if v >= lo * 0.3 && v <= hi * 2.5 => 1,
        v if v >= lo * 0.1 && v <= hi * 5.0 => 2,
        _ => 3,
    }
}

fn threes(key: &str) -> Vec<[u8; 3]> {
    let b = key.as_bytes();
    let mut v: Vec<[u8; 3]> = b.windows(3).map(|w| [w[0], w[1], w[2]]).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The known text with the numbers that were read. One that can't be right shows as the range it can be instead.
fn fill(text: &str, ranges: &[(f64, f64)], said: &[Vec<Option<f64>>]) -> String {
    let mut out = String::new();
    let mut n = 0;
    for part in text.split_inclusive('#') {
        let Some(before) = part.strip_suffix('#') else {
            out.push_str(part);
            continue;
        };
        out.push_str(before);
        let range = ranges.get(n).copied().unwrap_or((0.0, f64::MAX));
        let read: Vec<f64> = said.iter().filter_map(|s| s.get(n).copied().flatten()).collect();
        let agreed = read.first().copied().filter(|v| read.len() > 1 && read.iter().all(|r| r == v));
        let v = agreed.or_else(|| read.iter().copied().filter(|v| off(*v, range) < 3).min_by_key(|v| off(*v, range)));
        match v {
            Some(v) => out.push_str(&short(v)),
            None if range.0 == range.1 => out.push_str(&short(range.0)),
            None => out.push_str(&format!("({}-{})", short(range.0), short(range.1))),
        }
        n += 1;
    }
    out
}

/// A line of the list with its numbers filled in. `exact`: it's of this very tier, so its signs are right too.
fn say(line: &str, rolled: &[f64], exact: bool) -> Vec<String> {
    let parts = parts(line);
    let numbers: Vec<&Number> = parts.iter().filter_map(|p| if let Part::Number(n) = p { Some(n) } else { None }).collect();
    let mut rolled = rolled.to_vec();
    if rolled.len() == numbers.len() && rolled.len() > 1 {
        // The game doesn't always give them in the order of the text.
        let off = |v: &mut dyn Iterator<Item = &f64>| numbers.iter().zip(v).map(|(n, v)| n.off(*v)).sum::<f64>();
        let (there, back) = (off(&mut rolled.iter()), off(&mut rolled.iter().rev()));
        if back + 1e-9 < there || ((back - there).abs() < 1e-9 && bare(line).contains(" per ")) {
            rolled.reverse();
        }
    }
    let mut rolled = rolled.into_iter();
    let fill = |p: &Part| match p {
        Part::Text(t) => t.clone(),
        Part::Number(n) => match rolled.next() {
            Some(v) => format!("{}{}", if v < 0.0 || (exact && n.sign == "-") { "-" } else if n.sign.is_empty() { "" } else { "+" }, short(v.abs())),
            None => format!("{}{}", n.sign, short(n.hi)),
        },
    };
    let text: String = parts.iter().map(fill).collect();
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

fn short(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}

/// Without the game's list: keep what looks like a line on gear, as it was read.
pub fn plain_lines(rows: &[String]) -> Vec<Read> {
    rows.iter()
        .map(|r| r.trim())
        .filter(|r| {
            let low = r.to_lowercase();
            let letters = r.chars().filter(|c| c.is_alphabetic()).count();
            let number = r.chars().any(|c| c.is_ascii_digit());
            letters >= 5 && number && !["require", "level ", "lv.", "price", "energy"].iter().any(|w| low.starts_with(w))
        })
        .map(|r| Read { text: r.to_string(), sure: false })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows that were read in one way only.
    fn one(rows: &[impl ToString]) -> Vec<Vec<String>> {
        rows.iter().map(|r| vec![r.to_string()]).collect()
    }

    #[test]
    fn shapes() {
        let s = |t: &str| { let s = shape(t); (s.key, s.values) };
        assert_eq!(s("+38% Critical Strike  Damage"), ("+#% critical strike damage".into(), vec![38.0]));
        assert_eq!(s("+(54-74) Max Life"), ("+# max life".into(), vec![64.0]));
        assert_eq!(s("+(90\u{2013}120) Intelligence"), ("+# intelligence".into(), vec![105.0]));
        assert_eq!(s("\u{2212}6 Skill Cost"), ("-# skill cost".into(), vec![6.0]));
        assert_eq!(s("Adds 1,042 - 1,058 Cold Damage."), ("adds # - # cold damage".into(), vec![1042.0, 1058.0]));
        assert_eq!(s("0.14% additional Spell Damage"), ("#% additional spell damage".into(), vec![0.14]));
        assert_eq!(s("You have a Lv. 26 Precise Cruelty."), ("you have a lv. # precise cruelty".into(), vec![26.0]));
        assert_eq!(s("").0, "");
    }

    #[test]
    fn likeness() {
        assert_eq!(alike("abc", "abc"), 1.0);
        assert!((alike("abcd", "abxd") - 0.75).abs() < 1e-9);
        assert_eq!(alike("", ""), 1.0);
        assert_eq!(alike("abc", ""), 0.0);
    }

    const LIST: &str = r#"{"1":{"AffixsData":{}},"2":{"AffixsData":[
        {"AffixId":1,"AffixTypeDesc":"Basic Pre-fix","AffixDesc":"<p>+(155-220)</p> Max Life","AffixSourceDesc":"STR Gloves"},
        {"AffixId":2,"AffixTypeDesc":"Ultimate Pre-fix","AffixDesc":"<p>+(221-300)</p> Max Life","AffixSourceDesc":"STR Gloves"},
        {"AffixId":3,"AffixTypeDesc":"Advanced Pre-fix","AffixDesc":"Adds <p>(42-44)</p> - <p>(56-58)</p> <e id=3>Cold</e> Damage to Attacks and Spells","AffixSourceDesc":"STR Gloves"},
        {"AffixId":4,"AffixTypeDesc":"Legendary affix","AffixDesc":"<p>+5</p>% <e id=7>Critical Strike Rating</e> and <e id=8>Critical Strike Damage</e> for every <p>(880-900)</p> Mana consumed recently","AffixSourceDesc":"Tyrant's Iron Fist"},
        {"AffixId":5,"AffixTypeDesc":"Legendary affix","AffixDesc":"Knockback direction is reversed\n<p>+30</p>% Knockback distance","AffixSourceDesc":"Boom Gloves"}]}}"#;

    #[test]
    fn makes_sense_of_misread_text() {
        let c = Catalog::parse(LIST).unwrap();
        assert_eq!(c.len(), 5);
        assert_eq!(c.known.iter().find(|k| k.key == "+# max life").unwrap().ranges, [(155.0, 300.0)]);
        let rows: Vec<String> = ["Moose's Mitts", "STR Gloves", "+212 Max Lite", "Adds 43 - 57 Co1d Damage to Attacks", "and Spells", "+5% Critical Strike Rating and Critical", "Strike Damage for every 888 Mana", "consumed recently", "A story about a moose"].map(String::from).into();
        let read: Vec<String> = c.sort_out(&one(&rows)).into_iter().map(|r| r.text).collect();
        assert_eq!(read, ["+212 Max Life", "Adds 43 - 57 Cold Damage to Attacks and Spells", "+5% Critical Strike Rating and Critical Strike Damage for every 888 Mana consumed recently"]);
    }

    #[test]
    fn a_number_that_fits_the_line_somewhere_is_kept() {
        // The same line on a weapon only goes to 2, on a helmet to 9 and on a limb to 11.
        let row = |desc: &str, on: &str| format!(r#"{{"AffixDesc":"{desc} Support Skill Level","AffixSourceDesc":"{on}"}}"#);
        let list = format!(r#"{{"1":{{"AffixsData":[{},{},{}]}}}}"#, row("+(1-2)", "Cudgel"), row("+(6-9)", "INT Helmet"), row("+10", "Vorax Limb: Head"));
        let c = Catalog::parse(&list).unwrap();
        for said in ["+11 Support Skill Level", "+8 Support Skill Level", "+2 Support Skill Level"] {
            assert_eq!(c.sort_out(&one(&[said]))[0].text, said);
        }
        assert_eq!(c.sort_out(&one(&["+811 Support Skill Level"]))[0].text, "+(1-10) Support Skill Level");
    }

    #[test]
    fn a_number_that_cannot_be_right_is_not_shown_as_one() {
        let c = Catalog::parse(LIST).unwrap();
        assert_eq!(c.sort_out(&one(&["+2212222 Max Life"]))[0].text, "+(155-300) Max Life");
        assert_eq!(c.sort_out(&one(&["+30% Knockback distance"]))[0].text, "+30% Knockback distance");
        assert!(Catalog::parse("{}").is_err());
        assert!(Catalog::parse("nonsense").is_err());
    }

    #[test]
    fn two_readings_of_a_line() {
        let row = |desc: &str, on: &str| format!(r#"{{"AffixTypeDesc":"Legendary affix","AffixDesc":"{desc}","AffixSourceDesc":"{on}"}}"#);
        let all = [
            row("+(40-60)% additional <e id=1>Shadow</e> Damage", "Broken Sun Ring"),
            row("-(4-5)% Attack Speed", "Knuckles"),
            row("+75% chance to gain 1 stack(s) of <e id=2>Eternal Morale</e> on defeat. Stacks up to (240-300) time(s)", "Eternity"),
            row("+1% Aura Effect per +1% Sealed Mana Compensation", "Lone Walker's Boots"),
            row("Absolve My Sin", "Silent Avowal"),
        ];
        let c = Catalog::parse(&format!(r#"{{"1":{{"AffixsData":[{}]}}}}"#, all.join(","))).unwrap();
        let read = |rows: &[[&str; 2]]| c.sort_out(&rows.iter().map(|r| r.map(String::from).to_vec()).collect::<Vec<_>>()).into_iter().map(|r| r.text).collect::<Vec<_>>();
        // The letters of one, the numbers of the other.
        assert_eq!(read(&[["+54% additional Shad", "454% additional Shadow"], ["Damage", "Damage"]]), ["+54% additional Shadow Damage"]);
        assert_eq!(read(&[["", "454% additional Shadow Damage"]]), ["+54% additional Shadow Damage"], "a plus read as a 4");
        assert_eq!(read(&[["+240/0 additional Shadow", "+24% additional Shadow"], ["Damage", ""]]), ["+24% additional Shadow Damage"], "a percent sign read as 0/0");
        // Corroded gear goes past the list, and legendaries change between seasons: what's on the screen counts.
        assert_eq!(read(&[["-20% Attack Speed", "-20% Attack Speed"]]), ["-20% Attack Speed"]);
        assert_eq!(read(&[["+2% Aura Effect per +3%", "+2% Aura Effect per +3%"], ["Sealed Mana Compensation", "Sealed Mana Compensation"]]), ["+2% Aura Effect per +3% Sealed Mana Compensation"]);
        assert_eq!(
            read(&[["+50% chance to gain I stack(s)", "+50% chance to gain 1 stack(s)"], ["of Etemal Morale on defeat.", ""], ["Stacks up to 129 time(s)", "Stacks up to 129 time(s)"]]),
            ["+50% chance to gain 1 stack(s) of Eternal Morale on defeat. Stacks up to 129 time(s)"]
        );
        // One of them can't be: the other one it is.
        assert_eq!(read(&[["+1554% additional Shadow Damage", "+54% additional Shadow Damage"]]), ["+54% additional Shadow Damage"]);
        // Where a line on a limb comes from.
        assert_eq!(read(&[["Silent Avowal:AKsolve My Sin", "Silént Avowal:Absolve My Sin"]]), ["Silent Avowal: Absolve My Sin"]);
        // The end of a line that scrolled out of sight isn't a line without its number.
        assert_eq!(read(&[["Aura Effect per Sealed Mana Compensation", ""]]), Vec::<String>::new());
        assert_eq!(c.legendary("Broken Son Ring").map(|l| l.1).as_deref(), Some("Broken Sun Ring"));
        assert_eq!(c.legendary("Shadowless Swordsman's Blade"), None);
    }

    /// Lines the way the game's list has them.
    const BY_NUMBER: &str = r#"{"1": {"AffixsData": [
        {"AffixId": 51440341, "AffixTypeDesc": "Legendary affix", "AffixDesc": "<p>+(15-30)</p>% Aura effect when affected by <p>(4-5)</p> or more Auras", "AffixSourceDesc": "Lone Walker's Boots"},
        {"AffixId": 51440350, "AffixTypeDesc": "Legendary affix", "AffixDesc": "<p>+1</p>% Aura Effect per <p>+1</p>% Sealed Mana Compensation", "AffixSourceDesc": "Lone Walker's Boots"},
        {"AffixId": 56440320, "AffixTypeDesc": "Legendary affix", "AffixDesc": "You have a Lv. <p>(25-30)</p> Precise Cruelty.", "AffixSourceDesc": "Lone Walker's Boots"},
        {"AffixId": 51521020, "AffixTypeDesc": "Legendary affix", "AffixDesc": "<p>+75</p>% chance to gain <p>1</p> stack(s) of <e id=10123>Eternal Morale</e> on defeat. Stacks up to <p>(240-300)</p> time(s)", "AffixSourceDesc": "Eternity"},
        {"AffixId": 51521070, "AffixTypeDesc": "Legendary affix", "AffixDesc": "<p>+50</p>% chance to gain <p>2</p> stack(s) of <e id=10128>Eternal Reign</e> upon defeating an <e id=124>Elite</e>, up to 10 stacks", "AffixSourceDesc": "Eternity"},
        {"AffixId": 51432330, "AffixTypeDesc": "Legendary affix", "AffixDesc": "<p>+1</p> to Max Agility Blessing Stacks", "AffixSourceDesc": "Another"},
        {"AffixId": 51432331, "AffixTypeDesc": "Legendary affix", "AffixDesc": "Unable to gain <e id=716>Agility Blessing</e>", "AffixSourceDesc": "Another"},
        {"AffixId": 251151000, "AffixTypeDesc": "Prefix", "AffixDesc": "<p>(-20--16)</p>% additional damage dealt by <e id=102>Nearby</e> enemies", "AffixSourceDesc": "Belt"},
        {"AffixId": 51435530, "AffixTypeDesc": "Legendary affix", "AffixDesc": "<p>(-24-+24)</p>% Attack Speed", "AffixSourceDesc": "Another"}
    ]}, "2": {"AffixsData": [
        {"AffixId": 1506219, "AffixTypeDesc": "Base Affix", "AffixDesc": "<p>+(2-3)</p> Max <e id=10000107>Fortitude</e> Stacks", "AffixSourceDesc": "INT Chest Armor"},
        {"AffixId": 1506216, "AffixTypeDesc": "Base Affix", "AffixDesc": "<p>+(12-20)</p>% Critical Strike Damage Mitigation", "AffixSourceDesc": "INT Chest Armor"},
        {"AffixId": 140061801, "AffixTypeDesc": "Ultimate Suffix", "AffixDesc": "<e id=136>Shadow</e> Quantity <p>+2</p>\n<p>-5</p>% additional <e id=136>Shadow</e> Damage", "AffixSourceDesc": "One-Handed Sword"},
        {"AffixId": 3502007, "AffixTypeDesc": "Level 1 Core Talent", "AffixDesc": "<ed id=talent> <p>40002100</p> </ed>", "AffixSourceDesc": "Blending Rituals"},
        {"AffixId": 40002100, "AffixTypeDesc": "Core Talents", "AffixDesc": "<e id=40002100>Ambition</e>:On hit, has a 100% chance to Gain 10 Fervor Rating", "AffixSourceDesc": "Pedigree of Gods"}
    ]}}"#;

    #[test]
    fn a_line_by_its_number() {
        let c = Catalog::parse(BY_NUMBER).unwrap();
        for (id, args, says) in [
            (1506219, &[2.0][..], &["+2 Max Fortitude Stacks"][..]),
            (1506216, &[14.0], &["+14% Critical Strike Damage Mitigation"]),
            // The last digit is its tier. The list doesn't have all of them.
            (56440321, &[20.0], &["You have a Lv. 20 Precise Cruelty."]),
            // Which number is which goes by what each can be, or else what comes after "per" is told first.
            (51440341, &[5.0, 22.0], &["+22% Aura effect when affected by 5 or more Auras"]),
            (51440351, &[3.0, 2.0], &["+2% Aura Effect per +3% Sealed Mana Compensation"]),
            (51521021, &[50.0, 1.0, 145.0], &["+50% chance to gain 1 stack(s) of Eternal Morale on defeat. Stacks up to 145 time(s)"]),
            (51521071, &[50.0, 1.0], &["+50% chance to gain 1 stack(s) of Eternal Reign upon defeating an Elite, up to 10 stacks"]),
            // Two lines in one, and better than it is in a lower tier.
            (140061800, &[2.0, 12.0], &["Shadow Quantity +2", "+12% additional Shadow Damage"]),
            (140061801, &[2.0, -5.0], &["Shadow Quantity +2", "-5% additional Shadow Damage"]),
            (251151000, &[-18.0], &["-18% additional damage dealt by Nearby enemies"]),
            (251151000, &[17.5], &["-17.5% additional damage dealt by Nearby enemies"]),
            (51435530, &[-13.0], &["-13% Attack Speed"]),
            // A talent, by its name.
            (3502007, &[], &["Ambition"]),
            // Nobody knows, or it could be either of two.
            (660005, &[110.0], &[]),
            (51432332, &[1.0], &[]),
            (1506218, &[1.0], &[]),
        ] {
            assert_eq!(c.says(id, args), says, "{id}");
        }
        // What kind of gear has such lines, for a piece that's newer than Hideout.
        assert_eq!(c.kind(&[1506219, 140061800, 1506216]), Some("INT Chest Armor"));
        assert_eq!(c.kind(&[51440341, 51432330, 660005]), None, "a legendary's name isn't a kind");
        // And read off the screen they're found with their sign.
        let read = |t: &str| c.sort_out(&[vec![t.to_string()]]).into_iter().map(|r| (r.text, r.sure)).collect::<Vec<_>>();
        assert_eq!(read("-18% additionat damage dealt by Nearby enemies"), [("-18% additional damage dealt by Nearby enemies".to_string(), true)]);
    }

    #[test]
    fn the_real_list() {
        let Ok(json) = std::fs::read_to_string("../../samples/ingame/HelpManualV2AffixData") else { return };
        let t0 = std::time::Instant::now();
        let c = Catalog::parse(&json).unwrap();
        assert!(c.len() > 5000, "{}", c.len());
        eprintln!("{} lines in {:?}", c.len(), t0.elapsed());
        let t0 = std::time::Instant::now();
        let (k, like) = c.best("+59% Spe11 Aggression Effect").unwrap();
        assert!(like > 0.85, "{k:?} {like}");
        assert_eq!(k.key, "+#% spell aggression effect");
        eprintln!("one match in {:?}", t0.elapsed());
    }
}
