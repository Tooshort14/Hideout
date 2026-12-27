//! The game prints messages as trees: `+a+b [value]`, then `|   +c [value]` for more under `a`.

/// A parsed tree: every value with its path, in the order printed.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Tree {
    values: Vec<(Vec<String>, String)>,
}

impl Tree {
    pub fn parse<'a>(lines: impl IntoIterator<Item = &'a str>) -> Tree {
        let mut values = Vec::new();
        // The branch we are on: each key and the column its `+` sits in. The game indents what is under a key to the
        // column right after that key, so the column tells which key a line belongs under.
        let mut branch: Vec<(usize, String)> = Vec::new();
        for line in lines {
            let Some(first) = line.find('+') else { continue };
            if !line[..first].chars().all(|c| c == '|' || c == ' ' || c == '\t') {
                continue;
            }
            let under = |b: &(usize, String)| b.0 + 1 + b.1.len();
            let depth = (0..=branch.len()).rev().min_by_key(|d| first.abs_diff(if *d == 0 { 0 } else { under(&branch[*d - 1]) })).unwrap_or(0);
            branch.truncate(depth);
            let mut rest = &line[first..];
            let mut col = first;
            while let Some(after) = rest.strip_prefix('+') {
                // A key runs to the next `+` or to its value in brackets.
                let open = after.find(" [").or_else(|| after.find('['));
                let next = after.find('+').filter(|n| open.is_none_or(|o| *n < o));
                match (next, open) {
                    (Some(n), _) => {
                        branch.push((col, after[..n].trim().to_string()));
                        col += 1 + n;
                        rest = &after[n..];
                    }
                    (None, Some(o)) => {
                        branch.push((col, after[..o].trim().to_string()));
                        let value = after[o..].trim_start().trim_start_matches('[');
                        let value = value.rfind(']').map_or(value, |e| &value[..e]);
                        values.push((branch.iter().map(|b| b.1.clone()).collect(), value.trim().to_string()));
                        // Nothing sits under a value.
                        branch.pop();
                        break;
                    }
                    (None, None) => {
                        branch.push((col, after.trim().to_string()));
                        break;
                    }
                }
            }
        }
        Tree { values }
    }

    /// The value at a path. Keys match whatever their capitals: the game has printed both `playerId` and `PlayerId`.
    pub fn get(&self, path: &[&str]) -> Option<&str> {
        self.values
            .iter()
            .find(|(p, _)| p.len() == path.len() && p.iter().zip(path).all(|(a, b)| a.eq_ignore_ascii_case(b)))
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.is_empty())
    }

    /// Every value whose path passes `test`.
    pub fn all<'a>(&'a self, test: impl Fn(&[String]) -> bool + 'a) -> impl Iterator<Item = (&'a [String], &'a str)> + 'a {
        self.values.iter().filter(move |(p, _)| test(p)).map(|(p, v)| (p.as_slice(), v.as_str()))
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_pipes_and_columns() {
        let t = Tree::parse(
            "+areaId [110_abc]\n+worldInitArgs+ownerPlayerId [814]\n|             +seed [15]\n+mapId [111000]\n+checkType [MainCity]"
                .lines(),
        );
        assert_eq!(t.get(&["areaId"]), Some("110_abc"));
        assert_eq!(t.get(&["worldInitArgs", "ownerPlayerId"]), Some("814"));
        assert_eq!(t.get(&["worldInitArgs", "seed"]), Some("15"));
        assert_eq!(t.get(&["mapid"]), Some("111000"));
        assert_eq!(t.get(&["nope"]), None);
    }

    #[test]
    fn deep_lists() {
        let t = Tree::parse("+prices+1+currency [100300]\n|      | +unitPrices+1 [10]\n|      |            +2 [12]\n|      |            +3 [12.5]\n|      +2+currency [100200]\n+last [1]".lines());
        let units: Vec<&str> = t.all(|p| p.len() == 4 && p[2] == "unitPrices").map(|(_, v)| v).collect();
        assert_eq!(units, ["10", "12", "12.5"]);
        assert_eq!(t.get(&["prices", "2", "currency"]), Some("100200"));
        assert_eq!(t.get(&["last"]), Some("1"));
    }

    #[test]
    fn a_column_off_by_one_still_finds_its_place() {
        let t = Tree::parse("+prices+1+currency [100300]\n|       | +unitPrices+1 [10]\n|       | |          +2 [12]".lines());
        assert_eq!(t.get(&["prices", "1", "unitPrices", "2"]), Some("12"));
    }

    #[test]
    fn names_with_brackets_and_plus_signs() {
        let t = Tree::parse(["+player+Name [xX+[Moose]+Xx]", "|      +Level [95]"]);
        assert_eq!(t.get(&["player", "name"]), Some("xX+[Moose]+Xx"));
        assert_eq!(t.get(&["player", "level"]), Some("95"));
    }
}
