// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Turns scenes into words with positions, and finds who each word is about.
use std::collections::{HashMap, HashSet};

/// One scene as the check sees it.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    pub id: i64,
    /// One paragraph on each line.
    pub text: String,
    pub date: Option<chrono::NaiveDate>,
    pub pov: Option<i64>,
}

/// Somebody or something from the cast.
#[derive(Debug, Clone, Default)]
pub struct Who {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub aliases: Vec<String>,
    /// What the writer filled in: Eyes, Born and so on.
    pub fields: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub struct Tok {
    /// Bytes in the line.
    pub a: usize,
    pub b: usize,
    /// Lower case, straight apostrophe, without a possessive ending.
    pub low: String,
    pub cap: bool,
    pub owns: bool,
    /// Inside quotation marks.
    pub said: bool,
    /// The marks between this word and the next.
    pub gap: Gap,
    /// First word of a sentence.
    pub first: bool,
    /// The person this word is the last part of a name of.
    pub who: Option<i64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Gap {
    #[default]
    Space,
    Comma,
    /// Semicolon, colon, dash, bracket or quotation mark.
    Pause,
    Stop,
}

pub struct Line {
    pub toks: Vec<Tok>,
}

pub fn line(s: &str) -> Vec<Tok> {
    let mut out: Vec<Tok> = vec![];
    let mut said = false;
    let mut single = false;
    let mut first = true;
    let mut it = s.char_indices().peekable();
    while let Some(&(i, c)) = it.peek() {
        if c.is_alphanumeric() {
            let mut end = i;
            while let Some(&(j, c)) = it.peek() {
                let inner = matches!(c, '\'' | '’' | '-' | '\u{2011}')
                    && s[j + c.len_utf8()..].starts_with(|n: char| n.is_alphanumeric())
                    && end > i;
                if !(c.is_alphanumeric() || inner) {
                    break;
                }
                end = j + c.len_utf8();
                it.next();
            }
            let raw = &s[i..end];
            let mut low = raw.to_lowercase().replace('’', "'").replace('\u{2011}', "-");
            let mut owns = false;
            if let Some(x) = low.strip_suffix("'s") {
                low = x.into();
                owns = true;
            } else if low.ends_with('s') && s[end..].starts_with(['\'', '’']) && !said {
                owns = true;
            }
            out.push(Tok { a: i, b: end, low, cap: c.is_uppercase(), owns, said, gap: Gap::Space, first, who: None });
            first = false;
            continue;
        }
        it.next();
        let gap = match c {
            '“' | '«' | '„' | '‘' => {
                said = true;
                single = c == '‘';
                first = true;
                Gap::Pause
            }
            // The same sign is an apostrophe inside a word and closes speech after one.
            '’' if single && said => {
                said = false;
                Gap::Pause
            }
            '”' | '»' => {
                said = false;
                Gap::Pause
            }
            '"' => {
                said = !said;
                first |= said;
                Gap::Pause
            }
            '.' if out.last().is_some_and(|t| {
                matches!(
                    t.low.as_str(),
                    "mr" | "mrs" | "ms" | "dr" | "st" | "rev" | "capt" | "col" | "prof" | "lt" | "sgt"
                )
            }) =>
            {
                Gap::Space
            }
            '.' | '!' | '?' | '…' => Gap::Stop,
            ',' => Gap::Comma,
            ';' | ':' | '—' | '–' | '(' | ')' => Gap::Pause,
            _ => continue,
        };
        if gap == Gap::Stop {
            first = true;
        }
        if let Some(t) = out.last_mut()
            && gap as u8 > t.gap as u8
        {
            t.gap = gap;
        }
    }
    out
}

/// The words of a name, and whose it is unless two people share it.
type Entry = (Vec<String>, Option<i64>);

/// Finds names in tokens. The longest name wins; a name two people share belongs to neither.
pub struct Names {
    by_first: HashMap<String, Vec<Entry>>,
}
impl Names {
    pub fn new(cast: &[Who]) -> Self {
        let mut all: HashMap<Vec<String>, Option<i64>> = HashMap::new();
        for w in cast.iter().filter(|w| w.kind == "character") {
            for n in std::iter::once(&w.name).chain(&w.aliases) {
                let t: Vec<String> = line(n).into_iter().map(|t| t.low).collect();
                if t.is_empty() {
                    continue;
                }
                all.entry(t)
                    .and_modify(|x| {
                        if *x != Some(w.id) {
                            *x = None
                        }
                    })
                    .or_insert(Some(w.id));
            }
        }
        // A first name alone is enough when only one person has it.
        let mut firsts: HashMap<String, HashSet<i64>> = HashMap::new();
        for w in cast.iter().filter(|w| w.kind == "character") {
            let t: Vec<String> =
                line(&w.name).into_iter().map(|t| t.low).filter(|t| !TITLES.contains(&t.as_str())).collect();
            if t.len() > 1
                && let Some(f) = t.first()
            {
                firsts.entry(f.clone()).or_default().insert(w.id);
            }
        }
        for (f, ids) in firsts {
            if ids.len() == 1 {
                all.entry(vec![f]).or_insert(ids.into_iter().next());
            }
        }
        let mut by_first: HashMap<String, Vec<Entry>> = HashMap::new();
        for (t, id) in all {
            by_first.entry(t[0].clone()).or_default().push((t, id));
        }
        for v in by_first.values_mut() {
            v.sort_by_key(|x| std::cmp::Reverse(x.0.len()));
        }
        Self { by_first }
    }
    pub fn mark(&self, toks: &mut [Tok]) {
        let mut i = 0;
        while i < toks.len() {
            let hit = toks[i].cap.then(|| self.by_first.get(&toks[i].low)).flatten().and_then(|v| {
                v.iter().find(|(t, _)| {
                    t.len() <= toks.len() - i
                        && t.iter().zip(&toks[i..]).all(|(a, b)| *a == b.low)
                        && (0..t.len() - 1).all(|k| toks[i + k].gap == Gap::Space && !toks[i + k].owns)
                })
            });
            if let Some((t, id)) = hit {
                // Every word of the name, so that a pattern can stop at any of them.
                for t in &mut toks[i..i + t.len()] {
                    t.who = *id;
                }
                i += t.len();
            } else {
                i += 1;
            }
        }
    }
}

/// Whoever says “I” when no scene names its point of view.
pub const NARRATOR: i64 = 0;

pub const TITLES: [&str; 26] = [
    "mr",
    "mrs",
    "ms",
    "miss",
    "dr",
    "doctor",
    "sir",
    "lady",
    "lord",
    "captain",
    "colonel",
    "major",
    "professor",
    "father",
    "sister",
    "brother",
    "uncle",
    "aunt",
    "st",
    "madame",
    "monsieur",
    "inspector",
    "sergeant",
    "king",
    "queen",
    "prince",
];
const HERS: [&str; 10] =
    ["mrs", "ms", "miss", "lady", "madame", "aunt", "queen", "princess", "mademoiselle", "duchess"];
const HIS: [&str; 10] = ["mr", "sir", "lord", "monsieur", "uncle", "king", "prince", "duke", "count", "baron"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sex {
    She,
    He,
    /// The text goes both ways, so no pronoun is followed to this one.
    Unclear,
}
pub fn pronoun(w: &str) -> Option<Sex> {
    match w {
        "she" | "her" | "hers" | "herself" => Some(Sex::She),
        "he" | "his" | "him" | "himself" => Some(Sex::He),
        _ => None,
    }
}

/// Which pronoun goes with whom: from the title, or from the pronouns that follow the name.
pub fn sexes(cast: &[Who], scenes: &[Vec<Line>]) -> HashMap<i64, Sex> {
    let mut n: HashMap<i64, [usize; 2]> = HashMap::new();
    for l in scenes.iter().flatten() {
        let mut last: Option<i64> = None;
        for t in &l.toks {
            if let Some(w) = t.who {
                last = Some(w);
            } else if let (Some(w), Some(p)) = (last, pronoun(&t.low)) {
                n.entry(w).or_default()[p as usize] += 1;
                last = None;
            }
            if t.gap == Gap::Stop {
                last = None;
            }
        }
    }
    let mut out = HashMap::new();
    for w in cast {
        let title = line(&w.name).into_iter().chain(w.aliases.iter().flat_map(|a| line(a))).find_map(|t| {
            if HERS.contains(&t.low.as_str()) {
                Some(Sex::She)
            } else if HIS.contains(&t.low.as_str()) {
                Some(Sex::He)
            } else {
                None
            }
        });
        let said = w
            .fields
            .iter()
            .find(|f| matches!(f.0.to_lowercase().as_str(), "pronouns" | "gender" | "sex"))
            .and_then(|f| match f.1.to_lowercase() {
                s if s.starts_with("she") || s.starts_with('f') || s.starts_with("wom") || s.starts_with("girl") => {
                    Some(Sex::She)
                }
                s if s.starts_with("he") || s.starts_with('m') || s.starts_with("boy") => Some(Sex::He),
                _ => None,
            });
        let [s, h] = n.get(&w.id).copied().unwrap_or_default();
        let counted = if s + h < 2 {
            None
        } else if s >= h * 2 {
            Some(Sex::She)
        } else if h >= s * 2 {
            Some(Sex::He)
        } else {
            Some(Sex::Unclear)
        };
        if let Some(x) = said.or(title).or(counted) {
            out.insert(w.id, x);
        }
    }
    out
}

/// Who a possessive or pronoun at `i` in line `l` stands for. `true` when a name says so directly.
pub fn owner(lines: &[Line], l: usize, i: usize, sex: &HashMap<i64, Sex>, pov: Option<i64>) -> Option<(i64, bool)> {
    let t = &lines[l].toks[i];
    if let Some(w) = t.who {
        return Some((w, true));
    }
    if matches!(t.low.as_str(), "my" | "i") && !t.said {
        return Some((pov.unwrap_or(NARRATOR), true));
    }
    let want = pronoun(&t.low)?;
    if t.said {
        return None;
    }
    // Two people of one sex close by make the pronoun a guess, and a wrong guess is worse than none.
    let mut found: Option<i64> = None;
    let mut stops = 0;
    // Further back only while nobody at all has been named: a page of "she" is about one woman.
    for k in (l.saturating_sub(6)..=l).rev() {
        if k + 1 < l && found.is_some() {
            break;
        }
        let toks = &lines[k].toks;
        let end = if k == l { i } else { toks.len() };
        for t in toks[..end].iter().rev() {
            if t.gap == Gap::Stop && !t.said {
                stops += 1;
                if stops > 2 && found.is_some() {
                    return found.map(|f| (f, false));
                }
            }
            // Someone spoken about or to is not the one the sentence follows.
            if t.said || t.owns && found.is_some() {
                continue;
            }
            if let Some(w) = t.who
                && match sex.get(&w) {
                    Some(s) => *s == want,
                    // Nothing is known of them yet. Close by, the pronoun is likely theirs.
                    None => k + 1 >= l,
                }
            {
                match found {
                    None => found = Some(w),
                    Some(f) if f != w => return None,
                    _ => {}
                }
            }
        }
    }
    found.map(|f| (f, false))
}
