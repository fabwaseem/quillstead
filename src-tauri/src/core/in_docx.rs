// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Word files: headings, emphasis, footnotes, comments, tracked changes and page breaks.
use super::bring::Line;
use super::doc::{Align, Block, Comment, Inline, Marks, merge};
use crate::error::{AppError, Res};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::HashMap;
use std::io::{Read, Seek};

/// A novel is a few megabytes of XML. Anything far beyond that is a damaged or hostile file.
const LIMIT: u64 = 300 * 1024 * 1024;

fn part<R: Read + Seek>(z: &mut zip::ZipArchive<R>, name: &str) -> Res<Option<String>> {
    match z.by_name(name) {
        Ok(f) => {
            let mut b = vec![];
            f.take(LIMIT + 1).read_to_end(&mut b)?;
            if b.len() as u64 > LIMIT {
                return Err(AppError::new(
                    "too_big",
                    "This document is too large to be a manuscript.",
                    "Save it again from its own program, without pictures.",
                ));
            }
            Ok(Some(String::from_utf8_lossy(&b).into_owned()))
        }
        Err(zip::result::ZipError::FileNotFound) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn attr(e: &BytesStart, key: &str) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.local_name().as_ref() == key).map(|a| {
        let raw = a.value.into_owned();
        quick_xml::escape::unescape(&raw).map(|c| c.into_owned()).unwrap_or(raw)
    })
}
fn on(e: &BytesStart) -> bool {
    !matches!(attr(e, "val").as_deref(), Some("0" | "false" | "none" | "off"))
}

fn bad(e: impl std::fmt::Display) -> AppError {
    tracing::warn!(%e, "docx");
    AppError::new(
        "docx",
        "This Word document could not be read.",
        "Open it in Word or LibreOffice, save it again as .docx, and import that.",
    )
}

/// Which styles are headings, and which make text italic or bold by themselves.
#[derive(Default, Clone)]
struct Style {
    based: Option<String>,
    head: Option<u8>,
    em: Option<bool>,
    strong: Option<bool>,
    align: Option<Align>,
    quote: bool,
    page: bool,
    /// Word's own "Title" style: the name of the book, not a line of it.
    name: bool,
}

fn styles(xml: &str) -> HashMap<String, Style> {
    let mut out = HashMap::new();
    let mut r = Reader::from_str(xml);
    let (mut id, mut s) = (String::new(), Style::default());
    loop {
        match r.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => match e.local_name().as_ref() {
                "style" => {
                    id = attr(&e, "styleId").unwrap_or_default();
                    s = Style::default();
                }
                "name" => {
                    let n = attr(&e, "val").unwrap_or_default().to_lowercase();
                    s.head = n.strip_prefix("heading ").and_then(|d| d.trim().parse().ok());
                    s.name = n == "title";
                    s.quote = matches!(n.as_str(), "quote" | "intense quote" | "block text" | "block quotation");
                }
                "basedOn" => s.based = attr(&e, "val"),
                "outlineLvl" if s.head.is_none() => {
                    s.head = attr(&e, "val").and_then(|v| v.parse::<u8>().ok()).filter(|v| *v < 9).map(|v| v + 1)
                }
                "i" => s.em = Some(on(&e)),
                "b" => s.strong = Some(on(&e)),
                "pageBreakBefore" => s.page = on(&e),
                "jc" => s.align = align(&e),
                _ => {}
            },
            Ok(Event::End(e)) if e.local_name().as_ref() == "style" => {
                out.insert(std::mem::take(&mut id), std::mem::take(&mut s));
            }
            Ok(Event::Eof) | Err(_) => return out,
            _ => {}
        }
    }
}

fn align(e: &BytesStart) -> Option<Align> {
    match attr(e, "val").as_deref() {
        Some("center") => Some(Align::Center),
        Some("right" | "end") => Some(Align::End),
        Some(_) => Some(Align::Start),
        None => None,
    }
}

fn resolve(all: &HashMap<String, Style>, id: &str) -> Style {
    let mut out = Style { name: all.get(id).is_some_and(|s| s.name), ..Default::default() };
    let mut at = Some(id.to_string());
    for _ in 0..12 {
        let Some(s) = at.as_ref().and_then(|i| all.get(i)) else { break };
        out.head = out.head.or(s.head);
        out.em = out.em.or(s.em);
        out.strong = out.strong.or(s.strong);
        out.align = out.align.or(s.align);
        out.quote |= s.quote;
        out.page |= s.page;
        at = s.based.clone();
    }
    out
}

/// Text of each footnote or comment by its number.
fn asides(xml: &str, tag: &str, author: &str) -> HashMap<String, (String, i64)> {
    let mut out = HashMap::new();
    let mut r = Reader::from_str(xml);
    let (mut id, mut text, mut at, mut em, mut inside) = (String::new(), String::new(), 0, false, false);
    let mut by = String::new();
    loop {
        match r.read_event() {
            Ok(Event::Start(e)) if e.local_name().as_ref() == tag => {
                id = attr(&e, "id").unwrap_or_default();
                at = attr(&e, "date")
                    .and_then(|d| chrono::DateTime::parse_from_rfc3339(&d).ok())
                    .map_or(0, |d| d.timestamp_millis());
                text.clear();
                by = attr(&e, "author").unwrap_or_default();
            }
            Ok(Event::End(e)) if e.local_name().as_ref() == tag => {
                // The writer's own comments need no name.
                let said = text.trim();
                let said = if by.is_empty() || by == author { said.to_string() } else { format!("{by}: {said}") };
                out.insert(std::mem::take(&mut id), (said, at));
            }
            Ok(Event::Start(e) | Event::Empty(e)) => match e.local_name().as_ref() {
                "p" if !text.is_empty() => text.push('\n'),
                "r" => em = false,
                "i" => em = on(&e),
                "t" => inside = true,
                _ => {}
            },
            Ok(Event::End(e)) if e.local_name().as_ref() == "t" => inside = false,
            Ok(Event::Text(t)) if inside => {
                let s = t.as_ref().to_string();
                if em && tag == "footnote" { text.push_str(&format!("*{s}*")) } else { text.push_str(&s) }
            }
            Ok(Event::GeneralRef(g)) if inside => text.push_str(&entity(&g)),
            Ok(Event::Eof) | Err(_) => {
                return out
                    .into_iter()
                    .map(|(k, (t, a)): (String, (String, i64))| (k, (t.replace("**", ""), a)))
                    .collect();
            }
            _ => {}
        }
    }
}

fn entity(g: &quick_xml::events::BytesRef) -> String {
    if let Ok(Some(c)) = g.resolve_char_ref() {
        return c.to_string();
    }
    match g.as_ref() {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        _ => "",
    }
    .into()
}

pub struct Word {
    pub lines: Vec<Line>,
    pub title: String,
    pub author: String,
    pub warnings: Vec<String>,
}

pub fn read<R: Read + Seek>(src: R) -> Res<Word> {
    let mut z = zip::ZipArchive::new(src).map_err(|_| bad("not a zip"))?;
    let doc = part(&mut z, "word/document.xml")?.ok_or_else(|| bad("no document part"))?;
    let styles = styles(&part(&mut z, "word/styles.xml")?.unwrap_or_default());
    let notes = asides(&part(&mut z, "word/footnotes.xml")?.unwrap_or_default(), "footnote", "");
    let ends = asides(&part(&mut z, "word/endnotes.xml")?.unwrap_or_default(), "endnote", "");
    let core = part(&mut z, "docProps/core.xml")?.unwrap_or_default();
    let pick = |tag: &str| {
        core.split_once(&format!("<{tag}>"))
            .and_then(|(_, r)| r.split_once('<'))
            .map(|(t, _)| quick_xml::escape::unescape(t).map(|c| c.into_owned()).unwrap_or_default().trim().to_string())
            .unwrap_or_default()
    };

    let comments = asides(&part(&mut z, "word/comments.xml")?.unwrap_or_default(), "comment", &pick("dc:creator"));
    let mut out = Word { lines: vec![], title: pick("dc:title"), author: pick("dc:creator"), warnings: vec![] };
    let (mut pictures, mut tables, mut boxes) = (0, 0, 0);
    let mut r = Reader::from_str(&doc);
    let mut runs: Vec<Inline> = vec![];
    let mut st = Style::default();
    let mut al: Option<Align> = None;
    let mut m = Marks::default();
    let (mut ins, mut del, mut hidden) = (false, false, false);
    let mut note: Option<Comment> = None;
    let (mut in_t, mut in_ppr, mut skip) = (false, false, 0usize);
    let mut page_before = false;
    let mut field: Vec<bool> = vec![];
    let mut deep = 0i32;
    loop {
        let ev = r.read_event().map_err(bad)?;
        // Word nests a few dozen levels. Thousands are an attempt to hang the program.
        deep += i32::from(matches!(ev, Event::Start(_))) - i32::from(matches!(ev, Event::End(_)));
        if deep > 2000 {
            return Err(bad("nested too deep"));
        }
        if skip > 0 {
            match ev {
                Event::Start(_) => skip += 1,
                Event::End(_) => skip -= 1,
                Event::Eof => return Err(bad("ends early")),
                _ => {}
            }
            continue;
        }
        match ev {
            Event::Eof => break,
            Event::Start(ref e) | Event::Empty(ref e) => {
                let empty = matches!(ev, Event::Empty(_));
                match e.local_name().as_ref() {
                    "p" => {
                        runs.clear();
                        st = Style::default();
                        al = None;
                        page_before = false;
                        if empty {
                            out.lines.push(Line::Text(Block::para(vec![])));
                        }
                    }
                    "pPr" => in_ppr = !empty,
                    "pStyle" => st = resolve(&styles, &attr(e, "val").unwrap_or_default()),
                    "outlineLvl" if in_ppr => {
                        st.head = attr(e, "val")
                            .and_then(|v| v.parse::<u8>().ok())
                            .filter(|v| *v < 9)
                            .map(|v| v + 1)
                            .or(st.head)
                    }
                    "jc" if in_ppr => al = align(e),
                    "pageBreakBefore" if in_ppr => page_before = on(e),
                    "r" => {
                        m = Marks {
                            em: st.em == Some(true) && st.head.is_none(),
                            strong: st.strong == Some(true) && st.head.is_none(),
                            ins,
                            del,
                            comment: note.clone(),
                            ..Default::default()
                        };
                        hidden = false;
                    }
                    "rStyle" => {
                        let s = resolve(&styles, &attr(e, "val").unwrap_or_default());
                        m.em |= s.em == Some(true);
                        m.strong |= s.strong == Some(true);
                    }
                    "i" if !in_ppr => m.em = on(e),
                    "b" if !in_ppr => m.strong = on(e),
                    "u" if !in_ppr => m.underline = on(e),
                    "strike" if !in_ppr => m.strike = on(e),
                    "smallCaps" if !in_ppr => m.caps = on(e),
                    "vanish" if !in_ppr => hidden = on(e),
                    "ins" | "moveTo" if !in_ppr && !empty => ins = true,
                    "del" | "moveFrom" if !in_ppr && !empty => del = true,
                    "commentRangeStart" => {
                        let id = attr(e, "id").unwrap_or_default();
                        if let Some((t, at)) = comments.get(&id) {
                            note = Some(Comment { id: format!("w{id}-{at}"), text: t.clone(), at: *at, done: false });
                        }
                    }
                    "commentRangeEnd" => note = None,
                    "t" | "delText" => in_t = !empty,
                    "tab" if !in_ppr && !runs.is_empty() => runs.push(Inline::Text(" ".into(), m.clone())),
                    "noBreakHyphen" => runs.push(Inline::Text("\u{2011}".into(), m.clone())),
                    "br" => {
                        if attr(e, "type").as_deref() == Some("page") {
                            if runs.is_empty() {
                                out.lines.push(Line::Page)
                            } else {
                                page_after(&mut out.lines, &mut runs, &st, al)
                            }
                        } else {
                            runs.push(Inline::Break);
                        }
                    }
                    "footnoteReference" | "endnoteReference" => {
                        let from = if e.local_name().as_ref() == "footnoteReference" { &notes } else { &ends };
                        if let Some((t, _)) = attr(e, "id").and_then(|i| from.get(&i)) {
                            runs.push(Inline::Footnote(t.clone(), Marks { ins, del, ..Default::default() }));
                        }
                    }
                    "fldChar" => match attr(e, "fldCharType").as_deref() {
                        Some("begin") => field.push(true),
                        Some("separate") => {
                            if let Some(f) = field.last_mut() {
                                *f = false;
                            }
                        }
                        _ => {
                            field.pop();
                        }
                    },
                    "drawing" | "pict" | "object" => {
                        pictures += 1;
                        skip = usize::from(!empty);
                    }
                    "tbl" => tables += 1,
                    "txbxContent" => {
                        boxes += 1;
                        skip = usize::from(!empty);
                    }
                    // Word writes a second version of some things for old programs.
                    "Fallback" => skip = usize::from(!empty),
                    _ => {}
                }
            }
            Event::Text(t) if in_t && !hidden && field.last() != Some(&true) => {
                runs.push(Inline::Text(t.as_ref().to_string(), m.clone()))
            }
            Event::GeneralRef(g) if in_t && !hidden => runs.push(Inline::Text(entity(&g), m.clone())),
            Event::End(e) => match e.local_name().as_ref() {
                "t" | "delText" => in_t = false,
                "pPr" => in_ppr = false,
                "ins" | "moveTo" => ins = false,
                "del" | "moveFrom" => del = false,
                "p" => {
                    if st.name
                        && out
                            .lines
                            .iter()
                            .all(|l| matches!(l, Line::Page) || matches!(l, Line::Text(b) if b.runs().is_empty()))
                    {
                        let t: String =
                            runs.iter().map(|r| if let Inline::Text(t, _) = r { t.as_str() } else { " " }).collect();
                        if !t.trim().is_empty() {
                            out.title = t.trim().into();
                            runs.clear();
                            continue;
                        }
                    }
                    if page_before || (st.page && st.head.is_none()) {
                        out.lines.push(Line::Page);
                    }
                    page_after(&mut out.lines, &mut runs, &st, al);
                    if matches!(out.lines.last(), Some(Line::Page)) {
                        out.lines.pop();
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }
    if pictures > 0 {
        out.warnings.push(format!(
            "{pictures} picture{} left out. Quillstead books hold text only.",
            if pictures == 1 { " was" } else { "s were" }
        ));
    }
    if tables > 0 {
        out.warnings.push("Tables came in as ordinary paragraphs, one for each cell.".into());
    }
    if boxes > 0 {
        out.warnings.push("Text inside text boxes was left out.".into());
    }
    Ok(out)
}

/// Close the paragraph, then note the page break that ended it.
fn page_after(lines: &mut Vec<Line>, runs: &mut Vec<Inline>, st: &Style, al: Option<Align>) {
    let mut r = std::mem::take(runs);
    merge(&mut r);
    let line = match st.head {
        Some(d) => {
            let t: String = r
                .iter()
                .map(|r| match r {
                    Inline::Text(t, m) if !m.del => t.as_str(),
                    Inline::Break => " ",
                    _ => "",
                })
                .collect();
            if t.trim().is_empty() {
                Line::Text(Block::para(vec![]))
            } else {
                Line::Head(d, t.split_whitespace().collect::<Vec<_>>().join(" "))
            }
        }
        None => Line::Text(Block::Para { align: al.or(st.align).unwrap_or_default(), quote: st.quote, runs: r }),
    };
    lines.push(line);
    lines.push(Line::Page);
}
