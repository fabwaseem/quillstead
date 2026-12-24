// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Collects facts with their places, then looks for pairs that cannot both be true.
use super::read::{Gap, Line, Names, Scene, Sex, TITLES, Tok, Who, line, owner, pronoun, sexes};
use super::words::{self, GREY, PARTS, SPEAK, SPELLINGS, UNSURE};
use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

/// Words in the text, with enough around them to judge without opening the scene.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Place {
    pub node: i64,
    /// Line in the scene's plain text, then UTF-16 position and length in it.
    pub line: usize,
    pub at: usize,
    pub len: usize,
    pub before: String,
    pub hit: String,
    pub after: String,
}

/// One thing the book says about somebody.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Known {
    pub who: i64,
    pub topic: String,
    pub value: String,
    /// Nobody is named; a pronoun was followed back to this person.
    pub guessed: bool,
    pub place: Place,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Finding {
    /// Stays the same while the evidence does, so that "this is meant" is remembered.
    pub key: String,
    /// looks, age, death, family, body, date, order, thread, person, name or spelling
    pub kind: &'static str,
    pub who: Option<i64>,
    pub title: String,
    pub why: String,
    pub places: Vec<Place>,
    pub guessed: bool,
}

struct Fact {
    who: i64,
    topic: String,
    value: String,
    mask: u16,
    guessed: bool,
    place: Place,
}

struct Book<'a> {
    scenes: &'a [Scene],
    raw: Vec<Vec<&'a str>>,
    lines: Vec<Vec<Line>>,
    names: HashMap<i64, String>,
    sex: HashMap<i64, Sex>,
}

impl Book<'_> {
    fn place(&self, s: usize, l: usize, from: usize, to: usize) -> Place {
        let raw = self.raw[s][l];
        let toks = &self.lines[s][l].toks;
        let (a, b) = (toks[from].a, toks[to].b);
        let u = |x: &str| x.encode_utf16().count();
        let left = raw[..a].char_indices().rev().take(70).last().map_or(a, |x| x.0);
        let right = raw[b..].char_indices().nth(70).map_or(raw.len(), |x| b + x.0);
        // Cut at a word, and at the sentence if it begins within reach.
        let start = raw[left..a].rfind(['.', '!', '?']).map_or_else(
            || if left == 0 { 0 } else { raw[left..a].find(' ').map_or(left, |i| left + i + 1) },
            |i| left + i + raw[left + i..].chars().next().map_or(1, char::len_utf8),
        );
        // "Dr." ends no sentence.
        let stop = raw[b..right].match_indices(['.', '!', '?']).map(|x| b + x.0).find(|&i| {
            !TITLES
                .contains(&raw[..i].rsplit(|c: char| !c.is_alphanumeric()).next().unwrap_or("").to_lowercase().as_str())
        });
        let (end, cut) = stop.map_or_else(
            || {
                if right == raw.len() {
                    (right, "")
                } else {
                    (raw[b..right].rfind(' ').map_or(right, |i| b + i), "…")
                }
            },
            |i| (i + 1, ""),
        );
        let trim = |c: char| c.is_whitespace() || matches!(c, '”' | '"');
        Place {
            node: self.scenes[s].id,
            line: l,
            at: u(&raw[..a]),
            len: u(&raw[a..b]),
            before: raw[start..a].trim_start_matches(trim).into(),
            hit: raw[a..b].into(),
            after: format!("{}{cut}", &raw[b..end]),
        }
    }
    fn name(&self, id: i64) -> &str {
        self.names.get(&id).map_or("The narrator", |s| s.as_str())
    }
}

fn unsure(t: &[Tok]) -> bool {
    t.iter().any(|t| UNSURE.contains(&t.low.as_str()) || t.low.ends_with("n't"))
}
/// The start of the clause word `i` is in.
fn clause(t: &[Tok], i: usize) -> usize {
    (0..i).rev().find(|&k| matches!(t[k].gap, Gap::Stop | Gap::Pause)).map_or(0, |k| k + 1)
}
fn is_be(w: &str) -> bool {
    matches!(w, "was" | "were" | "is" | "are" | "'s" | "had" | "has")
}

/// Whose blue eyes: walks back from the first word of the description.
fn holder(b: &Book, s: usize, l: usize, i: usize) -> Option<(i64, bool)> {
    let toks = &b.lines[s][l].toks;
    let pov = b.scenes[s].pov;
    let from = clause(toks, i).max(i.saturating_sub(6));
    for k in (from..i).rev() {
        let t = &toks[k];
        let w = t.low.as_str();
        if UNSURE.contains(&w) {
            return None;
        }
        if t.owns {
            return t.who.map(|w| (w, true));
        }
        if matches!(w, "her" | "his" | "my") {
            return owner(&b.lines[s], l, k, &b.sex, pov);
        }
        if matches!(w, "their" | "your" | "its" | "our" | "a" | "whose" | "the") && w != "a" {
            return None;
        }
        if matches!(w, "had" | "has" | "with" | "have") {
            // Only the word right before counts: in "saw a man with blue eyes" that is the man.
            let mut j = k.checked_sub(1)?;
            while j > 0 && matches!(toks[j].low.as_str(), "also" | "always" | "still" | "both" | "all") {
                j -= 1;
            }
            if toks[j].gap == Gap::Stop || unsure(&toks[clause(toks, j)..j]) {
                return None;
            }
            return if toks[j].owns { None } else { owner(&b.lines[s], l, j, &b.sex, pov) };
        }
    }
    None
}

/// Colours of eyes and hair.
fn looks(b: &Book, s: usize, l: usize, out: &mut Vec<Fact>) {
    let toks = &b.lines[s][l].toks;
    let mut add = |topic: &str, who: Option<(i64, bool)>, mask: u16, from: usize, to: usize, value: String| {
        if let Some((who, direct)) = who {
            out.push(Fact { who, topic: topic.into(), value, mask, guessed: !direct, place: b.place(s, l, from, to) });
        }
    };
    for (i, t) in toks.iter().enumerate() {
        // What people say of each other may be a lie, a joke or a poem.
        if t.said {
            continue;
        }
        if let Some((c, end)) = t.low.rsplit_once('-')
            && matches!(end, "eyed" | "haired")
        {
            let (topic, of) = if end == "eyed" {
                ("eyes", words::eye as fn(&str) -> Option<u16>)
            } else {
                ("hair", words::hair as _)
            };
            if let Some(m) = words::colour(c, of) {
                let next = toks.get(i + 1).filter(|n| t.gap == Gap::Space && n.who.is_some() && !n.owns);
                let who = if let Some(n) = next {
                    n.who.map(|w| (w, true))
                } else if i > 1 && is_be(&toks[i - 1].low) && t.gap != Gap::Space && !unsure(&toks[clause(toks, i)..i])
                {
                    owner(&b.lines[s], l, i - 2, &b.sex, b.scenes[s].pov)
                } else {
                    None
                };
                add(topic, who, m, i, i, c.into());
            }
            continue;
        }
        let (topic, of): (&str, fn(&str) -> Option<u16>) = match t.low.as_str() {
            "eyes" => ("eyes", words::eye),
            "hair" | "curls" | "locks" => ("hair", words::hair),
            _ => continue,
        };
        // Her large blue eyes.
        let from = clause(toks, i).max(i.saturating_sub(3));
        let before = (from..i)
            .rev()
            .take_while(|&k| k + 1 == i || toks[k].gap != Gap::Stop)
            .find_map(|k| words::colour(&toks[k].low, of).map(|m| (k, m)));
        if let Some((k, m)) = before
            && !(k + 1..i).any(|j| {
                matches!(toks[j].low.as_str(), "eyes" | "hair" | "with" | "had" | "of" | "dress" | "coat" | "skin")
            })
        {
            // "Dark" alone says how a look feels as often as what colour it is.
            if toks[k].low != "dark" || topic == "hair" {
                add(topic, holder(b, s, l, k), m, k, i, toks[k].low.clone());
            }
            continue;
        }
        // Her eyes were a very deep blue.
        let Some(v) =
            toks.get(i + 1).filter(|v| t.gap == Gap::Space && matches!(v.low.as_str(), "were" | "was" | "are" | "is"))
        else {
            continue;
        };
        if v.gap != Gap::Space {
            continue;
        }
        let last = (i + 2..toks.len().min(i + 7))
            .take_while(|&k| k == i + 2 || matches!(toks[k - 1].gap, Gap::Space | Gap::Comma));
        let mut hit = None;
        for k in last {
            if UNSURE.contains(&toks[k].low.as_str()) {
                break;
            }
            if let Some(m) = words::colour(&toks[k].low, of) {
                hit = Some((k, m));
                break;
            }
        }
        if let Some((k, m)) = hit
            && toks[k].low != "dark"
            && !toks.get(k + 1).is_some_and(|n| {
                toks[k].gap == Gap::Space
                    && matches!(n.low.as_str(), "with" | "from" | "as" | "under" | "in" | "against")
            })
        {
            let who = i.checked_sub(1).and_then(|p| {
                if toks[p].gap != Gap::Space {
                    None
                } else if toks[p].owns {
                    toks[p].who.map(|w| (w, true))
                } else if matches!(toks[p].low.as_str(), "her" | "his" | "my") {
                    owner(&b.lines[s], l, p, &b.sex, b.scenes[s].pov)
                } else {
                    None
                }
            });
            add(topic, who, m, i, k, toks[k].low.clone());
        }
    }
}

fn limb(p: &str) -> &'static str {
    match p {
        "leg" | "knee" | "thigh" | "ankle" | "foot" | "calf" | "heel" | "hip" => "leg",
        "arm" | "forearm" | "elbow" | "wrist" | "hand" | "palm" | "thumb" | "finger" | "shoulder" => "arm",
        "cheek" | "jaw" | "temple" | "brow" | "eyebrow" => "face",
        "eye" => "eye",
        "ear" => "ear",
        _ => "body",
    }
}

/// Scars, limps and wounds, and which side they are on.
fn body(b: &Book, s: usize, l: usize, out: &mut Vec<Fact>) {
    let toks = &b.lines[s][l].toks;
    let mut i = 0;
    while i < toks.len() {
        let t = &toks[i];
        let wound = matches!(t.low.as_str(), "wound" | "wounded" | "bullet" | "shot");
        let mark = words::mark(&t.low);
        if t.said || !wound && mark.is_none() {
            i += 1;
            continue;
        }
        let lo = clause(toks, i).max(i.saturating_sub(12));
        let hi = (i..toks.len().min(i + 9))
            .find(|&k| matches!(toks[k].gap, Gap::Stop | Gap::Pause))
            .map_or(toks.len().min(i + 9), |k| k + 1);
        let near = |k: usize| PARTS.contains(&toks[k].low.as_str());
        let part = (i + 1..hi).find(|&k| near(k)).or_else(|| (lo..i).rev().find(|&k| near(k)));
        let Some(p) = part.filter(|_| !unsure(&toks[lo.max(i.saturating_sub(4))..hi])) else {
            i += 1;
            continue;
        };
        let side = p.checked_sub(1).map(|q| toks[q].low.as_str()).filter(|w| matches!(*w, "left" | "right"));
        // "His left cheek": the owner stands before the side. "The scar on Tom's left cheek" too.
        let at = p - usize::from(side.is_some());
        let who = holder(b, s, l, at).or_else(|| {
            (lo..i).rev().find_map(|k| {
                if matches!(toks[k].low.as_str(), "i")
                    || toks[k].who.is_some() && !toks[k].owns
                    || pronoun(&toks[k].low).is_some()
                {
                    owner(&b.lines[s], l, k, &b.sex, b.scenes[s].pov)
                } else {
                    None
                }
            })
        });
        if let Some((who, direct)) = who {
            let (a, z) = (i.min(at), i.max(p));
            if let Some(side) = side {
                let what = if wound { "wound" } else { mark.unwrap_or("mark") };
                out.push(Fact {
                    who,
                    topic: format!("{what} on the {}", toks[p].low),
                    value: format!("{side} {}", toks[p].low),
                    mask: if side == "left" { 1 } else { 2 },
                    guessed: !direct,
                    place: b.place(s, l, a, z),
                });
            }
            if wound {
                let g = limb(&toks[p].low);
                out.push(Fact {
                    who,
                    topic: "wound".into(),
                    value: toks[p].low.clone(),
                    mask: match g {
                        "leg" => 1,
                        "arm" => 2,
                        "face" => 4,
                        "eye" => 8,
                        "ear" => 16,
                        _ => 32,
                    },
                    guessed: !direct,
                    place: b.place(s, l, a, z),
                });
            }
        }
        i = p.max(i) + 1;
    }
}

struct Age {
    who: i64,
    years: i32,
    scene: usize,
    guessed: bool,
    place: Place,
}
fn ages(b: &Book, s: usize, l: usize, out: &mut Vec<Age>) {
    let toks = &b.lines[s][l].toks;
    for (i, t) in toks.iter().enumerate() {
        if t.said {
            continue;
        }
        let pov = b.scenes[s].pov;
        // Thirty-two-year-old Anna.
        if let Some(n) = t.low.strip_suffix("-year-old").and_then(words::number) {
            if let Some(w) = toks.get(i + 1).filter(|n| t.gap == Gap::Space && !n.owns).and_then(|n| n.who) {
                out.push(Age { who: w, years: n, scene: s, guessed: false, place: b.place(s, l, i, i) });
            }
            continue;
        }
        let Some(n) = words::number(&t.low).filter(|n| (3..=110).contains(n)) else { continue };
        let years_old = toks.get(i + 1).is_some_and(|x| x.low == "years")
            && toks.get(i + 2).is_some_and(|x| x.low == "old")
            || toks.get(i + 1).is_some_and(|x| x.low == "years")
                && toks.get(i + 2).is_some_and(|x| x.low == "of")
                && toks.get(i + 3).is_some_and(|x| x.low == "age");
        // "Was two hours late" is no age.
        let ends = t.gap != Gap::Space
            || toks.get(i + 1).is_none_or(|x| matches!(x.low.as_str(), "now" | "and" | "but" | "that" | "today"))
            || years_old;
        if !ends {
            continue;
        }
        let who = if i >= 2
            && matches!(toks[i - 1].low.as_str(), "was" | "is" | "turned" | "am")
            && toks[i - 1].gap == Gap::Space
            && !toks[i - 2].owns
            && toks[i - 2].gap == Gap::Space
        {
            // "When she was twelve" is about another time.
            let c = clause(toks, i);
            if unsure(&toks[c..i])
                || toks[c..i].iter().any(|t| {
                    matches!(
                        t.low.as_str(),
                        "when"
                            | "since"
                            | "until"
                            | "before"
                            | "after"
                            | "till"
                            | "while"
                            | "had"
                            | "whether"
                            | "who"
                            | "that"
                    )
                })
            {
                None
            } else {
                owner(&b.lines[s], l, i - 2, &b.sex, pov)
            }
        } else if i >= 1
            && toks[i - 1].who.is_some()
            && !toks[i - 1].owns
            && toks[i - 1].gap == Gap::Comma
            && t.gap == Gap::Comma
            && (t.low.parse::<i32>().is_ok() || years_old)
        {
            toks[i - 1].who.map(|w| (w, true))
        } else {
            None
        };
        if let Some((who, direct)) = who {
            out.push(Age {
                who,
                years: n,
                scene: s,
                guessed: !direct,
                place: b.place(s, l, i.saturating_sub(2), if years_old { i + 2 } else { i }),
            });
        }
    }
}

struct Tie {
    a: i64,
    b: i64,
    /// What a is to b.
    tie: &'static str,
    word: String,
    /// The one the word describes.
    of: i64,
    place: Place,
}
fn turned(t: &'static str) -> &'static str {
    match t {
        "parent" => "child",
        "child" => "parent",
        "uncle or aunt" => "nephew or niece",
        "nephew or niece" => "uncle or aunt",
        "grandparent" => "grandchild",
        "grandchild" => "grandparent",
        t => t,
    }
}
fn family(b: &Book, s: usize, l: usize, out: &mut Vec<Tie>) {
    let toks = &b.lines[s][l].toks;
    for (i, t) in toks.iter().enumerate() {
        let Some((tie, _)) = words::kin(&t.low) else { continue };
        if t.said || t.owns || i == 0 {
            continue;
        }
        let p = &toks[i - 1];
        let whose = if p.owns { p.who } else { None };
        let Some(whose) = whose.filter(|_| p.gap == Gap::Space) else { continue };
        let start = (0..i).rev().take_while(|&k| toks[k].who == Some(whose)).last().unwrap_or(i - 1);
        // Anna's brother Tom, or: Anna's brother, Tom,
        let after = toks.get(i + 1).filter(|n| {
            matches!(t.gap, Gap::Space | Gap::Comma)
                && !n.owns
                && n.who.is_some_and(|w| w != whose)
                && (t.gap == Gap::Space || n.gap != Gap::Space)
        });
        // Tom, Anna's brother, or: Tom was Anna's brother
        let before = start.checked_sub(1).and_then(|k| {
            let x = &toks[k];
            if x.gap == Gap::Comma && x.who.is_some() && !x.owns && t.gap != Gap::Space {
                x.who
            } else if matches!(x.low.as_str(), "was" | "is")
                && t.gap != Gap::Space
                && k > 0
                && !toks[k - 1].owns
                && !unsure(&toks[clause(toks, k)..k])
            {
                toks[k - 1].who
            } else {
                None
            }
        });
        let to = if after.is_some() { i + 1 } else { i };
        let Some(who) = after.and_then(|n| n.who).or(before).filter(|w| *w != whose) else { continue };
        let (a, c, tie2) = if who < whose { (who, whose, tie) } else { (whose, who, turned(tie)) };
        out.push(Tie { a, b: c, tie: tie2, word: t.low.clone(), of: who, place: b.place(s, l, start, to) });
    }
}
/// Half, step and full are often told apart only once.
fn same_tie(a: &str, b: &str) -> bool {
    a == b || a.contains("sibling") && b.contains("sibling")
}

fn deaths(b: &Book, s: usize, l: usize, dead: &mut Vec<(i64, usize, Place)>, alive: &mut Vec<(i64, usize, Place)>) {
    let toks = &b.lines[s][l].toks;
    for (i, t) in toks.iter().enumerate() {
        if t.said {
            continue;
        }
        let Some(w) = t.who else { continue };
        // Only from the last word of a name.
        if toks.get(i + 1).is_some_and(|n| n.who == Some(w) && t.gap == Gap::Space && !t.owns) {
            continue;
        }
        let first = (0..=i).rev().take_while(|&k| toks[k].who == Some(w)).last().unwrap_or(i);
        let c = clause(toks, first);
        let next = |n: usize| toks.get(i + n).map_or("", |t| t.low.as_str());
        let doubt = |from: usize, to: usize| {
            unsure(&toks[from..to.min(toks.len())])
                || toks[from..to.min(toks.len())].iter().any(|t| {
                    matches!(
                        t.low.as_str(),
                        "nearly"
                            | "thought"
                            | "believed"
                            | "feared"
                            | "dreamed"
                            | "dreamt"
                            | "hoped"
                            | "until"
                            | "before"
                            | "after"
                            | "when"
                            | "whether"
                            | "father"
                            | "mother"
                            | "brother"
                            | "sister"
                            | "wife"
                            | "husband"
                            | "son"
                            | "daughter"
                            | "friend"
                    )
                })
        };
        if t.gap == Gap::Space && !t.owns {
            let gone = match next(1) {
                "died" | "drowned" => 1,
                "was" | "lay" if matches!(next(2), "dead" | "killed" | "murdered") => 2,
                "had" if matches!(next(2), "died" | "drowned") => 2,
                "had" if next(2) == "been" && matches!(next(3), "killed" | "murdered") => 3,
                _ => 0,
            };
            // Died of laughter, dead tired.
            let odd = matches!(
                next(gone + 1),
                "of" | "tired"
                    | "asleep"
                    | "to"
                    | "drunk"
                    | "certain"
                    | "set"
                    | "serious"
                    | "against"
                    | "inside"
                    | "laughing"
                    | "away"
            ) && toks.get(i + gone).is_some_and(|t| t.gap == Gap::Space)
                && !matches!(next(gone + 2), "cancer" | "fever" | "typhoid" | "consumption" | "pneumonia" | "cholera");
            if gone > 0 && !odd && !doubt(c, i + gone + 1) {
                dead.push((w, s, b.place(s, l, first, i + gone)));
                continue;
            }
        }
        // Tom said, or: said Tom.
        let acts = t.gap == Gap::Space && !t.owns && SPEAK.contains(&next(1));
        let spoken = first > 0
            && !t.owns
            && toks[first - 1].gap == Gap::Space
            && SPEAK[..14].contains(&toks[first - 1].low.as_str());
        if (acts || spoken)
            && !doubt(c, i + 2)
            && !toks[c..i].iter().any(|t| matches!(t.low.as_str(), "remembered" | "had" | "ghost" | "used"))
        {
            let (a, z) = if acts { (first, i + 1) } else { (first - 1, i) };
            alive.push((w, s, b.place(s, l, a, z)));
        }
    }
}

fn days_in(y: Option<i32>, m: u32) -> u32 {
    match m {
        2 => y.map_or(29, |y| if NaiveDate::from_ymd_opt(y, 2, 29).is_some() { 29 } else { 28 }),
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];

fn dates(b: &Book, s: usize, l: usize, out: &mut Vec<Finding>) {
    let toks = &b.lines[s][l].toks;
    let scene = &b.scenes[s];
    let year = |k: usize| {
        toks.get(k)
            .filter(|t| t.low.len() == 4 && k > 0 && matches!(toks[k - 1].gap, Gap::Space | Gap::Comma))
            .and_then(|t| t.low.parse::<i32>().ok())
            .filter(|y| (1000..=2999).contains(y))
    };
    for (i, t) in toks.iter().enumerate() {
        if let Some(m) = words::month(&t.low).filter(|_| t.cap) {
            // The 31st of June, 31 June, June 31, June the 31st.
            let mut found = None;
            if let Some(p) = i.checked_sub(1) {
                let k = if toks[p].low == "of" { p.checked_sub(1) } else { Some(p) };
                if let Some(k) = k
                    && toks[k].gap == Gap::Space
                    && let Some(d) = words::day(&toks[k].low)
                    // "The second of June" is a day; "the second June" is not.
                    && (toks[p].low == "of" || toks[k].low.starts_with(|c: char| c.is_ascii_digit()))
                {
                    found = Some((d, k, i));
                }
            }
            if found.is_none() && t.gap == Gap::Space {
                let k = if toks.get(i + 1).is_some_and(|x| x.low == "the") { i + 2 } else { i + 1 };
                if let Some(d) = toks.get(k).and_then(|x| words::day(&x.low)) {
                    found = Some((d, i, k));
                }
            }
            let Some((d, from, to)) = found else { continue };
            let y = year(to + 1);
            let end = if y.is_some() { to + 1 } else { to };
            let known = y.or(scene.date.map(|d| d.year()));
            if d > days_in(y, m) && (29..=31).contains(&d) {
                let place = b.place(s, l, from, end);
                let why = if m == 2 && d == 29 {
                    format!("{} was not a leap year, so its February has 28 days.", y.unwrap_or_default())
                } else {
                    format!("{} has {} days.", MONTHS[m as usize - 1], days_in(y, m))
                };
                out.push(Finding {
                    key: format!("date:{}:{}", scene.id, place.hit),
                    kind: "date",
                    who: None,
                    title: format!(
                        "There is no {d} {}{}",
                        MONTHS[m as usize - 1],
                        y.map_or(String::new(), |y| format!(" {y}"))
                    ),
                    why,
                    places: vec![place],
                    guessed: false,
                });
                continue;
            }
            // Tuesday, 14 March 1905.
            let w = from
                .checked_sub(1)
                .map(|k| if toks[k].low == "the" { k.saturating_sub(1) } else { k })
                .filter(|&k| k < from && toks[k].gap as u8 <= Gap::Comma as u8);
            if let Some(k) = w
                && let Some(day) = words::weekday(&toks[k].low)
                && let Some(yy) = known
                && let Some(date) = NaiveDate::from_ymd_opt(yy, m, d)
                && date.weekday() != day
            {
                let real = DAYS[date.weekday().num_days_from_monday() as usize];
                let place = b.place(s, l, k, end);
                let why = if y.is_some() {
                    "Worked out with the calendar in use since 1582.".into()
                } else {
                    format!("The year {yy} comes from this scene’s story date.")
                };
                out.push(Finding {
                    key: format!("date:{}:{}", scene.id, place.hit),
                    kind: "date",
                    who: None,
                    title: format!(
                        "{d} {} {yy} was a {real}, not a {}",
                        MONTHS[m as usize - 1],
                        DAYS[day.num_days_from_monday() as usize]
                    ),
                    why,
                    places: vec![place],
                    guessed: false,
                });
            }
            continue;
        }
        // It was Tuesday, in a scene dated on a Monday.
        if let Some(day) = words::weekday(&t.low)
            && let Some(date) = scene.date
            && !t.said
            && i >= 2
            && toks[i - 2].low == "it"
            && toks[i - 1].low == "was"
            && t.gap != Gap::Space
            && date.weekday() != day
        {
            let real = DAYS[date.weekday().num_days_from_monday() as usize];
            let place = b.place(s, l, i - 2, i);
            out.push(Finding {
                key: format!("date:{}:{}", scene.id, place.hit),
                kind: "date",
                who: None,
                title: format!(
                    "This scene is dated on a {real}, but the text says {}",
                    DAYS[day.num_days_from_monday() as usize]
                ),
                why: format!("Its story date is {}.", date.format("%-d %B %Y")),
                places: vec![place],
                guessed: false,
            });
        }
    }
}

fn born(w: &Who) -> Option<i32> {
    let v = &w
        .fields
        .iter()
        .find(|f| {
            matches!(f.0.trim().to_lowercase().as_str(), "born" | "birth" | "birthday" | "date of birth" | "birth date")
        })?
        .1;
    v.split(|c: char| !c.is_ascii_digit()).filter(|p| p.len() == 4).find_map(|p| p.parse().ok())
}

pub struct Outcome {
    pub findings: Vec<Finding>,
    pub known: Vec<Known>,
}

/// `present` holds, for everybody and every thread, the scenes they are in, in reading order.
pub fn check(scenes: &[Scene], cast: &[Who], present: &HashMap<i64, Vec<usize>>) -> Outcome {
    let finder = Names::new(cast);
    let raw: Vec<Vec<&str>> = scenes.iter().map(|s| s.text.split('\n').collect()).collect();
    let lines: Vec<Vec<Line>> = raw
        .iter()
        .map(|s| {
            s.iter()
                .map(|l| {
                    let mut toks = line(l);
                    finder.mark(&mut toks);
                    Line { toks }
                })
                .collect()
        })
        .collect();
    let sex = sexes(cast, &lines);
    let b = Book { scenes, raw, lines, names: cast.iter().map(|w| (w.id, w.name.clone())).collect(), sex };
    let (mut facts, mut age, mut ties, mut dead, mut alive, mut out) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for s in 0..scenes.len() {
        for l in 0..b.lines[s].len() {
            looks(&b, s, l, &mut facts);
            body(&b, s, l, &mut facts);
            ages(&b, s, l, &mut age);
            family(&b, s, l, &mut ties);
            deaths(&b, s, l, &mut dead, &mut alive);
            dates(&b, s, l, &mut out);
        }
    }

    // Looks and marks: one place for each thing said, the usual one first.
    let mut groups: BTreeMap<(i64, String), Vec<&Fact>> = BTreeMap::new();
    for f in &facts {
        groups.entry((f.who, f.topic.clone())).or_default().push(f);
    }
    for w in cast {
        for topic in ["eyes", "hair"] {
            let Some(noted) = w
                .fields
                .iter()
                .find(|f| f.0.trim().to_lowercase().starts_with(if topic == "eyes" { "eye" } else { "hair" }))
            else {
                continue;
            };
            let of = if topic == "eyes" { words::eye } else { words::hair };
            let Some(m) =
                noted.1.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter_map(of).reduce(|a, b| a | b)
            else {
                continue;
            };
            let mut off: Vec<&Fact> = groups.remove(&(w.id, topic.into())).unwrap_or_default();
            off.retain(|f| f.mask & m == 0 && !(topic == "hair" && f.mask == GREY));
            let mut said: Vec<&str> = vec![];
            for f in &off {
                if !said.contains(&f.value.as_str()) {
                    said.push(&f.value);
                }
            }
            if !off.is_empty() {
                let note = noted.1.trim();
                let mut low = note.chars();
                let note: String = low.next().map_or(String::new(), |c| c.to_lowercase().chain(low).collect());
                out.push(Finding {
                    key: format!("looks:{}:{topic}:{note}:{}", w.id, said.join(",")),
                    kind: "looks",
                    who: Some(w.id),
                    title: format!(
                        "{}’s {topic} are {note} in your notes, but {} in the text",
                        w.name,
                        said.join(" and ")
                    )
                    .replace("hair are", "hair is"),
                    why: "The note in Cast and the text cannot both be right.".into(),
                    places: off.iter().map(|f| f.place.clone()).collect(),
                    guessed: off.iter().all(|f| f.guessed),
                });
            }
        }
    }
    for ((who, topic), fs) in &groups {
        let hair = topic == "hair";
        let mut kinds: Vec<(u16, Vec<&Fact>)> = vec![];
        for f in fs {
            match kinds.iter_mut().find(|k| k.0 & f.mask != 0) {
                Some(k) => k.1.push(f),
                None => kinds.push((f.mask, vec![f])),
            }
        }
        // Hair goes grey in most lives.
        if hair {
            kinds.retain(|k| k.0 != GREY);
        }
        if kinds.len() < 2 {
            continue;
        }
        kinds.sort_by_key(|k| std::cmp::Reverse(k.1.len()));
        let mut said: Vec<String> = kinds.iter().map(|k| k.1[0].value.clone()).collect();
        let key = {
            let mut k = said.clone();
            k.sort();
            format!("looks:{who}:{topic}:{}", k.join(","))
        };
        said.truncate(4);
        let last = said.pop().unwrap_or_default();
        let name = b.name(*who);
        let (kind, title) = if matches!(topic.as_str(), "eyes" | "hair") {
            ("looks", format!("{name}’s {topic} {} {}, then {last}", if hair { "is" } else { "are" }, said.join(", ")))
        } else {
            (
                "body",
                format!(
                    "{name}’s {} is on the {}, then on the {last}",
                    topic.split(" on ").next().unwrap_or(topic),
                    said.join(", ")
                ),
            )
        };
        let counts: Vec<String> = kinds
            .iter()
            .map(|k| {
                format!(
                    "{} {}",
                    k.1[0].value,
                    if k.1.len() == 1 { "once".into() } else { format!("{} times", k.1.len()) }
                )
            })
            .collect();
        // Up to two places for each side.
        let places = kinds.iter().flat_map(|k| k.1.iter().take(2)).map(|f| f.place.clone()).collect();
        out.push(Finding {
            key,
            kind,
            who: Some(*who).filter(|w| *w != super::read::NARRATOR),
            title,
            why: format!("The book says {}.", counts.join(" and ")),
            places,
            guessed: kinds.iter().any(|k| k.1.iter().all(|f| f.guessed)),
        });
    }

    // Ages against the calendar, or against the order of the book when scenes have no dates.
    let mut by: BTreeMap<i64, Vec<&Age>> = BTreeMap::new();
    for a in &age {
        by.entry(a.who).or_default().push(a);
    }
    for (who, list) in &by {
        let name = b.name(*who);
        let birth = cast.iter().find(|w| w.id == *who).and_then(born);
        let mut told = false;
        if let Some(y) = birth {
            for a in list {
                if let Some(d) = scenes[a.scene].date {
                    let most = d.year() - y;
                    if a.years > most || a.years < most - 1 {
                        out.push(Finding {
                            key: format!("age:{who}:{}:{}", a.years, a.place.node),
                            kind: "age",
                            who: Some(*who),
                            title: format!("{name} is {} here, but should be {} or {most}", a.years, most - 1),
                            why: format!(
                                "Your notes say born in {y}, and the scene is dated {}.",
                                d.format("%-d %B %Y")
                            ),
                            places: vec![a.place.clone()],
                            guessed: a.guessed,
                        });
                        told = true;
                    }
                }
            }
        }
        if told {
            continue;
        }
        'pairs: for (i, x) in list.iter().enumerate() {
            for z in &list[i + 1..] {
                let grown = z.years - x.years;
                let (bad, why) = match (scenes[x.scene].date, scenes[z.scene].date) {
                    (Some(a), Some(c)) => {
                        let gap = (c - a).num_days() as f64 / 365.25;
                        (f64::from(grown) > gap + 1.0 || f64::from(grown) < gap - 1.0, format!("The scenes are dated {} and {}.", a.format("%-d %B %Y"), c.format("%-d %B %Y")))
                    }
                    _ => (grown < 0, "The later scene makes this person younger. If it looks back, give both scenes a story date and the check will work it out.".into()),
                };
                if bad {
                    out.push(Finding {
                        key: format!("age:{who}:{}:{}", x.years, z.years),
                        kind: "age",
                        who: Some(*who),
                        title: format!("{name} is {}, then {}", x.years, z.years),
                        why,
                        places: vec![x.place.clone(), z.place.clone()],
                        guessed: x.guessed || z.guessed,
                    });
                    break 'pairs;
                }
            }
        }
    }

    let mut pairs: BTreeMap<(i64, i64), Vec<&Tie>> = BTreeMap::new();
    for t in &ties {
        pairs.entry((t.a, t.b)).or_default().push(t);
    }
    for ((x, y), list) in &pairs {
        if let Some(z) = list.iter().find(|t| !same_tie(t.tie, list[0].tie)) {
            let f = list[0];
            let other = |t: &Tie| if t.of == *x { *y } else { *x };
            out.push(Finding {
                key: format!("family:{x}:{y}:{}:{}", f.tie, z.tie),
                kind: "family",
                who: Some(f.of),
                title: format!(
                    "{} is {}’s {}, then {} is {}’s {}",
                    b.name(f.of),
                    b.name(other(f)),
                    f.word,
                    b.name(z.of),
                    b.name(other(z)),
                    z.word
                ),
                why: "Both cannot be true at once, unless the family has a secret.".into(),
                places: vec![f.place.clone(), z.place.clone()],
                guessed: false,
            });
        }
    }

    // The dead who speak.
    let mut seen = vec![];
    for (who, s, p) in &dead {
        if seen.contains(who) {
            continue;
        }
        let back = alive.iter().find(|(w, t, _)| {
            w == who && t > s && !matches!((scenes[*s].date, scenes[*t].date), (Some(a), Some(c)) if c < a)
        });
        if let Some((_, t, q)) = back {
            seen.push(*who);
            let dated = scenes[*s].date.is_some() && scenes[*t].date.is_some();
            out.push(Finding {
                key: format!("death:{who}:{}:{}", p.node, q.node),
                kind: "death",
                who: Some(*who),
                title: format!("{} is dead, then acts again", b.name(*who)),
                why: if dated {
                    "The story dates put the second scene later.".into()
                } else {
                    "If the second scene looks back, give both scenes a story date and this goes away.".into()
                },
                places: vec![p.clone(), q.clone()],
                guessed: false,
            });
        }
    }

    // Threads and people the book forgets.
    let n = scenes.len();
    if n >= 8 {
        for w in cast {
            let Some(at) = present.get(&w.id).filter(|a| !a.is_empty()) else { continue };
            let last = at[at.len() - 1];
            let left = n - 1 - last;
            let part = left as f64 / n as f64;
            let gone_for_good = dead.iter().any(|d| d.0 == w.id);
            let (yes, kind) = match w.kind.as_str() {
                "thread" => (part >= 0.25, "thread"),
                "character" => (at.len() >= 4 && part >= 0.4 && at.len() * 3 >= last && !gone_for_good, "person"),
                _ => (false, ""),
            };
            if yes {
                let title = if kind == "thread" {
                    format!("The thread “{}” is left hanging", w.name)
                } else {
                    format!("{} disappears from the story", w.name)
                };
                out.push(Finding {
                    key: format!("{kind}:{}:{}", w.id, scenes[last].id),
                    kind,
                    who: Some(w.id),
                    title,
                    why: format!(
                        "In {} of the {} scenes up to here, and in none of the {left} after it.",
                        at.len(),
                        last + 1
                    ),
                    places: vec![Place {
                        node: scenes[last].id,
                        line: 0,
                        at: 0,
                        len: 0,
                        before: String::new(),
                        hit: String::new(),
                        after: String::new(),
                    }],
                    guessed: false,
                });
            }
        }
    }

    out.extend(super::names::slips(&b.lines, cast, |s, l, t| b.place(s, l, t, t)));
    spellings(&b, &mut out);

    const ORDER: [&str; 11] =
        ["death", "looks", "body", "age", "family", "date", "name", "thread", "person", "order", "spelling"];
    out.sort_by_key(|f| (f.guessed, ORDER.iter().position(|k| *k == f.kind)));
    let mut known: Vec<Known> = facts
        .iter()
        .map(|f| Known {
            who: f.who,
            topic: f.topic.clone(),
            value: f.value.clone(),
            guessed: f.guessed,
            place: f.place.clone(),
        })
        .collect();
    known.extend(age.iter().map(|a| Known {
        who: a.who,
        topic: "age".into(),
        value: a.years.to_string(),
        guessed: a.guessed,
        place: a.place.clone(),
    }));
    known.extend(ties.iter().map(|t| Known {
        who: t.of,
        topic: "family".into(),
        value: format!("{}’s {}", b.name(if t.of == t.a { t.b } else { t.a }), t.word),
        guessed: false,
        place: t.place.clone(),
    }));
    known.extend(dead.iter().map(|(w, _, p)| Known {
        who: *w,
        topic: "death".into(),
        value: "dead".into(),
        guessed: false,
        place: p.clone(),
    }));
    Outcome { findings: out, known }
}

/// Scene, line and word.
type At = (usize, usize, usize);

/// Grey and gray in one book. The rarer one is shown.
fn spellings(b: &Book, out: &mut Vec<Finding>) {
    let mut n: HashMap<&str, (usize, Vec<At>)> = HashMap::new();
    for (s, ls) in b.lines.iter().enumerate() {
        for (l, x) in ls.iter().enumerate() {
            for (i, t) in x.toks.iter().enumerate() {
                // Miss Gray keeps her name.
                if (!t.cap || t.first)
                    && let Some((a, c)) = SPELLINGS.iter().find(|p| p.0 == t.low || p.1 == t.low)
                {
                    let e = n.entry(if *a == t.low { a } else { c }).or_default();
                    e.0 += 1;
                    if e.1.len() < 4 {
                        e.1.push((s, l, i));
                    }
                }
            }
        }
    }
    // Realise and recognize are one habit, so they are one line in the list.
    let ending = |w: &str| w.ends_with("ise") || w.ends_with("ised");
    let (mut s_end, mut z_end): ((usize, Vec<_>), (usize, Vec<_>)) = Default::default();
    for (a, c) in SPELLINGS.iter().filter(|p| ending(p.0)) {
        for (w, to) in [(a, &mut s_end), (c, &mut z_end)] {
            if let Some(x) = n.get(w) {
                to.0 += x.0;
                to.1.extend(x.1.iter().copied());
            }
        }
    }
    if s_end.0 > 0 && z_end.0 > 0 {
        let (few, many, fw, mw) =
            if s_end.0 <= z_end.0 { (s_end, z_end, "-ise", "-ize") } else { (z_end, s_end, "-ize", "-ise") };
        let mut at = few.1;
        at.sort_unstable();
        out.push(Finding {
            key: "spelling:-ise".into(),
            kind: "spelling",
            who: None,
            title: format!("Both “{mw}” and “{fw}” endings"),
            why: format!("Words such as “realise”: {} with “{mw}”, {} with “{fw}”.", many.0, few.0),
            places: at.iter().take(8).map(|&(s, l, i)| b.place(s, l, i, i)).collect(),
            guessed: false,
        });
    }
    for (a, c) in SPELLINGS.into_iter().filter(|p| !ending(p.0)) {
        let (Some(x), Some(y)) = (n.get(a), n.get(c)) else { continue };
        let (few, many, fw, mw) = if x.0 <= y.0 { (x, y, a, c) } else { (y, x, c, a) };
        let times = |n: usize| if n == 1 { "once".to_string() } else { format!("{n} times") };
        out.push(Finding {
            key: format!("spelling:{a}"),
            kind: "spelling",
            who: None,
            title: format!("Both “{mw}” and “{fw}”"),
            why: format!("“{mw}” {}, “{fw}” {}.", times(many.0), times(few.0)),
            places: few.1.iter().map(|&(s, l, i)| b.place(s, l, i, i)).collect(),
            guessed: false,
        });
    }
}
