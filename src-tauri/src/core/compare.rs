// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! A comparison a writer can read: paragraphs are matched first, then words inside them.
use super::doc::{Block, plain};
use serde::Serialize;
use similar::{Algorithm, ChangeTag, DiffOp, TextDiff, capture_diff_slices};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bit {
    /// same, add or cut
    pub k: &'static str,
    pub t: String,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Piece {
    /// same, add, cut or edit
    pub k: &'static str,
    pub bits: Vec<Bit>,
}

fn paragraphs(b: &[Block]) -> Vec<String> {
    b.iter()
        .map(|b| if matches!(b, Block::Rule) { "* * *".to_string() } else { plain(std::slice::from_ref(b)) })
        .filter(|s| !s.trim().is_empty())
        .collect()
}

fn bit(k: &'static str, t: &str) -> Bit {
    Bit { k, t: t.into() }
}

fn words(a: &str, b: &str) -> Vec<Bit> {
    let d = TextDiff::configure().algorithm(Algorithm::Patience).diff_unicode_words(a, b);
    let mut out: Vec<Bit> = vec![];
    for c in d.iter_all_changes() {
        let k = match c.tag() {
            ChangeTag::Equal => "same",
            ChangeTag::Insert => "add",
            ChangeTag::Delete => "cut",
        };
        match out.last_mut() {
            Some(l) if l.k == k => l.t.push_str(c.value()),
            _ => out.push(bit(k, c.value())),
        }
    }
    tidy(out)
}

/// Single spaces and commas kept between two changes make a comparison unreadable:
/// "cut add ' ' cut add" becomes one cut and one add.
fn tidy(bits: Vec<Bit>) -> Vec<Bit> {
    let mut out: Vec<Bit> = vec![];
    let (mut cut, mut add) = (String::new(), String::new());
    let n = bits.len();
    for (i, b) in bits.into_iter().enumerate() {
        match b.k {
            "cut" => cut.push_str(&b.t),
            "add" => add.push_str(&b.t),
            _ if i > 0
                && i + 1 < n
                && (!cut.is_empty() || !add.is_empty())
                && !b.t.chars().any(char::is_alphanumeric) =>
            {
                cut.push_str(&b.t);
                add.push_str(&b.t);
            }
            _ => {
                flush(&mut out, &mut cut, &mut add);
                out.push(b);
            }
        }
    }
    flush(&mut out, &mut cut, &mut add);
    out
}

fn flush(out: &mut Vec<Bit>, cut: &mut String, add: &mut String) {
    // Shared trailing space picked up by joining belongs to neither side.
    let tail = cut
        .chars()
        .rev()
        .zip(add.chars().rev())
        .take_while(|(a, b)| a == b && !a.is_alphanumeric())
        .map(|(a, _)| a)
        .collect::<Vec<_>>();
    let keep: String = tail.iter().rev().collect();
    cut.truncate(cut.len() - keep.len());
    add.truncate(add.len() - keep.len());
    for (k, s) in [("cut", &mut *cut), ("add", &mut *add)] {
        if !s.is_empty() {
            out.push(bit(k, s));
            s.clear();
        }
    }
    if !keep.is_empty() {
        out.push(bit("same", &keep));
    }
}

fn alike(a: &str, b: &str) -> f32 {
    if a.len().max(b.len()) > 20 * (a.len().min(b.len()) + 1) {
        return 0.0;
    }
    TextDiff::from_unicode_words(a, b).ratio()
}

pub fn compare(a: &[Block], b: &[Block]) -> Vec<Piece> {
    let (a, b) = (paragraphs(a), paragraphs(b));
    let whole = |k: &'static str, t: &str| Piece { k, bits: vec![bit(k, t)] };
    let mut out = vec![];
    for op in capture_diff_slices(Algorithm::Patience, &a, &b) {
        match op {
            DiffOp::Equal { old_index, len, .. } => {
                out.extend(a[old_index..old_index + len].iter().map(|t| whole("same", t)))
            }
            DiffOp::Delete { old_index, old_len, .. } => {
                out.extend(a[old_index..old_index + old_len].iter().map(|t| whole("cut", t)))
            }
            DiffOp::Insert { new_index, new_len, .. } => {
                out.extend(b[new_index..new_index + new_len].iter().map(|t| whole("add", t)))
            }
            DiffOp::Replace { old_index, old_len, new_index, new_len } => {
                let (x, y) = (&a[old_index..old_index + old_len], &b[new_index..new_index + new_len]);
                let mut j = 0;
                for old in x {
                    // The first later paragraph that is mostly the same text is its new version.
                    match (j..y.len().min(j + 12)).find(|k| alike(old, &y[*k]) > 0.45) {
                        Some(k) => {
                            out.extend(y[j..k].iter().map(|t| whole("add", t)));
                            out.push(Piece { k: "edit", bits: words(old, &y[k]) });
                            j = k + 1;
                        }
                        None => out.push(whole("cut", old)),
                    }
                }
                out.extend(y[j..].iter().map(|t| whole("add", t)));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::doc::text;
    fn d(p: &[&str]) -> Vec<Block> {
        p.iter().map(|s| Block::para(vec![text(*s)])).collect()
    }
    #[test]
    fn finds_edits_inside_paragraphs() {
        let r = compare(
            &d(&["The old house stood on the hill.", "Rain fell.", "Gone soon."]),
            &d(&["The old house leaned on the hill.", "New here entirely, nothing alike.", "Rain fell."]),
        );
        assert_eq!(r.iter().map(|p| p.k).collect::<Vec<_>>(), ["edit", "add", "same", "cut"]);
        assert_eq!(
            r[0].bits.iter().map(|b| (b.k, b.t.as_str())).collect::<Vec<_>>(),
            [("same", "The old house "), ("cut", "stood"), ("add", "leaned"), ("same", " on the hill.")]
        );
    }
    #[test]
    fn joins_runs_of_changes() {
        let r =
            compare(&d(&["She walked very slowly home that night."]), &d(&["She ran quite quickly home that night."]));
        assert_eq!(
            r[0].bits.iter().filter(|b| b.k == "cut").map(|b| b.t.as_str()).collect::<Vec<_>>(),
            ["walked very slowly"]
        );
    }
    #[test]
    fn nothing_is_lost() {
        let (a, b) = (d(&["a b c", "x, y; z", "one"]), d(&["a c d", "x y; z!", "two", "one"]));
        let r = compare(&a, &b);
        let side = |skip: &str| {
            r.iter()
                .filter(|p| p.k != skip)
                .map(|p| p.bits.iter().filter(|b| b.k != skip).map(|b| b.t.as_str()).collect::<String>())
                .collect::<Vec<_>>()
        };
        assert_eq!(side("add"), paragraphs(&a));
        assert_eq!(side("cut"), paragraphs(&b));
    }
}
