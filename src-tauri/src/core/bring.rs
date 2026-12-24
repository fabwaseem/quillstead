// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Reading other programs' manuscripts. Every reader produces a flat list of lines; one place
//! then decides where parts, chapters and scenes begin.
use super::doc::{Block, Inline, Marks, plain};
use crate::db::structure::Piece;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// A heading in the source and how deep it was.
    Head(u8, String),
    Text(Block),
    /// A page break: a new chapter often starts here in files without headings.
    Page,
}

#[derive(Debug, Default)]
pub struct Brought {
    pub title: String,
    pub author: String,
    pub pieces: Vec<Piece>,
    /// Plain sentences about anything that could not come along.
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outline {
    pub kind: &'static str,
    pub title: String,
    pub words: i64,
    pub depth: u8,
}

pub fn outline(pieces: &[Piece], depth: u8, out: &mut Vec<Outline>) {
    for p in pieces {
        out.push(Outline {
            kind: p.kind,
            title: if p.title.is_empty() {
                p.blocks.iter().map(|b| plain(std::slice::from_ref(b))).find(|s| !s.is_empty()).map_or(
                    if p.kids.is_empty() { "Empty" } else { "Without a title" }.into(),
                    |s| {
                        if s.chars().count() > 60 { s.chars().take(58).chain(['…']).collect() } else { s }
                    },
                )
            } else {
                p.title.clone()
            },
            words: p.words(),
            depth,
        });
        outline(&p.kids, depth + 1, out);
    }
}

/// `***`, `#`, `~` and the like on a line of their own.
pub fn is_break(b: &Block) -> bool {
    let s: String = plain(std::slice::from_ref(b)).chars().filter(|c| !c.is_whitespace()).collect();
    matches!(b, Block::Rule)
        || (!s.is_empty() && s.chars().count() <= 9 && s.chars().all(|c| "*#~•·–—-⁂❦§".contains(c)))
}

/// "Chapter Nine", "CHAPTER 9: The Key", "Prologue", "Part Two" typed as ordinary lines.
fn looks_like_head(b: &Block) -> Option<(u8, String)> {
    let Block::Para { runs, .. } = b else { return None };
    if runs.iter().any(|r| matches!(r, Inline::Footnote(..))) {
        return None;
    }
    let s = plain(std::slice::from_ref(b));
    let s = s.trim();
    if s.is_empty() || s.chars().count() > 90 {
        return None;
    }
    let low = s.to_lowercase();
    let mut w = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    let (first, second) = (w.next()?, w.next());
    let numeral = second.is_some_and(|w| {
        w.chars().all(|c| c.is_ascii_digit()) || w.chars().all(|c| "ivxlc".contains(c)) || NUMBERS.contains(&w)
    });
    match first {
        "chapter" if numeral => Some((2, s.into())),
        "part" | "book" if numeral && s.chars().count() < 60 && !s.ends_with('.') => Some((1, s.into())),
        "prologue" | "epilogue" | "interlude" if second.is_none() || s.contains([':', '—', '-']) => {
            Some((2, s.into()))
        }
        _ => None,
    }
}
const NUMBERS: [&str; 28] = [
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
    "thirty",
    "forty",
    "fifty",
    "sixty",
    "first",
    "second",
    "third",
    "the",
];

/// "Chapter 3: The Key" becomes "The Key": Quillstead numbers chapters itself.
/// The flag says whether the chapter should be numbered.
pub fn chapter_title(s: &str) -> (String, bool) {
    let s = s.trim().trim_matches('#').trim();
    let low = s.to_lowercase();
    if let Some(rest) = low.strip_prefix("chapter").filter(|r| r.starts_with(|c: char| !c.is_alphabetic())) {
        let cut = s.len() - rest.len();
        // Lowercasing can change byte lengths in rare scripts; then keep the whole title.
        if low.len() == s.len() && s.is_char_boundary(cut) {
            let rest = s[cut..].trim_start_matches(|c: char| !c.is_alphanumeric());
            let num: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '-').collect();
            let l = num.to_lowercase();
            let is_num = l.chars().all(|c| c.is_ascii_digit())
                || l.chars().all(|c| "ivxlc".contains(c))
                || l.split('-').all(|w| NUMBERS.contains(&w));
            if is_num {
                let mut after = rest[num.len()..].trim_start();
                // "Twenty One"
                let next: String = after.chars().take_while(|c| c.is_alphabetic()).collect();
                if NUMBERS[..9].contains(&next.to_lowercase().as_str()) && l.ends_with("ty") {
                    after = &after[next.len()..];
                }
                return (
                    after.trim_start_matches(|c: char| c.is_whitespace() || ".:—–-".contains(c)).trim().to_string(),
                    true,
                );
            }
        }
    }
    let first = low.split(|c: char| !c.is_alphabetic()).next().unwrap_or("");
    (s.to_string(), !["prologue", "epilogue", "interlude", "foreword", "afterword", "introduction"].contains(&first))
}

/// Build parts, chapters and scenes. `levels` is how many heading depths are in use.
pub fn shape(lines: Vec<Line>, keep_breaks: bool) -> Vec<Piece> {
    let real: Vec<u8> = lines.iter().filter_map(|l| if let Line::Head(d, _) = l { Some(*d) } else { None }).collect();
    let mut lines = lines;
    if real.is_empty() {
        for l in &mut lines {
            if let Line::Text(b) = l
                && let Some((d, s)) = looks_like_head(b)
            {
                *l = Line::Head(d, s);
            }
        }
    }
    let depths: std::collections::BTreeSet<u8> =
        lines.iter().filter_map(|l| if let Line::Head(d, _) = l { Some(*d) } else { None }).collect();
    let depths: Vec<u8> = depths.into_iter().collect();
    // The depth used most is the chapter. Anything above it is a part, anything below stays in the text.
    let count = |d: u8| lines.iter().filter(|l| matches!(l, Line::Head(x, _) if *x == d)).count();
    let chapter = match depths.as_slice() {
        [] => u8::MAX,
        [d] => *d,
        [a, b, ..] => {
            if count(*b) > count(*a) || count(*a) == 1 {
                *b
            } else {
                *a
            }
        }
    };
    let use_pages = depths.is_empty() && lines.iter().filter(|l| matches!(l, Line::Page)).count() >= 2;

    let mut top: Vec<Piece> = vec![];
    let mut scene: Vec<Block> = vec![];
    fn flush(top: &mut Vec<Piece>, scene: &mut Vec<Block>) {
        let blank = scene.iter().take_while(|b| b.runs().is_empty() && **b != Block::Rule).count();
        scene.drain(..blank);
        while scene.last().is_some_and(|b| b.runs().is_empty()) {
            scene.pop();
        }
        if scene.is_empty() {
            return;
        }
        let host = match top.last_mut() {
            Some(p) if p.kind == "part" => &mut p.kids,
            _ => &mut *top,
        };
        if !host.last().is_some_and(|c| c.kind == "chapter") {
            host.push(Piece::new("body", "chapter", ""));
        }
        if let Some(c) = host.last_mut() {
            let mut s = Piece::new("body", "scene", "");
            s.blocks = std::mem::take(scene);
            c.kids.push(s);
        }
    }
    let begin = |top: &mut Vec<Piece>, title: &str| {
        let (t, numbered) = chapter_title(title);
        let mut c = Piece::new("body", "chapter", t);
        c.numbered = numbered;
        match top.last_mut() {
            Some(p) if p.kind == "part" => p.kids.push(c),
            _ => top.push(c),
        }
    };
    let mut lines = lines.into_iter().peekable();
    while let Some(l) = lines.next() {
        match l {
            Line::Head(d, s) if d == chapter => {
                flush(&mut top, &mut scene);
                begin(&mut top, &s);
                // "Chapter One" with its name on the next line.
                let bare = top
                    .last()
                    .map(|p| {
                        if p.kind == "part" {
                            p.kids.last().is_some_and(|c| c.title.is_empty())
                        } else {
                            p.title.is_empty()
                        }
                    })
                    .unwrap_or(false);
                if bare
                    && let Some(Line::Head(e, s)) = lines.peek().cloned()
                    && e > chapter
                    && chapter_title(&s).0 == s
                {
                    lines.next();
                    if let Some(c) =
                        top.last_mut().and_then(|p| if p.kind == "part" { p.kids.last_mut() } else { Some(p) })
                    {
                        c.title = s;
                    }
                }
            }
            Line::Head(d, s) if d < chapter => {
                flush(&mut top, &mut scene);
                top.push(Piece::new("body", "part", part_title(&s)));
            }
            Line::Head(_, s) => scene.push(Block::Heading { level: 1, runs: vec![super::doc::text(s)] }),
            Line::Page if use_pages => {
                if !scene.is_empty() {
                    flush(&mut top, &mut scene);
                    begin(&mut top, "");
                }
            }
            Line::Page => {}
            Line::Text(b) if is_break(&b) => {
                if keep_breaks {
                    scene.push(Block::Rule);
                } else {
                    flush(&mut top, &mut scene);
                }
            }
            Line::Text(b) => scene.push(b),
        }
    }
    flush(&mut top, &mut scene);
    // Empty parts and chapters: a title page's heading, mostly.
    for p in &mut top {
        if p.kind == "part" {
            p.kids.retain(|c| !c.kids.is_empty());
        }
    }
    top.retain(|p| !p.kids.is_empty());
    top
}

fn part_title(s: &str) -> String {
    let low = s.to_lowercase();
    if let Some((a, b)) = s.split_once([':', '—', '–'])
        && low.starts_with("part")
        && !b.trim().is_empty()
        && a.split_whitespace().count() == 2
    {
        return b.trim().into();
    }
    s.trim().into()
}

/// Typewriter files wrap lines at 70 or so characters and leave a blank line between paragraphs.
pub fn from_text(s: &str) -> Vec<Line> {
    let s = s.replace("\r\n", "\n").replace('\r', "\n");
    let rows: Vec<&str> = s.split('\n').collect();
    let long = rows.iter().filter(|r| r.chars().count() > 45).count();
    let wrapped = long > 10
        && rows.iter().all(|r| r.chars().count() < 100)
        && rows.iter().filter(|r| r.trim().is_empty()).count() * 12 > rows.len();
    let para = |t: String| {
        Line::Text(Block::para(if t.is_empty() { vec![] } else { vec![Inline::Text(t, Marks::default())] }))
    };
    let mut out = vec![];
    if wrapped {
        for p in s.split("\n\n") {
            let t = p.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
            if !t.is_empty() {
                out.push(para(t));
            }
        }
    } else {
        for r in rows {
            if r.starts_with('\u{c}') {
                out.push(Line::Page);
            }
            let t = r.trim().to_string();
            if !t.is_empty() {
                out.push(para(t));
            }
        }
    }
    out
}

/// HTML inside Markdown: known marks take effect, comments go, and anything else was meant as text.
fn html(t: &str, m: &mut Marks, runs: &mut Vec<Inline>) {
    let mut rest = t;
    while let Some(i) = rest.find('<') {
        if i > 0 {
            runs.push(Inline::Text(rest[..i].replace('\n', " "), m.clone()));
        }
        rest = &rest[i..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |e| &rest[e + 3..]);
            continue;
        }
        let Some(e) = rest.find('>') else { break };
        let (tag, after) = rest.split_at(e + 1);
        let on = !tag.starts_with("</");
        let name: String = tag.trim_start_matches(['<', '/']).chars().take_while(char::is_ascii_alphanumeric).collect();
        match name.as_str() {
            "br" => runs.push(Inline::Break),
            "i" | "em" => m.em = on,
            "b" | "strong" => m.strong = on,
            "u" => m.underline = on,
            "s" | "del" => m.strike = on,
            "p" | "div" | "span" | "center" | "sup" | "sub" | "a" | "hr" | "blockquote" | "small" | "font" => {}
            _ => runs.push(Inline::Text(tag.into(), m.clone())),
        }
        rest = after;
    }
    let tail = rest.replace('\n', " ");
    if !tail.trim().is_empty() || !t.contains('\n') && !tail.is_empty() {
        runs.push(Inline::Text(tail, m.clone()));
    }
}

pub fn from_markdown(s: &str) -> Vec<Line> {
    use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
    let opts = Options::ENABLE_FOOTNOTES | Options::ENABLE_STRIKETHROUGH;
    // Notes first: the reference often comes long before the text of the note.
    let mut notes = std::collections::HashMap::<String, String>::new();
    let mut at: Option<String> = None;
    for e in Parser::new_ext(s, opts) {
        match e {
            Event::Start(Tag::FootnoteDefinition(n)) => at = Some(n.to_string()),
            Event::End(TagEnd::FootnoteDefinition) => at = None,
            Event::Text(t) | Event::Code(t) => {
                if let Some(n) = &at {
                    notes.entry(n.clone()).or_default().push_str(&t);
                }
            }
            Event::Start(Tag::Emphasis) | Event::End(TagEnd::Emphasis) => {
                if let Some(n) = &at {
                    notes.entry(n.clone()).or_default().push('*');
                }
            }
            Event::SoftBreak => {
                if let Some(n) = &at {
                    notes.entry(n.clone()).or_default().push(' ');
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    let (mut m, mut runs, mut quote, mut head, mut skip) = (Marks::default(), Vec::<Inline>::new(), 0, None::<u8>, 0);
    let end = |runs: &mut Vec<Inline>, quote: i32, out: &mut Vec<Line>| {
        let mut r = std::mem::take(runs);
        super::doc::merge(&mut r);
        if !r.is_empty() {
            out.push(Line::Text(Block::Para { align: Default::default(), quote: quote > 0, runs: r }));
        }
    };
    let used: std::collections::HashSet<String> = Parser::new_ext(s, opts)
        .filter_map(|e| if let Event::FootnoteReference(n) = e { Some(n.to_string()) } else { None })
        .collect();
    let mut lists: Vec<Option<u64>> = vec![];
    for e in Parser::new_ext(s, opts) {
        if skip > 0 {
            match e {
                Event::Start(Tag::FootnoteDefinition(_)) => skip += 1,
                Event::End(TagEnd::FootnoteDefinition) => skip -= 1,
                _ => {}
            }
            continue;
        }
        match e {
            Event::Start(Tag::FootnoteDefinition(n)) => {
                skip = 1;
                // A note nothing points to still holds words.
                if !used.contains(n.as_ref())
                    && let Some(t) = notes.get(n.as_ref())
                {
                    out.push(Line::Text(Block::para(vec![Inline::Text(t.trim().into(), Marks::default())])));
                }
            }
            Event::Start(Tag::List(n)) => {
                end(&mut runs, quote, &mut out);
                lists.push(n);
            }
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            // Writers number things by hand; the number is part of what they wrote.
            Event::Start(Tag::Item) => {
                end(&mut runs, quote, &mut out);
                let t = match lists.last_mut() {
                    Some(Some(n)) => {
                        *n += 1;
                        format!("{}. ", *n - 1)
                    }
                    _ => "• ".into(),
                };
                runs.push(Inline::Text(t, Marks::default()));
            }
            Event::Html(t) | Event::InlineHtml(t) => html(&t, &mut m, &mut runs),
            Event::End(TagEnd::HtmlBlock) => end(&mut runs, quote, &mut out),
            Event::Start(Tag::Heading { level, .. }) => {
                head = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    _ => 4,
                })
            }
            Event::End(TagEnd::Heading(_)) => {
                let r = std::mem::take(&mut runs);
                let t: String =
                    r.iter().filter_map(|r| if let Inline::Text(t, _) = r { Some(t.as_str()) } else { None }).collect();
                out.push(Line::Head(head.take().unwrap_or(2), t));
            }
            Event::Start(Tag::BlockQuote(_)) => quote += 1,
            Event::End(TagEnd::BlockQuote(_)) => {
                end(&mut runs, quote, &mut out);
                quote -= 1;
            }
            Event::End(TagEnd::Paragraph | TagEnd::Item | TagEnd::CodeBlock) => end(&mut runs, quote, &mut out),
            Event::Start(Tag::Emphasis) => m.em = true,
            Event::End(TagEnd::Emphasis) => m.em = false,
            Event::Start(Tag::Strong) => m.strong = true,
            Event::End(TagEnd::Strong) => m.strong = false,
            Event::Start(Tag::Strikethrough) => m.strike = true,
            Event::End(TagEnd::Strikethrough) => m.strike = false,
            Event::Text(t) | Event::Code(t) => runs.push(Inline::Text(t.to_string(), m.clone())),
            Event::SoftBreak => runs.push(Inline::Text(" ".into(), m.clone())),
            Event::HardBreak => runs.push(Inline::Break),
            Event::Rule => out.push(Line::Text(Block::Rule)),
            Event::FootnoteReference(n) => runs.push(Inline::Footnote(
                notes.get(n.as_ref()).cloned().unwrap_or_default().trim().into(),
                Marks::default(),
            )),
            _ => {}
        }
    }
    end(&mut runs, quote, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chapter_titles() {
        for (a, b) in [
            ("Chapter 3: The Key", ("The Key", true)),
            ("CHAPTER XII.", ("", true)),
            ("Chapter Twenty-One — Home", ("Home", true)),
            ("Chapter Twenty Two", ("", true)),
            ("Prologue", ("Prologue", false)),
            ("The Robin", ("The Robin", true)),
            ("Chapterhouse", ("Chapterhouse", true)),
        ] {
            assert_eq!(chapter_title(a), (b.0.to_string(), b.1), "{a}");
        }
    }
    #[test]
    fn markdown_keeps_every_word() {
        let s = "She read <The Times> and 1 < 2.\n\n1. First rule\n2. Second rule\n\n- a dash\n\n<div>\nBoxed <b>words</b>\n</div>\n\n<Unknown thing>\n\nA<br>B <i>slant</i>\n\n[^z]: Nobody points here.\n";
        let t: Vec<String> = from_markdown(s)
            .iter()
            .map(|l| {
                if let Line::Text(b) = l {
                    b.runs().iter().map(|r| if let Inline::Text(t, _) = r { t.as_str() } else { "/" }).collect()
                } else {
                    String::new()
                }
            })
            .collect();
        assert_eq!(
            t.iter().map(|t| t.trim()).collect::<Vec<_>>(),
            [
                "She read <The Times> and 1 < 2.",
                "1. First rule",
                "2. Second rule",
                "• a dash",
                "Boxed words",
                "<Unknown thing>",
                "A/B slant",
                "Nobody points here."
            ]
        );
    }
    #[test]
    fn markdown_book() {
        let s = "# My Book\n\n## Chapter 1: Go\n\nShe *ran*.[^1]\n\n* * *\n\nLater\\\nthat day.\n\n> A letter\n\n## Epilogue\n\nEnd.\n\n[^1]: See *Emma*.\n";
        let p = shape(from_markdown(s), false);
        // The single top heading is the book's own title and holds the chapters.
        assert_eq!((p.len(), p[0].kind, p[0].kids.len()), (1, "part", 2));
        let c = &p[0].kids[0];
        assert_eq!((c.title.as_str(), c.kids.len(), p[0].kids[1].numbered), ("Go", 2, false));
        assert_eq!(c.kids[0].blocks[0].runs()[3], Inline::Footnote("See *Emma*.".into(), Marks::default()));
        assert!(matches!(&c.kids[1].blocks[1], Block::Para { quote: true, .. }));
    }
    #[test]
    fn wrapped_text_is_unwrapped() {
        let row = "It was a long and rather dull line of perfectly ordinary prose text";
        let s = format!(
            "CHAPTER I.\n\n{}\n\nCHAPTER II.\n\n{}\n\n***\n\nAnother.\n",
            [row; 8].join("\n"),
            [row; 8].join("\n")
        );
        let p = shape(from_text(&s), false);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].kids[0].blocks.len(), p[1].kids.len()), (1, 2));
    }
}
