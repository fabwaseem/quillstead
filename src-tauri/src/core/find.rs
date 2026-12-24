// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Find and replace over the whole book. Formatting, comments and footnotes survive a replacement.
use super::doc::{Block, Inline, plain};
use crate::error::{AppError, Res};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub text: String,
    pub match_case: bool,
    pub whole_word: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Hit {
    pub node: i64,
    /// Which match in that scene this is, counted from zero.
    pub nth: usize,
    pub before: String,
    pub hit: String,
    pub after: String,
}

/// Straight and curly quotes count as the same character, or searching for "don't" finds nothing.
fn fold(c: char, case: bool) -> char {
    let c = match c {
        '’' | '‘' => '\'',
        '“' | '”' => '"',
        '\u{a0}' => ' ',
        c => c,
    };
    if case { c } else { c.to_lowercase().next().unwrap_or(c) }
}

/// Character positions of every match in one paragraph.
fn matches(t: &[char], q: &Query) -> Vec<usize> {
    let needle: Vec<char> = q.text.chars().map(|c| fold(c, q.match_case)).collect();
    let hay: Vec<char> = t.iter().map(|c| fold(*c, q.match_case)).collect();
    let mut out = vec![];
    if needle.is_empty() || hay.len() < needle.len() {
        return out;
    }
    let mut i = 0;
    while i + needle.len() <= hay.len() {
        let end = i + needle.len();
        let edge = |a: Option<&char>| a.is_none_or(|c| !c.is_alphanumeric());
        if hay[i..end] == needle[..]
            && (!q.whole_word || (edge(i.checked_sub(1).and_then(|k| hay.get(k))) && edge(hay.get(end))))
        {
            out.push(i);
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

fn check(q: &Query) -> Res<()> {
    if q.text.trim().is_empty() {
        Err(AppError::new("query", "There is nothing to look for.", "Type a word or phrase."))
    } else {
        Ok(())
    }
}

const MOST: usize = 5000;

pub fn find(texts: &[(i64, String)], q: &Query) -> Res<Vec<Hit>> {
    check(q)?;
    let mut out = vec![];
    for (node, text) in texts {
        let mut nth = 0;
        for line in text.split('\n') {
            let t: Vec<char> = line.chars().collect();
            for i in matches(&t, q) {
                let end = i + q.text.chars().count();
                out.push(Hit {
                    node: *node,
                    nth,
                    before: t[i.saturating_sub(48)..i].iter().collect(),
                    hit: t[i..end].iter().collect(),
                    after: t[end..(end + 64).min(t.len())].iter().collect(),
                });
                nth += 1;
                if out.len() >= MOST {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}

pub fn scenes_with(texts: &[(i64, String)], q: &Query) -> Res<Vec<(i64, usize)>> {
    check(q)?;
    Ok(texts
        .iter()
        .map(|(id, t)| (*id, t.split('\n').map(|l| matches(&l.chars().collect::<Vec<_>>(), q).len()).sum()))
        .filter(|(_, n)| *n > 0)
        .collect())
}

/// The new words take the look of the first letter they replace. Text marked for removal is not searched.
pub fn replace(blocks: &mut [Block], q: &Query, with: &str, wanted: impl Fn(usize) -> bool) -> Res<usize> {
    check(q)?;
    let (mut nth, mut done) = (0, 0);
    let len = q.text.chars().count();
    for b in blocks {
        let before = plain(std::slice::from_ref(b));
        let (Block::Para { runs, .. } | Block::Heading { runs, .. }) = b else { continue };
        // A line break splits a paragraph the same way it does in the plain text.
        let mut base = 0;
        let mut cuts: Vec<usize> = vec![];
        for line in before.split('\n') {
            let t: Vec<char> = line.chars().collect();
            for m in matches(&t, q) {
                if wanted(nth) {
                    cuts.push(base + m);
                }
                nth += 1;
            }
            base += t.len() + 1;
        }
        done += cuts.len();
        let mut at = 0;
        for r in runs.iter_mut() {
            match r {
                Inline::Text(t, m) if !m.del => {
                    let mut s = String::with_capacity(t.len());
                    for c in t.chars() {
                        match cuts.partition_point(|x| *x <= at).checked_sub(1).map(|i| cuts[i]) {
                            Some(x) if at == x => s.push_str(with),
                            Some(x) if at < x + len => {}
                            _ => s.push(c),
                        }
                        at += 1;
                    }
                    *t = s;
                }
                Inline::Break => at += 1,
                _ => {}
            }
        }
        super::doc::merge(runs);
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::doc::{Marks, text};
    fn q(t: &str) -> Query {
        Query { text: t.into(), ..Default::default() }
    }
    #[test]
    fn quotes_and_case_fold() {
        let t = vec![(1, "Don’t go.\n“DON'T,” she said. Donut".to_string())];
        assert_eq!(find(&t, &q("don't")).unwrap().len(), 2);
        assert_eq!(find(&t, &Query { match_case: true, ..q("Don't") }).unwrap().len(), 1);
        assert_eq!(find(&t, &Query { whole_word: true, ..q("do") }).unwrap().len(), 0);
        assert!(find(&t, &q("  ")).is_err());
    }
    #[test]
    fn replaces_across_formatting() {
        let em = Marks { em: true, ..Default::default() };
        let mut b = vec![Block::para(vec![
            text("Ma"),
            Inline::Text("ry ran. Ma".into(), em.clone()),
            Inline::Break,
            text("ry. Mary"),
        ])];
        assert_eq!(replace(&mut b, &q("mary"), "Rosamund", |_| true).unwrap(), 2);
        assert_eq!(
            b[0].runs(),
            [text("Rosamund"), Inline::Text(" ran. Ma".into(), em), Inline::Break, text("ry. Rosamund")]
        );
        let mut b = vec![Block::para(vec![text("a a a")])];
        assert_eq!(replace(&mut b, &q("a"), "", |i| i == 1).unwrap(), 1);
        assert_eq!(plain(&b), "a  a");
    }
}
