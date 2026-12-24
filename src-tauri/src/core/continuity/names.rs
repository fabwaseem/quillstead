// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Finds who is in a book that has no cast list yet, and names that are spelled two ways.
use super::find::{Finding, Place};
use super::read::{Gap, Line, TITLES, Tok, Who, line, pronoun};
use super::words::{SPEAK, month, weekday};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Newcomer {
    pub name: String,
    pub aliases: Vec<String>,
    /// character or place
    pub kind: &'static str,
    pub count: usize,
    pub scenes: usize,
}

const NOT: [&str; 44] = [
    "i",
    "god",
    "lord",
    "heaven",
    "english",
    "french",
    "german",
    "american",
    "latin",
    "italian",
    "spanish",
    "russian",
    "irish",
    "scotch",
    "british",
    "christmas",
    "easter",
    "oh",
    "ah",
    "yes",
    "no",
    "chapter",
    "part",
    "bible",
    "sir",
    "madam",
    "madame",
    "monsieur",
    "mister",
    "miss",
    "sire",
    "okay",
    "ok",
    "well",
    "the",
    "but",
    "and",
    "christian",
    "jesus",
    "christ",
    "indian",
    "greek",
    "roman",
    "european",
];

#[derive(Default)]
struct Seen {
    count: usize,
    scenes: HashSet<usize>,
    person: usize,
    place: usize,
    shown: HashMap<String, usize>,
    /// Also called Mr or Monsieur, so Madame is somebody else.
    his: bool,
}

fn plain(t: &Tok, l: &str) -> String {
    let s = &l[t.a..t.b];
    s.strip_suffix("'s").or_else(|| s.strip_suffix("’s")).unwrap_or(s).into()
}

/// "I'm" and "Don't" are no names, "O'Brien" is.
fn short_form(w: &str) -> bool {
    let w = w.replace('’', "'");
    w.starts_with("i'") || ["n't", "'ll", "'ve", "'re", "'d", "'m"].iter().any(|e| w.ends_with(e))
}

const HERS: [&str; 8] = ["mrs", "ms", "miss", "madame", "lady", "mademoiselle", "aunt", "sister"];

/// "Mr Holmes" and "Holmes" are one man. "Madame Homais" and "Homais" are two people,
/// unless nobody else has a title with that name.
fn untitle(runs: &mut HashMap<Vec<String>, Seen>) {
    let is = |w: &String| TITLES.contains(&w.as_str()) || HERS.contains(&w.as_str());
    let mut titled: Vec<Vec<String>> =
        runs.keys().filter(|k| k.len() > 1 && is(&k[0]) && !is(&k[1])).cloned().collect();
    titled.sort();
    for k in &titled {
        let rest = k[1..].to_vec();
        let hers = HERS.contains(&k[0].as_str());
        let others = titled.iter().any(|o| o[1..] == k[1..] && HERS.contains(&o[0].as_str()) != hers);
        if hers && (others || !runs.contains_key(&rest)) || !runs.contains_key(&rest) && rest.len() == 1 {
            continue;
        }
        let Some(v) = runs.remove(k) else { continue };
        let to = runs.entry(rest).or_default();
        to.his |= !hers;
        to.count += v.count;
        to.person += v.person;
        to.place += v.place;
        to.scenes.extend(v.scenes);
        if to.shown.is_empty() {
            to.shown =
                v.shown.into_iter().map(|(n, c)| (n.split_once(' ').map_or(n.clone(), |x| x.1.into()), c)).collect();
        }
    }
}

pub fn discover(texts: &[&str], cast: &[Who]) -> Vec<Newcomer> {
    let mut lower: HashMap<String, usize> = HashMap::new();
    let mut runs: HashMap<Vec<String>, Seen> = HashMap::new();
    let have: HashSet<String> = cast
        .iter()
        .flat_map(|w| std::iter::once(&w.name).chain(&w.aliases))
        .flat_map(|n| line(n))
        .map(|t| t.low)
        .filter(|t| !TITLES.contains(&t.as_str()))
        .collect();
    for text in texts {
        for t in text.split('\n').flat_map(line).filter(|t| !t.cap) {
            *lower.entry(t.low).or_default() += 1;
        }
    }
    for (s, text) in texts.iter().enumerate() {
        for l in text.split('\n') {
            let toks = line(l);
            // A heading in capitals names nobody.
            if toks.iter().all(|t| l[t.a..t.b].chars().all(|c| !c.is_lowercase())) {
                continue;
            }
            let mut i = 0;
            while i < toks.len() {
                let t = &toks[i];
                if !t.cap {
                    i += 1;
                    continue;
                }
                let mut end = i;
                while end + 1 < toks.len()
                    && end - i < 3
                    && toks[end].gap == Gap::Space
                    && !toks[end].owns
                    && toks[end + 1].cap
                    && toks[end + 1].low != "i"
                {
                    end += 1;
                }
                // The first word of a sentence has a capital anyway.
                let mut from = i;
                if t.first
                    && end > i
                    && !TITLES.contains(&t.low.as_str())
                    && (lower.contains_key(&t.low) || NOT.contains(&t.low.as_str()))
                {
                    from += 1;
                }
                let run = &toks[from..=end];
                let bad = run.iter().any(|t| {
                    NOT.contains(&t.low.as_str()) && !TITLES.contains(&t.low.as_str())
                        || month(&t.low).is_some()
                        || weekday(&t.low).is_some()
                        || t.low.len() < 2
                        || short_form(&t.low)
                });
                let only_title = run.iter().all(|t| TITLES.contains(&t.low.as_str()));
                if !bad && !only_title {
                    let e = runs.entry(run.iter().map(|t| t.low.clone()).collect()).or_default();
                    // Alone at the start of a sentence it may be any word.
                    if from > 0 && !toks[from].first || end > from {
                        e.count += 1;
                    }
                    e.scenes.insert(s);
                    *e.shown.entry(run.iter().map(|t| plain(t, l)).collect::<Vec<_>>().join(" ")).or_default() += 1;
                    let next = toks.get(end + 1).map_or("", |t| t.low.as_str());
                    let prev = from.checked_sub(1).map_or("", |k| toks[k].low.as_str());
                    if TITLES.contains(&run[0].low.as_str())
                        || HERS.contains(&run[0].low.as_str())
                        || SPEAK.contains(&next)
                        || SPEAK[..14].contains(&prev)
                        || toks[end].owns && !next.is_empty()
                        || toks[end + 1..].iter().take(4).any(|t| pronoun(&t.low).is_some())
                    {
                        e.person += 1;
                    }
                    if matches!(
                        prev,
                        "in" | "at"
                            | "to"
                            | "from"
                            | "near"
                            | "towards"
                            | "toward"
                            | "through"
                            | "of"
                            | "leaving"
                            | "reached"
                    ) {
                        e.place += 1;
                    }
                }
                i = end + 1;
            }
        }
    }
    // A word that is mostly written small is no name.
    runs.retain(|k, v| v.count > 0 && !(k.len() == 1 && lower.get(&k[0]).copied().unwrap_or(0) * 4 > v.count));
    untitle(&mut runs);
    let mut long: Vec<(Vec<String>, Seen)> = vec![];
    let mut short: Vec<(Vec<String>, Seen)> = vec![];
    for (k, v) in runs {
        if k.iter().filter(|w| !TITLES.contains(&w.as_str())).any(|w| have.contains(w)) {
            continue;
        }
        if k.len() > 1 { long.push((k, v)) } else { short.push((k, v)) }
    }
    let shown = |s: &Seen| s.shown.iter().max_by_key(|x| (x.1, x.0)).map(|x| x.0.clone()).unwrap_or_default();
    long.retain(|l| l.1.count >= 2);
    long.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(&b.0)));
    short.sort_by(|a, b| b.1.count.cmp(&a.1.count).then(a.0.cmp(&b.0)));
    let mut used: HashSet<Vec<String>> = HashSet::new();
    let mut out = vec![];
    let mut push = |name: String, aliases: Vec<String>, s: &Seen| {
        if s.count >= 4 && (s.scenes.len() >= 2 || s.count >= 8 || texts.len() < 4) {
            let kind = if s.place > s.person || name.ends_with("shire") { "place" } else { "character" };
            out.push(Newcomer { name, aliases, kind, count: s.count, scenes: s.scenes.len() });
        }
    };
    for (k, v) in &long {
        let mut all = Seen {
            count: v.count,
            scenes: v.scenes.clone(),
            person: v.person,
            place: v.place,
            shown: HashMap::new(),
            his: v.his,
        };
        let mut aliases = vec![];
        for w in k.iter().filter(|w| !TITLES.contains(&w.as_str())) {
            // Only when nobody else is called this.
            if long.iter().filter(|o| o.0.contains(w)).count() != 1 {
                continue;
            }
            if let Some(s) = short
                .iter()
                .find(|s| s.0[0] == *w && !used.contains(&s.0) && !(s.1.his && HERS.contains(&k[0].as_str())))
            {
                used.insert(s.0.clone());
                aliases.push(shown(&s.1));
                all.count += s.1.count;
                all.person += s.1.person;
                all.place += s.1.place;
                all.scenes.extend(&s.1.scenes);
            }
        }
        push(shown(v), aliases, &all);
    }
    for (k, v) in &short {
        if !used.contains(k) {
            push(shown(v), vec![], v);
        }
    }
    out.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
    out.truncate(80);
    out
}

/// One letter wrong, missing, added, or two swapped.
fn close(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (a, b) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    if b.len() - a.len() > 1 || a == b {
        return false;
    }
    let p = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if a.len() == b.len() {
        a[p + 1..] == b[p + 1..] || p + 1 < a.len() && a[p] == b[p + 1] && a[p + 1] == b[p] && a[p + 2..] == b[p + 2..]
    } else {
        a[p..] == b[p + 1..]
    }
}

/// Elisabeth once in a book about Elizabeth.
pub fn slips(scenes: &[Vec<Line>], cast: &[Who], place: impl Fn(usize, usize, usize) -> Place) -> Vec<Finding> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    let mut small: HashSet<&str> = HashSet::new();
    let mut at: HashMap<&str, Vec<(usize, usize, usize)>> = HashMap::new();
    for (s, ls) in scenes.iter().enumerate() {
        for (l, x) in ls.iter().enumerate() {
            for (i, t) in x.toks.iter().enumerate() {
                if t.cap {
                    *count.entry(&t.low).or_default() += 1;
                    let v = at.entry(&t.low).or_default();
                    if v.len() < 4 {
                        v.push((s, l, i));
                    }
                } else {
                    small.insert(&t.low);
                }
            }
        }
    }
    let known: HashSet<String> = cast
        .iter()
        .flat_map(|w| std::iter::once(&w.name).chain(&w.aliases))
        .flat_map(|n| line(n))
        .map(|t| t.low)
        .collect();
    let mut out = vec![];
    for w in cast.iter().filter(|w| w.kind != "thread") {
        for part in line(&w.name).iter().filter(|t| t.low.chars().count() >= 5 && !TITLES.contains(&t.low.as_str())) {
            let usual = count.get(part.low.as_str()).copied().unwrap_or(0);
            for (x, n) in &count {
                // The Lennoxes and the Bennets are families, not slips.
                let plural =
                    **x == format!("{}s", part.low) || **x == format!("{}es", part.low) || format!("{x}s") == part.low;
                if *n <= 3
                    && usual >= n * 4
                    && !known.contains(*x)
                    && !small.contains(x)
                    && !plural
                    && close(x, &part.low)
                {
                    let places: Vec<Place> = at[x].iter().map(|&(s, l, i)| place(s, l, i)).collect();
                    let shown = places[0].hit.trim_end_matches("'s").trim_end_matches("’s").to_string();
                    let right = &w.name[part.a..part.b];
                    out.push(Finding {
                        key: format!("name:{}:{x}", w.id),
                        kind: "name",
                        who: Some(w.id),
                        title: format!("“{shown}” may be “{right}”"),
                        why: format!(
                            "“{right}” stands {usual} times in the book, “{shown}” {}.",
                            if *n == 1 { "once".into() } else { format!("{n} times") }
                        ),
                        places,
                        guessed: false,
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.title.cmp(&b.title));
    out.dedup_by(|a, b| a.title == b.title);
    out
}
