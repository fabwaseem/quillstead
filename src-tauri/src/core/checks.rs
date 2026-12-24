// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Repeated words. Finds what the ear notices: the same unusual word twice in a few lines,
//! doubled words, and habits spread over the whole book.
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Echo {
    /// Line in the scene's plain text, then UTF-16 position and length in it.
    pub line: usize,
    pub at: usize,
    pub len: usize,
    /// echo or double
    pub kind: &'static str,
    /// The word in its plain form, to group its places.
    pub word: String,
}

/// Words nobody hears twice.
const COMMON: &str = "a about above across after again against ago all almost along already also although always am among an and another any anyone anything are aren't around as asked at away back be became because become been before began behind being below beside between both but by came can can't cannot come could couldn't day did didn't do does doesn't don't done door down each eat either else enough even ever every everyone everything eyes face far feel feet felt few find first for found from gave get give go going gone good got had hadn't half hand hands hard has hasn't have haven't having he he'd he'll he's head hear heard her here hers herself him himself his house how however i i'd i'll i'm i've if in inside into is isn't it it's its itself just keep kept knew know known last least left less let like little long look looked looking made make man many may me men might mine more most mother mr mrs miss much must my myself near never new next night no nobody nor not nothing now of off often oh old on once one only onto open or other others our out outside over own part people perhaps place put quite rather really right room round said same sat saw say says see seem seemed seen set shall she she'd she'll she's should shouldn't side since sir sit small so some someone something sometimes soon still stood stop such take taken tell than that that's the their them themselves then there there's these they they'd they'll they're they've thing things think this those though thought through till time to today together told too took toward towards turn turned two under until up upon us use used very voice walk want wanted was wasn't way we we'd we'll we're we've well went were weren't what what's when where which while who whole whom whose why will with within without woman won't word words work would wouldn't year years yes yet you you'd you'll you're you've your yours yourself";

/// Habits worth a look when they pile up.
const HABITS: [&str; 34] = [
    "just",
    "really",
    "very",
    "quite",
    "rather",
    "somehow",
    "suddenly",
    "slightly",
    "almost",
    "actually",
    "simply",
    "somewhat",
    "seemed",
    "felt",
    "began",
    "started",
    "nodded",
    "smiled",
    "shrugged",
    "sighed",
    "looked",
    "glanced",
    "turned",
    "gazed",
    "stared",
    "grinned",
    "laughed",
    "frowned",
    "whispered",
    "muttered",
    "finally",
    "perhaps",
    "maybe",
    "literally",
];

/// One form for word, words and worded, good enough to hear an echo.
fn stem(w: &str) -> String {
    let w = w.strip_suffix("'s").unwrap_or(w);
    for (end, min) in
        [("ingly", 4), ("edly", 4), ("ing", 4), ("ied", 3), ("ies", 3), ("ed", 4), ("ly", 4), ("es", 4), ("s", 4)]
    {
        if let Some(s) = w.strip_suffix(end)
            && s.len() >= min
            && !(end == "s" && (s.ends_with('s') || s.ends_with('u') || s.ends_with('i')))
        {
            let b = s.as_bytes();
            let n = b.len();
            return match end {
                "ied" | "ies" => format!("{s}y"),
                // stopped, stop
                "ing" | "ed" if n > 2 && b[n - 1] == b[n - 2] && !b"lsz".contains(&b[n - 1]) => s[..n - 1].into(),
                // whispered and whisper, but shine and shining
                "ing" | "ed" | "es" => s.trim_end_matches('e').into(),
                _ => s.trim_end_matches('e').into(),
            };
        }
    }
    w.trim_end_matches('e').into()
}

struct Word {
    line: usize,
    at: usize,
    len: usize,
    low: String,
    stem: String,
    index: usize,
}

fn words(text: &str) -> Vec<Word> {
    let mut out = vec![];
    for (line, l) in text.split('\n').enumerate() {
        let mut at = 0;
        let mut byte = 0;
        for (i, w) in l.unicode_word_indices() {
            at += l[byte..i].encode_utf16().count();
            byte = i;
            let low = w.to_lowercase().replace('’', "'");
            out.push(Word { line, at, len: w.encode_utf16().count(), stem: stem(&low), low, index: out.len() });
        }
    }
    out
}

/// `names` are never echoes: a scene about Mary says Mary.
pub fn echoes(text: &str, names: &HashSet<String>, within: usize) -> Vec<Echo> {
    let common: HashSet<&str> = COMMON.split(' ').collect();
    let ws = words(text);
    let mut out = vec![];
    let mut last: HashMap<&str, usize> = HashMap::new();
    let mut marked = HashSet::new();
    for (i, w) in ws.iter().enumerate() {
        if let Some(p) = i.checked_sub(1).map(|p| &ws[p])
            && p.low == w.low
            && p.line == w.line
            && w.at == p.at + p.len + 1
            && !matches!(w.low.as_str(), "had" | "that" | "no" | "very" | "now" | "there" | "ha" | "oh")
            && w.low.chars().all(|c| c.is_alphabetic() || c == '\'')
        {
            out.push(Echo { line: p.line, at: p.at, len: w.at + w.len - p.at, kind: "double", word: w.low.clone() });
            continue;
        }
        if w.low.chars().count() < 4
            || common.contains(w.low.as_str())
            || names.contains(&w.low)
            || names.contains(&w.stem)
            || !w.low.starts_with(char::is_alphabetic)
        {
            continue;
        }
        if let Some(&j) = last.get(w.stem.as_str())
            && w.index - ws[j].index <= within
        {
            for k in [j, i] {
                if marked.insert(k) {
                    let x = &ws[k];
                    out.push(Echo { line: x.line, at: x.at, len: x.len, kind: "echo", word: w.stem.clone() });
                }
            }
        }
        last.insert(&w.stem, i);
    }
    out.sort_by_key(|e| (e.line, e.at));
    out
}

#[derive(Debug, Clone, Serialize)]
pub struct Habit {
    pub word: String,
    pub count: usize,
    pub per_thousand: f64,
    /// Scenes that use it most: scene and count.
    pub scenes: Vec<(i64, usize)>,
    pub habit: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub words: usize,
    pub unique: usize,
    pub habits: Vec<Habit>,
    pub phrases: Vec<(String, usize)>,
    pub adverbs: usize,
    pub sentence: f64,
    /// Share of the text inside quotation marks.
    pub dialogue: f64,
}

pub fn report(texts: &[(i64, String)], names: &HashSet<String>) -> Report {
    let common: HashSet<&str> = COMMON.split(' ').collect();
    let mut count: HashMap<String, HashMap<i64, usize>> = HashMap::new();
    let mut phrases: HashMap<[String; 3], usize> = HashMap::new();
    let (mut total, mut adverbs, mut sentences, mut spoken, mut letters) = (0, 0, 0, 0, 0);
    let mut unique = HashSet::new();
    for (node, t) in texts {
        let ws = words(t);
        total += ws.len();
        for w in &ws {
            unique.insert(w.stem.clone());
            adverbs += usize::from(
                w.low.len() > 4
                    && w.low.ends_with("ly")
                    && ![
                        "only", "family", "early", "july", "belly", "reply", "holy", "silly", "ugly", "lonely",
                        "lovely", "supply", "italy", "jelly", "elderly",
                    ]
                    .contains(&w.low.as_str()),
            );
            if w.low.chars().count() >= 3
                && !names.contains(&w.low)
                && (HABITS.contains(&w.low.as_str()) || !common.contains(w.low.as_str()))
            {
                *count.entry(w.low.clone()).or_default().entry(*node).or_default() += 1;
            }
        }
        for p in ws.windows(3) {
            if p[0].line == p[2].line
                && p[1].at == p[0].at + p[0].len + 1
                && p[2].at == p[1].at + p[1].len + 1
                && p.iter().any(|w| w.low.len() > 3 && !common.contains(w.low.as_str()))
                && !p.iter().any(|w| names.contains(&w.low))
            {
                *phrases.entry([p[0].low.clone(), p[1].low.clone(), p[2].low.clone()]).or_default() += 1;
            }
        }
        sentences += t.unicode_sentences().filter(|s| s.chars().any(char::is_alphabetic)).count();
        for l in t.split('\n') {
            let mut open = false;
            for c in l.chars() {
                match c {
                    '“' | '«' | '„' => open = true,
                    '”' | '»' => open = false,
                    '"' => open = !open,
                    c if c.is_alphabetic() => {
                        letters += 1;
                        spoken += usize::from(open);
                    }
                    _ => {}
                }
            }
        }
    }
    let k = total.max(1) as f64 / 1000.0;
    let floor = (total / 8000).clamp(3, 14);
    let mut habits: Vec<Habit> = count
        .into_iter()
        .map(|(word, by)| {
            let n: usize = by.values().sum();
            let mut scenes: Vec<_> = by.into_iter().collect();
            scenes.sort_by_key(|(id, n)| (std::cmp::Reverse(*n), *id));
            scenes.truncate(5);
            Habit {
                habit: HABITS.contains(&word.as_str()),
                count: n,
                per_thousand: (n as f64 / k * 100.0).round() / 100.0,
                scenes,
                word,
            }
        })
        .filter(|h| h.count >= floor)
        .collect();
    habits.sort_by(|a, b| (b.habit, b.count, &a.word).cmp(&(a.habit, a.count, &b.word)));
    let (a, b): (Vec<_>, Vec<_>) = habits.into_iter().partition(|h| h.habit);
    let mut phrases: Vec<(String, usize)> =
        phrases.into_iter().filter(|(_, n)| *n >= floor).map(|(p, n)| (p.join(" "), n)).collect();
    phrases.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    phrases.truncate(30);
    Report {
        words: total,
        unique: unique.len(),
        habits: a.into_iter().take(24).chain(b.into_iter().take(40)).collect(),
        phrases,
        adverbs,
        sentence: total as f64 / sentences.max(1) as f64,
        dialogue: spoken as f64 / letters.max(1) as f64,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hears_echoes() {
        let names = HashSet::from(["mary".to_string()]);
        let e = echoes("The lantern glimmered. Mary lifted the lanterns, and Mary said the the word.", &names, 50);
        assert_eq!(
            e.iter().map(|e| (e.kind, e.at, e.len)).collect::<Vec<_>>(),
            [("echo", 4, 7), ("echo", 39, 8), ("double", 63, 7)]
        );
        assert!(echoes("He had had enough. “No, no,” she said.", &names, 50).is_empty());
        let far = format!("lantern {} lantern", "and so ".repeat(30));
        assert!(echoes(&far, &names, 50).is_empty());
    }
    #[test]
    fn stems() {
        for (a, b) in [
            ("whispered", "whispering"),
            ("stopped", "stopping"),
            ("shadows", "shadow"),
            ("hurried", "hurries"),
            ("shine", "shining"),
            ("softly", "soft"),
        ] {
            assert_eq!(stem(a), stem(b), "{a} {b}");
        }
        assert_ne!(stem("glass"), stem("gla"));
    }
    #[test]
    fn positions_are_utf16() {
        let e = echoes("😀 shadow 😀 shadow", &HashSet::new(), 9);
        assert_eq!((e[0].at, e[1].at), (3, 13));
    }
}
