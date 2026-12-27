//! An item box's text into a piece of gear.

use crate::builds::{Piece, Slot};
use crate::items::Items;
use crate::lines::{alike, plain_lines, shape, Catalog, Read};

/// A row of text off an item box: what it says, where its middle is from the top, how tall it is and where it starts,
/// all in widths of the box.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub text: String,
    pub y: f32,
    pub h: f32,
    pub x: f32,
}

/// Where a line starts, after its bullet. What every item of its kind has, like "+110 Max Life", has no bullet and starts
/// at about half of that.
const BULLET: f32 = 0.16;
const NO_BULLET: f32 = 0.11;

/// What a box said.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Seen {
    pub piece: Piece,
    pub slot: Option<Slot>,
    /// Every line matched the game's own list.
    pub sure: bool,
    /// The box starts with what every item of its kind has, so it isn't scrolled down.
    pub top: bool,
}

impl Seen {
    /// The name as the game writes it, and the kind that goes with it when the box didn't say.
    pub fn settle(&mut self, items: &Items) {
        let Some((id, (kind, slot))) = items.gear_named(&self.piece.name).and_then(|id| Some((id, items.gear(id)?))) else { return };
        // Something else that has almost that name.
        if self.slot.is_some_and(|s| s != slot) {
            return;
        }
        self.piece.name = items.name(id);
        if self.piece.kind.is_empty() {
            self.piece.kind = kind.to_string();
        }
        self.slot = Some(slot);
    }
}

/// Rows of text from an item box, top to bottom.
pub fn from_rows(rows: &[String], catalog: Option<&Catalog>) -> Seen {
    let rows = rows.iter().enumerate().map(|(i, t)| Row { text: t.clone(), y: i as f32 * 2.0, h: 1.0, x: BULLET });
    from_readings(&[rows.collect()], catalog)
}

/// One box, read in more than one way: for each line the reading that makes the most sense counts.
pub fn from_readings(readings: &[Vec<Row>], catalog: Option<&Catalog>) -> Seen {
    let rows = side_by_side(readings);
    let (mut name, mut kind, mut slot) = (String::new(), String::new(), None);
    let mut body = &rows[..];
    // On a PC the name comes first, then a row with only the level, then the kind.
    if let Some(level) = rows.iter().take(7).position(|r| r.iter().any(|t| just_the_level(&t.text))) {
        name = best_name(&rows[..level], readings.len(), catalog);
        body = &rows[level + 1..];
        if let Some((k, s)) = body.first().and_then(|r| r.iter().filter_map(|t| kind_of(&t.text, 0.6)).max_by(|a, b| a.0.total_cmp(&b.0))).map(|(_, k, s)| (k, s)) {
            (kind, slot) = (k.to_string(), s);
            body = &body[1..];
        }
    }
    // A Vorax limb has nothing that every one of its kind has.
    let top = kind.starts_with("Vorax") || is_top(body);
    // What every item of its kind has: nothing to craft there.
    let comes_with_it = |r: &Vec<Row>| {
        let mut read = r.iter().filter(|t| !t.text.is_empty()).peekable();
        read.peek().is_some() && read.all(|t| t.x < NO_BULLET && t.text.starts_with(['+', '-']) && signed(&t.text))
    };
    let body: Vec<Vec<Row>> = body.iter().filter(|r| !comes_with_it(r)).cloned().collect();
    let body: Vec<Vec<String>> = body.iter().map(|r| r.iter().map(|t| without_labels(&t.text)).collect()).collect();
    // What every item of a kind has comes before the first line with a sign: "929 Max Energy Shield".
    let first = body.iter().position(|r| r.iter().any(|t| signed(t))).unwrap_or(0);
    let mut lines: Vec<Vec<String>> = Vec::new();
    for (i, row) in body.into_iter().enumerate() {
        let low: Vec<String> = row.iter().map(|t| t.to_lowercase()).collect();
        if low.iter().all(|t| t.is_empty()) || low.iter().any(|t| heading(t)) || (i < first && row.iter().any(|t| bare_number(t))) {
            continue;
        }
        if let Some(k) = low.iter().find_map(|t| t.find("slot:").filter(|i| *i <= 4).map(|i| t[i + 5..].trim().to_string())) {
            slot = slot.or_else(|| Slot::from_name(&k).or_else(|| Slot::for_kind(&k)));
            continue;
        }
        if name.is_empty() {
            if let Some(t) = row.iter().find(|t| !t.chars().any(|c| c.is_ascii_digit()) && letters(t) >= 4) {
                name = tidy_name(t);
                continue;
            }
        }
        // The kind on a row of its own further down.
        if kind.is_empty() {
            if let Some((_, k, s)) = row.iter().filter(|t| !t.chars().any(|c| c.is_ascii_digit())).find_map(|t| kind_of(t, 0.85)) {
                (kind, slot) = (k.to_string(), slot.or(s));
                continue;
            }
        }
        lines.push(row);
    }
    let read = made_of(&lines, readings.len(), catalog);
    // A Vorax limb says what it is in its name.
    if slot.is_none() || name.to_lowercase().starts_with("vorax") {
        slot = Slot::for_kind(&name).filter(|_| kind_of(&name, 0.85).is_some()).or(slot);
    }
    if kind.is_empty() && slot.is_some() && kind_of(&name, 0.85).is_some() {
        kind = name.clone();
    }
    let sure = !read.is_empty() && read.iter().all(|r| r.sure);
    Seen { piece: Piece { name, kind, lines: read.into_iter().map(|r| r.text).collect(), ..Piece::default() }, slot, sure, top }
}

/// The piece you put in the game's crafter. On a bar above its lines are its name and "Item Level: 4|Slot: One-Handed Axe".
/// None when there's no piece in it.
pub fn from_crafter(head: &[Vec<Row>], body: &[Vec<Row>], catalog: Option<&Catalog>) -> Option<Seen> {
    let head = side_by_side(head);
    let kind_on = |r: &Vec<Row>| {
        let of = |t: &Row| {
            let low = t.text.to_lowercase();
            kind_of(low[low.find("slot")? + 4..].trim_start_matches(|c: char| !c.is_alphanumeric()), 0.6)
        };
        r.iter().filter_map(of).max_by(|a, b| a.0.total_cmp(&b.0))
    };
    let (at, (_, kind, slot)) = head.iter().enumerate().find_map(|(i, r)| Some((i, kind_on(r)?)))?;
    let rows: Vec<Vec<String>> = side_by_side(body).iter().map(|r| r.iter().map(|t| without_labels(&t.text)).collect()).collect();
    let lines: Vec<Vec<String>> = rows.into_iter().filter(|r: &Vec<String>| !r.iter().any(|t| heading(&t.to_lowercase())) && !r.iter().all(String::is_empty)).collect();
    let read = made_of(&lines, body.len(), catalog);
    let (name, sure) = (best_name(&head[..at], head.first().map_or(0, Vec::len), catalog), read.iter().all(|r| r.sure));
    Some(Seen { piece: Piece { name, kind: kind.to_string(), lines: read.into_iter().map(|r| r.text).collect(), ..Piece::default() }, slot: Some(slot?), sure, top: true })
}

/// Rows of text, each with what every reading made of it, into the lines of a piece.
fn made_of(rows: &[Vec<String>], readings: usize, catalog: Option<&Catalog>) -> Vec<Read> {
    let Some(list) = catalog else {
        // The reading that says most.
        let one = |n: usize| plain_lines(&rows.iter().filter_map(|r| r.get(n).filter(|t| !t.is_empty()).cloned()).collect::<Vec<_>>());
        return (0..readings).map(one).rev().max_by_key(|l| l.len()).unwrap_or_default();
    };
    list.sort_out(rows)
}

/// Whether the rows below the name are those of a box that isn't scrolled down.
fn is_top(rows: &[Vec<Row>]) -> bool {
    let low = |t: &Row| t.text.trim().to_lowercase();
    let any = |r: &[Row], f: &dyn Fn(&str) -> bool| r.iter().any(|t| f(&low(t)));
    // The box next to the crafter doesn't scroll.
    if rows.iter().any(|r| any(r, &|t| t.contains("item level") || (t.contains("fix (") && t.contains('/')))) {
        return true;
    }
    // What every item of its kind has starts further to the left than the lines with a bullet. A stroke in front of a line
    // can be read as a dash, so the reading that has it furthest to the right counts.
    let x = |r: &[Row]| r.iter().map(|t| if has_bullet(&t.text) { BULLET } else { t.x }).fold(0.0, f32::max);
    // What the picture next to it was read as is far to the right.
    let first = rows.iter().find(|r| x(r) < 0.45 && !any(r, &heading) && !any(r, &|t| kind_of(t, 0.6).is_some()));
    first.is_some_and(|r| x(r) < NO_BULLET)
}

/// Whether the bullet in front of a line was read as something too: "\u{2022} +207 Max Life" or "ee +20% Block Ratio".
fn has_bullet(row: &str) -> bool {
    let Some((first, rest)) = row.trim_start().split_once(' ') else { return false };
    let odd = |c: char| !c.is_alphanumeric() && !matches!(c, '+' | '-' | '\u{2013}' | '\u{2014}' | '_' | '|');
    first.chars().count() <= 2 && (first.chars().all(odd) || first.chars().all(char::is_alphabetic) && rest.starts_with(['+', '-']))
}

/// The rows of a box, each with what every reading made of it. One that missed a row has nothing there.
fn side_by_side(readings: &[Vec<Row>]) -> Vec<Vec<Row>> {
    // Bits of the pictures on a box are read as a letter or two.
    let all = readings.iter().enumerate().flat_map(|(n, r)| r.iter().filter(|r| r.text.chars().filter(|c| c.is_alphanumeric()).count() >= 2).map(move |r| (n, r)));
    let mut all: Vec<(usize, &Row)> = all.collect();
    all.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    let mut heights: Vec<f32> = all.iter().map(|(_, r)| r.h).collect();
    heights.sort_by(f32::total_cmp);
    let close = heights.get(heights.len() / 2).copied().unwrap_or_default() * 0.55;
    let mut rows: Vec<Vec<Row>> = Vec::new();
    let mut at = f32::NEG_INFINITY;
    for (n, r) in all {
        if r.y - at > close {
            rows.push(vec![Row::default(); readings.len()]);
            at = r.y;
        }
        let Some(here) = rows.last_mut().map(|row| &mut row[n]) else { continue };
        if here.text.is_empty() {
            *here = r.clone();
        } else {
            // Two parts of one row.
            let (a, b) = if r.x < here.x { (r.text.clone(), here.text.clone()) } else { (here.text.clone(), r.text.clone()) };
            *here = Row { text: format!("{a} {b}"), x: here.x.min(r.x), ..here.clone() };
        }
    }
    rows
}

fn letters(t: &str) -> usize {
    t.chars().filter(|c| c.is_alphabetic()).count()
}

/// "Lv.100", and nothing else but the odd bits text reading makes of the picture next to it.
fn just_the_level(row: &str) -> bool {
    let low = row.to_lowercase();
    let mut words = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let first = words.next().unwrap_or_default();
    let Some(number) = ["lv", "iv", "1v", "tv", "cv"].iter().find_map(|l| first.strip_prefix(l)) else { return false };
    let number = if number.is_empty() { words.next().unwrap_or_default() } else { number };
    // "Lv.100" also comes out as "Lv.IOO" and "LvÆOO".
    (1..=3).contains(&number.chars().count()) && number.chars().all(|c| c.is_ascii_digit() || "oil\u{e6}\u{e4}".contains(c)) && words.all(|w| w.chars().count() <= 3)
}

/// "929 Max Energy Shield", but not "30% of damage...".
fn bare_number(row: &str) -> bool {
    let after = row.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ',')).trim_start();
    row.starts_with(|c: char| c.is_ascii_digit()) && !after.starts_with('%')
}

/// The name of an item, going by every reading of the rows above its level.
fn best_name(rows: &[Vec<Row>], readings: usize, catalog: Option<&Catalog>) -> String {
    // A row that starts far to the right is something its picture was read as.
    let names = (0..readings).map(|n| name_above(&rows.iter().filter_map(|r| r.get(n).filter(|r| r.x < 0.45).map(|r| r.text.clone())).collect::<Vec<_>>()));
    let names: Vec<String> = names.filter(|n| !n.is_empty()).collect();
    if let Some((_, known)) = names.iter().filter_map(|n| catalog?.legendary(n)).max_by(|a, b| a.0.total_cmp(&b.0)) {
        return known;
    }
    // The one most like the others.
    let like = |n: &String| names.iter().map(|o| alike(n, o)).sum::<f64>();
    names.iter().rev().max_by(|a, b| like(a).total_cmp(&like(b))).cloned().unwrap_or_default()
}

/// The name, on one row or more, without its rarity at the end: "Long Night Sorcerer's" and "Mask- Priceless".
fn name_above(rows: &[String]) -> String {
    const DASHES: [char; 3] = ['-', '\u{2013}', '\u{2014}'];
    let buttons = ["price check", "equipped", "compare"];
    // A row can end in the dash before the rarity.
    let clean = |r: &String| r.trim_start_matches(|c: char| !c.is_alphanumeric()).trim_end_matches(|c: char| !c.is_alphanumeric() && c != '\'' && !DASHES.contains(&c)).to_string();
    let rows: Vec<String> = rows.iter().map(clean).filter(|r| letters(r) >= 3 && !buttons.iter().any(|b| alike(&r.to_lowercase(), b) >= 0.75)).collect();
    // The rows right above the level.
    let name = rows[rows.len().saturating_sub(3)..].join(" ");
    let end = name.rfind(DASHES).filter(|i| {
        let apart = name[..*i].ends_with(' ') || name[*i..].trim_start_matches(DASHES).starts_with(' ');
        let mut words = name[*i..].trim_start_matches(|c| DASHES.contains(&c) || c == ' ').split_whitespace();
        let rarity = words.next().is_some_and(|w| w.chars().count() >= 4 && w.starts_with(|c: char| c.is_uppercase()));
        // Behind it is only what the picture next to it was read as.
        apart && rarity && words.count() <= 2
    });
    tidy_name(end.map_or(name.as_str(), |i| &name[..i]))
}

/// Where in a row the "+" or "-" of a line like "+5% Max Life" is, whatever the bullet in front of it was read as.
fn sign(row: &str) -> Option<usize> {
    row.char_indices().take(5).find(|(i, c)| *c == '+' && row[i + 1..].trim_start().starts_with(|c: char| c.is_ascii_digit())).map(|(i, _)| i)
}

fn signed(row: &str) -> bool {
    sign(row).is_some()
}

/// Without what a number could have been: "+13(12-13)% Physical Damage" is 13.
fn own_numbers(row: &str) -> String {
    let mut out = String::with_capacity(row.len());
    let mut rest = row;
    while let Some(i) = rest.find('(') {
        let (before, from) = rest.split_at(i);
        out.push_str(before);
        let range = from.find(')').map(|end| &from[1..end]).filter(|r| {
            let far = |c: char| matches!(c, '-' | '\u{2013}' | '~');
            let only_numbers = r.chars().all(|c| c.is_ascii_digit() || far(c) || matches!(c, '+' | '.' | ',' | ' '));
            only_numbers && r.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '+') && r.char_indices().any(|(i, c)| i > 0 && far(c))
        });
        match range.filter(|_| out.trim_end().ends_with(|c: char| c.is_ascii_digit())) {
            Some(r) => {
                out.truncate(out.trim_end().len());
                rest = &from[r.len() + 2..];
            }
            None => {
                out.push('(');
                rest = &from[1..];
            }
        }
    }
    out + rest
}

/// Without the tier and the "Basic:" in front of a line, and with only its own numbers.
fn without_labels(row: &str) -> String {
    let row = &own_numbers(row);
    // The tier is a small badge that rarely reads right, so whatever is in front of the label goes with it.
    let low = row.to_lowercase();
    for label in ["basic:", "advanced:", "ultimate:", "basic :", "advanced :", "ultimate :"] {
        if let Some(i) = low.find(label).filter(|i| *i <= 10 && low.len() == row.len()) {
            return without_labels(&row[i + label.len()..]);
        }
    }
    let row = row.trim();
    // A minus is read as a bullet now and then. A real bullet doesn't touch the number.
    let minus = row.char_indices().take(4).find(|(i, c)| *c == '\u{2022}' && row[i + c.len_utf8()..].starts_with(|c: char| c.is_ascii_digit()));
    if let Some((i, c)) = minus {
        return format!("-{}", &row[i + c.len_utf8()..]);
    }
    let mut t = row.trim_start_matches(['\u{2022}', '*', '\u{25C6}', '|', '.', '\'']).trim_start();
    // The bullet is a small red diamond, and reads as anything: a circle, an o, an @.
    if let Some(i) = sign(t).filter(|i| t[..*i].chars().all(|c| !c.is_ascii_digit())) {
        t = &t[i..];
    }
    loop {
        let word = t.split_whitespace().next().unwrap_or_default();
        let w = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        // T1, or how it gets misread: 71, Ti, Tl, T].
        let tier = w.len() == 2 && (w.starts_with('t') || w.starts_with('7') || w.starts_with('n')) && w[1..].starts_with(|c: char| c.is_ascii_digit() || "ilo".contains(c)) || (w == "t" && word.len() <= 3);
        // Or the bullet again, in front of a line without a sign.
        let bullet = matches!(word, "O" | "o" | "0" | "\u{2014}" | "\u{2022}" | "U" | "+");
        if (tier || bullet) && t.len() > word.len() && !word.contains('%') && (bullet || !word.starts_with(['+', '-'])) {
            t = t[word.len()..].trim_start();
            continue;
        }
        if let Some((label, rest)) = t.split_once(':') {
            let l = label.trim().to_lowercase();
            if ["basic", "advanced", "ultimate", "base", "corrosion", "corrosion base", "legendary", "intermediate"].iter().any(|k| alike(&l, k) >= 0.8) {
                t = rest.trim_start();
                continue;
            }
        }
        return t.trim_end_matches(['|', '_']).trim().to_string();
    }
}

fn heading(low: &str) -> bool {
    let starts = ["pre-fix (", "prefix (", "suffix (", "item level", "require", "empty affix", "level requirement", "equipped", "energy:", "trade", "sell", "price", "lv. req", "base affix", "implicit", "corroded", "graftable"];
    // A letter or two of the picture next to it may come first.
    // "Energy 61" is what it needs, "Energy Shield" is a line.
    let needs = low.find("energy").filter(|i| *i <= 3).is_some_and(|i| low[i + 6..].chars().all(|c| c.is_ascii_digit() || c == ' ') && low.chars().any(|c| c.is_ascii_digit()));
    needs || starts.iter().any(|s| low.find(s).is_some_and(|i| i <= 3)) || (low.contains("fix (") && low.contains('/'))
}

/// The kinds of gear, as the game writes them.
const KINDS: [&str; 42] = [
    "STR Helmet", "DEX Helmet", "INT Helmet", "STR Chest Armor", "DEX Chest Armor", "INT Chest Armor", "STR Gloves", "DEX Gloves", "INT Gloves", "STR Boots", "DEX Boots", "INT Boots", "STR Shield", "DEX Shield", "INT Shield",
    "Belt", "Necklace", "Ring", "Spirit Ring", "Claw", "Dagger", "One-Handed Sword", "One-Handed Hammer", "One-Handed Axe", "Two-Handed Sword", "Two-Handed Hammer", "Two-Handed Axe", "Wand", "Rod", "Scepter", "Cane", "Pistol",
    "Bow", "Crossbow", "Musket", "Fire Cannon", "Cudgel", "Tin Staff", "Vorax Limb", "Vorax Aberrant Limb", "Vorax Gear", "Sickle",
];

/// A kind of gear by its whole name.
pub fn kind_named(name: &str) -> Option<&'static str> {
    KINDS.iter().find(|k| **k == name).copied()
}

/// The kind of item a row says it is, like "INT Helmet(Helmet)" or "One-Handed Sword(One-Ha...", how much it's like that,
/// and where it goes.
fn kind_of(row: &str, enough: f64) -> Option<(f64, &'static str, Option<Slot>)> {
    let low = row.trim().to_lowercase();
    // Behind it is where it's worn. The bracket in between may be read as a letter.
    let (exact, group) = low.split_once(['(', '{', '[']).map_or((low.as_str(), ""), |(a, b)| (a.trim(), b));
    let like = |k: &str| {
        let k = k.to_lowercase();
        let n = k.chars().count();
        let start = |n: usize| exact.chars().take(n).collect::<String>();
        // A limb goes on with which one it is.
        let whole = if k.starts_with("vorax") || group.is_empty() && exact.chars().count() > n + 2 { alike(&start(n), &k) } else { alike(exact, &k) };
        // On a row of its own it can't be a word of something longer.
        if enough > 0.8 && !k.starts_with("vorax") && exact.split_whitespace().count() > 4 { 0.0 } else { whole }
    };
    let (much, kind) = KINDS.iter().map(|k| (like(k), *k)).max_by(|a, b| a.0.total_cmp(&b.0))?;
    let worn = || {
        [("neck", Slot::Amulet), ("waist", Slot::Belt), ("feet", Slot::Boots), ("finger", Slot::Ring1), ("helm", Slot::Helmet), ("head", Slot::Helmet), ("chest", Slot::Chest), ("shield", Slot::OffHand)]
            .into_iter()
            .find(|(w, _)| group.contains(w))
            .map(|(_, s)| s)
            .or_else(|| if group.starts_with("hands") { Some(Slot::Gloves) } else { None })
    };
    let slot = if kind.starts_with("Vorax") { Slot::for_kind(&low).or_else(worn) } else { Slot::for_kind(kind) };
    (much >= enough).then_some((much, kind, slot))
}

fn tidy_name(name: &str) -> String {
    name.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'' && c != ')').to_string()
}

/// Whether two looks were at the same piece, going by its name and kind.
pub fn alike_pieces(a: &Piece, b: &Piece) -> bool {
    a.kind == b.kind && alike(&a.name.to_lowercase(), &b.name.to_lowercase()) >= 0.8
}

/// What a look at a piece is to one from before: its box is cut off when it's long, and scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Again {
    /// The same lines, or most of them.
    Same,
    /// Further down or up in the same box.
    Further,
    /// Another piece, or this one after a change.
    Other,
}

pub fn again(before: &Piece, now: &Piece) -> Again {
    if !alike_pieces(before, now) {
        return Again::Other;
    }
    let shared = now.lines.iter().filter(|l| before.lines.contains(l)).count();
    let place = |of: Option<&String>, all: &[String]| of.and_then(|l| all.iter().position(|a| a == l));
    match (place(now.lines.first(), &before.lines), place(before.lines.first(), &now.lines)) {
        (Some(0), _) if shared * 2 > now.lines.len().min(before.lines.len()) => Again::Same,
        (Some(0), _) => Again::Other,
        (Some(_), _) | (_, Some(1..)) => Again::Further,
        _ if shared * 2 >= now.lines.len().min(before.lines.len()) && shared > 0 => Again::Same,
        _ => Again::Other,
    }
}

/// The lines of a piece from two looks at it, in the order they have in its box. Between two lines both looks have, the
/// later look is right.
pub fn together(before: &[String], now: &[String]) -> Vec<String> {
    let key = |l: &String| shape(l).key;
    let (a, b): (Vec<String>, Vec<String>) = (before.iter().map(key).collect(), now.iter().map(key).collect());
    // How much two lines are the same one: a number can be misread, but the same numbers say more.
    let same = |i: usize, j: usize| if before[i] == now[j] { 10 } else { 3 * u32::from(a[i] == b[j]) };
    // The lines they share, in order.
    let w = b.len() + 1;
    let mut most = vec![0u32; (a.len() + 1) * w];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            let both = Some(same(i, j)).filter(|s| *s > 0).map_or(0, |s| s + most[(i + 1) * w + j + 1]);
            most[i * w + j] = both.max(most[(i + 1) * w + j]).max(most[i * w + j + 1]);
        }
    }
    let mut shared = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let here = most[i * w + j];
        if same(i, j) > 0 && here == same(i, j) + most[(i + 1) * w + j + 1] {
            shared.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if here == most[(i + 1) * w + j] {
            i += 1;
        } else {
            j += 1;
        }
    }
    let mut out: Vec<String> = Vec::new();
    // A line that was cut off half way is the start of a whole one.
    let mut put = |l: &String| {
        if let Some(last) = out.last_mut() {
            let (old, new) = (shape(last), shape(l));
            if old.values.iter().zip(&new.values).all(|(x, y)| x == y) {
                if new.key.starts_with(&old.key) {
                    *last = l.clone();
                    return;
                }
                if old.key.starts_with(&new.key) {
                    return;
                }
            }
        }
        out.push(l.clone());
    };
    let (first, last) = (shared.first().copied(), shared.last().copied());
    before[..first.map_or(a.len(), |f| f.0)].iter().chain(&now[..first.map_or(0, |f| f.1)]).for_each(&mut put);
    for (n, (i, j)) in shared.iter().enumerate() {
        // The later look, unless it couldn't read a number.
        put(if now[*j].contains('(') && !before[*i].contains('(') { &before[*i] } else { &now[*j] });
        if let Some((_, next)) = shared.get(n + 1) {
            now[j + 1..*next].iter().for_each(&mut put);
        }
    }
    before[last.map_or(a.len(), |l| l.0 + 1)..].iter().chain(&now[last.map_or(0, |l| l.1 + 1)..]).for_each(&mut put);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_box_without_the_games_list() {
        let s = from_rows(&rows(&["Vorax Limb: Neck", "Item Level: 90", "Slot: Vorax Gear", "Pre-fix (3/3)", "T1 Basic:+32% Evasion", "71 Basic: +289 Max Energy Shield", "Suffix (1/3)", "T1 Basic:+23% Fire Resistance", "Empty affix"]), None);
        assert_eq!(s.piece.name, "Vorax Limb: Neck");
        assert_eq!(s.slot, Some(Slot::Amulet));
        assert_eq!(s.piece.lines, ["+32% Evasion", "+289 Max Energy Shield", "+23% Fire Resistance"]);
        assert!(!s.sure);
    }

    #[test]
    fn labels_come_off_and_numbers_stay() {
        for (a, b) in [
            ("T1 Basic:+32% Evasion", "+32% Evasion"),
            ("Ti Advanced: +28% Sealed Mana", "+28% Sealed Mana"),
            ("+71 Max Life", "+71 Max Life"),
            ("Two-Handed Axe", "Two-Handed Axe"),
            ("Adds 4 - 6 Fire Damage", "Adds 4 - 6 Fire Damage"),
            ("[Gale] 60% of it", "[Gale] 60% of it"),
            ("(55H Basic:+289 Max Energy Shield", "+289 Max Energy Shield"),
            ("\u{2014}\" Advanced:+28% Sealed Mana", "+28% Sealed Mana"),
            // The bullet, read as another plus or an O, and a minus read as a bullet.
            ("+ +244 MaxLife", "+244 MaxLife"),
            ("O +20% Block Ratio", "+20% Block Ratio"),
            ("O Solar Ring", "Solar Ring"),
            ("O \u{2022}20% Attack Critical Strike", "-20% Attack Critical Strike"),
            ("\u{2022} +195 Max Life", "+195 Max Life"),
            // A piece you clicked in your bag says what each number could have been too.
            ("T9 +13(12-13)% Physical Damage", "+13% Physical Damage"),
            ("+34 (30-36)% Lightning Resistance", "+34% Lightning Resistance"),
            ("T3 Adds 4(3-5) - 8(7-9) Fire Damage", "Adds 4 - 8 Fire Damage"),
            ("T1 -18(-20--16)% Attack Speed", "-18% Attack Speed"),
            ("+0.5(0.4\u{2013}0.6)% Life Regain", "+0.5% Life Regain"),
            ("+(12-13)% Physical Damage", "+(12-13)% Physical Damage"),
            ("+50% chance to gain 1 stack(s)", "+50% chance to gain 1 stack(s)"),
            ("of it. Stacks up to 10 (5) times", "of it. Stacks up to 10 (5) times"),
        ] {
            assert_eq!(without_labels(a), b, "{a}");
        }
    }

    /// What the game shows on a PC.
    const HELMET: [&str; 15] = [
        "Long Night Sorcerer's", "Mask- Priceless", "Lv.100", "INT Helmet(Helmet)", "Require lv 82", "Energy 61", "929 Max Energy Shield", "+5% Max Elemental Resistance", "+24% Sealed Mana", "Compensation",
        "+385 gear Energy Shield", "+75% gear Energy Shield", "+11 Support Skill Level", "+30% Fire Resistance", "+34% Lightning Resistance",
    ];

    #[test]
    fn the_box_of_the_game_on_a_pc() {
        let s = from_rows(&rows(&HELMET), None);
        assert_eq!((s.piece.name.as_str(), s.piece.kind.as_str(), s.slot), ("Long Night Sorcerer's Mask", "INT Helmet", Some(Slot::Helmet)));
        assert!(!s.piece.lines.iter().any(|l| l.contains("929") || l.contains("Lv") || l.contains("Energy 61") || l.contains("82")), "{:?}", s.piece.lines);
        assert_eq!(s.piece.lines[0], "+5% Max Elemental Resistance");
        // The little pictures and buttons around it read as odd bits.
        let mut messy = vec!["Price Check".to_string(), "\u{2606}".into()];
        messy.extend(HELMET.iter().map(|r| if r.starts_with('+') { format!("\u{25C6} {r}") } else { r.to_string() }));
        let m = from_rows(&messy, None);
        assert_eq!((m.piece.name, m.slot, m.piece.lines), (s.piece.name, s.slot, s.piece.lines));
        // Other kinds, and a name that isn't on two rows.
        for (kind, slot) in [("Claw(One-Handed Weapon)", Slot::Weapon), ("DEX Boots (Feet)", Slot::Boots), ("Necklace(Neck)", Slot::Amulet), ("STR Chest Armor(Chest)", Slot::Chest), ("STR Gloves(Hands)", Slot::Gloves), ("Ring(Finger)", Slot::Ring1)] {
            let s = from_rows(&rows(&["Silence Piercing Claw - Legendary", "Lv. 86", kind, "Require lv 58", "+93 Strength"]), None);
            assert_eq!((s.piece.name.as_str(), s.slot, s.piece.lines.len()), ("Silence Piercing Claw", Some(slot), 1), "{kind}");
        }
    }

    #[test]
    fn the_same_box_the_way_it_really_reads() {
        // Both were read off one real picture, once in gray and once from the green only.
        let gray = [
            "Long Night Sorcerer's", "Mask- Priceless \u{2018}ay", "Lv.100 ev ~e", "INT Helmet(Helmet)", "Require lv 82", "Energy 61", "929 Max Energy Shield", "\u{AE} +5% Max Elemental Resistance", "\u{AE} +24% Sealed Mana", "Compensation",
            "\u{A9} +385 gear Energy Shield", "\u{A9} +75% gear Energy Shield", "\u{A9} +11 Support Skill Level", "\u{AE} +30% Fire Resistance", "\u{AE} +34% Lightning Resistance",
        ];
        let green = [
            "Long Night Sorcerer's |", "-Mask- Priceless \u{2018}Sap |", "Lv.100 Pg ~e", "INT Helmet(Helmet) |", "_ Require lv 82 |", "Energy 61 |", "929 Max Energy Shield", "+5% Max Elemental Resistance", "+24% Sealed Mana", "Compensation",
            "+385 gear Energy Shield", "+75% gear Energy Shield", "+11 Support Skill Level", "+30% Fire Resistance", "+34% Lightning Resistance",
        ];
        let want = from_rows(&rows(&HELMET), None);
        for way in [gray, green] {
            let s = from_rows(&rows(&way), None);
            assert_eq!((s.piece.name.as_str(), s.piece.kind.as_str(), s.slot), ("Long Night Sorcerer's Mask", "INT Helmet", Some(Slot::Helmet)));
            assert_eq!(s.piece.lines, want.piece.lines);
        }
    }

    #[test]
    fn what_every_ring_or_belt_has_is_not_one_of_its_lines_either() {
        // It has a sign like the others, but no bullet, and starts further to the left.
        let row = |(i, (x, t)): (usize, &(f32, &str))| Row { text: t.to_string(), y: i as f32 * 0.1, h: 0.05, x: *x };
        let of = |rows: &[(f32, &str)]| rows.iter().enumerate().map(row).collect::<Vec<_>>();
        let top = [(0.04, "Eternity"), (0.07, "Lv.80"), (0.07, "Belt(Waist)"), (0.07, "Require lv 66"), (0.075, "Corroded")];
        let a = of(&[&top[..], &[(0.071, "+110 Max Life"), (0.16, "+195 Max Life")]].concat());
        // The bullet was read as something here.
        let b = of(&[&top[..], &[(0.071, "+110 Max Life"), (0.075, "\u{2022} +195 Max Life")]].concat());
        assert_eq!(from_readings(&[a.clone(), b.clone()], None).piece.lines, ["+195 Max Life"]);
        assert_eq!(from_readings(&[b], None).piece.lines, ["+195 Max Life"]);
        assert!(from_readings(&[a], None).top);
    }

    /// The crafter has the piece you put in left of its middle: its name and kind on a coloured bar, and its lines below.
    #[test]
    fn the_piece_in_the_crafter() {
        let of = |rows: &[&str]| rows.iter().enumerate().map(|(i, t)| Row { text: t.to_string(), y: i as f32 * 0.1, h: 0.05, x: 0.18 }).collect::<Vec<_>>();
        let list = Catalog::parse(r#"{ "1": { "AffixsData": [
            { "AffixDesc": "<p>+(12-13)</p>% Physical Damage" }, { "AffixDesc": "<p>+(140-154)</p>% Gear Physical Damage" },
            { "AffixDesc": "<p>+(50-62)</p>% Attack Critical Strike Rating for this gear" } ] } }"#).unwrap();
        let axe = from_crafter(&[of(&["Twisted Copper Axe", "Item Level: 4|Slot: One-Handed Axe"])], &[of(&["Pre-fix (0/2)", "Empty affix", "Empty affix", "Suffix (1/2)", "Empty affix", "T9 +13% Physical Damage"])], Some(&list)).unwrap();
        assert_eq!((axe.piece.name.as_str(), axe.piece.kind.as_str(), axe.slot), ("Twisted Copper Axe", "One-Handed Axe", Some(Slot::Weapon)));
        assert_eq!(axe.piece.lines, ["+13% Physical Damage"]);
        // A better one, with a long line on two rows, and the bar between the two read as a letter.
        let heads = [of(&["Shadowless Swordsman's Blade", "Item Level: 86lSlot: One-Handed Sword"]), of(&["Shadowless Swordsmans Blade", "Item Level: 86"])];
        let sword = from_crafter(&heads, &[of(&["Pre-fix (1/3)", "T1 +150% Gear Physical Damage", "Empty affix", "Empty affix", "Suffix (1/3)", "T2 +55% Attack Critical Strike", "Rating for this gear"])], Some(&list)).unwrap();
        assert_eq!((sword.piece.kind.as_str(), sword.slot), ("One-Handed Sword", Some(Slot::Weapon)));
        assert_eq!(sword.piece.lines, ["+150% Gear Physical Damage", "+55% Attack Critical Strike Rating for this gear"]);
        // Nothing on it yet is a piece too, and an empty crafter isn't one.
        let hood = from_crafter(&[of(&["Rogue's Hood", "Item Level: 2|Slot: DEX Helmet"])], &[of(&["Pre-fix (0/2)", "Empty affix", "Suffix (0/2)", "Empty affix"])], Some(&list)).unwrap();
        assert_eq!((hood.slot, hood.piece.lines.len()), (Some(Slot::Helmet), 0));
        assert!(from_crafter(&[of(&["Re-roll affixes on Gear"])], &[of(&[])], Some(&list)).is_none());
        assert!(from_crafter(&[vec![]], &[vec![]], None).is_none());
        // Without the game's list its lines are taken as they are.
        let plain = from_crafter(&[of(&["Rogue's Hood", "Item Level: 2|Slot: DEX Helmet"])], &[of(&["Pre-fix (1/2)", "T9 +54 Max Life", "Empty affix", "Suffix (0/2)"])], None).unwrap();
        assert_eq!(plain.piece.lines, ["+54 Max Life"]);
    }

    #[test]
    fn what_every_item_of_a_kind_has_is_not_one_of_its_lines() {
        let list = |first: &[&str]| from_rows(&rows(&[first, &["+38% Critical Strike Damage", "+20% Attack Speed"]].concat()), None).piece.lines;
        for base in ["929 Max Energy Shield", "53 - 71 Physical Damage", "1.5 Attack Speed", "1150Physical DPS"] {
            assert_eq!(list(&[base]), ["+38% Critical Strike Damage", "+20% Attack Speed"], "{base}");
        }
        // These start with a number too.
        assert_eq!(list(&["30% of damage is taken from Mana before life"]).len(), 3);
    }

    /// Rows of a box, `at` its place from the top.
    fn read(t: &[(f32, &str)]) -> Vec<Row> {
        t.iter().map(|(y, t)| Row { text: t.to_string(), y: *y, h: 0.06, x: BULLET }).collect()
    }

    #[test]
    fn two_readings_of_one_box() {
        let whole: Vec<(f32, &str)> = HELMET.iter().enumerate().map(|(i, r)| (0.1 * i as f32, *r)).collect();
        let want = from_rows(&rows(&HELMET), None);
        // The colours of the name got in the way, and the places are a hair different.
        let top_gone: Vec<(f32, &str)> = [(0.21, "sll"), (0.31, "delmet) \u{2014}"), (0.42, "2 Iv 82"), (0.51, "~ Energy 61")].into_iter().chain(whole[6..].iter().map(|(y, t)| (y + 0.01, *t))).collect();
        for two in [[read(&whole), read(&top_gone)], [read(&top_gone), read(&whole)]] {
            assert_eq!(from_readings(&two, None), want);
        }
        assert_eq!(from_readings(&[read(&whole), Vec::new()], None), want);
        assert_eq!(from_readings(&[Vec::new(), Vec::new()], None), Seen::default());
    }

    #[test]
    fn a_kind_that_was_misread() {
        for (said, kind, slot) in [
            ("One Handed SwordtOne Ho...", "One-Handed Sword", Slot::Weapon),
            ("Ore Hanced SworC(Ore Ham", "One-Handed Sword", Slot::Weapon),
            ("Necktace(Neck)", "Necklace", Slot::Amulet),
            ("Belt(tnaist)", "Belt", Slot::Belt),
            ("INT Helmet(HeImet)", "INT Helmet", Slot::Helmet),
            ("Vorax Gear(Chest)", "Vorax Gear", Slot::Chest),
            ("STR Shield(Shield)", "STR Shield", Slot::OffHand),
        ] {
            let s = from_rows(&rows(&["Some Name", "Lv.90", said, "Require lv 58", "+93 Strength"]), None);
            assert_eq!((s.piece.kind.as_str(), s.slot, s.piece.lines.len()), (kind, Some(slot), 1), "{said}");
        }
        // The kind of something else isn't one of ours.
        assert_eq!(from_rows(&rows(&["Berserking Blade", "Lv.20", "Attack Skill", "Mana Cost 8", "+93% damage"]), None).slot, None);
    }

    #[test]
    fn kinds_and_names() {
        let s = from_rows(&rows(&["Boom Gloves", "STR Gloves", "Require Level 58", "+212 Max Life"]), None);
        assert_eq!((s.piece.name.as_str(), s.piece.kind.as_str(), s.slot), ("Boom Gloves", "STR Gloves", Some(Slot::Gloves)));
        assert_eq!(from_rows(&[], None), Seen::default());
        // On three rows.
        let s = from_rows(&rows(&["Shadowless", "Swordsman's Blade-", "Priceless", "Lv.100", "One-Handed Sword(One-Ha...", "+4 to Attack Skill Level"]), None);
        assert_eq!((s.piece.name.as_str(), s.slot), ("Shadowless Swordsman's Blade", Some(Slot::Weapon)));
    }

    #[test]
    fn a_name_read_wrong_is_put_right() {
        let items = Items::built_in();
        let settled = |name: &str, kind: &str, slot: Option<Slot>| {
            let mut s = Seen { piece: Piece { kind: kind.into(), ..piece(name, &["+1 Life"]) }, slot, ..Seen::default() };
            s.settle(&items);
            (s.piece.name, s.piece.kind, s.slot)
        };
        assert_eq!(settled("Long Night Sokcerer's Mask", "INT Helmet", Some(Slot::Helmet)), ("Long Night Sorcerer's Mask".into(), "INT Helmet".into(), Some(Slot::Helmet)));
        assert_eq!(settled("Long Night Sorcerers Robe", "", None), ("Long Night Sorcerer's Robe".into(), "INT Chest Armor".into(), Some(Slot::Chest)), "the kind couldn't be read");
        assert_eq!(settled("Broken Sun Ring", "Necklace", Some(Slot::Amulet)), ("Broken Sun Ring".into(), "Necklace".into(), Some(Slot::Amulet)));
        assert_eq!(settled("Long Night Sorcerer's Robe", "INT Boots", Some(Slot::Boots)).0, "Long Night Sorcerer's Robe", "something new that looks like it stays as it is");
        assert_eq!(settled("New Season's Mask", "INT Helmet", Some(Slot::Helmet)).0, "New Season's Mask");
    }

    #[test]
    fn odd_bits_around_the_top_of_a_box() {
        let row = |(i, (x, t)): (usize, &(f32, &str))| Row { text: t.to_string(), y: i as f32 * 0.1, h: 0.05, x: *x };
        let seen = |rows: &[(f32, &str)]| from_readings(&[rows.iter().enumerate().map(row).collect()], None);
        // The picture of the item, read as letters, sits between the level and the kind.
        let s = seen(&[(0.04, "Long Night Mask"), (0.07, "Lv.100"), (0.7, "eX fre"), (0.07, "INT Helmet(Helmet)"), (0.07, "~ Require lv 82"), (0.075, "929 Max Energy Shield"), (0.16, "+5% Max Elemental Resistance")]);
        assert_eq!((s.piece.kind.as_str(), s.slot, s.top), ("INT Helmet", Some(Slot::Helmet), true));
        let s = seen(&[(0.04, "Long Night Mask"), (0.07, "Lv.100"), (0.7, "eX fre"), (0.07, "INT Helmet(Helmet)"), (0.07, "~ Require lv 82"), (0.16, "+5% Max Elemental Resistance"), (0.16, "+3% Max Life")]);
        assert!(!s.top);
        // The box next to the crafter says more, and shows all of it.
        let s = seen(&[(0.04, "Vorax Limb: Neck"), (0.04, "Item Level: 90"), (0.12, "Slot: Vorax Gear"), (0.14, "Pre-fix (3/3)"), (0.14, "Basic:+32% Evasion")]);
        assert!(s.top);
    }

    fn piece(name: &str, lines: &[&str]) -> Piece {
        Piece { name: name.into(), kind: "One-Handed Sword".into(), lines: lines.iter().map(|l| l.to_string()).collect(), ..Piece::default() }
    }

    #[test]
    fn a_long_box_in_more_than_one_look() {
        let top = piece("Shadowless Swordsman's Blade", &["+6% Penetration", "+8% Life Regain", "+80% Gear Physical Damage", "-20% Attack Critical Strike Rating for this gear", "+4 to Attack Skill Level"]);
        let middle = piece("Shadowless Swordsman's Blade", &["+80% Gear Physical Damage", "-20% Attack Critical Strike Rating for this gear", "+4 to Attack Skill Level", "+124% Melee Damage", "+130% Gear Physical Damage", "Shadow Quantity +2"]);
        let end = piece("Shadowless Swordsmans Blade", &["+124% Melee Damage", "+130% Gear Physical Damage", "Shadow Quantity +2", "+14% additional Shadow Damage", "+39% gear Attack Speed"]);
        let whole = ["+6% Penetration", "+8% Life Regain", "+80% Gear Physical Damage", "-20% Attack Critical Strike Rating for this gear", "+4 to Attack Skill Level", "+124% Melee Damage", "+130% Gear Physical Damage", "Shadow Quantity +2", "+14% additional Shadow Damage", "+39% gear Attack Speed"];
        assert_eq!((again(&top, &middle), again(&middle, &end), again(&middle, &top)), (Again::Further, Again::Further, Again::Further));
        assert_eq!(together(&together(&top.lines, &middle.lines), &end.lines), whole);
        assert_eq!(together(&end.lines, &together(&middle.lines, &top.lines)), whole, "from the bottom up");
        assert_eq!(together(&whole.map(String::from), &middle.lines), whole, "nothing new");
        // The last line was cut off half way, and a number that couldn't be read.
        let cut = ["+207 Max Life", "+38% Critical Strike Rating"].map(String::from);
        let more = ["+(155-220) Max Life", "+38% Critical Strike Rating for the Main-Hand Weapon", "+8% Movement Speed"].map(String::from);
        assert_eq!(together(&cut, &more), ["+207 Max Life", "+38% Critical Strike Rating for the Main-Hand Weapon", "+8% Movement Speed"]);
        assert_eq!(together(&more, &cut)[1], "+38% Critical Strike Rating for the Main-Hand Weapon");
        // Two lines of one kind are two lines.
        assert_eq!(together(&["+110 Max Life", "Caged Fury", "+195 Max Life"].map(String::from), &["+195 Max Life", "+50% chance"].map(String::from)), ["+110 Max Life", "Caged Fury", "+195 Max Life", "+50% chance"]);
        // Between two lines both looks have, the later look is right: one was misread, or it's gone.
        assert_eq!(
            together(&["+5% Max Life", "+24% Sealed Marta", "+3% odd", "+75% gear Energy Shield", "+11 Support Skill Level"].map(String::from), &["+5% Max Life", "+24% Sealed Mana Compensation", "+75% gear Energy Shield"].map(String::from)),
            ["+5% Max Life", "+24% Sealed Mana Compensation", "+75% gear Energy Shield", "+11 Support Skill Level"]
        );
        assert_eq!(together(&[], &cut), cut);
    }

    #[test]
    fn the_same_piece_or_another() {
        let ring = |lines: &[&str]| Piece { kind: "Ring".into(), ..piece("Myriad Radiance Ward Ring", lines) };
        let left = ring(&["+4% Elemental Resistance", "+1 to Max Agility Blessing Stacks", "+71 Dexterity", "+76 Intelligence", "+453 Max Energy Shield", "+30% additional damage for Main-Hand Weapons", "+34% Erosion Resistance", "+43 to Max Frostbite Rating"]);
        let right = ring(&["+4% Elemental Resistance", "+1 to Max Agility Blessing Stacks", "+24% Elemental and Erosion Resistance Penetration", "+76 Dexterity", "+430 Max Energy Shield", "+30% additional damage for Main-Hand Weapons", "100% chance to gain a Barrier for every 5 m you move"]);
        assert_eq!(again(&left, &left), Again::Same);
        assert_eq!(again(&left, &right), Again::Other, "two rings of one name");
        assert_eq!(again(&left, &Piece { name: "Broken Sun Ring".into(), ..left.clone() }), Again::Other);
    }
}
