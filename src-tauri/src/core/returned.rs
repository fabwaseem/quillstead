// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! An editor's copy comes home. The Word file that went out is matched to the scenes it was made
//! from, paragraph by paragraph, and every difference lands in its scene as a revision mark that
//! the writer accepts or declines. Tracked or not makes no difference, comments come along, and
//! what the writer changed meanwhile stays.
use super::bring::{Line, is_break};
use super::doc::{Block, Inline, Marks, merge, plain};
use serde::Serialize;
use similar::{Algorithm, DiffOp, TextDiff, capture_diff_slices};
use std::collections::HashSet;

pub struct Mine {
    pub id: i64,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub id: i64,
    /// Words suggested and words struck out.
    pub added: i64,
    pub cut: i64,
    pub comments: usize,
    #[serde(skip)]
    pub blocks: Vec<Block>,
}
#[derive(Debug, Default, Serialize)]
pub struct Merged {
    pub scenes: Vec<Change>,
    /// Scenes the file does not hold; they stay as they are.
    pub missing: Vec<i64>,
    /// Paragraphs that both sides changed.
    pub both: usize,
    pub matched: usize,
}

/// The same paragraph after a trip through Word: straight quotes, other dashes, doubled spaces.
fn norm(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '’' | '‘' => out.push('\''),
            '“' | '”' => out.push('"'),
            '\u{2011}' => out.push('-'),
            '…' => out.push_str("..."),
            c if c.is_whitespace() => {
                if !out.ends_with(' ') && !out.is_empty() {
                    out.push(' ');
                }
            }
            c => out.push(c),
        }
    }
    out.truncate(out.trim_end().len());
    out
}
fn text_of(b: &Block) -> String {
    norm(&plain(std::slice::from_ref(b)))
}
/// Short and stable, to remember which paragraphs were sent.
pub fn mark(b: &Block) -> u64 {
    text_of(b).bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The paragraph as it was before the editor's tracked changes.
fn before(b: &Block) -> Block {
    let mut b = b.clone();
    if let Block::Para { runs, .. } | Block::Heading { runs, .. } = &mut b {
        runs.retain(|r| !matches!(r, Inline::Text(_, m) | Inline::Footnote(_, m) if m.ins));
        for r in runs.iter_mut() {
            if let Inline::Text(_, m) | Inline::Footnote(_, m) = r {
                m.del = false;
            }
        }
    }
    b
}

/// Words, spaces and signs one by one, each with its formatting.
fn atoms(runs: &[Inline]) -> Vec<(String, Inline)> {
    let mut out: Vec<(String, Inline)> = vec![];
    for r in runs {
        match r {
            Inline::Text(t, m) => {
                let mut word = String::new();
                for c in t.chars() {
                    if c.is_alphanumeric() || matches!(c, '\'' | '’') && !word.is_empty() {
                        word.push(c);
                        continue;
                    }
                    if !word.is_empty() {
                        let w = std::mem::take(&mut word);
                        out.push((norm(&w), Inline::Text(w, m.clone())));
                    }
                    let key = if c.is_whitespace() { " ".into() } else { norm(&c.to_string()) };
                    out.push((key, Inline::Text(c.to_string(), m.clone())));
                }
                if !word.is_empty() {
                    out.push((norm(&word), Inline::Text(word, m.clone())));
                }
            }
            Inline::Break => out.push(("\n".into(), Inline::Break)),
            Inline::Footnote(t, m) => {
                out.push((format!("\u{fffc}{}", norm(t)), Inline::Footnote(t.clone(), m.clone())))
            }
        }
    }
    out
}
fn marks_of(i: &mut Inline) -> Option<&mut Marks> {
    match i {
        Inline::Text(_, m) | Inline::Footnote(_, m) => Some(m),
        Inline::Break => None,
    }
}
fn set(i: &Inline, ins: bool, del: bool) -> Inline {
    let mut i = i.clone();
    if let Some(m) = marks_of(&mut i) {
        m.ins = ins;
        m.del = del;
    }
    i
}
fn gone(i: &Inline) -> bool {
    matches!(i, Inline::Text(_, m) | Inline::Footnote(_, m) if m.del)
}

/// Mine with every difference from theirs marked.
fn weave(mine: &[Inline], theirs: &[Inline]) -> Vec<Inline> {
    let a: Vec<_> = atoms(mine).into_iter().filter(|x| !gone(&x.1)).collect();
    let b: Vec<_> = atoms(theirs).into_iter().filter(|x| !gone(&x.1)).collect();
    let keys = |v: &[(String, Inline)]| v.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    let ops = capture_diff_slices(Algorithm::Patience, &keys(&a), &keys(&b));
    let mut out: Vec<Inline> = vec![];
    let (mut cut, mut add): (Vec<Inline>, Vec<Inline>) = (vec![], vec![]);
    let n = ops.len();
    for (i, op) in ops.iter().enumerate() {
        let (x, y) = (&a[op.old_range()], &b[op.new_range()]);
        if let DiffOp::Equal { .. } = op {
            // A space or a comma left standing between two changes makes them unreadable.
            let small = i > 0
                && i + 1 < n
                && !x.iter().any(|t| t.0.chars().any(char::is_alphanumeric) || t.0.starts_with('\u{fffc}'));
            if small && !(cut.is_empty() && add.is_empty()) {
                cut.extend(x.iter().map(|t| set(&t.1, false, true)));
                add.extend(y.iter().map(|t| set(&t.1, true, false)));
                continue;
            }
            out.append(&mut cut);
            out.append(&mut add);
            for (m, t) in x.iter().zip(y) {
                let mut m = m.1.clone();
                let c = if let Inline::Text(_, k) | Inline::Footnote(_, k) = &t.1 { k.comment.clone() } else { None };
                if let Some(k) = marks_of(&mut m) {
                    k.ins = false;
                    // A comment of my own that came back with the file is the one I have.
                    if let Some(c) = c.filter(|c| k.comment.as_ref().is_none_or(|o| o.text != c.text)) {
                        k.comment = Some(c);
                    }
                }
                out.push(m);
            }
        } else {
            cut.extend(x.iter().map(|t| set(&t.1, false, true)));
            add.extend(y.iter().map(|t| set(&t.1, true, false)));
        }
    }
    out.append(&mut cut);
    out.append(&mut add);
    merge(&mut out);
    out
}
fn all(b: &Block, ins: bool) -> Block {
    let mut b = b.clone();
    if let Block::Para { runs, .. } | Block::Heading { runs, .. } = &mut b {
        runs.retain(|r| !gone(r));
        for r in runs.iter_mut() {
            *r = set(r, ins, !ins);
        }
    }
    b
}
fn alike(a: &str, b: &str) -> f32 {
    if a.len().max(b.len()) > 20 * (a.len().min(b.len()) + 1) {
        0.0
    } else {
        TextDiff::from_unicode_words(a, b).ratio()
    }
}
/// `sent` holds the marks of every paragraph that ever went out in a Word file, `titles` the
/// headings of the book, which some programs send back as plain lines.
pub fn take_in(mine: &[Mine], theirs: Vec<Line>, sent: &HashSet<u64>, titles: &HashSet<String>) -> Merged {
    let theirs: Vec<Block> = theirs
        .into_iter()
        .filter_map(|l| if let Line::Text(b) = l { Some(b) } else { None })
        .filter(|b| !is_break(b) && (!text_of(b).is_empty() || !text_of(&before(b)).is_empty()))
        .collect();
    let flat: Vec<(usize, usize)> = mine
        .iter()
        .enumerate()
        .flat_map(|(s, m)| {
            m.blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| !matches!(b, Block::Rule) && !text_of(b).is_empty())
                .map(move |(i, _)| (s, i))
        })
        .collect();
    let a: Vec<String> = flat.iter().map(|&(s, i)| text_of(&mine[s].blocks[i])).collect();
    let b: Vec<String> = theirs.iter().map(|t| text_of(&before(t))).collect();
    // For each of mine, the one it became; for each of theirs, whose it is.
    let mut to: Vec<Option<usize>> = vec![None; a.len()];
    let mut from: Vec<Option<usize>> = vec![None; b.len()];
    for op in capture_diff_slices(Algorithm::Patience, &a, &b) {
        let (x, y) = (op.old_range(), op.new_range());
        if let DiffOp::Equal { .. } = op {
            for (i, j) in x.zip(y) {
                to[i] = Some(j);
                from[j] = Some(i);
            }
            continue;
        }
        let mut j = y.start;
        for i in x {
            // Short lines are too alike to be told apart by their words alone.
            if let Some(k) = (j..y.end.min(j + 12))
                .find(|&k| alike(&a[i], &b[k]) > 0.45 || alike(&a[i], &text_of(&theirs[k])) > 0.45)
            {
                to[i] = Some(k);
                from[k] = Some(i);
                j = k + 1;
            }
        }
    }
    let mut out = Merged { matched: to.iter().flatten().count(), ..Default::default() };
    for (s, m) in mine.iter().enumerate() {
        let own: Vec<usize> = (0..flat.len()).filter(|&f| flat[f].0 == s).collect();
        if own.is_empty() {
            continue;
        }
        let hits = own.iter().filter(|&&f| to[f].is_some()).count();
        // An editor may send back three chapters of thirty.
        if hits * 10 < own.len() * 3 {
            out.missing.push(m.id);
            continue;
        }
        let mut blocks = vec![];
        let mut touched = false;
        for (i, block) in m.blocks.iter().enumerate() {
            let Some(f) = own.iter().copied().find(|&f| flat[f].1 == i) else {
                blocks.push(block.clone());
                continue;
            };
            let mut last = None;
            if let Some(j) = to[f] {
                last = Some(j);
                let t = &theirs[j];
                let comments = t
                    .runs()
                    .iter()
                    .any(|r| matches!(r, Inline::Text(_, m) | Inline::Footnote(_, m) if m.comment.is_some()));
                let tracked =
                    t.runs().iter().any(|r| matches!(r, Inline::Text(_, m) | Inline::Footnote(_, m) if m.ins || m.del));
                let same = text_of(t) == a[f]
                    && atoms(t.runs()).iter().filter(|x| x.0.starts_with('\u{fffc}') && !gone(&x.1)).count()
                        == atoms(block.runs()).iter().filter(|x| x.0.starts_with('\u{fffc}')).count();
                // It came back as it went out, and mine is newer.
                let mine_newer = !tracked && !same && sent.contains(&mark(t));
                if mine_newer || same && !comments {
                    blocks.push(block.clone());
                } else {
                    let mut n = block.clone();
                    let woven = weave(block.runs(), t.runs());
                    if !same && b[j] != a[f] && (tracked || !sent.is_empty() && !sent.contains(&mark(block))) {
                        out.both += 1;
                    }
                    if woven != *block.runs() {
                        touched = true;
                    }
                    if let Block::Para { runs, .. } | Block::Heading { runs, .. } = &mut n {
                        *runs = woven;
                    }
                    blocks.push(n);
                }
            } else if sent.is_empty() || sent.contains(&mark(block)) {
                // Struck out as a whole, unless I wrote it after the file had left.
                blocks.push(all(block, false));
                touched = true;
            } else {
                blocks.push(block.clone());
            }
            // What the editor wrote after this paragraph.
            if let Some(j) = last {
                for k in j + 1..theirs.len() {
                    if from[k].is_some() {
                        break;
                    }
                    let low = b[k].to_lowercase();
                    let end = low == "the end"
                        || titles.contains(&low)
                        || low.len() < 60
                            && low.strip_prefix("chapter ").or(low.strip_prefix("part ")).is_some_and(|r| {
                                r.starts_with(|c: char| c.is_ascii_digit())
                                    || r.split_whitespace()
                                        .next()
                                        .is_some_and(|w| super::continuity::words::number(w).is_some())
                            });
                    // Taken out by me since it was sent, so it is not new.
                    if text_of(&theirs[k]).is_empty() || end || sent.contains(&mark(&theirs[k])) {
                        continue;
                    }
                    blocks.push(all(&theirs[k], true));
                    touched = true;
                }
            }
        }
        if touched {
            let (mut added, mut cut) = (String::new(), String::new());
            let mut ids = HashSet::new();
            for b in &blocks {
                for r in b.runs() {
                    if let Inline::Text(t, m) = r {
                        if m.ins {
                            added.push_str(t)
                        } else if m.del {
                            cut.push_str(t)
                        }
                        if let Some(c) = &m.comment {
                            ids.insert(c.id.clone());
                        }
                    }
                }
                added.push(' ');
                cut.push(' ');
            }
            let old: HashSet<&String> = m
                .blocks
                .iter()
                .flat_map(|b| b.runs())
                .filter_map(|r| if let Inline::Text(_, m) = r { m.comment.as_ref().map(|c| &c.id) } else { None })
                .collect();
            out.scenes.push(Change {
                id: m.id,
                added: super::doc::count_words(&added),
                cut: super::doc::count_words(&cut),
                comments: ids.iter().filter(|i| !old.contains(i)).count(),
                blocks,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::doc::{Comment, clean, text};
    use super::*;

    fn p(s: &str) -> Block {
        Block::para(vec![text(s)])
    }
    fn mine(v: &[&[&str]]) -> Vec<Mine> {
        v.iter().enumerate().map(|(i, s)| Mine { id: i as i64 + 1, blocks: s.iter().map(|t| p(t)).collect() }).collect()
    }
    fn lines(v: &[&str]) -> Vec<Line> {
        v.iter().map(|s| Line::Text(p(s))).collect()
    }
    fn show(b: &[Block]) -> String {
        b.iter()
            .map(|b| {
                b.runs()
                    .iter()
                    .map(|r| match r {
                        Inline::Text(t, m) if m.ins => format!("[+{t}]"),
                        Inline::Text(t, m) if m.del => format!("[-{t}]"),
                        Inline::Text(t, m) if m.comment.is_some() => format!("<{t}>"),
                        Inline::Text(t, _) => t.clone(),
                        _ => "¹".into(),
                    })
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("|")
    }

    #[test]
    fn untracked_edits_land_in_their_scene() {
        let m = mine(&[
            &["The moon rose over the hill.", "He went home at last."],
            &["Morning came slowly to the harbour.", "Nobody spoke."],
        ]);
        let r = take_in(
            &m,
            lines(&[
                "The Title",
                "Chapter 1",
                "The moon rose over the quiet hill.",
                "He went home at last.",
                "#",
                "Morning came to the harbour.",
                "Gulls cried.",
                "Nobody spoke.",
                "THE END",
            ]),
            &HashSet::new(),
            &HashSet::new(),
        );
        assert_eq!(
            r.scenes.iter().map(|s| (s.id, show(&s.blocks))).collect::<Vec<_>>(),
            [
                (1, "The moon rose over the [+quiet ]hill.|He went home at last.".into()),
                (2, "Morning came [-slowly ]to the harbour.|[+Gulls cried.]|Nobody spoke.".into())
            ]
        );
        assert_eq!((r.scenes[1].added, r.scenes[1].cut), (2, 1));
        // Declining everything gives the old words back, accepting gives the editor's.
        assert_eq!(plain(&clean(&r.scenes[1].blocks)), "Morning came to the harbour.\nGulls cried.\nNobody spoke.");
    }

    #[test]
    fn tracked_changes_and_comments() {
        let m = mine(&[&["She walked to the door and opened it.", "“Come in,” she said."]]);
        let t = |s: &str, ins, del| Inline::Text(s.into(), Marks { ins, del, ..Default::default() });
        let c = Marks {
            comment: Some(Comment { id: "w1".into(), text: "Who?".into(), at: 1, done: false }),
            ..Default::default()
        };
        let l = vec![
            Line::Text(Block::para(vec![
                t("She ", false, false),
                t("walked", false, true),
                t("strode", true, false),
                t(" to the door and opened it.", false, false),
            ])),
            Line::Text(Block::para(vec![
                t("\"Come in,\" ", false, false),
                Inline::Text("she".into(), c),
                t(" said.", false, false),
            ])),
        ];
        let r = take_in(&m, l, &HashSet::new(), &HashSet::new());
        assert_eq!(
            show(&r.scenes[0].blocks),
            "She [-walked][+strode] to the door and opened it.|“Come in,” <she> said."
        );
        assert_eq!(r.scenes[0].comments, 1);
    }

    #[test]
    fn my_newer_words_stay() {
        let old = mine(&[&[
            "The first line as it was sent out.",
            "The second line as it was sent out.",
            "The third line was sent too.",
        ]]);
        let sent: HashSet<u64> = old[0].blocks.iter().map(mark).collect();
        let now = mine(&[&[
            "The first line as I rewrote it since then, sent out.",
            "The second line as it was sent out.",
            "The third line was sent too.",
            "A paragraph written since.",
        ]]);
        let r = take_in(
            &now,
            lines(&[
                "The first line as it was sent out.",
                "The second line as it was mailed out.",
                "The third line was sent too.",
            ]),
            &sent,
            &HashSet::new(),
        );
        assert_eq!(
            show(&r.scenes[0].blocks),
            "The first line as I rewrote it since then, sent out.|The second line as it was [-sent][+mailed] out.|The third line was sent too.|A paragraph written since."
        );
    }

    #[test]
    fn a_part_of_the_book_leaves_the_rest_alone() {
        let m = mine(&[
            &["Alpha beta gamma delta.", "Epsilon zeta eta theta."],
            &["Iota kappa lambda mu.", "Nu xi omicron pi."],
        ]);
        let r =
            take_in(&m, lines(&["Alpha beta gamma delta.", "Epsilon zeta theta."]), &HashSet::new(), &HashSet::new());
        assert_eq!((r.scenes.len(), r.missing.clone()), (1, vec![2]));
        assert!(
            take_in(
                &m,
                lines(&[
                    "Alpha beta gamma delta.",
                    "Epsilon zeta eta theta.",
                    "Iota kappa lambda mu.",
                    "Nu xi omicron pi."
                ]),
                &HashSet::new(),
                &HashSet::new()
            )
            .scenes
            .is_empty()
        );
    }
}
