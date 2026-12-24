// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! The text of one scene. The editor stores ProseMirror JSON; everything that reads
//! a manuscript (counting, search, export) goes through these types instead.
use serde::Serialize;
use serde_json::{Value, json};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    pub em: bool,
    pub strong: bool,
    pub underline: bool,
    pub strike: bool,
    pub caps: bool,
    /// Revision marks: text suggested for adding or removing.
    pub ins: bool,
    pub del: bool,
    pub comment: Option<Comment>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Comment {
    pub id: String,
    pub text: String,
    pub at: i64,
    pub done: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Inline {
    Text(String, Marks),
    Break,
    Footnote(String, Marks),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    Para {
        align: Align,
        quote: bool,
        runs: Vec<Inline>,
    },
    Heading {
        level: u8,
        runs: Vec<Inline>,
    },
    /// A break inside a scene, set as an ornament.
    Rule,
}

impl Block {
    pub fn para(runs: Vec<Inline>) -> Self {
        Block::Para { align: Align::Start, quote: false, runs }
    }
    pub fn runs(&self) -> &[Inline] {
        match self {
            Block::Para { runs, .. } | Block::Heading { runs, .. } => runs,
            Block::Rule => &[],
        }
    }
    fn runs_mut(&mut self) -> Option<&mut Vec<Inline>> {
        match self {
            Block::Para { runs, .. } | Block::Heading { runs, .. } => Some(runs),
            Block::Rule => None,
        }
    }
}

pub fn text(s: impl Into<String>) -> Inline {
    Inline::Text(s.into(), Marks::default())
}

fn marks(v: &Value) -> Marks {
    let mut m = Marks::default();
    for x in v["marks"].as_array().into_iter().flatten() {
        match x["type"].as_str().unwrap_or("") {
            "em" => m.em = true,
            "strong" => m.strong = true,
            "underline" => m.underline = true,
            "strike" => m.strike = true,
            "caps" => m.caps = true,
            "ins" => m.ins = true,
            "del" => m.del = true,
            "comment" => {
                let a = &x["attrs"];
                m.comment = Some(Comment {
                    id: a["id"].as_str().unwrap_or("").into(),
                    text: a["text"].as_str().unwrap_or("").into(),
                    at: a["at"].as_i64().unwrap_or(0),
                    done: a["done"].as_bool().unwrap_or(false),
                });
            }
            _ => {}
        }
    }
    m
}

fn inlines(v: &Value) -> Vec<Inline> {
    let mut out = vec![];
    for n in v["content"].as_array().into_iter().flatten() {
        match n["type"].as_str().unwrap_or("") {
            "text" => out.push(Inline::Text(n["text"].as_str().unwrap_or("").into(), marks(n))),
            "hard_break" => out.push(Inline::Break),
            "footnote" => out.push(Inline::Footnote(n["attrs"]["text"].as_str().unwrap_or("").into(), marks(n))),
            _ => {}
        }
    }
    out
}

fn walk(v: &Value, quote: bool, out: &mut Vec<Block>) {
    for n in v["content"].as_array().into_iter().flatten() {
        match n["type"].as_str().unwrap_or("") {
            "paragraph" => {
                let align = match n["attrs"]["align"].as_str() {
                    Some("center") => Align::Center,
                    Some("right") => Align::End,
                    _ => Align::Start,
                };
                out.push(Block::Para { align, quote, runs: inlines(n) });
            }
            "heading" => {
                out.push(Block::Heading { level: n["attrs"]["level"].as_u64().unwrap_or(1) as u8, runs: inlines(n) })
            }
            "scene_break" => out.push(Block::Rule),
            "blockquote" => walk(n, true, out),
            _ => {}
        }
    }
}

pub fn parse_value(v: &Value) -> Vec<Block> {
    let mut out = vec![];
    walk(v, false, &mut out);
    out
}

/// Refuses anything that is not a whole document, so a broken message can never replace good text.
pub fn parse(s: &str) -> Option<Vec<Block>> {
    let v: Value = serde_json::from_str(s).ok()?;
    (v["type"] == "doc" && v["content"].as_array().is_some_and(|c| !c.is_empty())).then(|| parse_value(&v))
}

fn marks_json(m: &Marks) -> Value {
    let mut a = vec![];
    if let Some(c) = &m.comment {
        a.push(json!({"type": "comment", "attrs": {"id": c.id, "text": c.text, "at": c.at, "done": c.done}}));
    }
    for (on, name) in [
        (m.ins, "ins"),
        (m.del, "del"),
        (m.em, "em"),
        (m.strong, "strong"),
        (m.underline, "underline"),
        (m.strike, "strike"),
        (m.caps, "caps"),
    ] {
        if on {
            a.push(json!({"type": name}));
        }
    }
    Value::Array(a)
}

fn inline_json(runs: &[Inline]) -> Vec<Value> {
    runs.iter()
        .filter_map(|r| {
            let (mut v, m) = match r {
                Inline::Text(t, _) if t.is_empty() => return None,
                Inline::Text(t, m) => (json!({"type": "text", "text": t}), m),
                Inline::Break => return Some(json!({"type": "hard_break"})),
                Inline::Footnote(t, m) => (json!({"type": "footnote", "attrs": {"text": t}}), m),
            };
            if *m != Marks::default() {
                v["marks"] = marks_json(m);
            }
            Some(v)
        })
        .collect()
}

pub fn to_json(blocks: &[Block]) -> String {
    let mut out: Vec<Value> = vec![];
    let mut in_quote = false;
    for b in blocks {
        let (quote, v) = match b {
            Block::Para { align, quote, runs } => {
                let mut v = json!({"type": "paragraph"});
                match align {
                    Align::Start => {}
                    Align::Center => v["attrs"] = json!({"align": "center"}),
                    Align::End => v["attrs"] = json!({"align": "right"}),
                }
                let c = inline_json(runs);
                if !c.is_empty() {
                    v["content"] = Value::Array(c);
                }
                (*quote, v)
            }
            Block::Heading { level, runs } => {
                let mut v = json!({"type": "heading", "attrs": {"level": level}});
                let c = inline_json(runs);
                if !c.is_empty() {
                    v["content"] = Value::Array(c);
                }
                (false, v)
            }
            Block::Rule => (false, json!({"type": "scene_break"})),
        };
        if quote {
            if in_quote && let Some(c) = out.last_mut().and_then(|l| l["content"].as_array_mut()) {
                c.push(v);
            } else {
                out.push(json!({"type": "blockquote", "content": [v]}));
            }
        } else {
            out.push(v);
        }
        in_quote = quote;
    }
    if out.is_empty() {
        out.push(json!({"type": "paragraph"}));
    }
    json!({"type": "doc", "content": out}).to_string()
}

pub const EMPTY: &str = r#"{"type":"doc","content":[{"type":"paragraph"}]}"#;

/// The text as it reads with every suggestion accepted: paragraphs on their own lines.
pub fn plain(blocks: &[Block]) -> String {
    let mut s = String::new();
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 {
            s.push('\n');
        }
        for r in b.runs() {
            match r {
                Inline::Text(t, m) if !m.del => s.push_str(t),
                Inline::Break => s.push('\n'),
                _ => {}
            }
        }
    }
    s
}

/// Must match `countWords` in `src/lib/words.ts`.
pub fn count_words(s: &str) -> i64 {
    s.split(|c: char| c.is_whitespace() || c == '—' || c == '–')
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count() as i64
}

/// What a reader should see: accepted suggestions, no comments, no empty leftovers.
pub fn clean(blocks: &[Block]) -> Vec<Block> {
    let mut out: Vec<Block> = vec![];
    for b in blocks {
        let mut b = b.clone();
        if let Some(runs) = b.runs_mut() {
            runs.retain(|r| !matches!(r, Inline::Text(_, m) | Inline::Footnote(_, m) if m.del));
            for r in runs.iter_mut() {
                if let Inline::Text(_, m) | Inline::Footnote(_, m) = r {
                    m.ins = false;
                    m.comment = None;
                }
            }
            merge(runs);
            if runs.iter().all(|r| matches!(r, Inline::Text(t, _) if t.trim().is_empty())) {
                continue;
            }
        }
        out.push(b);
    }
    while matches!(out.first(), Some(Block::Rule)) {
        out.remove(0);
    }
    while matches!(out.last(), Some(Block::Rule)) {
        out.pop();
    }
    out
}

/// Join neighbouring runs that look the same.
pub fn merge(runs: &mut Vec<Inline>) {
    let mut out: Vec<Inline> = Vec::with_capacity(runs.len());
    for r in runs.drain(..) {
        if let (Some(Inline::Text(a, m)), Inline::Text(b, n)) = (out.last_mut(), &r)
            && m == n
        {
            a.push_str(b);
        } else if !matches!(&r, Inline::Text(t, _) if t.is_empty()) {
            out.push(r);
        }
    }
    *runs = out;
}

/// `*word*` in a footnote is set in italics.
pub fn note_runs(s: &str) -> Vec<Inline> {
    let parts: Vec<&str> = s.split('*').collect();
    if parts.len().is_multiple_of(2) {
        return vec![text(s)];
    }
    parts
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.is_empty())
        .map(|(i, p)| Inline::Text((*p).into(), Marks { em: i % 2 == 1, ..Default::default() }))
        .collect()
}

/// Turns typewriter punctuation into book punctuation. Used by imports and the "Smarten" command.
pub fn smarten(blocks: &mut [Block]) {
    for b in blocks {
        let Some(runs) = b.runs_mut() else { continue };
        let mut prev = ' ';
        for r in runs {
            match r {
                Inline::Text(t, _) => {
                    let (s, last) = smart(t, prev);
                    *t = s;
                    prev = last;
                }
                _ => prev = ' ',
            }
        }
    }
}

fn smart(t: &str, mut prev: char) -> (String, char) {
    let src: Vec<char> = t.chars().collect();
    let mut s = String::with_capacity(t.len() + 8);
    let mut i = 0;
    while i < src.len() {
        let c = src[i];
        let opens = prev.is_whitespace() || matches!(prev, '(' | '[' | '—' | '–' | '“' | '‘' | '-');
        let next = src.get(i + 1).copied();
        let out = match c {
            '"' if opens => '“',
            '"' => '”',
            '\'' if opens && !next.is_some_and(|n| n.is_ascii_digit()) && !elided(&src[i + 1..]) => '‘',
            '\'' => '’',
            '-' if next == Some('-') => {
                i += if src.get(i + 2) == Some(&'-') { 2 } else { 1 };
                '—'
            }
            '.' if prev != '.' && next == Some('.') && src.get(i + 2) == Some(&'.') && src.get(i + 3) != Some(&'.') => {
                i += 2;
                '…'
            }
            c => c,
        };
        s.push(out);
        prev = out;
        i += 1;
    }
    (s, prev)
}

/// 'tis, 'twas, 'em and friends take an apostrophe, not an opening quote.
fn elided(rest: &[char]) -> bool {
    let w: String = rest.iter().take_while(|c| c.is_alphabetic()).collect::<String>().to_lowercase();
    ["tis", "twas", "em", "til", "cause", "bout", "round", "twere", "tisn", "n"].contains(&w.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trip_keeps_everything() {
        let c = Comment { id: "c1".into(), text: "why?".into(), at: 5, done: true };
        let blocks = vec![
            Block::Heading { level: 2, runs: vec![text("A letter")] },
            Block::Para { align: Align::Center, quote: true, runs: vec![text("one"), Inline::Break, text("two")] },
            Block::Para { align: Align::Start, quote: true, runs: vec![text("three")] },
            Block::Rule,
            Block::para(vec![
                Inline::Text("né ".into(), Marks { em: true, caps: true, ..Default::default() }),
                Inline::Text("x".into(), Marks { ins: true, comment: Some(c), ..Default::default() }),
                Inline::Footnote("see *Emma*".into(), Marks::default()),
            ]),
        ];
        assert_eq!(parse(&to_json(&blocks)).unwrap(), blocks);
        assert_eq!(parse(&to_json(&[])).unwrap(), vec![Block::para(vec![])]);
    }
    #[test]
    fn refuses_broken_documents() {
        for bad in [
            "",
            "null",
            "{}",
            r#"{"type":"doc"}"#,
            r#"{"type":"doc","content":[]}"#,
            r#"{"type":"doc","content":[{"type":"para"#,
        ] {
            assert!(parse(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn counts_like_a_writer() {
        assert_eq!(count_words("Well—she said, “don’t” … 42 half-asleep"), 6);
        assert_eq!(count_words(" \n — * "), 0);
    }
    #[test]
    fn clean_accepts_suggestions() {
        let m = |ins, del| Marks { ins, del, ..Default::default() };
        let b = vec![
            Block::Rule,
            Block::para(vec![
                text("a "),
                Inline::Text("old".into(), m(false, true)),
                Inline::Text("new".into(), m(true, false)),
            ]),
            Block::para(vec![text(" ")]),
            Block::Rule,
        ];
        assert_eq!(clean(&b), vec![Block::para(vec![text("a new")])]);
        assert_eq!(plain(&b[1..2]), "a new");
    }
    #[test]
    fn smart_punctuation() {
        let s = |t: &str| smart(t, ' ').0;
        assert_eq!(s(r#""It's '90s stuff," she said--"'tis 'odd'..." "#), "“It’s ’90s stuff,” she said—“’tis ‘odd’…” ");
        assert_eq!(s("...."), "....");
    }
    #[test]
    fn footnote_italics() {
        assert_eq!(note_runs("see *Emma* now").len(), 3);
        assert_eq!(note_runs("2 * 3").len(), 1);
    }
}
