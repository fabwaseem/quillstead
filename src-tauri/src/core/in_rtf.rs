// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! RTF, as Word, WordPad, Scrivener and TextEdit write it. Only what a manuscript needs.
use super::bring::Line;
use super::doc::{Align, Block, Inline, Marks, merge};
use crate::error::{AppError, Res};

#[derive(Clone, Default)]
struct State {
    m: Marks,
    /// Inside a group whose text is not the document's.
    skip: bool,
    /// Bytes to pass over after a \u character.
    uc: usize,
    note: bool,
    align: Align,
    head: Option<u8>,
    indent: i32,
}

const SKIP: [&str; 22] = [
    "fonttbl",
    "colortbl",
    "stylesheet",
    "info",
    "pict",
    "object",
    "header",
    "footer",
    "headerl",
    "headerr",
    "footerl",
    "footerr",
    "headerf",
    "footerf",
    "fldinst",
    "listtable",
    "listoverridetable",
    "themedata",
    "generator",
    "xmlnstbl",
    "pntext",
    "shpinst",
];

/// Code page 1252, the part that differs from Latin-1.
const HIGH: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}', '\u{90}', '‘', '’',
    '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];
fn cp1252(b: u8) -> char {
    if (0x80..0xA0).contains(&b) { HIGH[(b - 0x80) as usize] } else { b as char }
}

pub fn read(src: &[u8]) -> Res<Vec<Line>> {
    if !src.starts_with(b"{\\rtf") {
        return Err(AppError::new(
            "rtf",
            "This is not an RTF document.",
            "Open it in WordPad or Word and save it as RTF or DOCX.",
        ));
    }
    let mut out: Vec<Line> = vec![];
    let mut stack: Vec<State> = vec![];
    let mut st = State { uc: 1, ..Default::default() };
    let mut runs: Vec<Inline> = vec![];
    let mut note = String::new();
    let mut pass = 0usize;
    let mut high: Option<u32> = None;
    let mut i = 0;

    fn put(c: char, st: &State, runs: &mut Vec<Inline>, note: &mut String) {
        if st.skip {
            return;
        }
        if st.note {
            note.push(c);
            return;
        }
        if let Some(Inline::Text(t, m)) = runs.last_mut()
            && *m == st.m
        {
            t.push(c);
        } else {
            runs.push(Inline::Text(c.to_string(), st.m.clone()));
        }
    }
    let end = |runs: &mut Vec<Inline>, st: &State, out: &mut Vec<Line>| {
        let mut r = std::mem::take(runs);
        merge(&mut r);
        out.push(match st.head {
            Some(d) if !r.is_empty() => Line::Head(
                d,
                r.iter()
                    .filter_map(|r| if let Inline::Text(t, _) = r { Some(t.as_str()) } else { None })
                    .collect::<String>()
                    .trim()
                    .into(),
            ),
            _ => Line::Text(Block::Para { align: st.align, quote: st.indent > 500, runs: r }),
        });
    };

    while i < src.len() {
        let b = src[i];
        i += 1;
        match b {
            b'{' => {
                stack.push(st.clone());
                pass = 0;
            }
            b'}' => {
                let was = st.note;
                st = stack.pop().unwrap_or_default();
                if was && !st.note {
                    runs.push(Inline::Footnote(note.trim().into(), Marks::default()));
                    note.clear();
                }
                pass = 0;
                if stack.is_empty() {
                    break;
                }
            }
            b'\\' => {
                let Some(&c) = src.get(i) else { break };
                if c == b'\'' {
                    let h = src
                        .get(i + 1..i + 3)
                        .and_then(|h| std::str::from_utf8(h).ok())
                        .and_then(|h| u8::from_str_radix(h, 16).ok());
                    i = (i + 3).min(src.len());
                    if pass > 0 {
                        pass -= 1;
                    } else if let Some(h) = h {
                        put(cp1252(h), &st, &mut runs, &mut note);
                    }
                    continue;
                }
                if !c.is_ascii_alphabetic() {
                    i += 1;
                    match c {
                        b'~' => put('\u{a0}', &st, &mut runs, &mut note),
                        b'_' => put('\u{2011}', &st, &mut runs, &mut note),
                        b'*' => st.skip = true,
                        b'\n' | b'\r' if !st.skip => {
                            if st.note {
                                note.push('\n')
                            } else {
                                end(&mut runs, &st, &mut out)
                            }
                        }
                        b'\\' | b'{' | b'}' => put(c as char, &st, &mut runs, &mut note),
                        _ => {}
                    }
                    continue;
                }
                let s = i;
                while src.get(i).is_some_and(u8::is_ascii_alphabetic) {
                    i += 1;
                }
                let word = std::str::from_utf8(&src[s..i]).unwrap_or("");
                let s = i;
                if src.get(i) == Some(&b'-') {
                    i += 1;
                }
                while src.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                let n: Option<i32> = std::str::from_utf8(&src[s..i]).ok().and_then(|t| t.parse().ok());
                if src.get(i) == Some(&b' ') {
                    i += 1;
                }
                let yes = n != Some(0);
                if SKIP.contains(&word) {
                    st.skip = true;
                }
                match word {
                    "bin" => i = i.saturating_add(n.unwrap_or(0).max(0) as usize).min(src.len()),
                    "uc" => st.uc = n.unwrap_or(1).clamp(0, 8) as usize,
                    "u" => {
                        let v = n.unwrap_or(0);
                        let v = if v < 0 { v + 65536 } else { v } as u32;
                        pass = st.uc;
                        // Two halves make one character outside the basic range.
                        let c = match (high.take(), v) {
                            (_, 0xD800..=0xDBFF) => {
                                high = Some(v);
                                None
                            }
                            (Some(h), 0xDC00..=0xDFFF) => char::from_u32(0x10000 + ((h - 0xD800) << 10) + (v - 0xDC00)),
                            _ => char::from_u32(v),
                        };
                        if let Some(c) = c {
                            match c {
                                '\u{2028}' if !st.skip => runs.push(Inline::Break),
                                c => put(c, &st, &mut runs, &mut note),
                            }
                        }
                    }
                    _ if st.skip => {}
                    "par" | "sect" => {
                        if st.note {
                            note.push('\n')
                        } else {
                            end(&mut runs, &st, &mut out)
                        }
                    }
                    "page" => {
                        if !runs.is_empty() {
                            end(&mut runs, &st, &mut out);
                        }
                        out.push(Line::Page);
                    }
                    "line" => runs.push(Inline::Break),
                    "tab" if runs.is_empty() => {}
                    "tab" => put(' ', &st, &mut runs, &mut note),
                    "pard" => {
                        st.align = Align::Start;
                        st.head = None;
                        st.indent = 0;
                    }
                    "plain" => st.m = Marks::default(),
                    "i" => st.m.em = yes,
                    "b" => st.m.strong = yes,
                    "ul" => st.m.underline = yes,
                    "ulnone" => st.m.underline = false,
                    "strike" => st.m.strike = yes,
                    "scaps" => st.m.caps = yes,
                    "v" => st.skip = yes,
                    "qc" => st.align = Align::Center,
                    "qr" => st.align = Align::End,
                    "ql" | "qj" => st.align = Align::Start,
                    "li" => st.indent = n.unwrap_or(0),
                    "outlinelevel" => st.head = n.filter(|n| (0..9).contains(n)).map(|n| n as u8 + 1),
                    "footnote" => {
                        st.note = true;
                        st.m = Marks::default();
                    }
                    "emdash" => put('—', &st, &mut runs, &mut note),
                    "endash" => put('–', &st, &mut runs, &mut note),
                    "lquote" => put('‘', &st, &mut runs, &mut note),
                    "rquote" => put('’', &st, &mut runs, &mut note),
                    "ldblquote" => put('“', &st, &mut runs, &mut note),
                    "rdblquote" => put('”', &st, &mut runs, &mut note),
                    "bullet" => put('•', &st, &mut runs, &mut note),
                    _ => {}
                }
            }
            b'\r' | b'\n' => {}
            _ if pass > 0 => pass -= 1,
            b => put(cp1252(b), &st, &mut runs, &mut note),
        }
    }
    if !runs.is_empty() {
        end(&mut runs, &st, &mut out);
    }
    // Scrivener marks its own notes and styles in the text: <$Scr_Ps::0>, <!$Scr_Ps::0>.
    for l in &mut out {
        if let Line::Text(Block::Para { runs, .. }) = l {
            for r in runs.iter_mut() {
                if let Inline::Text(t, _) = r
                    && t.contains("$Scr_")
                {
                    *t = strip(t);
                }
            }
            merge(runs);
        }
    }
    Ok(out)
}

fn strip(t: &str) -> String {
    let mut o = String::new();
    let mut rest = t;
    while let Some(a) = rest.find("<$Scr_").into_iter().chain(rest.find("<!$Scr_")).min() {
        o.push_str(&rest[..a]);
        rest = rest[a..].find('>').map_or("", |b| &rest[a + b + 1..]);
    }
    o + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::doc::text;
    #[test]
    fn reads_what_writers_write() {
        let s = br"{\rtf1\ansi\ansicpg1252{\fonttbl{\f0 Times;}}{\*\generator X;}\pard\qc Title\par\pard\li720 It\rquote s \i caf\'e9\i0  \u8212?{\b bold}.{\super\chftn}{\footnote\pard See {\i Emma}.}\line next \u-10179?\u-8704?\par\pard <$Scr_Ps::0>Kept<!$Scr_Ps::0>\page End \{x\}}";
        let l = read(s).unwrap();
        assert_eq!(l[0], Line::Text(Block::Para { align: Align::Center, quote: false, runs: vec![text("Title")] }));
        let Line::Text(Block::Para { runs, quote, .. }) = &l[1] else { panic!() };
        assert!(quote);
        assert_eq!(runs[0], text("It’s "));
        assert_eq!(runs[1], Inline::Text("café".into(), Marks { em: true, ..Default::default() }));
        assert_eq!(runs[2], text(" —"));
        assert_eq!(runs[5], Inline::Footnote("See Emma.".into(), Marks::default()));
        assert_eq!(runs[7], text("next 😀"));
        assert_eq!(l[2], Line::Text(Block::para(vec![text("Kept")])));
        assert_eq!((&l[3], &l[4]), (&Line::Page, &Line::Text(Block::para(vec![text("End {x}")]))));
    }
    #[test]
    fn survives_rubbish() {
        for s in [
            "{\\rtf1",
            "{\\rtf1}}}}}",
            "{\\rtf1\\bin999999999 x",
            "{\\rtf1\\'",
            "{\\rtf1\\u",
            "{\\rtf1 \\u-1? \\u55357?x}",
        ] {
            let _ = read(s.as_bytes());
        }
        assert!(read(b"hello").is_err());
    }
}
